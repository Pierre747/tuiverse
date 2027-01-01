//! What the command line and the interface share: scanning, finding, choosing.

use std::{
    cmp::Reverse,
    collections::BTreeMap,
    env, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    thread,
    time::{Duration, SystemTime},
};

use rustix::process::geteuid;
use serde::Serialize;
use tuiverse_core::{
    adapter::{
        AdapterWarning, Found, Notice, Operation, PackageManager, Plan, PlanNote, Query, Target,
    },
    catalog::{Catalog, Entry},
    desktop,
    inventory::{self, Inventory, Sources},
    model::{AppId, Application, Interface, ManagerId},
    path_scan::{self, PathIssue, SearchDir},
    selection::Selected,
    store::{
        AnalysisCache, Announced, AppChoices, AurHelper, Config, Dirs, Downloaded, History,
        Journal, Launch, Library, Performed, Release, Snapshot, Updates, Upstream,
    },
    text::printable,
};

use tuiverse_adapters::{
    Places,
    download::{self, DownloadError},
    upstream::{self, UpstreamError},
    within,
};

use crate::{
    doctor,
    launch::{self, Outcome, Request},
    report,
    words::{Text, category, pair, t},
};

/// For each manager to answer about updates or a search. The others are shown
/// without the one that is silent.
const PATIENCE: Duration = Duration::from_secs(90);

/// Managers that have not answered yet.
pub type Waiting = Mutex<Vec<String>>;

pub fn names(waiting: &Waiting) -> MutexGuard<'_, Vec<String>> {
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

pub type Result<T> = std::result::Result<T, String>;

pub struct Engine {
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
    pub fn new(dirs: Dirs, config: Config) -> Self {
        let (search, issues) = search_dirs(&dirs, &config);
        Self {
            catalog: Downloaded::load(&dirs).unwrap_or_else(Catalog::embedded),
            dirs,
            search,
            issues,
            aur_helper: config.aur_helper,
            config,
            managers: OnceLock::new(),
        }
    }

    /// The same, with the catalog downloaded meanwhile.
    pub fn renewed(&self) -> Self {
        Self::new(self.dirs.clone(), self.config.clone())
    }

    /// Whether the catalog may be downloaded every day. `None`: to be asked.
    pub fn catalog_updates(&self) -> Option<bool> {
        if !may_write() || !download::possible() {
            return Some(false);
        }
        let set = self.config.catalog_updates;
        set.or_else(|| Downloaded::wanted(&self.dirs))
    }

    /// Whether an earlier no may be changed from the interface.
    pub fn may_ask_catalog(&self) -> bool {
        may_write() && download::possible() && self.config.catalog_updates.is_none()
    }

    /// Whether today's download remains to be done.
    pub fn catalog_is_old(&self) -> bool {
        let age = Downloaded::saved_at(&self.dirs).map(|at| now() as i64 - at);
        // In the future, the clock was wrong.
        age.is_none_or(|a| !(0..86_400).contains(&a))
    }

    /// Downloads the catalog, the same file for everyone. Returns the names of
    /// new applications, or `None` if nothing changed.
    pub fn refresh_catalog(&self) -> Result<Option<Vec<String>>> {
        if !may_write() {
            return Err(t(Text::SudoHome).to_owned());
        }
        let failed = |why: String| pair(t(Text::CatalogNotUpdated), why);
        let text = download::catalog().map_err(|e| failed(download_error(e)))?;
        let fresh = Catalog::published(&text).map_err(failed)?;
        Downloaded::save(&self.dirs, &fresh).map_err(|e| failed(e.to_string()))?;
        if fresh.publish() == self.catalog.publish() {
            return Ok(None);
        }
        let known: Vec<&str> = self.catalog.offered().map(|e| e.id.as_str()).collect();
        let new = fresh.offered().filter(|e| !known.contains(&e.id.as_str()));
        Ok(Some(new.map(|e| e.name.clone()).collect()))
    }

    pub fn managers(&self) -> &[Box<dyn PackageManager>] {
        self.managers.get_or_init(|| {
            let dirs: Vec<PathBuf> = self.search.iter().map(|d| d.path.clone()).collect();
            let env = tuiverse_adapters::VARIABLES.iter().filter_map(|name| {
                let path = PathBuf::from(env::var_os(name)?);
                path.is_absolute().then_some((*name, path))
            });
            let places = Places {
                cache: &self.dirs.cache,
                home: self.dirs.home.as_deref(),
                data: &self.dirs.data_home,
                dirs: &dirs,
                env: env.collect(),
            };
            let mut all = tuiverse_adapters::available(&places, self.aur_helper);
            all.retain(|m| !self.config.disabled_managers.contains(&m.id().0));
            all
        })
    }

    pub fn manager(&self, id: &str) -> Option<&dyn PackageManager> {
        let mut all = self.managers().iter();
        all.find(|m| m.id().0 == id).map(|m| &**m)
    }

    /// The one that installs the system itself.
    pub fn system(&self) -> Option<&dyn PackageManager> {
        let mut all = self.managers().iter();
        all.find(|m| m.system()).map(|m| &**m)
    }

    /// Asks all managers at the same time: most answers come from a network.
    fn ask<T: Send>(
        &self,
        question: impl Fn(&dyn PackageManager) -> T + Sync,
    ) -> Vec<(ManagerId, T)> {
        thread::scope(|scope| {
            let question = &question;
            let all = self.managers().iter();
            let all: Vec<_> = all
                .map(|m| (m.id(), scope.spawn(move || question(&**m))))
                .collect();
            let answers = all
                .into_iter()
                .filter_map(|(id, a)| Some((id, a.join().ok()?)));
            answers.collect()
        })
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
        let answers = self.ask(|m| {
            let id = m.id().0;
            let packages = entries.iter().filter_map(|e| e.packages.get(&id));
            let query = Query {
                terms: terms.clone(),
                names: packages.flatten().cloned().collect(),
            };
            within(PATIENCE, || m.search(&query))
        });
        for (ManagerId(id), result) in answers {
            notices.extend(result.notices.iter().map(doctor::notice));
            hits.extend(result.found.into_iter().map(|mut found| {
                let entry = self.catalog.by_package(&id, &found.name);
                if let Some(e) = entry {
                    found.description = e.description.en.clone();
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
    pub fn check_updates(&self, waiting: &Waiting) -> Result<(Updates, Vec<String>)> {
        let all = self.managers().iter().map(|m| m.id().0);
        *names(waiting) = all.chain(["TUIverse".to_owned()]).collect();
        let own = thread::spawn(latest_release);
        let mut updates = Updates::load(&self.dirs);
        let mut notices = Vec::new();
        for (id, check) in self.ask(|m| {
            let check = within(PATIENCE, || m.check_updates());
            names(waiting).retain(|n| *n != m.id().0);
            check
        }) {
            // Only the first is shown: what failed matters more than advice.
            let failed = |n: &&Notice| matches!(n, Notice::Failed { .. });
            let (bad, other): (Vec<_>, Vec<_>) = check.notices.iter().partition(failed);
            notices.splice(0..0, bad.into_iter().map(doctor::notice));
            notices.extend(other.into_iter().map(doctor::notice));
            updates.record(&id, &check, now());
        }
        match own.join() {
            Ok(Some(Ok(release))) => updates.tuiverse = Some(release),
            Ok(Some(Err(why))) => notices.push(pair("TUIverse", why)),
            _ => {}
        }
        names(waiting).clear();
        if may_write()
            && let Err(e) = updates.save(&self.dirs)
        {
            notices.push(pair(t(Text::CacheNotSaved), e));
        }
        Ok((updates, notices))
    }

    /// Asks only for the latest version of TUIverse, and keeps the answer.
    pub fn check_own(&self) -> Result<()> {
        let none = || Err(t(Text::NoDownloadTool).to_owned());
        let release = latest_release().unwrap_or_else(none)?;
        let mut updates = Updates::load(&self.dirs);
        updates.tuiverse = Some(release);
        match may_write() {
            true => updates.save(&self.dirs).map_err(|e| e.to_string()),
            false => Ok(()),
        }
    }

    /// Lowercase text to search in an entry, with its categories as displayed.
    pub fn search_text(&self, e: &Entry) -> String {
        let names = e.categories.iter().map(|c| category(*c));
        let names: Vec<String> = names.map(str::to_lowercase).collect();
        format!("{} {}", e.search_text(), names.join(" "))
    }

    /// Entry of the catalog by identifier, name, command or installed application.
    pub fn entry(&self, query: &str) -> Result<&Entry> {
        let entries = self.catalog.entries().iter();
        let named = || entries.clone().find(|e| e.name.eq_ignore_ascii_case(query));
        let found = self.catalog.get(query).or_else(named);
        let found = found.or_else(|| self.catalog.find_command(query));
        found.ok_or_else(|| pair(t(Text::NotFound), query))
    }

    /// Asks the project itself, on the network, for its latest version.
    pub fn upstream(&self, id: &str) -> Result<Announced> {
        let entry = self.entry(id)?;
        let url = entry.repository();
        let url = url.ok_or_else(|| pair(&entry.name, t(Text::NoRepository)))?;
        let tags = upstream::tags(url).map_err(|e| match e {
            UpstreamError::NoGit => t(Text::NoGit).to_owned(),
            UpstreamError::TooSlow => pair(url, t(Text::TooSlow)),
            UpstreamError::Failed(why) => pair(url, why),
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
        let id = operation.manager();
        let manager = self.manager(&id.0);
        let manager = manager.ok_or_else(|| t(Text::NoManager).to_owned())?;
        let plan = manager.plan(operation);
        let mut plan = plan.map_err(|e| report::plan_error(&e))?;
        if let Operation::Remove { .. } = plan.operation {
            let apps = Snapshot::load(&self.dirs).map(|s| s.applications);
            let mut commands: Vec<String> = apps
                .iter()
                .flatten()
                .flat_map(|a| &a.installations)
                .filter(|i| {
                    let mut changes = plan.changes.iter();
                    i.package
                        .as_ref()
                        .is_some_and(|p| p.manager == *id && changes.any(|c| c.name == p.name))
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
        if let Some(first) = &plan.first {
            let result = self.start(first)?;
            if !result.status.success() {
                return Ok(result);
            }
        }
        self.start(&plan.command)
    }

    pub fn start(&self, words: &[String]) -> io::Result<Outcome> {
        let mut command = words.iter().cloned();
        let result = launch::run(&Request {
            program: command.next().unwrap_or_default().into(),
            args: command.map(Into::into).collect(),
            dir: None,
            env: Vec::new(),
        });
        if may_write() {
            let performed = Performed {
                at: now(),
                command: words.to_owned(),
                exit_code: result.as_ref().ok().and_then(|o| o.status.code()),
            };
            if let Err(e) = Journal::add(&self.dirs, &performed) {
                self.warn(&e.to_string());
            }
        }
        result
    }

    /// What to install for `query`: `manager:name`, `repository/name`, a package,
    /// or an application of the catalog. The manager of the system wins, and
    /// there the repositories win over the AUR.
    pub fn to_install(&self, query: &str) -> Result<Operation> {
        let (chosen, query) = self.split(query);
        if let Some(m) = chosen.filter(|m| !m.system()) {
            let name = self.catalog.full_name(&m.id().0, query);
            return Ok(Operation::install(&m.id(), "", name));
        }
        let entry = self.catalog.get(query);
        let mut why = vec![pair(t(Text::PackageNotFound), query)];
        if let Some(manager) = chosen.or(self.system()) {
            let id = manager.id();
            if let Some((repository, name)) = query.split_once('/') {
                return Ok(Operation::install(&id, repository, name));
            }
            let names = entry.and_then(|e| e.packages.get(&id.0).cloned());
            let names = names.unwrap_or_default();
            let search = manager.search(&Query {
                terms: Vec::new(),
                names: std::iter::once(query.to_owned())
                    .chain(names.iter().cloned())
                    .collect(),
            });
            let candidates = std::iter::once(query).chain(names.iter().map(String::as_str));
            // The answers follow the order in which pacman would choose.
            let found = candidates
                .flat_map(|n| search.found.iter().filter(move |f| f.name == n))
                .min_by_key(|f| f.repository == "aur");
            if let Some(f) = found {
                return Ok(Operation::install(&id, &f.repository, &f.name));
            }
            if let ("pacman", [name, ..]) = (id.0.as_str(), names.as_slice()) {
                // Known to exist, but not in the repositories: the plan says
                // what is missing, such as a tool for the AUR.
                return Ok(Operation::install(&id, "aur", name));
            }
            // Why the search was incomplete only matters when it finds nothing.
            why.extend(search.notices.iter().map(doctor::notice));
        }
        if let (None, Some(entry)) = (chosen, entry)
            && let Some((manager, name)) = self.elsewhere(entry)
        {
            return Ok(Operation::install(&manager, "", name));
        }
        why.push(t(Text::ChooseManager).to_owned());
        Err(why.join("\n"))
    }

    /// `manager:rest`, if there is such a manager here.
    fn split<'a>(&self, query: &'a str) -> (Option<&dyn PackageManager>, &'a str) {
        let parts = query.split_once(':');
        let known = parts.and_then(|(m, rest)| Some((self.manager(m)?, rest)));
        match known {
            Some((m, rest)) => (Some(m), rest),
            None => (None, query),
        }
    }

    /// Where an application can come from, besides the system.
    fn elsewhere<'a>(&self, entry: &'a Entry) -> Option<(ManagerId, &'a str)> {
        let all = self.managers().iter().filter(|m| !m.system());
        let mut found = all.filter_map(|m| {
            let names = entry.packages.get(&m.id().0)?;
            Some((m.id(), names.first()?.as_str()))
        });
        found.next()
    }

    /// How to install from here what a selection names, and what nothing offers.
    /// A package of another system is looked for through the catalog.
    pub fn locate(&self, wanted: &[&Selected]) -> (Vec<Operation>, Vec<String>) {
        let mut missing = Vec::new();
        // By manager, then whether the AUR is needed.
        let mut groups: BTreeMap<(String, bool), Vec<Target>> = BTreeMap::new();
        let mut left: Vec<&Selected> = wanted.to_vec();
        for m in self.managers().iter().filter(|m| m.system()) {
            let ManagerId(id) = m.id();
            let names = |s: &Selected| match s.manager == id {
                true => vec![s.package.clone()],
                false => {
                    let entry = self.catalog.get(&s.id);
                    let names = entry.and_then(|e| e.packages.get(&id));
                    names.cloned().unwrap_or_default()
                }
            };
            let all: Vec<String> = left.iter().flat_map(|s| names(s)).collect();
            if all.is_empty() {
                continue;
            }
            let answer = m.search(&Query {
                terms: Vec::new(),
                names: all,
            });
            left.retain(|s| {
                // What came from elsewhere goes back there if it can.
                if s.manager != id && self.manager(&s.manager).is_some() {
                    return true;
                }
                let names = names(s);
                let offers = names
                    .iter()
                    .flat_map(|n| answer.found.iter().filter(move |f| f.name == *n));
                let Some(f) = offers.min_by_key(|f| f.repository == "aur") else {
                    return true;
                };
                let target = Target {
                    repository: f.repository.clone(),
                    name: f.name.clone(),
                };
                let group = groups
                    .entry((id.clone(), f.repository == "aur"))
                    .or_default();
                if f.installed.is_none() && !group.contains(&target) {
                    group.push(target);
                }
                false
            });
        }
        let mut operations: Vec<Operation> = groups
            .into_iter()
            .filter(|(_, packages)| !packages.is_empty())
            .map(|((manager, _), packages)| Operation::Install {
                manager: ManagerId(manager),
                packages,
            })
            .collect();
        for s in left {
            let same = self.manager(&s.manager).filter(|m| !m.system());
            let same = same.map(|m| (m.id(), self.catalog.full_name(&s.manager, &s.package)));
            let entry = self.catalog.get(&s.id);
            match same.or_else(|| self.elsewhere(entry?)) {
                Some((m, name)) => {
                    let operation = Operation::install(&m, "", name);
                    if !operations.contains(&operation) {
                        operations.push(operation);
                    }
                }
                None => missing.push(format!("{} ({})", s.package, s.manager)),
            }
        }
        (operations, missing)
    }

    /// Installed package behind an application, or named as `manager:name` or
    /// `name`.
    pub fn installed(&self, apps: &[Application], query: &str) -> Result<(ManagerId, String)> {
        let packages = |a: &Application| -> Vec<(ManagerId, String)> {
            let all = a.installations.iter().filter_map(|i| i.package.as_ref());
            all.map(|p| (p.manager.clone(), p.name.clone())).collect()
        };
        let (chosen, name) = self.split(query);
        let mut found: Vec<_> = apps.iter().flat_map(packages).collect();
        found.retain(|(m, n)| n == name && chosen.is_none_or(|c| c.id() == *m));
        if found.is_empty() {
            match (matching(apps, query).is_empty(), chosen) {
                (true, Some(m)) => return Ok((m.id(), name.to_owned())),
                (true, None) => {
                    let m = self.system().map(PackageManager::id);
                    let m = m.ok_or_else(|| pair(t(Text::NotFound), query))?;
                    return Ok((m, name.to_owned()));
                }
                (false, _) => {
                    let app = self.find(apps, query)?;
                    found = packages(app);
                    if found.is_empty() {
                        return Err(pair(t(Text::NotFromPackage), &app.name));
                    }
                }
            }
        }
        found.sort();
        found.dedup();
        if let [one] = &found[..] {
            return Ok(one.clone());
        }
        let all = found.iter().map(|(m, n)| format!("\n  {}:{n}", m.0));
        Err(format!("{}{}", t(Text::Ambiguous), all.collect::<String>()))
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
            // Read again: a first installation may have created `~/.local/bin`.
            dirs: &search_dirs(&self.dirs, &self.config).0,
            desktop: &desktop::read(&desktop_dirs),
            managers: self.managers(),
            catalog: &self.catalog,
            library: &library,
            cache: &cache,
            exclude: crate::launch::own_file().as_deref(),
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
                .map(|(m, w)| format!("{}: {}", m.0, doctor::describe(w))),
        );
        if may_write() {
            let mut saved = Snapshot::save(&self.dirs, &inventory.applications);
            if inventory.cache_changed {
                saved = saved.and(inventory.cache.save(&self.dirs));
            }
            if let Err(e) = saved {
                warnings.push(pair(t(Text::CacheNotSaved), e));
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
            [] => Err(pair(t(Text::NotFound), query)),
            [one] => Ok(one),
            many => {
                let ids: Vec<String> = many.iter().map(|a| format!("  {}", a.id)).collect();
                let intro = t(Text::Ambiguous);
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
        let bad = || pair(t(Text::NotExecutable), given.display());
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

    /// Text of the catalog, or that of the package.
    pub fn description<'a>(&'a self, app: &'a Application) -> Option<&'a str> {
        let entry = match &app.id {
            AppId::Catalog(id) => self.catalog.get(id),
            _ => None,
        };
        entry
            .map(|e| e.description.en.as_str())
            .or(app.description.as_deref())
    }

    pub fn warn(&self, message: &str) {
        let label = t(Text::Warning);
        eprintln!("{}", pair(label, printable(message)));
    }
}

fn search_dirs(dirs: &Dirs, config: &Config) -> (Vec<SearchDir>, Vec<PathIssue>) {
    path_scan::search_dirs(
        env::var_os("PATH").as_deref(),
        dirs.home.as_deref(),
        &config.extra_paths,
        config.standard_paths,
    )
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

pub fn download_error(e: DownloadError) -> String {
    match e {
        DownloadError::NoTool => t(Text::NoDownloadTool).to_owned(),
        DownloadError::TooSlow => t(Text::TooSlow).to_owned(),
        DownloadError::Failed(why) => why,
    }
}

/// The latest version of TUIverse, from its releases. `None`: this system has
/// nothing to download it with.
fn latest_release() -> Option<Result<Release>> {
    let unknown = || t(Text::Unknown).to_owned();
    match download::sums() {
        Err(DownloadError::NoTool) => None,
        Err(e) => Some(Err(download_error(e))),
        Ok(text) => Some(Release::parse(&text).ok_or_else(unknown)),
    }
}

/// Under sudo, `HOME` may be the user's: do not leave files of root there.
pub fn may_write() -> bool {
    !(geteuid().is_root() && env::var_os("SUDO_UID").is_some())
}
