//! Flatpak applications. Few run in a terminal, but some do.

use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

use tuiverse_core::{
    adapter::{AdapterWarning, Found, Ownership, PlanError},
    model::Repository,
};

use crate::{
    command::{output, text, words},
    source::{Installed, Latest, Source, head, inside, plain_name},
};

pub struct Flatpak {
    /// The system tool: it asks for rights itself, through polkit.
    pub program: PathBuf,
    /// `/var/lib/flatpak`, and the one of the user.
    pub roots: Vec<PathBuf>,
}

pub(crate) struct Row {
    id: String,
    version: String,
    origin: String,
    description: String,
}

const LIST: &str = "--columns=application,version,active,origin,description";

/// Some applications have no version: their build says as much.
fn version(version: &str, commit: &str) -> String {
    match version.trim() {
        "" => commit.chars().take(12).collect(),
        v => v.to_owned(),
    }
}

pub(crate) fn parse_list(out: &str) -> Vec<Row> {
    let rows = out.lines().filter_map(|l| {
        let mut c = l.split('\t').map(str::trim);
        let mut next = || c.next().unwrap_or_default().to_owned();
        let (id, v, commit) = (next(), next(), next());
        Some(Row {
            version: version(&v, &commit),
            origin: next(),
            description: next(),
            id: Some(id).filter(|i| i.contains('.'))?,
        })
    });
    rows.collect()
}

impl Flatpak {
    fn text(&self, args: &[&str]) -> Result<String, String> {
        text(output(&self.program, args), true)
    }

    fn list(&self) -> Result<Vec<Row>, String> {
        Ok(parse_list(&self.text(&["list", "--app", LIST])?))
    }

    fn command(&self, args: &[&str]) -> Vec<String> {
        words(&[&self.program], args)
    }

    fn ask(&self, term: &str) -> Result<Vec<Found>, String> {
        let columns = "--columns=application,version,remotes,name,description";
        let out = self.text(&["search", columns, "--", term])?;
        let rows = out.lines().filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            let [id, version, remotes, name, description] = c[..] else {
                return None;
            };
            let remote = remotes.split(',').next()?;
            Some(Found {
                repository: remote.to_owned(),
                ..self.found(id, version, &format!("{name}: {description}"))
            })
        });
        Ok(rows.collect())
    }
}

impl Source for Flatpak {
    fn id(&self) -> &'static str {
        "flatpak"
    }

    fn source(&self) -> &'static str {
        "flatpak"
    }

    fn open(&self) -> bool {
        false
    }

    /// `org.example.Program`
    fn valid(&self, name: &str) -> bool {
        plain_name(name, "-_.") && name.split('.').filter(|p| !p.is_empty()).count() >= 3
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let mut o = Ownership::default();
        let mut files: Vec<(PathBuf, String)> = Vec::new();
        for root in &self.roots {
            let apps = inside(wanted, &root.join("app"));
            files.extend(apps.filter_map(|(f, inner)| Some((f.clone(), head(&inner)?))));
        }
        if files.is_empty() {
            return o;
        }
        let rows = self.list().unwrap_or_else(|e| {
            o.warnings.push(AdapterWarning::UnreadableEntry(e));
            Vec::new()
        });
        for (file, id) in files {
            let i = o.packages.iter().position(|p| p.name == id);
            let i = i.unwrap_or_else(|| {
                let mut p = self.package(&id);
                p.repository = Repository::Unknown;
                if let Some(r) = rows.iter().find(|r| r.id == id) {
                    p.version = Some(r.version.clone());
                    p.repository = Repository::Known(r.origin.clone());
                    p.description = Some(r.description.clone()).filter(|d| !d.is_empty());
                }
                o.packages.push(p);
                o.packages.len() - 1
            });
            o.files.insert(file, i);
        }
        o
    }

    fn installed(&self) -> Result<BTreeMap<String, Installed>, String> {
        let all = self.list()?.into_iter().map(|r| {
            let installed = Installed {
                version: r.version,
                foreign: false,
                pinned: false,
            };
            (r.id, installed)
        });
        Ok(all.collect())
    }

    fn search(&self, terms: &[String]) -> Result<Vec<Found>, String> {
        let mut found = self.ask(terms.first().map(String::as_str).unwrap_or_default())?;
        found.retain(|f| {
            let text = format!("{} {}", f.name, f.description).to_lowercase();
            terms.iter().all(|t| text.contains(&t.to_lowercase()))
        });
        Ok(found)
    }

    /// Asks the remotes themselves: the search only knows what describes itself.
    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        let out = self.text(&[
            "remote-ls",
            "--app",
            "--columns=application,version,commit,origin,description",
        ])?;
        let rows = parse_list(&out).into_iter();
        let rows = rows.filter(|r| names.contains(&r.id));
        let found = rows.map(|r| Found {
            repository: r.origin,
            ..self.found(&r.id, &r.version, &r.description)
        });
        Ok(found.collect())
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let out = self.text(&[
            "remote-ls",
            "--updates",
            "--app",
            "--columns=application,version,commit",
        ])?;
        let mut all: BTreeMap<String, String> = installed
            .iter()
            .map(|(n, i)| (n.clone(), i.version.clone()))
            .collect();
        for line in out.lines() {
            let c: Vec<&str> = line.split('\t').map(str::trim).collect();
            let [id, new, commit] = c[..] else { continue };
            let Some(old) = all.get_mut(id) else { continue };
            // A new build can have the same version.
            let new = version(new, commit);
            *old = match new == *old {
                true => format!("{new} ({})", version("", commit)),
                false => new,
            };
        }
        Ok((all, None))
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        Ok(self.command(&["install", "--app", "--", &found.repository, &found.name]))
    }

    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        Ok(match name {
            Some(name) => self.command(&["update", "--app", "--", name]),
            None => self.command(&["update"]),
        })
    }

    /// Never its data: that is another option, and another decision.
    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        Ok(self.command(&["uninstall", "--app", "--", name]))
    }
}

pub fn roots(data: &Path) -> Vec<PathBuf> {
    vec!["/var/lib/flatpak".into(), data.join("flatpak")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list() {
        let out = "org.x.A\t1.2\tabcdef0123456789\tflathub\tAn app\norg.x.B\t\tabcdef0123456789\tflathub\t\n\n";
        let rows = parse_list(out);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].version.as_str(), rows[0].origin.as_str()),
            ("1.2", "flathub")
        );
        assert_eq!(rows[1].version, "abcdef012345");
    }

    #[test]
    fn names() {
        let f = Flatpak {
            program: "/usr/bin/flatpak".into(),
            roots: Vec::new(),
        };
        assert!(f.valid("io.github.x.Y"));
        for bad in ["btop", "-q", "a.b", "a..b", "org.x/A", "https://x.y.z"] {
            assert!(!f.valid(bad), "{bad}");
        }
        assert_eq!(
            f.remove("org.x.A").unwrap(),
            ["/usr/bin/flatpak", "uninstall", "--app", "--", "org.x.A"]
        );
    }
}
