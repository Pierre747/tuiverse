//! `tuiverse`: interface when called alone, commands otherwise.

mod cli;
mod doctor;
mod engine;
mod lang;
mod launch;
mod report;
mod ui;

use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};

use clap::ArgMatches;
use serde::Deserialize;
use signal_hook::{
    consts::{SIGINT, SIGQUIT},
    flag,
};
use tuiverse_core::{
    adapter::Operation,
    catalog::{self, Entry},
    model::{AppId, Application, Interface},
    store::{AppChoices, Config, Dirs, Journal, Snapshot, Updates, Upstream},
    text::printable,
};

use engine::{Engine, Result, Scan, matching};
use lang::{Lang, Text, pair, t};
use report::{Applications, UpdateLine};

fn main() -> ExitCode {
    // The language of the help comes from the configuration, so read it first.
    let dirs = Dirs::from_env();
    let config = dirs.as_ref().map(Config::load).transpose();
    let lang = Lang::pick(match &config {
        Ok(Some(c)) => c.language.as_deref(),
        _ => None,
    });
    let args = cli::command(lang).get_matches();
    let result = (|| {
        if let Some(("check-entry", args)) = args.subcommand() {
            return check_entries(lang, args);
        }
        let dirs = dirs.ok_or_else(|| t(lang, Text::NoHome).to_owned())?;
        let config = config.map_err(|e| e.to_string())?.unwrap_or_default();
        run(Engine::new(lang, dirs, config), &args)
    })();
    match result {
        Ok(out) => match io::stdout().lock().write_all(out.as_bytes()) {
            // `tuiverse list | head` is not a failure.
            Err(e) if e.kind() != io::ErrorKind::BrokenPipe => ExitCode::FAILURE,
            _ => ExitCode::SUCCESS,
        },
        Err(e) => {
            let e = e.lines().map(printable).collect::<Vec<_>>().join("\n");
            eprintln!("{}", pair(lang, t(lang, Text::Error), e));
            ExitCode::FAILURE
        }
    }
}

fn run(engine: Engine, args: &ArgMatches) -> Result<String> {
    let lang = engine.lang;
    let Some((name, args)) = args.subcommand() else {
        if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
            return Err(t(lang, Text::NeedsTerminal).to_owned());
        }
        return ui::run(engine).map(|()| String::new());
    };
    // Not every subcommand has every flag.
    let flag = |n: &str| matches!(args.try_get_one::<bool>(n), Ok(Some(true)));
    let text = |n: &str| {
        args.get_one::<String>(n)
            .map(String::as_str)
            .unwrap_or_default()
    };
    let json = flag("json");
    let scan = |use_cache| -> Result<Scan> {
        let scan = engine.scan(use_cache)?;
        scan.warnings.iter().for_each(|w| engine.warn(w));
        Ok(scan)
    };
    let choose = |change: &dyn Fn(&mut AppChoices)| {
        let apps = scan(true)?.inventory.applications;
        let id = &engine.find(&apps, text("app"))?.id;
        engine.choose(id, change)?;
        Ok(saved(lang, id))
    };
    match name {
        "scan" => {
            let inventory = scan(!flag("full"))?.inventory;
            let apps = visible(&inventory.applications, false, false);
            Ok(if json {
                report::json(Applications { applications: apps })
            } else {
                report::summary(lang, &apps, inventory.executables)
            })
        }
        "list" => {
            let inventory = scan(true)?.inventory;
            let apps = visible(&inventory.applications, flag("all"), flag("hidden"));
            Ok(if json {
                report::json(Applications { applications: apps })
            } else {
                report::list(lang, &apps)
            })
        }
        "info" => {
            let apps = scan(true)?.inventory.applications;
            let found = engine.find(&apps, text("app"));
            // Not installed, but known: say what it is.
            if let (true, Ok(e)) = (
                matching(&apps, text("app")).is_empty(),
                engine.entry(text("app")),
            ) {
                let known = Upstream::load(&engine.dirs);
                return Ok(if json {
                    report::json(serde_json::json!({ "applications": [], "catalog": [e] }))
                } else {
                    let fields = report::entry(&engine, e, known.0.get(&e.id));
                    format!("{}\n{}", e.name, fields.render(2))
                });
            }
            let app = found?;
            let applications = vec![app];
            Ok(if json {
                report::json(Applications { applications })
            } else {
                let updates = Updates::load(&engine.dirs);
                let mut out = report::info(lang, app, engine.description(app), &updates);
                if let AppId::Catalog(id) = &app.id
                    && let Some(a) = Upstream::load(&engine.dirs).0.get(id)
                {
                    let label = t(lang, Text::UpstreamVersion);
                    out += &format!("\n{}\n", pair(lang, label, report::announced(lang, a)));
                }
                out
            })
        }
        "launch" => {
            let given: Vec<OsString> = args
                .get_many("args")
                .map(|a| a.cloned().collect())
                .unwrap_or_default();
            // The last known inventory is enough, as long as the file is still there.
            let known = Snapshot::load(&engine.dirs)
                .and_then(|s| engine.find_program(&s.applications, text("app")).ok())
                .filter(|(_, path)| path.is_file());
            let (id, program) = match known {
                Some(found) => found,
                None => engine.find_program(&scan(true)?.inventory.applications, text("app"))?,
            };
            if let Err(e) = engine.record(&id, &program) {
                engine.warn(&e.to_string());
            }
            Err(launch::replace(&program, &given))
        }
        "search" => {
            let terms: Vec<&str> = args
                .get_many::<String>("terms")
                .map(|v| v.map(String::as_str).collect())
                .unwrap_or_default();
            let (hits, notices) = engine.search(&terms.join(" "));
            notices.iter().for_each(|n| engine.warn(n));
            Ok(if json {
                report::json(serde_json::json!({ "packages": hits, "notices": notices }))
            } else {
                report::hits(lang, &hits)
            })
        }
        "updates" => {
            // Installed versions may have changed: what follows compares them.
            let apps = scan(true)?.inventory.applications;
            let (updates, notices) = engine.check_updates()?;
            notices.iter().for_each(|n| engine.warn(n));
            let packages: HashSet<(&str, &str)> = visible(&apps, false, true)
                .into_iter()
                .flat_map(|a| a.installations.iter().filter_map(|i| i.package.as_ref()))
                .map(|p| (p.manager.0.as_str(), p.name.as_str()))
                .collect();
            let lines: Vec<UpdateLine> = updates
                .available()
                .map(|(manager, name, checked)| UpdateLine {
                    application: packages.contains(&(manager, name)),
                    manager: manager.into(),
                    name: name.into(),
                    checked: checked.clone(),
                })
                .collect();
            Ok(if json {
                report::json(serde_json::json!({
                    "checked_at": updates.checked_at, "updates": lines, "notices": notices,
                }))
            } else {
                report::updates(lang, &lines, flag("all"))
            })
        }
        "install" | "upgrade" | "remove" => {
            let operation = match name {
                "install" => engine.to_install(text("package"))?,
                "upgrade" => Operation::Upgrade {
                    aur: !flag("no-aur"),
                },
                _ => {
                    let apps = scan(true)?.inventory.applications;
                    Operation::Remove {
                        name: engine.to_remove(&apps, text("app"))?,
                        unneeded: flag("unneeded"),
                    }
                }
            };
            operate(&engine, &operation, flag("dry-run"), json)
        }
        "catalog" => {
            let terms: Vec<String> = args
                .get_many::<String>("terms")
                .map(|v| v.map(|t| t.to_lowercase()).collect())
                .unwrap_or_default();
            let mut entries: Vec<&Entry> = engine.catalog.entries().iter().collect();
            entries.retain(|e| {
                let words = engine.search_text(e);
                terms.iter().all(|t| words.contains(t))
            });
            let apps = scan(true)?.inventory.applications;
            let installed = report::installed_versions(&apps);
            Ok(if json {
                let ids: Vec<&&str> = installed.keys().collect();
                report::json(serde_json::json!({ "catalog": entries, "installed": ids }))
            } else {
                report::catalog(&engine, &entries, &installed)
            })
        }
        "upstream" => {
            let entry = engine.entry(text("app"))?;
            let answer = engine.upstream(&entry.id)?;
            Ok(if json {
                let source = entry.repository();
                report::json(serde_json::json!({
                    "id": entry.id, "version": answer.version, "source": source,
                }))
            } else {
                let version = answer.version.as_deref().unwrap_or(t(lang, Text::Unknown));
                let from = entry.repository().unwrap_or_default();
                format!("{} ({from})\n", pair(lang, &entry.name, printable(version)))
            })
        }
        "draft" => {
            let apps = scan(true)?.inventory.applications;
            let app = engine.find(&apps, text("app"))?;
            if let AppId::Catalog(id) = &app.id {
                return Err(pair(lang, t(lang, Text::AlreadyInCatalog), id));
            }
            Ok(catalog::draft(app).1)
        }
        "log" => {
            let operations = Journal::load(&engine.dirs);
            Ok(if json {
                report::json(serde_json::json!({ "operations": operations }))
            } else {
                report::log(lang, &operations)
            })
        }
        "doctor" => Ok(doctor::run(&engine, &scan(true)?.inventory, json)),
        "classify" => {
            let kind = text("type");
            let interface = (kind != "auto").then(|| {
                Interface::deserialize(
                    serde::de::value::StrDeserializer::<serde::de::value::Error>::new(kind),
                )
                .expect("clap only accepts known types")
            });
            choose(&|c| c.interface = interface)
        }
        "hide" => choose(&|c| c.hidden = true),
        "unhide" => choose(&|c| c.hidden = false),
        "favorite" => choose(&|c| c.favorite = true),
        "unfavorite" => choose(&|c| c.favorite = false),
        "add" => {
            let path = args.get_one::<PathBuf>("path").ok_or("path")?;
            Ok(saved(lang, engine.add(path)?))
        }
        other => Err(other.to_owned()),
    }
}

/// Works without the embedded catalog: from a source tree, the entry to check is
/// already in it, mistakes included.
fn check_entries(lang: Lang, args: &ArgMatches) -> Result<String> {
    let paths: Vec<&PathBuf> = args.get_many("files").into_iter().flatten().collect();
    let mut files = Vec::new();
    for p in &paths {
        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
        let body = fs::read_to_string(p);
        let body = body.map_err(|e| pair(lang, &p.display().to_string(), e))?;
        files.push((stem.into_owned(), body));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
    catalog::check(&files).map_err(|e| e.join("\n"))?;
    let done = files.iter().map(|(stem, _)| {
        let stem = printable(stem);
        pair(lang, &stem, t(lang, Text::EntryValid)) + "\n"
    });
    Ok(done.collect())
}

fn operate(engine: &Engine, operation: &Operation, dry_run: bool, json: bool) -> Result<String> {
    let l = engine.lang;
    if !(dry_run || io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return Err(t(l, Text::AskTerminal).to_owned());
    }
    let plan = engine.plan(operation)?;
    if json {
        return Ok(report::json(serde_json::json!({ "plan": plan })));
    }
    let title = printable(&report::plan_title(l, &plan.operation));
    let text = format!("{title}\n\n{}\n", report::plan(l, &plan).join("\n"));
    if dry_run {
        return Ok(text);
    }
    let asked = write!(io::stdout(), "{text}\n{} ", t(l, Text::Continue));
    asked
        .and_then(|()| io::stdout().flush())
        .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    let _ = io::stdin().read_line(&mut answer);
    if !["y", "yes", "o", "oui"].contains(&answer.trim().to_lowercase().as_str()) {
        return Ok(format!("{}\n", t(l, Text::Cancelled)));
    }
    // Ctrl-C is for the package manager: stay, to write down how it ended.
    for signal in [SIGINT, SIGQUIT] {
        flag::register(signal, Arc::default()).map_err(|e| e.to_string())?;
    }
    let result = engine.perform(&plan);
    // Even after a failure, something may have changed.
    if let Err(e) = engine.scan(true) {
        engine.warn(&e);
    }
    let why = match result {
        Ok(o) if o.status.success() => return Ok(String::new()),
        Ok(o) => o.status.to_string(),
        Err(e) => e.to_string(),
    };
    Err(pair(l, t(l, Text::OperationFailed), why))
}

fn saved(lang: Lang, id: impl ToString) -> String {
    let id = printable(&id.to_string());
    pair(lang, t(lang, Text::Saved), id) + "\n"
}

fn visible(apps: &[Application], all: bool, hidden: bool) -> Vec<&Application> {
    apps.iter()
        .filter(|a| all || a.classification.interface.is_terminal_ui())
        .filter(|a| hidden || !a.hidden)
        .collect()
}
