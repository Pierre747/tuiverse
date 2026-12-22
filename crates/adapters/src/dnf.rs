//! DNF 4 and 5, on Fedora and its relatives.
//!
//! What is installed comes from `rpm`. DNF only simulates as root, so it shows
//! the full list itself, and asks.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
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

const ID: &str = "dnf";

pub struct Dnf {
    program: PathBuf,
    rpm: PathBuf,
}

const FILES: &str = "[%{=NAME}\t%{FILENAMES}\n]";
const DETAILS: &str =
    "%{NAME}\t%{EVR}\t%{ARCH}\t%{LICENSE}\t%{URL}\t%{SIZE}\t%{INSTALLTIME}\t%{SUMMARY}\n";
const OFFER: &str = "%{name}|%{evr}|%{repoid}|%{summary}\n";

/// `name|version|origin|summary`; DNF 4 adds empty lines.
fn rows(text: &str) -> impl Iterator<Item = [&str; 4]> {
    text.lines().filter_map(|l| {
        let mut c = l.splitn(4, '|');
        Some([c.next()?, c.next()?, c.next()?, c.next().unwrap_or("")])
    })
}

/// Names of `x is needed by (installed) name-version-release.arch`.
pub(crate) fn parse_needed(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|l| l.split_once("(installed) "))
        .filter_map(|(_, full)| Some(full.trim().rsplitn(3, '-').nth(2)?.to_owned()))
        .collect();
    names.sort();
    names.dedup();
    names
}

fn valid(name: &str) -> bool {
    plain_name(name, "+-._")
}

fn failed(reason: String) -> Notice {
    Notice::Failed {
        source: ID.into(),
        reason,
    }
}

impl Dnf {
    pub fn detect() -> Option<Self> {
        let databases = ["/usr/lib/sysimage/rpm", "/var/lib/rpm"];
        databases.iter().find(|d| Path::new(d).is_dir())?;
        Some(Self {
            program: system_program("dnf").or_else(|| system_program("dnf5"))?,
            rpm: system_program("rpm")?,
        })
    }

    fn rpm(&self, args: &[&str]) -> Result<String, String> {
        text(output(&self.rpm, args), false)
    }

    fn query(&self, args: &[&str]) -> Result<String, String> {
        let args = [&["-q", "repoquery"], args].concat();
        text(output(&self.program, &args), false)
    }

    fn installed(&self) -> Result<BTreeMap<String, String>, String> {
        let out = self.rpm(&["-qa", "--qf", "%{NAME}\t%{EVR}\n"])?;
        let pairs = out.lines().filter_map(|l| l.split_once('\t'));
        Ok(pairs.map(|(n, v)| (n.to_owned(), v.to_owned())).collect())
    }

    /// Repository each package came from. Asks no server.
    fn origins(&self) -> Result<HashMap<String, String>, String> {
        let format = "%{name}|%{evr}|%{from_repo}\n";
        let out = self.query(&["--installed", "--disablerepo=*", "--qf", format])?;
        let rows =
            rows(&out).map(|[n, _, r, _]| (n.to_owned(), r.trim_start_matches('@').to_owned()));
        Ok(rows.collect())
    }

    /// `None`: everything the repositories offer.
    fn offers(&self, names: Option<&[&str]>) -> Result<Vec<Found>, String> {
        let mut args = vec!["--latest-limit=1", "--qf", OFFER];
        if let Some(names) = names {
            args.push("--");
            args.extend(names);
        }
        let mut seen = HashSet::new();
        let out = self.query(&args)?;
        let found = rows(&out).map(|[name, version, repository, summary]| Found {
            manager: self.id(),
            repository: repository.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            description: summary.to_owned(),
            installed: None,
            votes: None,
            out_of_date: false,
        });
        // Once per architecture otherwise.
        Ok(found.filter(|f| seen.insert(f.name.clone())).collect())
    }

    fn find(&self, query: &Query) -> Result<Vec<Found>, String> {
        let names: Vec<&str> = query
            .names
            .iter()
            .map(String::as_str)
            .filter(|n| valid(n))
            .collect();
        let mut found = match (query.terms.is_empty(), names.is_empty()) {
            (true, true) => return Ok(Vec::new()),
            (true, false) => self.offers(Some(&names))?,
            (false, _) => self.offers(None)?,
        };
        let terms: Vec<String> = query.terms.iter().map(|t| t.to_lowercase()).collect();
        found.retain(|f| {
            let text = format!("{} {}", f.name, f.description).to_lowercase();
            names.contains(&f.name.as_str())
                || (!terms.is_empty() && terms.iter().all(|t| text.contains(t)))
        });
        if let Some(first) = terms.first() {
            // Names first: summaries mention common words by the hundred.
            found.sort_by_key(|f| {
                (
                    !names.contains(&f.name.as_str()),
                    !f.name.contains(first),
                    f.name.len(),
                )
            });
            found.truncate(60 + names.len());
        }
        let installed = self.installed()?;
        for f in &mut found {
            f.installed = installed.get(&f.name).cloned();
        }
        Ok(found)
    }

    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        // The system is an image there, and `dnf` does not change it.
        if Path::new("/run/ostree-booted").exists() {
            return Err(PlanError::Refused("image-based system (rpm-ostree)".into()));
        }
        Ok(words(&privileged(&self.program)?, args))
    }

    fn incomplete() -> PlanNote {
        PlanNote::Incomplete("dnf".into())
    }

    fn plan_install(&self, packages: &[Target]) -> Result<Plan, PlanError> {
        let names: Vec<&str> = packages.iter().map(|t| t.name.as_str()).collect();
        if let Some(bad) = names.iter().find(|n| !valid(n)) {
            return Err(PlanError::InvalidName((*bad).to_owned()));
        }
        let installed = self.installed().map_err(PlanError::Refused)?;
        if let ([name], Some(version)) = (&names[..], names.first().and_then(|n| installed.get(*n)))
        {
            return Err(PlanError::AlreadyInstalled {
                name: (*name).to_owned(),
                version: version.clone(),
            });
        }
        let missing: Vec<&Target> = packages
            .iter()
            .filter(|t| !installed.contains_key(&t.name))
            .collect();
        if missing.is_empty() {
            return Err(PlanError::NothingToDo);
        }
        let names: Vec<&str> = missing.iter().map(|t| t.name.as_str()).collect();
        let offers = self.offers(Some(&names)).map_err(PlanError::Refused)?;
        let mut targets = Vec::new();
        let mut changes = Vec::new();
        for t in missing {
            let same = |f: &&Found| {
                f.name == t.name && (t.repository.is_empty() || t.repository == f.repository)
            };
            let found = offers.iter().find(same);
            let found =
                found.ok_or_else(|| PlanError::Refused(format!("{}: not found", t.name)))?;
            targets.push(Target {
                repository: found.repository.clone(),
                name: t.name.clone(),
            });
            changes.push(PackageChange {
                name: t.name.clone(),
                repository: Some(found.repository.clone()),
                from: None,
                to: Some(found.version.clone()),
            });
        }
        Ok(Plan {
            operation: Operation::Install {
                manager: self.id(),
                packages: targets,
            },
            alternative: None,
            first: None,
            command: self.command(&[&["install", "--"], &names[..]].concat())?,
            changes,
            notes: vec![Self::incomplete()],
        })
    }

    fn upgrades(&self) -> Result<BTreeMap<String, (String, String)>, String> {
        let out = self.query(&["--upgrades", "--refresh", "--latest-limit=1", "--qf", OFFER])?;
        let rows = rows(&out).map(|[n, v, r, _]| (n.to_owned(), (v.to_owned(), r.to_owned())));
        Ok(rows.collect())
    }

    fn plan_upgrade(&self, name: Option<&str>) -> Result<Plan, PlanError> {
        let installed = self.installed().map_err(PlanError::Refused)?;
        if let Some(name) = name {
            if !valid(name) {
                return Err(PlanError::InvalidName(name.to_owned()));
            }
            if !installed.contains_key(name) {
                return Err(PlanError::NotInstalled(name.to_owned()));
            }
        }
        let mut newer = self.upgrades().map_err(PlanError::Refused)?;
        newer.retain(|n, _| name.is_none_or(|name| name == n));
        if newer.is_empty() {
            return Err(PlanError::NothingToDo);
        }
        let mut args = vec!["upgrade", "--refresh"];
        args.extend(name.into_iter().flat_map(|n| ["--", n]));
        let changes = newer
            .into_iter()
            .map(|(name, (version, repository))| PackageChange {
                from: installed.get(&name).cloned(),
                name,
                repository: Some(repository),
                to: Some(version),
            });
        Ok(Plan {
            operation: Operation::Upgrade {
                manager: self.id(),
                name: name.map(str::to_owned),
                aur: false,
            },
            alternative: None,
            first: None,
            changes: changes.collect(),
            command: self.command(&args)?,
            notes: vec![Self::incomplete()],
        })
    }

    fn plan_remove(&self, name: &str, unneeded: bool) -> Result<Plan, PlanError> {
        if !valid(name) {
            return Err(PlanError::InvalidName(name.to_owned()));
        }
        let installed = self.installed().map_err(PlanError::Refused)?;
        let Some(version) = installed.get(name) else {
            return Err(PlanError::NotInstalled(name.to_owned()));
        };
        // DNF also removes what needs the package, so ask rpm before.
        let test = output(&self.rpm, &["-e", "--test", "--", name]);
        let test = test.map_err(|e| PlanError::Refused(e.to_string()))?;
        let users = parse_needed(&String::from_utf8_lossy(&test.stderr));
        if !users.is_empty() {
            return Err(PlanError::NeededBy(users));
        }
        let operation = |unneeded| Operation::Remove {
            manager: self.id(),
            name: name.to_owned(),
            unneeded,
        };
        let args = match unneeded {
            true => vec!["remove", "--", name],
            false => vec!["remove", "--noautoremove", "--", name],
        };
        Ok(Plan {
            operation: operation(unneeded),
            alternative: Some(operation(!unneeded)),
            first: None,
            command: self.command(&args)?,
            changes: vec![PackageChange {
                name: name.to_owned(),
                repository: None,
                from: Some(version.clone()),
                to: None,
            }],
            notes: unneeded.then(Self::incomplete).into_iter().collect(),
        })
    }
}

impl PackageManager for Dnf {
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
        let error = |e| AdapterError::Io(self.rpm.clone(), std::io::Error::other(e));
        let mut o = Ownership::default();
        let wanted: HashSet<&str> = wanted.iter().filter_map(|p| p.to_str()).collect();
        let list = self.rpm(&["-qa", "--qf", FILES]).map_err(error)?;
        let mut files: Vec<(&str, PathBuf)> = Vec::new();
        for (name, file) in list.lines().filter_map(|l| l.split_once('\t')) {
            let file = merged(file);
            if wanted.contains(&*file) {
                files.push((name, PathBuf::from(&*file)));
            }
        }
        let names: HashSet<&str> = files.iter().map(|(n, _)| *n).collect();
        let origins = self.origins().unwrap_or_else(|e| {
            o.warnings.push(AdapterWarning::RepositoriesUnavailable(e));
            HashMap::new()
        });
        let details = self.rpm(&["-qa", "--qf", DETAILS]).map_err(error)?;
        let mut known: HashMap<&str, usize> = HashMap::new();
        for line in details.lines() {
            let c: Vec<&str> = line.splitn(8, '\t').collect();
            let [name, version, arch, license, url, size, time, summary] = c[..] else {
                continue;
            };
            if !names.contains(name) {
                continue;
            }
            let some = |v: &str| Some(v.to_owned()).filter(|v| v != "(none)" && !v.is_empty());
            known.insert(name, o.packages.len());
            o.packages.push(Package {
                manager: self.id(),
                name: name.to_owned(),
                version: some(version),
                repository: match origins.get(name).map(String::as_str) {
                    None | Some("" | "<unknown>") => Repository::Unknown,
                    Some("commandline") => Repository::Foreign,
                    Some(r) => Repository::Known(r.to_owned()),
                },
                description: some(summary),
                homepage: some(url),
                architecture: some(arch),
                licenses: some(license).into_iter().collect(),
                dependencies: Vec::new(),
                provides: Vec::new(),
                installed_size: size.parse().ok(),
                installed_at: time.parse().ok(),
            });
        }
        let files = files
            .iter()
            .filter_map(|(n, f)| Some((f.clone(), *known.get(n)?)));
        o.files.extend(files);
        // Dependencies serve to recognize toolkits, and need another question.
        let format = "[%{=NAME}\t%{REQUIRENAME}\n]";
        let needs = self.rpm(&["-qa", "--qf", format]).unwrap_or_default();
        for (name, need) in needs.lines().filter_map(|l| l.split_once('\t')) {
            if let (Some(i), true) = (known.get(name), valid(need)) {
                o.packages[*i].dependencies.push(need.to_owned());
            }
        }
        for p in &mut o.packages {
            p.dependencies.sort();
            p.dependencies.dedup();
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
        let answer = self.upgrades().and_then(|n| Ok((n, self.installed()?)));
        match answer {
            Ok((newer, installed)) => {
                let origins = self.origins().unwrap_or_default();
                let all = installed.into_iter().filter_map(|(name, version)| {
                    let available = newer.get(&name).map(|(v, _)| v.clone());
                    let origin = origins.get(&name).map_or("", String::as_str);
                    // From a file: nothing to compare with.
                    let local = ["", "commandline", "<unknown>"].contains(&origin);
                    (available.is_some() || !local).then(|| {
                        let checked = Checked {
                            installed: version,
                            available,
                            ignored: false,
                        };
                        (name, checked)
                    })
                });
                check.packages.extend(all);
            }
            Err(reason) => check.notices.push(failed(reason)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let out = "\nlazygit|1.0-1|t|Git | interface\n\nplain|2.0-1|u|\n";
        let all: Vec<_> = rows(out).collect();
        assert_eq!(
            all,
            [
                ["lazygit", "1.0-1", "t", "Git | interface"],
                ["plain", "2.0-1", "u", ""]
            ]
        );
        let out = "error: Failed dependencies:\n\thelper is needed by (installed) lazy-git-1.0-1.noarch\n\tx >= 2 is needed by (installed) lazy-git-1.0-1.noarch\n";
        assert_eq!(parse_needed(out), ["lazy-git"]);
        assert!(parse_needed("error: package x is not installed").is_empty());
    }

    #[test]
    fn names() {
        assert!(valid("gcc-c++") && valid("python3.12"));
        for bad in ["", "-q", "@group", "/usr/bin/x", "x*", "http://x", "a b"] {
            assert!(!valid(bad), "{bad}");
        }
    }
}
