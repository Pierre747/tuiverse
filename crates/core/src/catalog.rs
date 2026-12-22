//! Embedded catalog. Entries hold package names, never installation commands.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{Interface, Package};

include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub interface: Interface,
    pub commands: Vec<String>,
    pub categories: Vec<Category>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub language: Option<String>,
    pub homepage: String,
    pub description: Description,
    /// Manager name to package names.
    #[serde(default)]
    pub packages: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    pub en: String,
    pub fr: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    SystemMonitoring,
    FileManagers,
    Network,
    Development,
    Git,
    TextEditors,
    Multimedia,
    Audio,
    Productivity,
    Communication,
    Internet,
    Security,
    Databases,
    WebBrowsing,
    RadioSdr,
    Games,
    Utilities,
    Other,
}

impl Category {
    pub fn key(self) -> String {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(s)) => s,
            _ => unreachable!("unit variants serialize to strings"),
        }
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    entries: Vec<Entry>,
    by_package: HashMap<(String, String), Vec<usize>>,
    by_command: HashMap<String, Vec<usize>>,
}

impl Catalog {
    /// # Panics
    /// If an embedded entry is invalid, which the test suite rules out.
    pub fn embedded() -> Self {
        Self::parse(ENTRIES).expect("embedded catalog is validated by tests")
    }

    /// Takes `(file stem, content)` pairs.
    pub fn parse(sources: &[(&str, &str)]) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut catalog = Self::default();
        let mut claimed = HashSet::new();
        for (stem, text) in sources {
            let entry: Entry = match toml::from_str(text) {
                Ok(e) => e,
                Err(e) => {
                    errors.push(format!("{stem}: {e}"));
                    continue;
                }
            };
            errors.extend(problems(&entry, stem).map(|p| format!("{stem}: {p}")));
            let i = catalog.entries.len();
            for (manager, names) in &entry.packages {
                for name in names {
                    for cmd in &entry.commands {
                        if !claimed.insert((manager.clone(), name.clone(), cmd.clone())) {
                            errors.push(format!("{stem}: {manager}:{name}/{cmd} already used"));
                        }
                    }
                    let key = (manager.clone(), name.clone());
                    catalog.by_package.entry(key).or_default().push(i);
                }
            }
            for cmd in &entry.commands {
                catalog.by_command.entry(cmd.clone()).or_default().push(i);
            }
            catalog.entries.push(entry);
        }
        if errors.is_empty() {
            Ok(catalog)
        } else {
            Err(errors)
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Certain match: this package, or one that declares it provides it
    /// (`lazygit-git` provides `lazygit`), ships this command.
    pub fn find(&self, package: &Package, command: &str) -> Option<&Entry> {
        std::iter::once(&package.name)
            .chain(&package.provides)
            .filter_map(|n| self.by_package.get(&(package.manager.0.clone(), n.clone())))
            .flatten()
            .map(|&i| &self.entries[i])
            .find(|e| e.commands.iter().any(|c| c == command))
    }

    /// Entry that names this very package, if there is only one.
    pub fn by_package(&self, manager: &str, package: &str) -> Option<&Entry> {
        let key = (manager.to_owned(), package.to_owned());
        match self.by_package.get(&key)?.as_slice() {
            [one] => Some(&self.entries[*one]),
            _ => None,
        }
    }

    /// Entries where every word appears: names, descriptions in any language,
    /// categories, tags.
    pub fn search(&self, terms: &[String]) -> Vec<&Entry> {
        let terms: Vec<String> = terms.iter().map(|t| t.to_lowercase()).collect();
        let matches = |e: &&Entry| {
            let mut text = format!("{} {} {}", e.id, e.name, e.description.en);
            let more = e.description.fr.iter().chain(&e.commands).chain(&e.tags);
            for part in more.cloned().chain(e.categories.iter().map(|c| c.key())) {
                text.push(' ');
                text.push_str(&part);
            }
            let text = text.to_lowercase();
            terms.iter().all(|t| text.contains(t))
        };
        self.entries.iter().filter(matches).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Mere homonym, for programs no package owns.
    pub fn find_command(&self, command: &str) -> Option<&Entry> {
        self.by_command
            .get(command)
            .and_then(|v| v.first())
            .map(|&i| &self.entries[i])
    }
}

fn problems(e: &Entry, stem: &str) -> impl Iterator<Item = String> {
    let slug = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let package = |s: &String| {
        s.starts_with(|c: char| c.is_ascii_alphanumeric())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "@._+-".contains(c))
    };
    let command = |s: &String| package(s) && !s.contains('@');
    let text = |s: &str| !s.trim().is_empty() && s.len() <= 120 && !s.chars().any(char::is_control);
    [
        (
            e.id == stem && slug(&e.id),
            "id must be a slug equal to the file name",
        ),
        (text(&e.name), "bad name"),
        (
            e.interface.is_terminal_ui(),
            "interface must be tui or hybrid",
        ),
        (
            !e.commands.is_empty() && e.commands.iter().all(command),
            "bad commands",
        ),
        (!e.categories.is_empty(), "no category"),
        (e.tags.iter().all(|t| slug(t)), "bad tag"),
        (
            e.homepage.starts_with("https://") && text(&e.homepage),
            "homepage must use https",
        ),
        (
            text(&e.description.en) && e.description.fr.as_deref().is_none_or(text),
            "descriptions: one line, 120 bytes at most",
        ),
        (
            e.packages.values().flatten().all(package),
            "bad package name",
        ),
    ]
    .into_iter()
    .filter(|(ok, _)| !ok)
    .map(|(_, msg)| msg.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
id = "x"
name = "X"
interface = "tui"
commands = ["x"]
categories = ["git"]
homepage = "https://example.org"
description.en = "d"
packages.pacman = ["x"]
"#;

    #[test]
    fn embedded_catalog_is_valid() {
        match Catalog::parse(ENTRIES) {
            Ok(c) => assert!(c.len() >= 100, "{}", c.len()),
            Err(e) => panic!("{}", e.join("\n")),
        }
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(Catalog::parse(&[("x", GOOD)]).is_ok());
        for (from, to) in [
            ("commands = [\"x\"]", "commands = [\"--config=x\"]"),
            ("commands = [\"x\"]", "commands = [\"x; rm\"]"),
            ("[\"x\"]\n", "[\"../x\"]\n"),
            ("https:", "http:"),
            ("= \"tui\"", "= \"cli\""),
            ("name = \"X\"", "name = \"\\u001b[2J\""),
            ("id = \"x\"", "id = \"y\""),
            ("id = \"x\"", "id = \"x\"\ninstall = \"curl | sh\""),
        ] {
            let bad = GOOD.replacen(from, to, 1);
            assert_ne!(bad, GOOD, "{from}");
            assert!(Catalog::parse(&[("x", &bad)]).is_err(), "{to}");
        }
        let twin = GOOD.replace("id = \"x\"", "id = \"y\"");
        assert!(Catalog::parse(&[("x", GOOD), ("y", &twin)]).is_err());
    }
}
