//! `tuiverse`: interface when called alone, commands otherwise.

mod cli;
mod copies;
mod desktop;
mod doctor;
mod engine;
mod launch;
mod own;
mod report;
mod ui;
mod words;

use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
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
    adapter::{Operation, PackageManager},
    catalog::{self, Entry},
    model::{AppId, Application, Interface, ManagerId},
    selection::{Selected, Selection},
    store::{
        AppChoices, Config, Dirs, Journal, Library, Snapshot, Updates, Upstream, collection_names,
    },
    text::printable,
};

use engine::{Engine, Result, Scan, matching};
use launch::Request;
use report::{Applications, UpdateLine};
use words::{Text, pair, t};

fn main() -> ExitCode {
    let dirs = Dirs::from_env();
    let config = dirs.as_ref().map(Config::load).transpose();
    let args = cli::command().get_matches();
    let result = (|| {
        if let Some(("check-entry", args)) = args.subcommand() {
            return check_entries(args);
        }
        let dirs = dirs.ok_or_else(|| t(Text::NoHome).to_owned())?;
        let config = config.map_err(|e| e.to_string())?.unwrap_or_default();
        run(Engine::new(dirs, config), &args)
    })();
    match result {
        Ok(out) => match io::stdout().lock().write_all(out.as_bytes()) {
            // `tuiverse list | head` is not a failure.
            Err(e) if e.kind() != io::ErrorKind::BrokenPipe => ExitCode::FAILURE,
            _ => ExitCode::SUCCESS,
        },
        Err(e) => {
            let e = e.lines().map(printable).collect::<Vec<_>>().join("\n");
            eprintln!("{}", pair(t(Text::Error), e));
            ExitCode::FAILURE
        }
    }
}

fn run(engine: Engine, args: &ArgMatches) -> Result<String> {
    let Some((name, args)) = args.subcommand() else {
        if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
            if desktop::needs_window() {
                desktop::open_window();
            }
            return Err(t(Text::NeedsTerminal).to_owned());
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
        Ok(saved(id))
    };
    match name {
        "scan" => {
            let inventory = scan(!flag("full"))?.inventory;
            let apps = visible(&inventory.applications, false, false);
            Ok(if json {
                report::json(Applications { applications: apps })
            } else {
                report::summary(&apps, inventory.executables)
            })
        }
        "list" => {
            let inventory = scan(true)?.inventory;
            let mut apps = visible(&inventory.applications, flag("all"), flag("hidden"));
            let library = load_library(&engine)?;
            apps.retain(|a| in_collection(&library, a, text("collection")));
            Ok(if json {
                report::json(Applications { applications: apps })
            } else {
                report::list(&apps)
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
                    let fields = report::entry(e, known.0.get(&e.id));
                    format!("{}\n{}", e.name, fields.render(2))
                });
            }
            let app = found?;
            let applications = vec![app];
            Ok(if json {
                // Not the content of profiles, which may be secret.
                let c = choices(&engine, app)?;
                let profiles: Vec<&String> = c.profiles.iter().map(|p| &p.name).collect();
                report::json(serde_json::json!({
                    "applications": applications, "note": c.note,
                    "collections": c.collections, "profiles": profiles,
                }))
            } else {
                let updates = Updates::load(&engine.dirs);
                let mut out = report::info(app, engine.description(app), &updates);
                let mine = report::choices(&choices(&engine, app)?);
                if !mine.is_empty() {
                    out += &format!("\n{mine}");
                }
                if let AppId::Catalog(id) = &app.id
                    && let Some(a) = Upstream::load(&engine.dirs).0.get(id)
                {
                    let label = t(Text::UpstreamVersion);
                    out += &format!("\n{}\n", pair(label, report::announced(a)));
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
            let mut request = Request::new(program.clone());
            let name = text("profile");
            if !name.is_empty() {
                let library = load_library(&engine)?;
                let profiles = library.apps.get(&id.to_string()).map(|c| &c.profiles);
                let found = profiles.and_then(|p| p.iter().find(|p| p.name == name));
                let p = found.ok_or_else(|| pair(t(Text::ProfileNotFound), name))?;
                let filled = request.with(&p.args, &p.dir, &p.env);
                request = filled.map_err(|e| pair(name, t(e)))?;
            } else if given.is_empty() {
                let command = program.file_name().and_then(OsStr::to_str);
                let word = command.and_then(|c| engine.catalog.subcommand(c));
                request.args.extend(word.map(OsString::from));
            }
            request.args.extend(given);
            if let Err(e) = engine.record(&id, &program) {
                engine.warn(&e.to_string());
            }
            Err(launch::replace(&request))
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
                report::hits(&hits)
            })
        }
        "updates" => {
            // Installed versions may have changed: what follows compares them.
            let apps = scan(true)?.inventory.applications;
            let (updates, notices) = engine.check_updates(&Default::default())?;
            notices.iter().for_each(|n| engine.warn(n));
            if let Some(c) = copies::Copies::find(&engine) {
                engine.warn(&c.describe());
            }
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
                let own = updates.tuiverse.filter(|r| r.is_newer(own::VERSION));
                let own = own.map(|r| {
                    let title = pair(t(Text::OwnNewer), &r.version);
                    format!("{title}. {}\n", t(Text::OwnCommand))
                });
                report::updates(&lines, flag("all")) + &own.unwrap_or_default()
            })
        }
        "upgrade" if text("app") == "tuiverse" => update_own(&engine, flag("dry-run")),
        "install" | "upgrade" | "remove" => {
            let operation = match name {
                "install" => engine.to_install(text("package"))?,
                "upgrade" if text("app").is_empty() => {
                    let manager = match text("manager") {
                        "" => engine.system().map(PackageManager::id),
                        name => Some(ManagerId(name.to_owned())),
                    };
                    Operation::Upgrade {
                        manager: manager.ok_or(t(Text::NoManager))?,
                        name: None,
                        aur: !flag("no-aur"),
                    }
                }
                _ => {
                    let apps = scan(true)?.inventory.applications;
                    let (manager, package) = engine.installed(&apps, text("app"))?;
                    match name {
                        "upgrade" => Operation::Upgrade {
                            manager,
                            name: Some(package),
                            aur: true,
                        },
                        _ => Operation::Remove {
                            manager,
                            name: package,
                            unneeded: flag("unneeded"),
                        },
                    }
                }
            };
            let done = operate(&engine, &operation, flag("dry-run"), json)?;
            Ok(done.unwrap_or_else(|| format!("{}\n", t(Text::Cancelled))))
        }
        "catalog" if flag("refresh") => {
            let new = engine.refresh_catalog()?;
            let total = engine.renewed().catalog.offered().count();
            Ok(format!("{}\n", report::refreshed(new.as_deref(), total)))
        }
        "catalog" => {
            let terms: Vec<String> = args
                .get_many::<String>("terms")
                .map(|v| v.map(|t| t.to_lowercase()).collect())
                .unwrap_or_default();
            let mut entries: Vec<&Entry> = engine.catalog.offered().collect();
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
                report::catalog(&entries, &installed)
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
                let version = answer.version.as_deref().unwrap_or(t(Text::Unknown));
                let from = entry.repository().unwrap_or_default();
                format!("{} ({from})\n", pair(&entry.name, printable(version)))
            })
        }
        "draft" => {
            let apps = scan(true)?.inventory.applications;
            let app = engine.find(&apps, text("app"))?;
            if let AppId::Catalog(id) = &app.id {
                return Err(pair(t(Text::AlreadyInCatalog), id));
            }
            Ok(catalog::draft(app).1)
        }
        "log" => {
            let operations = Journal::load(&engine.dirs);
            Ok(if json {
                report::json(serde_json::json!({ "operations": operations }))
            } else {
                report::log(&operations)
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
        "note" => match args.get_one::<String>("text") {
            Some(note) if note.chars().any(char::is_control) => Err(t(Text::OneLine).to_owned()),
            Some(note) => choose(&|c| note.trim().clone_into(&mut c.note)),
            None => {
                let apps = scan(true)?.inventory.applications;
                let note = choices(&engine, engine.find(&apps, text("app"))?)?.note;
                Ok(format!("{}\n", printable(&note)))
            }
        },
        "tag" | "untag" => {
            let names = collection_names(text("collection"));
            if names.is_empty() || names.iter().any(|n| n.chars().any(char::is_control)) {
                return Err(t(Text::ArgCollection).to_owned());
            }
            choose(&|c| match name {
                "tag" => c.collections.extend(names.iter().cloned()),
                _ => c.collections.retain(|n| !names.contains(n)),
            })
        }
        "export" => {
            let inventory = scan(true)?.inventory;
            let library = load_library(&engine)?;
            let mut apps = visible(&inventory.applications, false, false);
            apps.retain(|a| in_collection(&library, a, text("collection")));
            apps.retain(|a| a.favorite || !flag("favorites"));
            let (selection, left_out) = Selection::of(&apps, &library, flag("notes"));
            if !left_out.is_empty() {
                engine.warn(&pair(t(Text::LeftOut), left_out.join(", ")));
            }
            Ok(selection.to_toml())
        }
        "import" => {
            let path = args.get_one::<PathBuf>("file").ok_or("file")?;
            let bad = |e: String| pair(&path.display().to_string(), e);
            let selection = fs::read_to_string(path).map_err(|e| bad(e.to_string()))?;
            let selection = Selection::parse(&selection).map_err(bad)?;
            import(
                &engine,
                &selection,
                &scan(true)?.inventory.applications,
                flag("dry-run"),
            )
        }
        "menu" => {
            let menu = desktop::Menu::new(&engine.dirs).ok_or_else(|| t(Text::NoHome))?;
            let (files, text) = match flag("remove") {
                true => (menu.remove(), Text::MenuRemoved),
                false => (menu.add(), Text::MenuAdded),
            };
            let files = files.map_err(|e| e.to_string())?;
            let lines = files.iter().map(|p| format!("  {}\n", p.display()));
            Ok(format!("{}\n{}", t(text), lines.collect::<String>()))
        }
        "add" => {
            let path = args.get_one::<PathBuf>("path").ok_or("path")?;
            Ok(saved(engine.add(path)?))
        }
        other => Err(other.to_owned()),
    }
}

/// Works without the embedded catalog: from a source tree, the entry to check is
/// already in it, mistakes included.
fn check_entries(args: &ArgMatches) -> Result<String> {
    let paths: Vec<&PathBuf> = args.get_many("files").into_iter().flatten().collect();
    let mut files = Vec::new();
    for p in &paths {
        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
        let body = fs::read_to_string(p);
        let body = body.map_err(|e| pair(&p.display().to_string(), e))?;
        files.push((stem.into_owned(), body));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
    catalog::check(&files).map_err(|e| e.join("\n"))?;
    let done = files.iter().map(|(stem, _)| {
        let stem = printable(stem);
        pair(&stem, t(Text::EntryValid)) + "\n"
    });
    Ok(done.collect())
}

fn update_own(engine: &Engine, dry_run: bool) -> Result<String> {
    if !(dry_run || io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return Err(t(Text::AskTerminal).to_owned());
    }
    engine.check_own()?;
    let own = own::Own::prepare(engine)?;
    let text = format!("{}\n", own.lines().join("\n"));
    if dry_run {
        return Ok(text);
    }
    if !confirmed(&text)? {
        return Ok(format!("{}\n", t(Text::Cancelled)));
    }
    let failed = |e: String| pair(t(Text::OwnFailed), e);
    own.perform(engine).map_err(failed)?;
    Ok(format!("{} {}\n", t(Text::OwnDone), own.version))
}

/// Shows what will happen, then waits for a yes. Ctrl-C is then for the program
/// that does it: TUIverse stays, to write down how it ended.
fn confirmed(text: &str) -> Result<bool> {
    let asked = write!(io::stdout(), "{text}\n{} ", t(Text::Continue));
    asked
        .and_then(|()| io::stdout().flush())
        .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    let _ = io::stdin().read_line(&mut answer);
    if !["y", "yes"].contains(&answer.trim().to_lowercase().as_str()) {
        return Ok(false);
    }
    for signal in [SIGINT, SIGQUIT] {
        flag::register(signal, Arc::default()).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

fn operate(
    engine: &Engine,
    operation: &Operation,
    dry_run: bool,
    json: bool,
) -> Result<Option<String>> {
    if !(dry_run || io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return Err(t(Text::AskTerminal).to_owned());
    }
    let plan = engine.plan(operation)?;
    if json {
        return Ok(Some(report::json(serde_json::json!({ "plan": plan }))));
    }
    let title = printable(&report::plan_title(&plan.operation));
    let text = format!("{title}\n\n{}\n", report::plan(&plan).join("\n"));
    if dry_run {
        return Ok(Some(text));
    }
    if !confirmed(&text)? {
        return Ok(None);
    }
    let result = engine.perform(&plan);
    // Even after a failure, something may have changed.
    if let Err(e) = engine.scan(true) {
        engine.warn(&e);
    }
    let why = match result {
        Ok(o) if o.status.success() => return Ok(Some(String::new())),
        Ok(o) => o.status.to_string(),
        Err(e) => e.to_string(),
    };
    Err(pair(t(Text::OperationFailed), why))
}

fn saved(id: impl ToString) -> String {
    let id = printable(&id.to_string());
    pair(t(Text::Saved), id) + "\n"
}

/// Installs what is missing, then adds favorites, collections and notes. A
/// refusal stops everything.
fn import(
    engine: &Engine,
    selection: &Selection,
    apps: &[Application],
    dry_run: bool,
) -> Result<String> {
    let installed: HashSet<(&str, &str)> = apps
        .iter()
        .flat_map(|a| a.installations.iter().filter_map(|i| i.package.as_ref()))
        .map(|p| (p.manager.0.as_str(), p.name.as_str()))
        .collect();
    let here: HashSet<String> = apps.iter().map(|a| a.id.to_string()).collect();
    let mut missing: Vec<&Selected> = selection.applications.iter().collect();
    // Installed in another way counts too.
    missing.retain(|a| {
        !installed.contains(&(a.manager.as_str(), a.package.as_str())) && !here.contains(&a.id)
    });
    missing.sort_by_key(|a| &a.package);
    let mut out = String::new();
    if missing.is_empty() {
        out = format!("{}\n", t(Text::AllHere));
    }
    let (operations, nowhere) = engine.locate(&missing);
    for operation in &operations {
        match operate(engine, operation, dry_run, false)? {
            Some(text) => out += &text,
            None => return Ok(format!("{}\n", t(Text::Cancelled))),
        }
    }
    if !nowhere.is_empty() {
        engine.warn(&pair(t(Text::NowhereFound), nowhere.join(", ")));
    }
    if dry_run {
        return Ok(out);
    }
    let mut changed = false;
    Library::update(&engine.dirs, |library| {
        for a in &selection.applications {
            let choices = library.apps.entry(a.id.clone()).or_default();
            let before = choices.clone();
            a.merge_into(choices);
            changed |= *choices != before;
        }
    })
    .map_err(|e| e.to_string())?;
    if changed {
        out += &format!("{}\n", t(Text::ChoicesAdded));
    }
    Ok(out)
}

fn load_library(engine: &Engine) -> Result<Library> {
    Library::load(&engine.dirs).map_err(|e| e.to_string())
}

fn choices(engine: &Engine, app: &Application) -> Result<AppChoices> {
    let mut library = load_library(engine)?;
    Ok(library.apps.remove(&app.id.to_string()).unwrap_or_default())
}

/// No name: all of them.
fn in_collection(library: &Library, a: &Application, name: &str) -> bool {
    let choices = library.apps.get(&a.id.to_string());
    name.is_empty() || choices.is_some_and(|c| c.collections.contains(name))
}

fn visible(apps: &[Application], all: bool, hidden: bool) -> Vec<&Application> {
    apps.iter()
        .filter(|a| all || a.is_certain())
        .filter(|a| hidden || !a.hidden)
        .collect()
}
