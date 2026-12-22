//! APT, on Debian, Ubuntu and their relatives.
//!
//! Installed packages are read from the database of dpkg. Everything else is
//! asked from `apt-get -s` and `apt-cache`, which need no rights.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use tuiverse_core::{
    adapter::{
        AdapterError, AdapterWarning, Checked, Found, Notice, Operation, Ownership, PackageChange,
        PackageManager, Plan, PlanError, PlanNote, Query, Search, Target, UpdateCheck,
    },
    model::{ManagerId, Package, Repository},
};

use crate::{
    command::{output, privileged, system_program, text, words},
    source::{merged, plain_name},
};

const ID: &str = "apt";
const DATABASE: &str = "/var/lib/dpkg";

pub struct Apt {
    get: PathBuf,
    cache: PathBuf,
    database: PathBuf,
    /// Our own copy of the lists of the repositories, to look for updates
    /// without touching those of the system.
    private: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    name: String,
    architecture: String,
    version: String,
    held: bool,
    fields: HashMap<String, String>,
}

/// Paragraphs of `Key: value`, continuation lines left out.
fn paragraphs(text: &str) -> impl Iterator<Item = HashMap<&str, &str>> {
    text.split("\n\n").map(|p| {
        let lines = p.lines().filter(|l| !l.starts_with([' ', '\t']));
        lines
            .filter_map(|l| l.split_once(':').map(|(k, v)| (k, v.trim())))
            .collect()
    })
}

/// Installed packages, named as apt does: with an architecture only if it is
/// not the one of the system.
pub(crate) fn parse_status(text: &str) -> Vec<Entry> {
    let mut all: Vec<Entry> = paragraphs(text)
        .filter_map(|p| {
            let status = p.get("Status").filter(|s| s.ends_with(" installed"))?;
            let keep = [
                "Description",
                "Homepage",
                "Depends",
                "Provides",
                "Installed-Size",
            ];
            Some(Entry {
                name: (*p.get("Package")?).to_owned(),
                architecture: (*p.get("Architecture")?).to_owned(),
                version: (*p.get("Version")?).to_owned(),
                held: status.starts_with("hold "),
                fields: keep
                    .iter()
                    .filter_map(|k| Some(((*k).to_owned(), (*p.get(k)?).to_owned())))
                    .collect(),
            })
        })
        .collect();
    let native = all.iter().find(|e| e.name == "dpkg");
    let native = native.map(|e| e.architecture.clone());
    for e in &mut all {
        if e.architecture != "all" && native.as_ref().is_some_and(|n| *n != e.architecture) {
            e.name = format!("{}:{}", e.name, e.architecture);
        }
    }
    all
}

/// Names of `a (>= 1), b | c`.
fn relations(text: &str) -> Vec<String> {
    let names = text.split([',', '|']).filter_map(|r| {
        let name = r.split_whitespace().next()?;
        Some(name.split(':').next()?.to_owned())
    });
    names.collect()
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Policy {
    installed: Option<String>,
    candidate: Option<String>,
    /// Component of the repository that offers each version, such as `main`.
    offers: HashMap<String, String>,
}

/// Output of `apt-cache policy`.
pub(crate) fn parse_policy(text: &str) -> BTreeMap<String, Policy> {
    let mut all: BTreeMap<String, Policy> = BTreeMap::new();
    let (mut name, mut version) = (String::new(), String::new());
    let known = |v: &str| Some(v.trim().to_owned()).filter(|v| v != "(none)");
    for line in text.lines() {
        if !line.starts_with(' ') {
            name = line.trim_end_matches(':').to_owned();
            all.insert(name.clone(), Policy::default());
            continue;
        }
        let Some(p) = all.get_mut(&name) else {
            continue;
        };
        if let Some(v) = line.strip_prefix("  Installed: ") {
            p.installed = known(v);
        } else if let Some(v) = line.strip_prefix("  Candidate: ") {
            p.candidate = known(v);
        } else {
            let mut words: Vec<&str> = line.split_whitespace().collect();
            words.retain(|w| *w != "***");
            match words[..] {
                [v, priority, ..] if priority.parse::<i32>().is_ok() => version = v.to_owned(),
                // `500 http://host/ubuntu noble/universe amd64 Packages`
                [_, _, place, ..] => {
                    let component = place.rsplit('/').next().unwrap_or(place);
                    let offers = p.offers.entry(version.clone());
                    offers.or_insert_with(|| component.to_owned());
                }
                _ => {}
            }
        }
    }
    all
}

/// `Inst name [old] (new …)` and `Remv name [old]`.
pub(crate) fn parse_simulation(text: &str) -> Vec<PackageChange> {
    let changes = text.lines().filter_map(|l| {
        let (action, rest) = l.split_once(' ')?;
        let (name, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let from = rest.strip_prefix('[').and_then(|r| r.split(']').next());
        let to = match action {
            "Inst" => Some(rest.split_once('(')?.1.split([' ', ')']).next()?.to_owned()),
            "Remv" => None,
            _ => return None,
        };
        Some(PackageChange {
            name: name.to_owned(),
            repository: None,
            from: from.map(str::to_owned),
            to,
        })
    });
    changes.collect()
}

/// The end of a name can be an action for apt: `name-` removes it.
fn valid(name: &str) -> bool {
    plain_name(name, "+-.:") && !name.ends_with('-') && name.len() > 1
}

impl Apt {
    pub fn detect(cache: &Path) -> Option<Self> {
        let database = PathBuf::from(DATABASE);
        // The tools alone can be there on another distribution.
        fs::metadata(database.join("status"))
            .ok()
            .filter(|m| m.len() > 0)?;
        Some(Self {
            get: system_program("apt-get")?,
            cache: system_program("apt-cache")?,
            database,
            private: cache.join("apt"),
        })
    }

    fn status(&self) -> Result<Vec<Entry>, AdapterError> {
        let path = self.database.join("status");
        match fs::read(&path) {
            Ok(text) => Ok(parse_status(&String::from_utf8_lossy(&text))),
            Err(e) => Err(AdapterError::Io(path, e)),
        }
    }

    /// Options to work on our own lists.
    fn private(&self) -> Vec<String> {
        let dir = self.private.display();
        vec![
            format!("-oDir::State::lists={dir}/lists"),
            format!("-oDir::Cache={dir}/cache"),
            "-oDebug::NoLocking=1".into(),
        ]
    }

    fn refresh(&self) -> Result<Vec<String>, String> {
        for dir in ["lists/partial", "cache/archives/partial"] {
            fs::create_dir_all(self.private.join(dir)).map_err(|e| e.to_string())?;
        }
        let mut args = self.private();
        args.extend(["-qq", "-oAPT::Update::Error-Mode=any", "update"].map(str::to_owned));
        text(output(&self.get, &args), false)?;
        Ok(self.private())
    }

    fn policy(
        &self,
        options: &[String],
        names: &[&str],
    ) -> Result<BTreeMap<String, Policy>, String> {
        if names.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut args: Vec<&str> = options.iter().map(String::as_str).collect();
        args.extend(["policy", "--"]);
        args.extend(names);
        Ok(parse_policy(&text(output(&self.cache, &args), true)?))
    }

    /// What `args` would do. Changes nothing, and needs no rights.
    fn simulate(&self, options: &[String], args: &[&str]) -> Result<Vec<PackageChange>, String> {
        let mut all: Vec<&str> = options.iter().map(String::as_str).collect();
        all.push("-s");
        all.extend(args);
        text(output(&self.get, &all), false).map(|t| parse_simulation(&t))
    }

    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        Ok(words(&privileged(&self.get)?, args))
    }

    fn plan_install(&self, packages: &[Target]) -> Result<Plan, PlanError> {
        let names: Vec<&str> = packages.iter().map(|t| t.name.as_str()).collect();
        if let Some(bad) = names.iter().find(|n| !valid(n)) {
            return Err(PlanError::InvalidName((*bad).to_owned()));
        }
        let known = self.policy(&[], &names).map_err(PlanError::Refused)?;
        let mut missing = Vec::new();
        for t in packages {
            let policy = known.get(&t.name);
            let candidate = policy.and_then(|p| Some((p, p.candidate.as_ref()?)));
            // Without this, apt would look for names that resemble it.
            let absent = || PlanError::Refused(format!("{}: not found", t.name));
            let (p, version) = candidate.ok_or_else(absent)?;
            if let Some(version) = &p.installed {
                if packages.len() == 1 {
                    return Err(PlanError::AlreadyInstalled {
                        name: t.name.clone(),
                        version: version.clone(),
                    });
                }
                continue;
            }
            let repository = p.offers.get(version).cloned().unwrap_or_default();
            if !t.repository.is_empty() && t.repository != repository {
                return Err(absent());
            }
            missing.push(Target {
                repository,
                name: t.name.clone(),
            });
        }
        if missing.is_empty() {
            return Err(PlanError::NothingToDo);
        }
        let mut args = vec!["install", "--"];
        args.extend(missing.iter().map(|t| t.name.as_str()));
        let mut changes = self.simulate(&[], &args).map_err(PlanError::Refused)?;
        for c in &mut changes {
            let asked = missing.iter().find(|t| t.name == c.name);
            c.repository = asked.map(|t| t.repository.clone());
        }
        Ok(Plan {
            command: self.command(&args)?,
            operation: Operation::Install {
                manager: self.id(),
                packages: missing,
            },
            alternative: None,
            first: None,
            changes,
            notes: Vec::new(),
        })
    }

    fn plan_upgrade(&self, name: Option<&str>) -> Result<Plan, PlanError> {
        if let Some(name) = name {
            if !valid(name) {
                return Err(PlanError::InvalidName(name.to_owned()));
            }
            let status = self
                .status()
                .map_err(|e| PlanError::Refused(e.to_string()))?;
            match status.iter().find(|e| e.name == name) {
                None => return Err(PlanError::NotInstalled(name.to_owned())),
                Some(e) if e.held => return Err(PlanError::Pinned(name.to_owned())),
                Some(_) => {}
            }
        }
        let args = match name {
            Some(name) => vec!["install", "--only-upgrade", "--", name],
            // New dependencies are allowed, removing something is not.
            None => vec!["upgrade", "--with-new-pkgs"],
        };
        let (options, notes) = match self.refresh() {
            Ok(options) => (options, Vec::new()),
            Err(why) => (Vec::new(), vec![PlanNote::OldDatabases(why)]),
        };
        let changes = self.simulate(&options, &args).map_err(PlanError::Refused)?;
        if changes.is_empty() {
            return Err(match notes.into_iter().next() {
                Some(PlanNote::OldDatabases(why)) => PlanError::Refused(why),
                _ => PlanError::NothingToDo,
            });
        }
        Ok(Plan {
            operation: Operation::Upgrade {
                manager: self.id(),
                name: name.map(str::to_owned),
                aur: false,
            },
            alternative: None,
            first: Some(self.command(&["update"])?),
            command: self.command(&args)?,
            changes,
            notes,
        })
    }

    fn plan_remove(&self, name: &str, unneeded: bool) -> Result<Plan, PlanError> {
        if !valid(name) {
            return Err(PlanError::InvalidName(name.to_owned()));
        }
        let status = self
            .status()
            .map_err(|e| PlanError::Refused(e.to_string()))?;
        if !status.iter().any(|e| e.name == name) {
            return Err(PlanError::NotInstalled(name.to_owned()));
        }
        // apt also removes what needs the package, so look before.
        let alone = ["remove", "--no-auto-remove", "--", name];
        let changes = self.simulate(&[], &alone).map_err(PlanError::Refused)?;
        let others = changes.iter().map(|c| c.name.clone());
        let others: Vec<String> = others.filter(|n| n != name).collect();
        if !others.is_empty() {
            return Err(PlanError::NeededBy(others));
        }
        let more = ["remove", "--auto-remove", "--", name];
        let (args, changes) = match unneeded {
            true => (more, self.simulate(&[], &more).map_err(PlanError::Refused)?),
            false => (alone, changes),
        };
        let operation = |unneeded| Operation::Remove {
            manager: self.id(),
            name: name.to_owned(),
            unneeded,
        };
        Ok(Plan {
            operation: operation(unneeded),
            alternative: Some(operation(!unneeded)),
            first: None,
            command: self.command(&args)?,
            changes,
            notes: Vec::new(),
        })
    }

    fn find(&self, query: &Query) -> Result<Vec<Found>, String> {
        let mut names: Vec<String> = query.names.iter().filter(|n| valid(n)).cloned().collect();
        if !query.terms.is_empty() {
            let mut args = vec!["search".to_owned(), "--".to_owned()];
            args.extend(query.terms.iter().map(|t| escaped(t)));
            let out = text(output(&self.cache, &args), false)?;
            let mut more: Vec<&str> = out
                .lines()
                .filter_map(|l| Some(l.split_once(" - ")?.0))
                .collect();
            // Thousands of packages mention common words: names come first.
            let first = query.terms[0].to_lowercase();
            more.sort_by_key(|n| (!n.contains(&first), n.len()));
            names.extend(
                more.into_iter()
                    .filter(|n| valid(n))
                    .take(60)
                    .map(str::to_owned),
            );
        }
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let list: Vec<&str> = names.iter().map(String::as_str).collect();
        let policy = self.policy(&[], &list)?;
        let show = [&["show", "--no-all-versions", "--"], &list[..]].concat();
        let show = output(&self.cache, &show).map_err(|e| e.to_string())?;
        let show = String::from_utf8_lossy(&show.stdout).into_owned();
        let mut out: Vec<Found> = Vec::new();
        for p in paragraphs(&show) {
            let Some(name) = p.get("Package") else {
                continue;
            };
            let Some(state) = policy.get(*name) else {
                continue;
            };
            let Some(version) = &state.candidate else {
                continue;
            };
            if out.iter().any(|f| f.name == *name) {
                continue;
            }
            let description = p.get("Description-en").or(p.get("Description"));
            out.push(Found {
                manager: self.id(),
                repository: state.offers.get(version).cloned().unwrap_or_default(),
                name: (*name).to_owned(),
                version: version.clone(),
                description: description.map(|d| (*d).to_owned()).unwrap_or_default(),
                installed: state.installed.clone(),
                votes: None,
                out_of_date: false,
            });
        }
        Ok(out)
    }
}

/// apt searches regular expressions.
fn escaped(term: &str) -> String {
    let mut out = String::new();
    for c in term.chars() {
        if r"\.+*?()|[]{}^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl PackageManager for Apt {
    fn id(&self) -> ManagerId {
        ManagerId(ID.into())
    }

    fn system(&self) -> bool {
        true
    }

    fn installs_many(&self) -> bool {
        true
    }

    fn tools(&self) -> Vec<String> {
        vec![ID.into()]
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError> {
        let mut o = Ownership::default();
        let wanted: HashSet<&str> = wanted.iter().filter_map(|p| p.to_str()).collect();
        let info = self.database.join("info");
        for e in self.status()? {
            let plain = e.name.split(':').next().unwrap_or(&e.name);
            let with = info.join(format!("{plain}:{}.list", e.architecture));
            let without = info.join(format!("{plain}.list"));
            let list = fs::read_to_string(with).or_else(|_| fs::read_to_string(without));
            let Ok(list) = list else {
                o.warnings.push(AdapterWarning::UnreadableEntry(e.name));
                continue;
            };
            let files = list.lines().filter_map(|l| {
                let path = merged(l);
                wanted.contains(&*path).then(|| PathBuf::from(&*path))
            });
            let files: Vec<PathBuf> = files.collect();
            if files.is_empty() {
                continue;
            }
            let get = |k: &str| e.fields.get(k).cloned();
            let i = o.packages.len();
            o.packages.push(Package {
                manager: self.id(),
                name: e.name.clone(),
                version: Some(e.version.clone()),
                repository: Repository::Unknown,
                description: get("Description"),
                homepage: get("Homepage"),
                architecture: Some(e.architecture.clone()),
                licenses: Vec::new(),
                dependencies: relations(&get("Depends").unwrap_or_default()),
                provides: relations(&get("Provides").unwrap_or_default()),
                installed_size: get("Installed-Size")
                    .and_then(|s| s.parse::<u64>().ok())
                    .map(|k| k * 1024),
                installed_at: None,
            });
            o.files.extend(files.into_iter().map(|f| (f, i)));
        }
        let names: Vec<&str> = o.packages.iter().map(|p| p.name.as_str()).collect();
        match self.policy(&[], &names) {
            Ok(policy) => {
                // Without any list, everything would look foreign.
                let lists = policy.values().any(|p| !p.offers.is_empty());
                for p in o.packages.iter_mut().filter(|_| lists) {
                    let Some(state) = policy.get(&p.name) else {
                        continue;
                    };
                    let version = p.version.as_deref().unwrap_or_default();
                    // An older version than the lists offer is not foreign.
                    let place = state.offers.get(version).or(state.offers.values().next());
                    p.repository = match place {
                        Some(r) => Repository::Known(r.clone()),
                        None => Repository::Foreign,
                    };
                }
            }
            Err(e) => o.warnings.push(AdapterWarning::RepositoriesUnavailable(e)),
        }
        Ok(o)
    }

    fn search(&self, query: &Query) -> Search {
        let mut s = Search::default();
        match self.find(query) {
            Ok(found) => s.found = found,
            Err(reason) => s.notices.push(failed(reason)),
        }
        s
    }

    fn check_updates(&self) -> UpdateCheck {
        let mut check = UpdateCheck::default();
        let (options, fresh) = match self.refresh() {
            Ok(options) => (options, true),
            Err(reason) => {
                check.notices.push(failed(reason));
                (Vec::new(), false)
            }
        };
        let answer = (|| {
            let status = self.status().map_err(|e| e.to_string())?;
            let names: Vec<&str> = status.iter().map(|e| e.name.as_str()).collect();
            let policy = self.policy(&options, &names)?;
            let taken = self.simulate(&options, &["upgrade", "--with-new-pkgs"])?;
            Ok::<_, String>((status, policy, taken))
        })();
        let (status, policy, taken) = match answer {
            Ok(a) => a,
            Err(reason) => {
                check.notices.push(failed(reason));
                return check;
            }
        };
        let taken: HashSet<String> = taken.into_iter().map(|c| c.name).collect();
        for e in status {
            let Some(p) = policy.get(&e.name) else {
                continue;
            };
            // From a file: nothing to compare with.
            if p.offers.is_empty() {
                continue;
            }
            let available = p.candidate.clone().filter(|c| *c != e.version);
            // Old lists are right about what they know, not about the rest.
            if available.is_none() && !fresh {
                continue;
            }
            let checked = Checked {
                installed: e.version,
                // Held, or not offered to every machine yet.
                ignored: available.is_some() && (e.held || !taken.contains(&e.name)),
                available,
            };
            check.packages.insert(e.name, checked);
        }
        check
    }

    fn plan(&self, operation: &Operation) -> Result<Plan, PlanError> {
        match operation {
            Operation::Install { packages, .. } => self.plan_install(packages),
            Operation::Upgrade { name, .. } => self.plan_upgrade(name.as_deref()),
            Operation::Remove { name, unneeded, .. } => self.plan_remove(name, *unneeded),
        }
    }
}

fn failed(reason: String) -> Notice {
    Notice::Failed {
        source: ID.into(),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status() {
        let all = parse_status(include_str!("../tests/fixtures/dpkg-status"));
        let names: Vec<&str> = all.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["dpkg", "btop", "libc6:i386"]);
        assert!(all[1].held);
        assert_eq!(all[1].version, "1.3.0-1");
        assert_eq!(
            all[1].fields["Description"],
            "Modern and colorful command line resource monitor"
        );
        assert_eq!(
            relations(&all[1].fields["Depends"]),
            ["libc6", "libgcc-s1", "a", "b"]
        );
    }

    #[test]
    fn policy() {
        let all = parse_policy(include_str!("../tests/fixtures/apt-policy"));
        assert_eq!(all["btop"].candidate.as_deref(), Some("1.3.0-1"));
        assert_eq!(all["btop"].offers["1.3.0-1"], "universe");
        assert_eq!(all["curl"].installed.as_deref(), Some("8.5.0-2ubuntu10.6"));
        assert_eq!(all["curl"].offers["8.5.0-2ubuntu10.17"], "main");
        assert!(!all["curl"].offers.contains_key("8.5.0-2ubuntu10.6"));
        assert!(all["local"].offers.is_empty());
    }

    #[test]
    fn simulation() {
        let out = "NOTE: This is only a simulation!\nInst curl [8.5.0-2ubuntu10.6] (8.5.0-2ubuntu10.17 Ubuntu:24.04/noble-updates [amd64]) []\nInst btop (1.3.0-1 Ubuntu:24.04/noble [amd64])\nConf btop (1.3.0-1 Ubuntu:24.04/noble [amd64])\nRemv nano [7.2-2]\n";
        let all = parse_simulation(out);
        let short: Vec<_> = all
            .iter()
            .map(|c| (c.name.as_str(), c.from.as_deref(), c.to.as_deref()))
            .collect();
        assert_eq!(
            short,
            [
                (
                    "curl",
                    Some("8.5.0-2ubuntu10.6"),
                    Some("8.5.0-2ubuntu10.17")
                ),
                ("btop", None, Some("1.3.0-1")),
                ("nano", Some("7.2-2"), None),
            ]
        );
    }

    #[test]
    fn names() {
        for ok in ["btop", "g++", "libc6:i386", "0ad"] {
            assert!(valid(ok), "{ok}");
        }
        for bad in [
            "",
            "btop-",
            "-q",
            "btop=1",
            "btop/noble",
            "./x.deb",
            "b*",
            "a b",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        assert_eq!(escaped("c++ (x)"), r"c\+\+ \(x\)");
    }
}
