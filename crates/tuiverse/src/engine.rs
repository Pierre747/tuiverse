//! What the command line and the interface share: scanning, finding, choosing.

use std::{
    cmp::Reverse,
    env, io,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::SystemTime,
};

use rustix::process::geteuid;
use serde::Serialize;
use tuiverse_core::{
    adapter::{AdapterWarning, Found, Operation, PackageManager, Plan, PlanNote, Query, Target},
    catalog::{Catalog, Entry},
    desktop,
    inventory::{self, Inventory, Sources},
    model::{AppId, Application, Interface},
    path_scan::{self, PathIssue, SearchDir},
    store::{
        AnalysisCache, Announced, AppChoices, AurHelper, Config, Dirs, History, Journal, Launch,
        Library, Performed, Snapshot, Updates, Upstream,
    },
    text::printable,
};

use tuiverse_adapters::upstream::{self, UpstreamError};

use crate::{
    doctor,
    lang::{Lang, Text, category, pair, t},
    launch::{self, Outcome, Request},
    report,
};

pub type Result<T> = std::result::Result<T, String>;

pub struct Engine {
    pub lang: Lang,
    pub dirs: Dirs,
    pub catalog: Catalog,
    pub search: Vec<SearchDir>,
    pub issues: Vec<PathIssue>,
    pub config: Config,
    aur_helper: AurHelper,
    managers: OnceLock<Vec<Box<dyn PackageManager>>>,
}

/// A package that can be installed.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    #[serde(flatten)]
    pub found: Found,
    /// Name in the catalog: this is a terminal application. Otherwise, unknown.
    pub application: Option<String>,
}

pub struct Scan {
    pub inventory: Inventory,
    pub warnings: Vec<String>,
}

impl Engine {
    pub fn new(lang: Lang, dirs: Dirs, config: Config) -> Self {
        let (search, issues) = path_scan::search_dirs(
            env::var_os("PATH").as_deref(),
            dirs.home.as_deref(),
            &config.extra_paths,
            config.standard_paths,
        );
        Self {
            lang,
            dirs,
            catalog: Catalog::embedded(),
            search,
            issues,
            aur_helper: config.aur_helper,
            config,
            managers: OnceLock::new(),
        }
    }

    pub fn managers(&self) -> &[Box<dyn PackageManager>] {
        self.managers
            .get_or_init(|| tuiverse_adapters::available(&self.dirs.cache, self.aur_helper))
    }

    /// Searches everything the managers offer, applications of the catalog
    /// first. Also returns why the answer may be incomplete.
    pub fn search(&self, text: &str) -> (Vec<Hit>, Vec<String>) {
        let terms: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let entries = match terms.is_empty() {
            true => return Default::default(),
            false => self.catalog.search(&terms),
        };
        let (mut hits, mut notices) = (Vec::new(), Vec::new());
        for m in self.managers() {
            let id = m.id().0;
            let packages = entries.iter().filter_map(|e| e.packages.get(&id));
            let result = m.search(&Query {
                terms: terms.clone(),
                names: packages.flatten().cloned().collect(),
            });
            notices.extend(result.notices.iter().map(|n| doctor::notice(self.lang, n)));
            hits.extend(result.found.into_iter().map(|mut found| {
                let entry = self.catalog.by_package(&id, &found.name);
                if let Some(e) = entry {
                    found.description = self.entry_description(e).to_owned();
                }
                Hit {
                    application: entry.map(|e| e.name.clone()),
                    found,
                }
            }));
        }
        let whole = text.trim().to_lowercase();
        hits.sort_by_cached_key(|h| {
            let f = &h.found;
            let place = match f.name.to_lowercase() {
                n if n == whole => 0,
                n if n.starts_with(&whole) => 1,
                n if n.contains(&whole) => 2,
                _ => 3,
            };
            (
                h.application.is_none(),
                place,
                f.repository == "aur",
                Reverse(f.votes),
                f.name.clone(),
            )
        });
        (hits, notices)
    }

    /// Asks the managers what is newer. The system is not changed.
    pub fn check_updates(&self) -> Result<(Updates, Vec<String>)> {
        let mut updates = Updates::load(&self.dirs);
        let mut notices = Vec::new();
        for m in self.managers() {
            let check = m.check_updates();
            notices.extend(check.notices.iter().map(|n| doctor::notice(self.lang, n)));
            updates.record(&m.id(), &check, now());
        }
        if may_write()
            && let Err(e) = updates.save(&self.dirs)
        {
            notices.push(pair(self.lang, t(self.lang, Text::CacheNotSaved), e));
        }
        Ok((updates, notices))
    }

    /// Lowercase text to search in an entry, with its categories as displayed.
    pub fn search_text(&self, e: &Entry) -> String {
        let names = e.categories.iter().map(|c| category(self.lang, *c));
        let names: Vec<String> = names.map(str::to_lowercase).collect();
        format!("{} {}", e.search_text(), names.join(" "))
    }

    /// Entry of the catalog by identifier, name, command or installed application.
    pub fn entry(&self, query: &str) -> Result<&Entry> {
        let entries = self.catalog.entries().iter();
        let named = || entries.clone().find(|e| e.name.eq_ignore_ascii_case(query));
        let found = self.catalog.get(query).or_else(named);
        let found = found.or_else(|| self.catalog.find_command(query));
        found.ok_or_else(|| pair(self.lang, t(self.lang, Text::NotFound), query))
    }

    /// Asks the project itself, on the network, for its latest version.
    pub fn upstream(&self, id: &str) -> Result<Announced> {
        let l = self.lang;
        let entry = self.entry(id)?;
        let url = entry.repository();
        let url = url.ok_or_else(|| pair(l, &entry.name, t(l, Text::NoRepository)))?;
        let tags = upstream::tags(url).map_err(|e| match e {
            UpstreamError::NoGit => t(l, Text::NoGit).to_owned(),
            UpstreamError::TooSlow => pair(l, url, t(l, Text::TooSlow)),
            UpstreamError::Failed(why) => pair(l, url, why),
        })?;
        let project = url.trim_end_matches('/').rsplit('/').next();
        let mut names = vec![entry.id.as_str(), &entry.name];
        names.extend(project.map(|p| p.trim_end_matches(".git")));
        names.extend(entry.commands.iter().map(String::as_str));
        let answer = Announced {
            version: upstream::latest(&tags, &names),
            checked_at: now(),
        };
        if may_write() {
            let mut all = Upstream::load(&self.dirs);
            all.0.insert(entry.id.clone(), answer.clone());
            // Only a cache: the answer itself matters more.
            let _ = all.save(&self.dirs);
        }
        Ok(answer)
    }

    /// Prepares an operation. Nothing is changed.
    pub fn plan(&self, operation: &Operation) -> Result<Plan> {
        let managers = self.managers().first();
        let manager = managers.ok_or_else(|| t(self.lang, Text::NoManager).to_owned())?;
        let plan = manager.plan(operation);
        let mut plan = plan.map_err(|e| report::plan_error(self.lang, &e))?;
        if let Operation::Remove { .. } = plan.operation {
            let apps = Snapshot::load(&self.dirs).map(|s| s.applications);
            let mut commands: Vec<String> = apps
                .iter()
                .flatten()
                .flat_map(|a| &a.installations)
                .filter(|i| {
                    let name = i.package.as_ref().map(|p| &p.name);
                    plan.changes.iter().any(|c| Some(&c.name) == name)
                })
                .flat_map(|i| i.executables.iter().map(|e| e.command.clone()))
                .collect();
            commands.sort();
            commands.dedup();
            if commands.len() > 1 {
                plan.notes.push(PlanNote::RemovedCommands(commands));
            }
        }
        Ok(plan)
    }

    /// Runs a confirmed plan on the current terminal, and writes it down.
    pub fn perform(&self, plan: &Plan) -> io::Result<Outcome> {
        let mut command = plan.command.iter().cloned();
        let result = launch::run(&Request {
            program: command.next().unwrap_or_default().into(),
            args: command.map(Into::into).collect(),
            dir: None,
            env: Vec::new(),
        });
        if may_write() {
            let performed = Performed {
                at: now(),
                command: plan.command.clone(),
                exit_code: result.as_ref().ok().and_then(|o| o.status.code()),
            };
            if let Err(e) = Journal::add(&self.dirs, &performed) {
                self.warn(&e.to_string());
            }
        }
        result
    }

    /// What to install for `query`: `repository/name`, a package, or an
    /// application of the catalog. The repositories win over the AUR.
    pub fn to_install(&self, query: &str) -> Result<Operation> {
        let l = self.lang;
        if let Some((repository, name)) = query.split_once('/') {
            return Ok(Operation::install(repository, name));
        }
        let manager = self.managers().first();
        let manager = manager.ok_or_else(|| t(l, Text::NoManager).to_owned())?;
        let entry = self.catalog.get(query);
        let names = entry.and_then(|e| e.packages.get(&manager.id().0).cloned());
        let names = names.unwrap_or_default();
        let search = manager.search(&Query {
            terms: vec![query.to_owned()],
            names: names.clone(),
        });
        let candidates = std::iter::once(query).chain(names.iter().map(String::as_str));
        // The answers follow the order in which pacman would choose.
        let found = candidates
            .flat_map(|n| search.found.iter().filter(move |f| f.name == n))
            .min_by_key(|f| f.repository == "aur");
        if let (None, [name, ..]) = (found, names.as_slice()) {
            // Known to exist, but not in the repositories: the plan says what
            // is missing, such as a tool for the AUR.
            return Ok(Operation::install("aur", name));
        }
        // Why the search was incomplete only matters when it finds nothing.
        let found = found.ok_or_else(|| {
            let why = search.notices.iter().map(|n| doctor::notice(l, n));
            let first = pair(l, t(l, Text::PackageNotFound), query);
            let all: Vec<String> = std::iter::once(first).chain(why).collect();
            all.join("\n")
        })?;
        Ok(Operation::install(&found.repository, &found.name))
    }

    /// Where packages named by a selection can be installed from here: from the
    /// repositories, from the AUR, and those nothing offers.
    pub fn locate(&self, names: &[String]) -> Result<(Vec<Target>, Vec<Target>, Vec<String>)> {
        let manager = self.managers().first();
        let manager = manager.ok_or_else(|| t(self.lang, Text::NoManager).to_owned())?;
        let found = manager.search(&Query {
            terms: Vec::new(),
            names: names.to_vec(),
        });
        let (mut repositories, mut aur, mut missing) = (Vec::new(), Vec::new(), Vec::new());
        for n in names {
            let offers = found.found.iter().filter(|f| f.name == *n);
            let Some(f) = offers.min_by_key(|f| f.repository == "aur") else {
                missing.push(n.clone());
                continue;
            };
            let target = Target {
                repository: f.repository.clone(),
                name: n.clone(),
            };
            match f.repository.as_str() {
                "aur" => aur.push(target),
                _ => repositories.push(target),
            }
        }
        Ok((repositories, aur, missing))
    }

    /// Package to remove for an application, or for a package name.
    pub fn to_remove(&self, apps: &[Application], query: &str) -> Result<String> {
        let l = self.lang;
        let owns = |a: &&Application| {
            let mut packages = a.installations.iter().filter_map(|i| i.package.as_ref());
            packages.any(|p| p.name == query)
        };
        if apps.iter().any(|a| owns(&a)) || matching(apps, query).is_empty() {
            return Ok(query.to_owned());
        }
        let app = self.find(apps, query)?;
        let packages = app.installations.iter().filter_map(|i| i.package.as_ref());
        let mut names: Vec<&str> = packages.map(|p| p.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        match names.as_slice() {
            [] => Err(pair(l, t(l, Text::NotFromPackage), &app.name)),
            [one] => Ok((*one).to_owned()),
            many => Err(format!(
                "{}\n  {}",
                t(l, Text::Ambiguous),
                many.join("\n  ")
            )),
        }
    }

    pub fn scan(&self, use_cache: bool) -> Result<Scan> {
        let library = Library::load(&self.dirs).map_err(|e| e.to_string())?;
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
            managers: self.managers(),
            catalog: &self.catalog,
            library: &library,
            cache: &cache,
            exclude: env::current_exe().ok().as_deref(),
        });
        let mut warnings: Vec<String> = inventory
            .failures
            .iter()
            .map(|(m, e)| format!("{}: {e}", m.0))
            .collect();
        warnings.extend(
            inventory
                .warnings
                .iter()
                // Permanent state of the system: `doctor` explains it.
                .filter(|(_, w)| !matches!(w, AdapterWarning::MissingRepositoryDatabases(_)))
                .map(|(m, w)| format!("{}: {}", m.0, doctor::describe(self.lang, w))),
        );
        if may_write() {
            let mut saved = Snapshot::save(&self.dirs, &inventory.applications);
            if inventory.cache_changed {
                saved = saved.and(inventory.cache.save(&self.dirs));
            }
            if let Err(e) = saved {
                warnings.push(pair(self.lang, t(self.lang, Text::CacheNotSaved), e));
            }
        }
        Ok(Scan {
            inventory,
            warnings,
        })
    }

    /// Identifier first, then name or command, then package.
    pub fn find<'a>(&self, apps: &'a [Application], query: &str) -> Result<&'a Application> {
        match matching(apps, query).as_slice() {
            [] => Err(pair(self.lang, t(self.lang, Text::NotFound), query)),
            [one] => Ok(one),
            many => {
                let ids: Vec<String> = many.iter().map(|a| format!("  {}", a.id)).collect();
                let intro = t(self.lang, Text::Ambiguous);
                Err(format!("{intro}\n{}", ids.join("\n")))
            }
        }
    }

    /// Program to start for `query`. Among several copies of the same command,
    /// the one the `PATH` selects wins, as it would in a shell.
    pub fn find_program(&self, apps: &[Application], query: &str) -> Result<(AppId, PathBuf)> {
        let found = matching(apps, query);
        for a in &found {
            let mut all = a.executables();
            if let Some(e) =
                all.find(|e| e.command == query && e.in_path && e.shadowed_by.is_none())
            {
                return Ok((a.id.clone(), e.path.clone()));
            }
        }
        let app = self.find(apps, query)?;
        Ok((app.id.clone(), app.default_executable.clone()))
    }

    pub fn choose(&self, id: &AppId, change: impl FnOnce(&mut AppChoices)) -> Result<()> {
        Library::update(&self.dirs, |l| {
            change(l.apps.entry(id.to_string()).or_default());
        })
        .map_err(|e| e.to_string())
    }

    /// Adds a program by its path and returns its application.
    pub fn add(&self, given: &Path) -> Result<AppId> {
        let l = self.lang;
        let bad = || pair(l, t(l, Text::NotExecutable), given.display());
        // Same form as scanned paths: resolved directory, literal file name.
        let absolute = std::path::absolute(given).map_err(|_| bad())?;
        let dir = absolute.parent().map(Path::canonicalize);
        let path = match (dir, absolute.file_name()) {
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
        let apps = self.scan(true)?.inventory.applications;
        let id = &apps.iter().find(|a| a.owns(&path)).ok_or_else(bad)?.id;
        // It was added as a terminal application: say so.
        self.choose(id, |c| {
            c.hidden = false;
            c.interface.get_or_insert(Interface::Tui);
        })?;
        Ok(id.clone())
    }

    pub fn record(&self, id: &AppId, program: &Path) -> io::Result<Launch> {
        let launch = Launch {
            at: now(),
            id: id.to_string(),
            program: program.to_owned(),
        };
        if may_write() {
            History::add(&self.dirs, &launch)?;
        }
        Ok(launch)
    }

    /// Installs an application of the catalog from wherever it is offered.
    pub fn plan_entry(&self, id: &str) -> Result<Plan> {
        self.plan(&self.to_install(id)?)
    }

    /// Text of the catalog in the user's language, or that of the package.
    pub fn description<'a>(&'a self, app: &'a Application) -> Option<&'a str> {
        let entry = match &app.id {
            AppId::Catalog(id) => self.catalog.get(id),
            _ => None,
        };
        entry
            .map(|e| self.entry_description(e))
            .or(app.description.as_deref())
    }

    pub fn entry_description<'a>(&self, e: &'a Entry) -> &'a str {
        match (self.lang, &e.description.fr) {
            (Lang::Fr, Some(fr)) => fr,
            _ => &e.description.en,
        }
    }

    pub fn warn(&self, message: &str) {
        let label = t(self.lang, Text::Warning);
        eprintln!("{}", pair(self.lang, label, printable(message)));
    }
}

pub fn matching<'a>(apps: &'a [Application], query: &str) -> Vec<&'a Application> {
    let tests: [&dyn Fn(&Application) -> bool; 3] = [
        &|a| a.id.to_string() == query,
        &|a| a.name.eq_ignore_ascii_case(query) || a.executables().any(|e| e.command == query),
        &|a| {
            let mut packages = a.installations.iter().filter_map(|i| i.package.as_ref());
            packages.any(|p| p.name == query)
        },
    ];
    tests
        .iter()
        .map(|test| apps.iter().filter(|a| test(a)).collect::<Vec<_>>())
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Under sudo, `HOME` may be the user's: do not leave files of root there.
fn may_write() -> bool {
    !(geteuid().is_root() && env::var_os("SUDO_UID").is_some())
}
