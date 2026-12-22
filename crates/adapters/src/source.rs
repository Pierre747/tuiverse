//! What managers of one user's programs have in common: a single source, where
//! packages are installed, updated and removed one at a time.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use tuiverse_core::{
    adapter::{
        AdapterError, Checked, Found, Notice, Operation, Ownership, PackageChange, PackageManager,
        Plan, PlanError, PlanNote, Query, Search, UpdateCheck,
    },
    model::{ManagerId, Package, Repository},
};

/// An installed package, as an operation needs to know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    /// Not from the source: a repository, a local directory…
    pub foreign: bool,
    /// Whoever installed it asked for one version: updates change nothing.
    pub pinned: bool,
}

/// Latest versions by package, and why some may be missing.
pub type Latest = (BTreeMap<String, String>, Option<String>);

pub trait Source: Send + Sync {
    fn id(&self) -> &'static str;
    /// Name of the source: `crates.io`.
    fn source(&self) -> &'static str;
    /// Anyone publishes there, and nobody reviews it.
    fn open(&self) -> bool {
        true
    }
    fn valid(&self, name: &str) -> bool;
    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership;
    fn installed(&self) -> Result<BTreeMap<String, Installed>, String>;
    fn search(&self, terms: &[String]) -> Result<Vec<Found>, String>;
    /// Packages by exact name. The absent ones are left out.
    fn named(&self, names: &[String]) -> Result<Vec<Found>, String>;
    /// Every package that could be compared, up to date or not.
    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String>;
    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError>;
    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError>;
    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError>;
    /// Name of a package once installed.
    fn installed_name<'a>(&self, name: &'a str) -> &'a str {
        name
    }
    /// Installed packages that need this one.
    fn needed_by(&self, _name: &str) -> Vec<String> {
        Vec::new()
    }
    /// Dependencies an operation brings, if the manager can tell.
    fn along(&self, _command: &[String], _name: &str) -> Vec<PackageChange> {
        Vec::new()
    }

    fn manager(&self) -> ManagerId {
        ManagerId(self.id().into())
    }

    fn package(&self, name: &str) -> Package {
        Package {
            manager: self.manager(),
            name: name.to_owned(),
            version: None,
            repository: Repository::Known(self.source().to_owned()),
            description: None,
            homepage: None,
            architecture: None,
            licenses: Vec::new(),
            dependencies: Vec::new(),
            provides: Vec::new(),
            installed_size: None,
            installed_at: None,
        }
    }

    fn found(&self, name: &str, version: &str, description: &str) -> Found {
        Found {
            manager: self.manager(),
            repository: self.source().to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            description: description.to_owned(),
            installed: None,
            votes: None,
            out_of_date: false,
        }
    }
}

pub struct Adapter<S>(pub S);

impl<S: Source> Adapter<S> {
    fn change(&self, name: &str, from: Option<String>, to: Option<String>) -> PackageChange {
        PackageChange {
            name: name.to_owned(),
            repository: None,
            from,
            to,
        }
    }

    fn plan_install(&self, packages: &[tuiverse_core::adapter::Target]) -> Result<Plan, PlanError> {
        let [target] = packages else {
            return Err(PlanError::OneByOne);
        };
        let name = &target.name;
        self.check_name(name)?;
        let installed = self.0.installed().map_err(PlanError::Refused)?;
        if let Some(i) = installed.get(self.0.installed_name(name)) {
            return Err(PlanError::AlreadyInstalled {
                name: name.clone(),
                version: i.version.clone(),
            });
        }
        let found = self.0.named(std::slice::from_ref(name));
        let found = found.map_err(PlanError::Refused)?;
        let mut found = found.into_iter().filter(|f| f.name == *name);
        let same = |f: &Found| target.repository.is_empty() || f.repository == target.repository;
        let found = found
            .find(same)
            .ok_or_else(|| PlanError::Refused(format!("{name}: not found")))?;
        let command = self.0.install(&found)?;
        let mut changes = vec![PackageChange {
            repository: Some(found.repository.clone()),
            ..self.change(name, None, Some(found.version.clone()))
        }];
        changes.extend(self.0.along(&command, name));
        Ok(Plan {
            operation: Operation::install(&self.0.manager(), &found.repository, name),
            alternative: None,
            first: None,
            command,
            changes,
            notes: self.notes(),
        })
    }

    fn plan_upgrade(&self, name: Option<&str>) -> Result<Plan, PlanError> {
        let mut installed = self.0.installed().map_err(PlanError::Refused)?;
        if let Some(name) = name {
            self.check_name(name)?;
            match installed.get(name) {
                None => return Err(PlanError::NotInstalled(name.to_owned())),
                Some(i) if i.pinned => return Err(PlanError::Pinned(name.to_owned())),
                Some(i) if i.foreign => {
                    let why = format!("{name}: {}", self.0.source());
                    return Err(PlanError::Refused(why));
                }
                Some(_) => installed.retain(|n, _| n == name),
            }
        }
        let command = self.0.upgrade(name)?;
        let (latest, incomplete) = self.0.latest(&installed).map_err(PlanError::Refused)?;
        let mut changes: Vec<PackageChange> = installed
            .iter()
            .filter(|(_, i)| !i.foreign && !i.pinned)
            .filter_map(|(n, i)| {
                let to = latest.get(n).filter(|v| **v != i.version)?;
                Some(self.change(n, Some(i.version.clone()), Some(to.clone())))
            })
            .collect();
        if changes.is_empty() {
            return Err(match incomplete {
                Some(why) => PlanError::Refused(why),
                None => PlanError::NothingToDo,
            });
        }
        if let Some(name) = name {
            changes.extend(self.0.along(&command, name));
        }
        let mut notes = self.notes();
        notes.extend(incomplete.map(PlanNote::Incomplete));
        Ok(Plan {
            operation: Operation::Upgrade {
                manager: self.0.manager(),
                name: name.map(str::to_owned),
                aur: false,
            },
            alternative: None,
            first: None,
            command,
            changes,
            notes,
        })
    }

    fn plan_remove(&self, name: &str) -> Result<Plan, PlanError> {
        self.check_name(name)?;
        let installed = self.0.installed().map_err(PlanError::Refused)?;
        let Some(i) = installed.get(name) else {
            return Err(PlanError::NotInstalled(name.to_owned()));
        };
        let users = self.0.needed_by(name);
        if !users.is_empty() {
            return Err(PlanError::NeededBy(users));
        }
        Ok(Plan {
            operation: Operation::Remove {
                manager: self.0.manager(),
                name: name.to_owned(),
                unneeded: false,
            },
            alternative: None,
            first: None,
            command: self.0.remove(name)?,
            changes: vec![self.change(name, Some(i.version.clone()), None)],
            notes: Vec::new(),
        })
    }

    fn check_name(&self, name: &str) -> Result<(), PlanError> {
        match self.0.valid(name) {
            true => Ok(()),
            false => Err(PlanError::InvalidName(name.to_owned())),
        }
    }

    fn notes(&self) -> Vec<PlanNote> {
        let open = self.0.open().then(|| self.0.source().to_owned());
        open.into_iter().map(PlanNote::OpenRegistry).collect()
    }
}

impl<S: Source> PackageManager for Adapter<S> {
    fn id(&self) -> ManagerId {
        self.0.manager()
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError> {
        Ok(self.0.owners(wanted))
    }

    fn search(&self, query: &Query) -> Search {
        let mut s = Search::default();
        let names: Vec<String> = query
            .names
            .iter()
            .filter(|n| self.0.valid(n))
            .cloned()
            .collect();
        for answer in [
            (!query.terms.is_empty()).then(|| self.0.search(&query.terms)),
            (!names.is_empty()).then(|| self.0.named(&names)),
        ] {
            match answer {
                Some(Ok(found)) => {
                    for f in found {
                        if !s
                            .found
                            .iter()
                            .any(|o| o.name == f.name && o.repository == f.repository)
                        {
                            s.found.push(f);
                        }
                    }
                }
                Some(Err(reason)) => s.notices.push(self.failed(reason)),
                None => {}
            }
        }
        let installed = self.0.installed().unwrap_or_default();
        for f in &mut s.found {
            f.installed = installed
                .get(self.0.installed_name(&f.name))
                .map(|i| i.version.clone());
        }
        s
    }

    fn check_updates(&self) -> UpdateCheck {
        let mut check = UpdateCheck::default();
        let answer = self.0.installed().and_then(|mut installed| {
            installed.retain(|_, i| !i.foreign);
            if installed.is_empty() {
                return Ok((installed, Latest::default()));
            }
            let latest = self.0.latest(&installed)?;
            Ok((installed, latest))
        });
        match answer {
            Ok((installed, (latest, incomplete))) => {
                check
                    .packages
                    .extend(installed.into_iter().filter_map(|(name, i)| {
                        let latest = latest.get(&name)?;
                        let available = (*latest != i.version).then(|| latest.clone());
                        let checked = Checked {
                            installed: i.version,
                            available,
                            ignored: i.pinned,
                        };
                        Some((name, checked))
                    }));
                check.notices.extend(incomplete.map(|why| self.failed(why)));
            }
            Err(reason) => check.notices.push(self.failed(reason)),
        }
        check
    }

    fn plan(&self, operation: &Operation) -> Result<Plan, PlanError> {
        match operation {
            Operation::Install { packages, .. } => self.plan_install(packages),
            Operation::Upgrade { name, .. } => self.plan_upgrade(name.as_deref()),
            Operation::Remove { name, .. } => self.plan_remove(name),
        }
    }
}

impl<S: Source> Adapter<S> {
    fn failed(&self, reason: String) -> Notice {
        Notice::Failed {
            source: self.0.id().to_owned(),
            reason,
        }
    }
}

/// Files of `wanted` under `root`, once links are resolved, with
/// the rest of their path.
pub fn inside<'a>(
    wanted: &'a HashSet<PathBuf>,
    root: &Path,
) -> impl Iterator<Item = (&'a PathBuf, PathBuf)> + use<'a> {
    let root = root.canonicalize().ok();
    wanted.iter().filter_map(move |p| {
        let inner = p.strip_prefix(root.as_ref()?).ok()?;
        Some((p, inner.to_owned()))
    })
}

/// First directory of a path.
pub fn head(path: &Path) -> Option<String> {
    let first = path.components().next()?.as_os_str();
    first.to_str().map(str::to_owned)
}

/// Whether a name holds only letters, digits and `extra`, and starts like a word.
pub fn plain_name(name: &str, extra: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// Some packages still place files in `/bin`, now a link to `/usr/bin`.
pub fn merged(path: &str) -> std::borrow::Cow<'_, str> {
    use std::sync::LazyLock;
    static LINKS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
        let dirs = ["/usr/sbin/", "/bin/", "/sbin/"].into_iter();
        let links = dirs.filter_map(|d| {
            let real = Path::new(d).canonicalize().ok()?;
            let real = format!("{}/", real.to_str()?);
            (real != d).then(|| (d.to_owned(), real))
        });
        links.collect()
    });
    for (from, to) in LINKS.iter() {
        if let Some(rest) = path.strip_prefix(from.as_str()) {
            return format!("{to}{rest}").into();
        }
    }
    path.into()
}
