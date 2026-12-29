//! Pacman, for Arch Linux and derivatives.
//!
//! Installed packages are read from the local database, a documented set of text
//! files; repositories come from `pacman -Sl`, which copes with any compression.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use rustix::{
    fs::{FlockOperation, flock},
    io::Errno,
    process::geteuid,
};
use tuiverse_core::{
    adapter::{
        AdapterError, AdapterWarning, Checked, Found, Notice, Operation, Ownership, PackageChange,
        PackageManager, Plan, PlanError, PlanNote, Query, Search, Target, UpdateCheck,
    },
    model::{ManagerId, Package, Repository},
    store::AurHelper,
};

use crate::{
    aur::{Aur, follows_a_repository},
    command::{left, output, output_with, privileged, system_program, text, within, words},
};

/// For fresh databases, before being content with those of the system.
const DOWNLOAD: Duration = Duration::from_secs(60);

const DEFAULT_DB: &str = "/var/lib/pacman";

pub struct Pacman {
    program: PathBuf,
    db: PathBuf,
    /// Our copy of the repository databases. Refreshing those of the system
    /// without updating it would prepare a partial update.
    private: PathBuf,
    aur: Option<Aur>,
}

impl Pacman {
    pub fn detect(cache: &Path, aur: AurHelper) -> Option<Self> {
        let program = system_program("pacman")?;
        let db = system_program("pacman-conf")
            .and_then(|p| output(&p, &["DBPath"]).ok())
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| PathBuf::from(s.trim()))
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| DEFAULT_DB.into());
        // Installed as an ordinary program on another distribution.
        let mut packages = fs::read_dir(db.join("local")).ok()?.flatten();
        packages.find(|e| e.path().is_dir())?;
        Some(Self {
            program,
            db,
            private: cache.join("pacman"),
            aur: Aur::detect(aur),
        })
    }

    /// Refreshes the private databases with `checkupdates`, which needs no
    /// privilege. `Err` holds the reason, `Ok(false)` means it is not installed.
    fn refresh(&self) -> Result<bool, String> {
        let Some(program) = system_program("checkupdates") else {
            return Ok(false);
        };
        let error = |e: io::Error| format!("{}: {e}", self.private.display());
        fs::create_dir_all(&self.private).map_err(error)?;
        let lock = fs::File::create(self.private.join(".lock")).map_err(error)?;
        while let Err(e) = flock(&lock, FlockOperation::NonBlockingLockExclusive) {
            if left().is_zero() {
                return Err("another check is running".into());
            }
            match e {
                Errno::WOULDBLOCK | Errno::INTR => thread::sleep(Duration::from_millis(100)),
                e => return Err(error(e.into())),
            }
        }
        // Left by an interrupted check: we hold the lock, so nobody uses it.
        // As root, `ln` would follow the old link and write into the system.
        for stale in ["db.lck", "local"] {
            match fs::remove_file(self.private.join(stale)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(error(e)),
                _ => {}
            }
        }
        let env = [("CHECKUPDATES_DB", self.private.as_os_str())];
        let out = output_with(&program, &["--nocolor"], &env).map_err(|e| e.to_string())?;
        // 2: no update.
        if out.status.code() == Some(2) {
            return Ok(true);
        }
        text(Ok(out), false).map(|_| true)
    }

    /// Runs pacman on `db`, whose own databases may be older or newer.
    fn read(&self, db: &Path, args: &[&str]) -> Result<String, String> {
        let db = db.to_str().ok_or("invalid path")?;
        let mut all = vec!["--dbpath", db, "--color", "never"];
        all.extend(args);
        text(output(&self.program, &all), true)
    }

    /// The most recent databases at hand.
    fn best_db(&self) -> &Path {
        let date = |db: &Path| {
            fs::read_dir(db.join("sync"))
                .ok()?
                .filter_map(|e| e.ok()?.metadata().ok()?.modified().ok())
                .max()
        };
        match date(&self.private) >= date(&self.db) && self.private.join("local").is_dir() {
            true => &self.private,
            false => &self.db,
        }
    }

    fn repositories(&self, query: &Query) -> Result<Vec<Found>, String> {
        let db = self.best_db();
        let mut found = Vec::new();
        if !query.terms.is_empty() {
            let mut args = vec!["-Ss".to_owned(), "--".to_owned()];
            args.extend(query.terms.iter().map(|t| escape(t)));
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            found = parse_search(&self.id(), &self.read(db, &args)?);
        }
        if !query.names.is_empty() {
            let names: Vec<String> = query.names.iter().map(|n| escape(n)).collect();
            let pattern = format!("^({})$", names.join("|"));
            let out = self.read(db, &["-Ss", "--", &pattern])?;
            for f in parse_search(&self.id(), &out) {
                // The pattern also applies to descriptions.
                if query.names.contains(&f.name) && !found.contains(&f) {
                    found.push(f);
                }
            }
        }
        Ok(found)
    }

    /// Changes pacman announces for `args`, or its reasons to refuse. Works
    /// without privileges, and changes nothing.
    fn preview(&self, db: &Path, args: &[&str]) -> Result<Vec<(String, String, String)>, String> {
        let mut all = vec!["--dbpath".as_ref(), db.as_os_str()];
        let options = ["--color", "never", "--print", "--print-format", PRINT];
        all.extend(options.iter().chain(args).map(AsRef::<OsStr>::as_ref));
        let out = output(&self.program, &all).map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let reasons = stdout.lines().filter(|l| l.starts_with(":: "));
            let errors = stderr.lines().filter(|l| l.starts_with("error:"));
            let all: Vec<&str> = errors.chain(reasons).collect();
            return Err(match all.is_empty() {
                true => out.status.to_string(),
                false => all.join("\n"),
            });
        }
        Ok(stdout.lines().filter_map(parse_print).collect())
    }

    /// Updates the databases of the system already know about.
    fn pending(&self) -> usize {
        let out = self.read(&self.db, &["-Qu"]).unwrap_or_default();
        out.lines()
            .filter_map(parse_upgrade)
            .filter(|(_, c)| !c.ignored)
            .count()
    }

    fn plan_install(&self, packages: &[Target]) -> Result<Plan, PlanError> {
        for part in packages.iter().flat_map(|t| [&t.repository, &t.name]) {
            if !valid_name(part) {
                return Err(PlanError::InvalidName(part.clone()));
            }
        }
        let is_aur = |t: &Target| t.repository == AUR;
        if packages.iter().any(is_aur) {
            if let Some(t) = packages.iter().find(|t| !is_aur(t)) {
                let mixed = format!("{}/{}", t.repository, t.name);
                return Err(PlanError::InvalidName(mixed));
            }
            return self.plan_build(packages);
        }
        // Installing one again could bring a newer version alone.
        let installed = self.installed();
        let missing = wanted(packages, |t| installed.get(&t.name).cloned())?;
        let targets = targets(&missing);
        let alone = match self.pending() {
            0 => self.preview(&self.db, &with_targets(&["-S", "--"], &targets)),
            _ => Err(String::new()),
        };
        let (action, found, notes) = match alone {
            Ok(found) => ("-S", found, Vec::new()),
            // Either updates wait, or a package is too recent for our databases.
            Err(_) => {
                let found = self
                    .preview(self.best_db(), &with_targets(&["-Su", "--"], &targets))
                    .map_err(PlanError::Refused)?;
                ("-Syu", found, vec![PlanNote::WithFullUpgrade])
            }
        };
        let args = with_targets(&[action, "--"], &targets);
        Ok(Plan {
            operation: self.installing(missing),
            alternative: None,
            first: None,
            command: words(&self.privileged()?, &args),
            changes: changes(found, &installed),
            notes,
        })
    }

    fn plan_build(&self, packages: &[Target]) -> Result<Plan, PlanError> {
        let aur = self.aur.as_ref().ok_or(PlanError::NoAurHelper)?;
        if geteuid().is_root() {
            return Err(PlanError::AurAsRoot);
        }
        let names: Vec<String> = packages.iter().map(|t| t.name.clone()).collect();
        let found = aur.named(&self.id(), &names).map_err(PlanError::Refused)?;
        let found: HashMap<&str, &str> = found
            .iter()
            .map(|f| (f.name.as_str(), f.version.as_str()))
            .collect();
        if let Some(n) = names.iter().find(|n| !found.contains_key(n.as_str())) {
            return Err(PlanError::Refused(format!("{AUR}/{n}: not found")));
        }
        let installed = self.installed();
        let missing = wanted(packages, |t| {
            let v = installed.get(&t.name)?;
            let current = found[t.name.as_str()] == v && !follows_a_repository(&t.name);
            current.then(|| v.clone())
        })?;
        let mut notes = vec![PlanNote::BuiltFromAur {
            tool: aur.name.to_owned(),
        }];
        match self.pending() {
            0 => {}
            n => notes.push(PlanNote::PendingUpdates(n)),
        }
        let targets = targets(&missing);
        let args = with_targets(&["-S", "--"], &targets);
        Ok(Plan {
            alternative: None,
            first: None,
            command: words(&[aur.program.as_os_str()], &args),
            changes: missing
                .iter()
                .map(|t| PackageChange {
                    name: t.name.clone(),
                    repository: Some(AUR.into()),
                    from: installed.get(&t.name).cloned(),
                    to: Some(found[t.name.as_str()].to_owned()),
                })
                .collect(),
            operation: self.installing(missing),
            notes,
        })
    }

    fn plan_upgrade(&self, aur: bool) -> Result<Plan, PlanError> {
        let helper = self.aur.as_ref().filter(|_| !geteuid().is_root());
        let chosen = helper.filter(|_| aur);
        let mut notes = Vec::new();
        let db = match self.refresh() {
            Ok(true) => self.private.as_path(),
            Ok(false) => {
                notes.push(PlanNote::OldDatabases("pacman-contrib".into()));
                self.best_db()
            }
            Err(reason) => {
                notes.push(PlanNote::OldDatabases(reason));
                self.best_db()
            }
        };
        let installed = self.installed();
        let mut all = match self.preview(db, &["-Su"]) {
            Ok(found) => changes(found, &installed),
            // For instance a conflict pacman asks about: it can still be solved.
            Err(reason) => {
                notes.push(PlanNote::Incomplete(reason));
                let out = self.read(db, &["-Qu"]).unwrap_or_default();
                let waiting = out.lines().filter_map(parse_upgrade);
                waiting
                    .filter(|(_, c)| !c.ignored)
                    .map(|(name, c)| PackageChange {
                        name,
                        repository: None,
                        from: Some(c.installed),
                        to: c.available,
                    })
                    .collect()
            }
        };
        if let Some(aur) = chosen {
            let foreign = self.read(db, &["-Qm"]).map_err(PlanError::Refused)?;
            let foreign = foreign.lines().filter_map(name_and_version).collect();
            match aur.check(&foreign) {
                Ok(checked) => all.extend(checked.into_iter().filter_map(|(name, c)| {
                    Some(PackageChange {
                        name,
                        repository: Some(AUR.into()),
                        from: Some(c.installed),
                        to: Some(c.available?),
                    })
                })),
                Err(reason) => notes.push(PlanNote::OldDatabases(reason)),
            }
            if all.iter().any(|c| c.repository.as_deref() == Some(AUR)) {
                notes.push(PlanNote::BuiltFromAur {
                    tool: aur.name.to_owned(),
                });
            }
        }
        if all.is_empty() && notes.is_empty() {
            return Err(PlanError::NothingToDo);
        }
        Ok(Plan {
            operation: self.upgrading(chosen.is_some()),
            alternative: helper.map(|_| self.upgrading(!aur)),
            first: None,
            command: match chosen {
                Some(aur) => words(&[aur.program.as_os_str()], &["-Syu"]),
                None => words(&self.privileged()?, &["-Syu"]),
            },
            changes: all,
            notes,
        })
    }

    fn plan_remove(&self, name: &str, unneeded: bool) -> Result<Plan, PlanError> {
        if !valid_name(name) {
            return Err(PlanError::InvalidName(name.to_owned()));
        }
        let action = if unneeded { "-Rs" } else { "-R" };
        let found = self
            .preview(&self.db, &[action, "--", name])
            .map_err(PlanError::Refused)?;
        Ok(Plan {
            operation: self.removing(name, unneeded),
            alternative: Some(self.removing(name, !unneeded)),
            first: None,
            command: words(&self.privileged()?, &[action, "--", name]),
            changes: found
                .into_iter()
                .map(|(name, version, _)| PackageChange {
                    name,
                    repository: None,
                    from: Some(version),
                    to: None,
                })
                .collect(),
            notes: Vec::new(),
        })
    }

    /// A package alone: only what comes from the AUR.
    fn plan_upgrade_one(&self, name: &str) -> Result<Plan, PlanError> {
        if !valid_name(name) {
            return Err(PlanError::InvalidName(name.to_owned()));
        }
        let foreign = self.read(&self.db, &["-Qm"]).map_err(PlanError::Refused)?;
        let mut foreign = foreign.lines().filter_map(name_and_version);
        if !foreign.any(|(n, _)| n == name) {
            return Err(PlanError::PartialUpgrade);
        }
        self.plan_build(&[Target {
            repository: AUR.into(),
            name: name.to_owned(),
        }])
    }

    fn installing(&self, packages: Vec<Target>) -> Operation {
        let manager = self.id();
        Operation::Install { manager, packages }
    }

    fn upgrading(&self, aur: bool) -> Operation {
        Operation::Upgrade {
            manager: self.id(),
            name: None,
            aur,
        }
    }

    fn removing(&self, name: &str, unneeded: bool) -> Operation {
        Operation::Remove {
            manager: self.id(),
            name: name.to_owned(),
            unneeded,
        }
    }

    /// How to start pacman as root.
    fn privileged(&self) -> Result<Vec<PathBuf>, PlanError> {
        privileged(&self.program)
    }

    fn installed(&self) -> BTreeMap<String, String> {
        let out = self.read(&self.db, &["-Q"]).unwrap_or_default();
        out.lines().filter_map(name_and_version).collect()
    }
}

impl PackageManager for Pacman {
    fn id(&self) -> ManagerId {
        ManagerId("pacman".into())
    }

    fn system(&self) -> bool {
        true
    }

    fn installs_many(&self) -> bool {
        true
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError> {
        let mut o = read_local(&self.db.join("local"), wanted, &self.id())?;
        match output(&self.program, &["-Sl"]) {
            Ok(out) => {
                let repos = SyncList::parse(
                    &String::from_utf8_lossy(&out.stdout),
                    &String::from_utf8_lossy(&out.stderr),
                );
                for p in &mut o.packages {
                    if p.repository == Repository::Unknown {
                        p.repository = repos.origin(&p.name);
                    }
                }
                if !repos.missing.is_empty() {
                    o.warnings
                        .push(AdapterWarning::MissingRepositoryDatabases(repos.missing));
                }
            }
            Err(e) => o
                .warnings
                .push(AdapterWarning::RepositoriesUnavailable(e.to_string())),
        }
        Ok(o)
    }

    fn tools(&self) -> Vec<String> {
        let mut out = vec![self.id().0];
        out.extend(self.aur.iter().map(|a| a.name.to_owned()));
        out
    }

    fn search(&self, query: &Query) -> Search {
        let mut s = Search::default();
        let fail = |source: &str| {
            let source = source.to_owned();
            move |reason| Notice::Failed { source, reason }
        };
        match self.repositories(query) {
            Ok(found) => s.found = found,
            Err(e) => s.notices.push(fail("pacman")(e)),
        }
        let Some(aur) = &self.aur else { return s };
        if !query.terms.is_empty() {
            match aur.search(&self.id(), &query.terms) {
                Ok(found) => s.found.extend(found),
                Err(e) => s.notices.push(fail(aur.name)(e)),
            }
        }
        let known: HashSet<&str> = s.found.iter().map(|f| f.name.as_str()).collect();
        let missing = query.names.iter().filter(|n| !known.contains(n.as_str()));
        let missing: Vec<String> = missing.cloned().collect();
        // Absent there too: nothing to say, it was not asked for by name.
        if let Ok(found) = aur.named(&self.id(), &missing) {
            s.found.extend(found);
        }
        let installed = self.installed();
        for f in &mut s.found {
            f.installed = installed.get(&f.name).cloned();
        }
        s
    }

    fn check_updates(&self) -> UpdateCheck {
        let mut check = UpdateCheck::default();
        // What is left of the time is for the rest: old databases still help.
        let refreshed = within(DOWNLOAD, || self.refresh());
        let db = match &refreshed {
            Ok(true) => &self.private,
            _ => &self.db,
        };
        let source = "pacman".to_owned();
        match &refreshed {
            Ok(true) => {}
            Ok(false) => check.notices.push(Notice::NotRefreshed {
                missing_tool: "pacman-contrib".into(),
            }),
            Err(reason) => check.notices.push(Notice::Failed {
                source: source.clone(),
                reason: reason.clone(),
            }),
        }
        let result = (|| {
            let all = self.read(db, &["-Q"])?;
            let foreign = self.read(db, &["-Qm"])?;
            let upgrades = self.read(db, &["-Qu"])?;
            // Without its databases, pacman calls every package foreign.
            let complete = output(
                &self.program,
                &["-Sl".as_ref(), "--dbpath".as_ref(), db.as_os_str()],
            )
            .map(|o| {
                let list = SyncList::parse(
                    &String::from_utf8_lossy(&o.stdout),
                    &String::from_utf8_lossy(&o.stderr),
                );
                list.missing.is_empty() && !list.repos.is_empty()
            })
            .map_err(|e| e.to_string())?;
            Ok::<_, String>((all, foreign, upgrades, complete))
        })();
        let (all, foreign, upgrades, complete) = match result {
            Ok(r) => r,
            Err(reason) => {
                check.notices.push(Notice::Failed { source, reason });
                return check;
            }
        };
        let foreign: BTreeMap<String, String> = match complete {
            true => foreign.lines().filter_map(name_and_version).collect(),
            false => BTreeMap::new(),
        };
        if complete && matches!(refreshed, Ok(true)) {
            for (name, installed) in all.lines().filter_map(name_and_version) {
                if !foreign.contains_key(&name) {
                    let checked = Checked {
                        installed,
                        available: None,
                        ignored: false,
                    };
                    check.packages.insert(name, checked);
                }
            }
        }
        // Even old databases are right about what they already know to be newer.
        check
            .packages
            .extend(upgrades.lines().filter_map(parse_upgrade));
        match &self.aur {
            _ if foreign.is_empty() => {}
            None => check.notices.push(Notice::NoHelper {
                packages: foreign.len(),
            }),
            Some(aur) => match aur.check(&foreign) {
                Ok(found) => check.packages.extend(found),
                Err(reason) => check.notices.push(Notice::Failed {
                    source: aur.name.into(),
                    reason,
                }),
            },
        }
        check
    }

    fn plan(&self, operation: &Operation) -> Result<Plan, PlanError> {
        let lock = self.db.join("db.lck");
        if lock.exists() {
            return Err(PlanError::Locked(lock));
        }
        match operation {
            Operation::Install { packages, .. } => self.plan_install(packages),
            Operation::Upgrade {
                name: Some(name), ..
            } => self.plan_upgrade_one(name),
            Operation::Upgrade { aur, .. } => self.plan_upgrade(*aur),
            Operation::Remove { name, unneeded, .. } => self.plan_remove(name, *unneeded),
        }
    }
}

const AUR: &str = "aur";

/// Packages left to install. `current` is the version that makes one useless.
fn wanted(
    packages: &[Target],
    current: impl Fn(&Target) -> Option<String>,
) -> Result<Vec<Target>, PlanError> {
    let missing = packages.iter().filter(|t| current(t).is_none());
    let missing: Vec<Target> = missing.cloned().collect();
    match (missing.is_empty(), packages.first()) {
        (false, _) => Ok(missing),
        (true, Some(t)) => Err(PlanError::AlreadyInstalled {
            version: current(t).unwrap_or_default(),
            name: t.name.clone(),
        }),
        (true, None) => Err(PlanError::NothingToDo),
    }
}

fn targets(packages: &[Target]) -> Vec<String> {
    let names = packages
        .iter()
        .map(|t| format!("{}/{}", t.repository, t.name));
    names.collect()
}

fn with_targets<'a>(args: &[&'a str], targets: &'a [String]) -> Vec<&'a str> {
    let args = args.iter().copied();
    args.chain(targets.iter().map(String::as_str)).collect()
}

/// The mark tells answers apart from anything else pacman prints.
const PRINT: &str = "tuiverse|%n|%v|%r";

pub(crate) fn parse_print(line: &str) -> Option<(String, String, String)> {
    let mut parts = line.strip_prefix("tuiverse|")?.split('|');
    let mut next = || parts.next().map(str::to_owned);
    Some((next()?, next()?, next()?))
}

fn changes(
    found: Vec<(String, String, String)>,
    installed: &BTreeMap<String, String>,
) -> Vec<PackageChange> {
    found
        .into_iter()
        .map(|(name, version, repository)| PackageChange {
            from: installed.get(&name).cloned(),
            to: Some(version),
            repository: Some(repository),
            name,
        })
        .collect()
}

/// Rules of Arch for package names, also right for repositories.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '.'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._+-".contains(c))
}

/// Whether version `a` comes after `b`, by the rules of pacman.
pub fn newer(a: &str, b: &str) -> Result<bool, String> {
    if a == b {
        return Ok(false);
    }
    // `vercmp` has no `--` separator.
    if a.starts_with('-') || b.starts_with('-') {
        return Err(format!("invalid version: {a}, {b}"));
    }
    let program = system_program("vercmp").ok_or("vercmp not found")?;
    let out = text(output(&program, &[a, b]), false)?;
    let order: i32 = out.trim().parse().map_err(|_| "vercmp: no answer")?;
    Ok(order > 0)
}

fn name_and_version(line: &str) -> Option<(String, String)> {
    let (name, version) = line.split_once(' ')?;
    Some((name.to_owned(), version.trim().to_owned()))
}

/// `name 1-1 -> 2-1`, then `[ignored]` for packages of `IgnorePkg`.
pub(crate) fn parse_upgrade(line: &str) -> Option<(String, Checked)> {
    let mut words = line.split(' ');
    let (name, installed) = (words.next()?, words.next()?);
    let (arrow, available) = (words.next()?, words.next()?);
    (arrow == "->").then(|| {
        let checked = Checked {
            installed: installed.into(),
            available: Some(available.into()),
            ignored: words.next() == Some("[ignored]"),
        };
        (name.to_owned(), checked)
    })
}

/// `pacman -Ss` takes extended regular expressions.
fn escape(term: &str) -> String {
    let mut out = String::new();
    for c in term.chars() {
        if "\\^$.|?*+()[]{}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Two lines per package, for pacman, Paru and Yay alike:
/// `aur/name 1-1 [+12 ~0.50] [out-of-date: …] [installed: 0-1]`, then the description.
pub fn parse_search(manager: &ManagerId, out: &str) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for line in out.lines() {
        if let Some(description) = line.strip_prefix("    ") {
            if let Some(f) = found.last_mut() {
                let space = if f.description.is_empty() { "" } else { " " };
                f.description = format!("{}{space}{}", f.description, description.trim());
            }
            continue;
        }
        let mut words = line.splitn(3, ' ');
        let (Some(name), Some(version)) = (words.next(), words.next()) else {
            continue;
        };
        let Some((repository, name)) = name.split_once('/') else {
            continue;
        };
        let rest = words.next().unwrap_or_default().to_ascii_lowercase();
        let marks: Vec<&str> = rest.split(['[', '(']).map(str::trim).collect();
        let installed = marks.iter().find_map(|m| {
            let m = m.strip_prefix("installed")?;
            Some(match m.strip_prefix(": ") {
                Some(v) => v.trim_end_matches([']', ')']).to_owned(),
                None => version.to_owned(),
            })
        });
        let votes = marks.iter().find_map(|m| {
            let m = m.strip_prefix('+')?;
            m.split(' ').next()?.parse().ok()
        });
        found.push(Found {
            manager: manager.clone(),
            repository: repository.into(),
            name: name.into(),
            version: version.into(),
            description: String::new(),
            installed,
            votes,
            out_of_date: marks.iter().any(|m| m.starts_with("out-of-date")),
        });
    }
    found
}

fn read_local(
    dir: &Path,
    wanted: &HashSet<PathBuf>,
    manager: &ManagerId,
) -> Result<Ownership, AdapterError> {
    let error = |e| AdapterError::Io(dir.to_owned(), e);
    // The database stores paths without the leading slash.
    let wanted: HashSet<&str> = wanted
        .iter()
        .filter_map(|p| p.to_str()?.strip_prefix('/'))
        .collect();
    let mut o = Ownership::default();
    for entry in fs::read_dir(dir).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if !path.is_dir() {
            continue;
        }
        match read_package(&path, &wanted, manager) {
            Ok(Some((package, files))) => {
                let i = o.packages.len();
                o.packages.push(package);
                o.files.extend(files.into_iter().map(|f| (f, i)));
            }
            Ok(None) => {}
            Err(_) => o.warnings.push(AdapterWarning::UnreadableEntry(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
            )),
        }
    }
    Ok(o)
}

/// `None` when the package owns none of the wanted files.
fn read_package(
    dir: &Path,
    wanted: &HashSet<&str>,
    manager: &ManagerId,
) -> io::Result<Option<(Package, Vec<PathBuf>)>> {
    let files = read_lossy(&dir.join("files"))?;
    let owned: Vec<PathBuf> = section(&files, "%FILES%")
        .filter(|f| wanted.contains(f))
        .map(|f| Path::new("/").join(f))
        .collect();
    if owned.is_empty() {
        return Ok(None);
    }
    let desc = read_lossy(&dir.join("desc"))?;
    let one = |key| {
        section(&desc, key)
            .next()
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let names = |key| {
        section(&desc, key)
            .map(|d| bare_name(d).to_owned())
            .collect()
    };
    let name = one("%NAME%").ok_or(io::ErrorKind::InvalidData)?;
    let package = Package {
        manager: manager.clone(),
        name,
        version: one("%VERSION%"),
        // Written by the pacman of CachyOS; elsewhere, `pacman -Sl` has to tell.
        repository: one("%INSTALLED_DB%").map_or(Repository::Unknown, Repository::Known),
        description: one("%DESC%"),
        homepage: one("%URL%"),
        architecture: one("%ARCH%"),
        licenses: section(&desc, "%LICENSE%").map(str::to_owned).collect(),
        dependencies: names("%DEPENDS%"),
        provides: names("%PROVIDES%"),
        installed_size: one("%SIZE%").and_then(|v| v.parse().ok()),
        installed_at: one("%INSTALLDATE%").and_then(|v| v.parse().ok()),
    };
    Ok(Some((package, owned)))
}

fn read_lossy(path: &Path) -> io::Result<String> {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Lines between a `%KEY%` header and the next blank line.
fn section<'a>(text: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .skip_while(move |l| *l != key)
        .skip(1)
        .take_while(|l| !l.is_empty())
}

/// `glibc>=2.38` becomes `glibc`.
fn bare_name(dep: &str) -> &str {
    dep.split(['<', '>', '=']).next().unwrap_or(dep)
}

#[derive(Debug, Default)]
pub(crate) struct SyncList {
    /// Package to repositories, with whether the installed version is that one.
    repos: HashMap<String, Vec<(String, bool)>>,
    missing: Vec<String>,
}

impl SyncList {
    /// Lines look like `extra htop 3.4.1-1 [installed]` or `[installed: 3.4.0-1]`.
    pub(crate) fn parse(stdout: &str, stderr: &str) -> Self {
        let mut list = Self::default();
        for line in stdout.lines() {
            let mut words = line.splitn(4, ' ');
            if let (Some(repo), Some(name), Some(_)) = (words.next(), words.next(), words.next()) {
                let same = words.next() == Some("[installed]");
                let repos = list.repos.entry(name.to_owned()).or_default();
                repos.push((repo.to_owned(), same));
            }
        }
        list.missing = stderr
            .lines()
            .filter_map(|l| {
                l.split_once("database file for '")?
                    .1
                    .split_once("' does not exist")
            })
            .map(|(repo, _)| repo.to_owned())
            .collect();
        list
    }

    /// Several repositories may carry the same name (CachyOS rebuilds Arch
    /// packages): without a single candidate, the answer is "unknown".
    fn origin(&self, name: &str) -> Repository {
        let Some(repos) = self.repos.get(name) else {
            return match self.missing.is_empty() && !self.repos.is_empty() {
                true => Repository::Foreign,
                false => Repository::Unknown,
            };
        };
        let same: Vec<_> = repos.iter().filter(|(_, same)| *same).collect();
        match (same.as_slice(), repos.as_slice()) {
            ([(repo, _)], _) => Repository::Known(repo.clone()),
            // Installed in another version: only certain if no other repository can have it.
            ([], [(repo, _)]) if self.missing.is_empty() => Repository::Known(repo.clone()),
            _ => Repository::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(root: &Path, dir: &str, desc: &str, files: &str) {
        let d = root.join(dir);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("desc"), desc).unwrap();
        fs::write(d.join("files"), files).unwrap();
    }

    #[test]
    fn package_and_command_names_are_not_confused() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("ALPM_DB_VERSION"), "9\n").unwrap();
        package(
            t.path(),
            "bottom-0.11-1",
            "%NAME%\nbottom\n\n%VERSION%\n0.11-1\n\n%SIZE%\n42\n\n%INSTALLED_DB%\ncachyos\n\n%DEPENDS%\nglibc>=2.38\ngcc-libs\n\n%LICENSE%\nMIT\n\n",
            "%FILES%\nusr/\nusr/bin/\nusr/bin/btm\n\n%BACKUP%\nusr/bin/evil\tabc\n",
        );
        package(
            t.path(),
            "btm-1-1",
            "%NAME%\nbtm\n\n",
            "%FILES%\nusr/share/btm\n\n",
        );
        package(t.path(), "empty-1-1", "", "%FILES%\nusr/bin/evil\n\n");

        let wanted = ["/usr/bin/btm", "/usr/bin/evil", "/usr/bin/none"].map(PathBuf::from);
        let o = read_local(t.path(), &wanted.into(), &ManagerId("pacman".into())).unwrap();
        assert_eq!(o.packages.len(), 1);
        let p = &o.packages[o.files[Path::new("/usr/bin/btm")]];
        assert_eq!(
            (p.name.as_str(), p.version.as_deref()),
            ("bottom", Some("0.11-1"))
        );
        assert_eq!(p.dependencies, ["glibc", "gcc-libs"]);
        assert_eq!(p.installed_size, Some(42));
        assert_eq!(p.homepage, None);
        assert_eq!(p.repository, Repository::Known("cachyos".into()));
        // A nameless entry is reported instead of being invented.
        assert_eq!(
            o.warnings,
            [AdapterWarning::UnreadableEntry("empty-1-1".into())]
        );
    }

    #[test]
    fn search_results_of_the_three_programs() {
        let id = ManagerId("pacman".into());
        let one = |out: &str| {
            let mut f = parse_search(&id, out);
            assert_eq!(f.len(), 1, "{out}");
            f.remove(0)
        };
        let f = one(
            "extra/btop 1.4.8-1 (monitors) [installed: 1.4.7-1]\n    A monitor, ported to C++\n",
        );
        assert_eq!((f.repository.as_str(), f.name.as_str()), ("extra", "btop"));
        assert_eq!(f.installed.as_deref(), Some("1.4.7-1"));
        assert_eq!(f.description, "A monitor, ported to C++");
        assert_eq!((f.votes, f.out_of_date), (None, false));

        let paru =
            one("aur/x-git 1:2-1 [+12 ~0.50] [out-of-date: 2025-01-01] [installed]\n    X\n");
        let yay = one("aur/x-git 1:2-1 (+12 0.50) (Out-of-date: 2025-01-01) (Installed)\n    X\n");
        assert_eq!(paru, yay);
        assert_eq!((paru.votes, paru.out_of_date), (Some(12), true));
        assert_eq!(paru.installed.as_deref(), Some("1:2-1"));
        assert!(parse_search(&id, " \n:: noise\nerror: x y\n").is_empty());
    }

    #[test]
    fn upgrades_and_ignored_packages() {
        let (name, c) = parse_upgrade("linux 6.1-1 -> 6.2-1 [ignored]").unwrap();
        assert_eq!((name.as_str(), c.installed.as_str()), ("linux", "6.1-1"));
        assert_eq!((c.available.as_deref(), c.ignored), (Some("6.2-1"), true));
        assert!(!parse_upgrade("a 1 -> 2").unwrap().1.ignored);
        assert_eq!(parse_upgrade("warning: something is wrong"), None);
    }

    #[test]
    fn names_that_could_be_anything_else_are_refused() {
        for good in ["gtk4", "libc++", "python-foo_bar", "a@b", "7zip", "extra"] {
            assert!(valid_name(good), "{good}");
        }
        for bad in [
            "",
            "-S",
            "--config=x",
            ".x",
            "a;b",
            "a b",
            "../x",
            "a/b",
            "$(id)",
            "a\n",
            "é",
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn only_marked_lines_are_changes() {
        let line = "tuiverse|libgit2|1:1.9.8-1|extra";
        let (name, version, repository) = parse_print(line).unwrap();
        let all = [name, version, repository];
        assert_eq!(all, ["libgit2", "1:1.9.8-1", "extra"]);
        assert_eq!(parse_print(":: Replace a with extra/b? [Y/n]"), None);
    }

    #[test]
    fn words_are_not_patterns() {
        assert_eq!(escape("c++"), "c\\+\\+");
        assert_eq!(escape("[a|b]"), "\\[a\\|b\\]");
        assert_eq!(escape("lazy-git"), "lazy-git");
    }

    #[test]
    fn origin_is_never_guessed() {
        let out = "cachyos-extra-v3 nvim 1-1.1 [installed]\nextra nvim 1-1 [installed: 1-1.1]\nextra htop 2-1 [installed: 1-1]\na dup 1 [installed]\nb dup 1 [installed]\n";
        let l = SyncList::parse(out, "");
        assert_eq!(
            l.origin("nvim"),
            Repository::Known("cachyos-extra-v3".into())
        );
        assert_eq!(l.origin("htop"), Repository::Known("extra".into()));
        assert_eq!(l.origin("dup"), Repository::Unknown);
        assert_eq!(l.origin("yay"), Repository::Foreign);

        let l = SyncList::parse(
            out,
            "warning: database file for 'core' does not exist (use '-Sy' to download)\n",
        );
        assert_eq!(l.missing, ["core"]);
        assert_eq!(l.origin("yay"), Repository::Unknown);
        assert_eq!(l.origin("htop"), Repository::Unknown);

        // No repository data at all: everything would otherwise look foreign.
        assert_eq!(SyncList::parse("", "").origin("bash"), Repository::Unknown);
    }
}
