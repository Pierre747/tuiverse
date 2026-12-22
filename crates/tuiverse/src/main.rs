//! `tuiverse` command line.

mod cli;
mod doctor;
mod lang;
mod report;

use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::ArgMatches;
use rustix::process::geteuid;
use serde::Deserialize;
use tuiverse_core::{
    adapter::AdapterWarning,
    catalog::Catalog,
    desktop,
    inventory::{self, Inventory, Sources},
    model::{Application, Interface},
    path_scan::{self, PathIssue, SearchDir},
    store::{AnalysisCache, Config, Dirs, Library},
    text::printable,
};

use lang::{Lang, Text, pair, t};
use report::Applications;

type Result<T> = std::result::Result<T, String>;

pub struct App {
    lang: Lang,
    dirs: Dirs,
    library: Library,
    catalog: Catalog,
    search: Vec<SearchDir>,
    issues: Vec<PathIssue>,
}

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
        let dirs = dirs.ok_or_else(|| t(lang, Text::NoHome).to_owned())?;
        let config = config.map_err(|e| e.to_string())?.unwrap_or_default();
        let library = Library::load(&dirs).map_err(|e| e.to_string())?;
        let (search, issues) = path_scan::search_dirs(
            env::var_os("PATH").as_deref(),
            dirs.home.as_deref(),
            &config.extra_paths,
        );
        App {
            lang,
            dirs,
            library,
            catalog: Catalog::embedded(),
            search,
            issues,
        }
        .run(&args)
    })();
    match result {
        Ok(out) => match io::stdout().lock().write_all(out.as_bytes()) {
            // `tuiverse list | head` is not a failure.
            Err(e) if e.kind() != io::ErrorKind::BrokenPipe => ExitCode::FAILURE,
            _ => ExitCode::SUCCESS,
        },
        Err(e) => {
            eprintln!("{}", pair(lang, t(lang, Text::Error), multiline(&e)));
            ExitCode::FAILURE
        }
    }
}

fn multiline(s: &str) -> String {
    s.lines().map(printable).collect::<Vec<_>>().join("\n")
}

impl App {
    fn run(&self, args: &ArgMatches) -> Result<String> {
        let (name, args) = args.subcommand().ok_or("no command")?;
        // Not every subcommand has every flag.
        let flag = |n: &str| matches!(args.try_get_one::<bool>(n), Ok(Some(true)));
        let text = |n: &str| {
            args.get_one::<String>(n)
                .map(String::as_str)
                .unwrap_or_default()
        };
        let json = flag("json");
        match name {
            "scan" => {
                let inventory = self.scan(!flag("full"));
                let apps = visible(&inventory, false, false);
                Ok(if json {
                    report::json(Applications { applications: apps })
                } else {
                    report::summary(self.lang, &apps, inventory.executables)
                })
            }
            "list" => {
                let inventory = self.scan(true);
                let apps = visible(&inventory, flag("all"), flag("hidden"));
                Ok(if json {
                    report::json(Applications { applications: apps })
                } else {
                    report::list(self.lang, &apps)
                })
            }
            "info" => {
                let inventory = self.scan(true);
                let app = self.find(&inventory, text("app"))?;
                Ok(if json {
                    report::json(Applications {
                        applications: vec![app],
                    })
                } else {
                    report::info(self.lang, app)
                })
            }
            "doctor" => Ok(doctor::run(self, &self.scan(true), json)),
            "classify" => {
                let kind = text("type");
                let interface = (kind != "auto").then(|| {
                    Interface::deserialize(serde::de::value::StrDeserializer::<
                        serde::de::value::Error,
                    >::new(kind))
                    .expect("clap only accepts known types")
                });
                self.choose(text("app"), |c| c.interface = interface)
            }
            "hide" => self.choose(text("app"), |c| c.hidden = true),
            "unhide" => self.choose(text("app"), |c| c.hidden = false),
            "add" => {
                let given = args.get_one::<PathBuf>("path").ok_or("path")?;
                self.add(given)
            }
            other => Err(other.to_owned()),
        }
    }

    fn scan(&self, use_cache: bool) -> Inventory {
        let cache = match use_cache {
            true => AnalysisCache::load(&self.dirs),
            false => AnalysisCache::default(),
        };
        let desktop_dirs = desktop::application_dirs(
            &self.dirs.data_home,
            env::var_os("XDG_DATA_DIRS").as_deref(),
        );
        let inventory = inventory::scan(&Sources {
            dirs: &self.search,
            desktop: &desktop::read(&desktop_dirs),
            managers: &tuiverse_adapters::available(),
            catalog: &self.catalog,
            library: &self.library,
            cache: &cache,
            exclude: env::current_exe().ok().as_deref(),
        });
        for (manager, e) in &inventory.failures {
            self.warn(&format!("{}: {e}", manager.0));
        }
        for (manager, w) in &inventory.warnings {
            // Permanent state of the system: `doctor` explains it.
            if !matches!(w, AdapterWarning::MissingRepositoryDatabases(_)) {
                self.warn(&format!(
                    "{}: {}",
                    manager.0,
                    doctor::describe(self.lang, w)
                ));
            }
        }
        // Under sudo, HOME may be the user's: do not leave root's files there.
        let sudo = geteuid().is_root() && env::var_os("SUDO_UID").is_some();
        if inventory.cache_changed
            && !sudo
            && let Err(e) = inventory.cache.save(&self.dirs)
        {
            self.warn(&pair(self.lang, t(self.lang, Text::CacheNotSaved), e));
        }
        inventory
    }

    fn warn(&self, message: &str) {
        eprintln!(
            "{}",
            pair(self.lang, t(self.lang, Text::Warning), printable(message))
        );
    }

    /// Identifier first, then exact name, then command.
    fn find<'a>(&self, inventory: &'a Inventory, query: &str) -> Result<&'a Application> {
        let apps = &inventory.applications;
        let by_command = |a: &Application| {
            a.installations
                .iter()
                .flat_map(|i| &i.executables)
                .any(|e| e.command == query)
        };
        let tests: [&dyn Fn(&Application) -> bool; 3] = [
            &|a| a.id.to_string() == query,
            &|a| a.name.eq_ignore_ascii_case(query) || by_command(a),
            &|a| {
                a.installations
                    .iter()
                    .any(|i| i.package.as_ref().is_some_and(|p| p.name == query))
            },
        ];
        for test in tests {
            let found: Vec<&Application> = apps.iter().filter(|a| test(a)).collect();
            match found.as_slice() {
                [] => {}
                [one] => return Ok(one),
                many => {
                    let ids: Vec<String> = many.iter().map(|a| format!("  {}", a.id)).collect();
                    let intro = t(self.lang, Text::Ambiguous);
                    return Err(format!("{intro}\n{}", ids.join("\n")));
                }
            }
        }
        Err(pair(self.lang, t(self.lang, Text::NotFound), query))
    }

    fn choose(
        &self,
        query: &str,
        change: impl FnOnce(&mut tuiverse_core::store::AppChoices),
    ) -> Result<String> {
        let inventory = self.scan(true);
        let id = self.find(&inventory, query)?.id.to_string();
        Library::update(&self.dirs, |l| {
            change(l.apps.entry(id.clone()).or_default())
        })
        .map_err(|e| e.to_string())?;
        Ok(format!(
            "{}: {}\n",
            t(self.lang, Text::Saved),
            printable(&id)
        ))
    }

    fn add(&self, given: &std::path::Path) -> Result<String> {
        let bad = || {
            pair(
                self.lang,
                t(self.lang, Text::NotExecutable),
                given.display(),
            )
        };
        // Same form as scanned paths: resolved directory, literal file name.
        let absolute = std::path::absolute(given).map_err(|_| bad())?;
        let path = match (
            absolute.parent().map(|d| d.canonicalize()),
            absolute.file_name(),
        ) {
            (Some(Ok(dir)), Some(name)) => dir.join(name),
            _ => return Err(bad()),
        };
        path_scan::inspect(path.clone(), false).ok_or_else(bad)?;
        Library::update(&self.dirs, |l| {
            if !l.programs.contains(&path) {
                l.programs.push(path.clone());
            }
        })
        .map_err(|e| e.to_string())?;
        // The program was added as a terminal application: say so.
        let updated = App {
            library: Library::load(&self.dirs).map_err(|e| e.to_string())?,
            catalog: Catalog::embedded(),
            dirs: self.dirs.clone(),
            search: self.search.clone(),
            issues: Vec::new(),
            lang: self.lang,
        };
        let inventory = updated.scan(true);
        let app = inventory.applications.iter().find(|a| {
            a.installations
                .iter()
                .flat_map(|i| &i.executables)
                .any(|e| e.path == path)
        });
        let id = app.ok_or_else(bad)?.id.to_string();
        updated.choose(&id, |c| {
            c.hidden = false;
            c.interface.get_or_insert(Interface::Tui);
        })
    }
}

fn visible(inventory: &Inventory, all: bool, hidden: bool) -> Vec<&Application> {
    inventory
        .applications
        .iter()
        .filter(|a| all || a.classification.interface.is_terminal_ui())
        .filter(|a| hidden || !a.hidden)
        .collect()
}
