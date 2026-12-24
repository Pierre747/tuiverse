//! Embedded catalog. Entries hold package names, never installation commands.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{Application, Interface, Package};

include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub interface: Interface,
    pub commands: Vec<String>,
    /// Alone it only prints an error, or its help: it opens a file, an address.
    #[serde(default)]
    pub needs_arguments: bool,
    /// The project is over: still recognized where installed, no longer offered.
    #[serde(default)]
    pub retired: bool,
    pub categories: Vec<Category>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub language: Option<String>,
    pub homepage: String,
    /// Git repository, when `homepage` is not already one.
    pub repository: Option<String>,
    pub description: Description,
    /// Manager name to package names.
    #[serde(default)]
    pub packages: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub const LIST: [Self; 18] = [
        Self::SystemMonitoring,
        Self::FileManagers,
        Self::Network,
        Self::Development,
        Self::Git,
        Self::TextEditors,
        Self::Multimedia,
        Self::Audio,
        Self::Productivity,
        Self::Communication,
        Self::Internet,
        Self::Security,
        Self::Databases,
        Self::WebBrowsing,
        Self::RadioSdr,
        Self::Games,
        Self::Utilities,
        Self::Other,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::LIST.into_iter().find(|c| c.key() == key)
    }

    pub fn key(self) -> String {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(s)) => s,
            _ => unreachable!("unit variants serialize to strings"),
        }
    }
}

/// Commands that look like terminal applications and are not.
const NOT_APPS: &str = include_str!("../catalog/not-apps.txt");

fn not_apps() -> impl Iterator<Item = &'static str> {
    let lines = NOT_APPS.lines().map(str::trim);
    lines.filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// `python3.13` is python, `lldb-server-18` is lldb-server.
pub fn is_not_an_app(command: &str) -> bool {
    let bare = command.trim_end_matches(|c: char| c.is_ascii_digit() || ".-".contains(c));
    not_apps().any(|n| n == command || n == bare)
}

/// Sites where `https://site/owner/project` is a git repository.
const FORGES: [&str; 3] = ["github.com", "gitlab.com", "codeberg.org"];

impl Entry {
    /// Everything a search looks at, in lowercase.
    pub fn search_text(&self) -> String {
        let mut text = format!("{} {} {}", self.id, self.name, self.description.en);
        let more = self.description.fr.iter().chain(&self.commands);
        let more = more.chain(&self.tags).cloned();
        for part in more.chain(self.categories.iter().map(|c| c.key())) {
            text.push(' ');
            text.push_str(&part);
        }
        text.to_lowercase()
    }

    /// Where the project publishes its tags, if known.
    pub fn repository(&self) -> Option<&str> {
        if let Some(r) = &self.repository {
            return Some(r);
        }
        let mut parts = self.homepage.strip_prefix("https://")?.split('/');
        let forge = FORGES.contains(&parts.next()?);
        let project = parts.filter(|p| !p.is_empty()).count() == 2;
        (forge && project).then_some(&self.homepage)
    }
}

/// Checks files meant for the catalog as if they were in it: `(stem, content)`.
pub fn check(files: &[(&str, &str)]) -> Result<(), Vec<String>> {
    let replaced = |stem: &str| files.iter().any(|(s, _)| *s == stem);
    let mut all: Vec<(&str, &str)> = ENTRIES.to_vec();
    all.retain(|(stem, _)| !replaced(stem));
    all.extend(files);
    Catalog::parse(&all).map(|_| ())
}

/// Start of an entry for an installed program. What only a person can write is
/// left empty, and refused by [`check`] until it is filled in.
pub fn draft(app: &Application) -> (String, String) {
    let name = app.name.to_lowercase();
    let id: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let id = id.trim_matches('-').to_owned();
    let quote = |s: &str| toml::Value::String(s.to_owned()).to_string();
    let list = |all: &BTreeSet<&str>| {
        let all: Vec<String> = all.iter().map(|s| quote(s)).collect();
        format!("[{}]", all.join(", "))
    };
    let commands = app.executables().map(|e| e.command.as_str()).collect();
    let interface = match app.classification.interface {
        Interface::Hybrid => "hybrid",
        _ => "tui",
    };
    let keys: Vec<String> = Category::LIST.iter().map(|c| c.key()).collect();
    let homepage = app.homepage.as_deref().unwrap_or_default();
    let homepage = homepage.replacen("http://", "https://", 1);
    let mut out = format!(
        "id = {}\nname = {}\ninterface = \"{interface}\"\ncommands = {}\n\
         # One or more of: {}\ncategories = []\n\
         # language = \"\"\nhomepage = {}\n\n\
         [description]\n# In your own words, 120 bytes at most.\nen = \"\"\n# fr = \"\"\n",
        quote(&id),
        quote(&app.name),
        list(&commands),
        keys.join(", "),
        quote(&homepage),
    );
    let mut packages: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for p in app.installations.iter().filter_map(|i| i.package.as_ref()) {
        packages.entry(&p.manager.0).or_default().insert(&p.name);
    }
    if !packages.is_empty() {
        out.push_str("\n[packages]\n");
    }
    for (manager, names) in packages {
        out.push_str(&format!("{manager} = {}\n", list(&names)));
    }
    (id, out)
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

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// What the catalog shows to someone looking for an application.
    pub fn offered(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.retired)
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
            let text = e.search_text();
            terms.iter().all(|t| text.contains(t))
        };
        self.offered().filter(matches).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Mere homonym, for programs of no package, or of one the catalog ignores.
    pub fn find_command(&self, command: &str) -> Option<&Entry> {
        self.by_command
            .get(command)
            .and_then(|v| v.first())
            .map(|&i| &self.entries[i])
    }
}

/// Whether a manager could give this name to a package. `@scope/name` and
/// `host/path` exist, but neither options, addresses nor relative paths.
pub fn package_name(s: &str) -> bool {
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '~' || c == '_')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "@._+-~".contains(c))
    };
    !s.starts_with(['~', '_']) && s.strip_prefix('@').unwrap_or(s).split('/').all(part)
}

fn problems(e: &Entry, stem: &str) -> impl Iterator<Item = String> {
    let slug = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let command = |s: &String| package_name(s) && !s.contains(['@', '/', '~']);
    // Given to `git`: neither credentials nor anything unusual.
    let repository = |s: &str| {
        s.strip_prefix("https://").is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_ascii_alphanumeric())
                && rest
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._~/+".contains(c))
        })
    };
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
            e.repository().is_none_or(repository),
            "repository must be a plain https address",
        ),
        (
            e.packages.values().flatten().all(|n| package_name(n)),
            "bad package name",
        ),
    ]
    .into_iter()
    .filter(|(ok, _)| !ok)
    .map(|(_, msg)| msg.to_owned())
    .chain(
        [
            ("en", Some(&e.description.en)),
            ("fr", e.description.fr.as_ref()),
        ]
        .into_iter()
        .filter_map(|(lang, d)| Some((lang, d?)))
        .filter(move |(_, d)| !text(d))
        .map(|(lang, d)| match d.len() {
            n if n > 120 => format!("description {lang}: {n} bytes, 120 at most"),
            _ => format!("description {lang}: empty, or not on one line"),
        }),
    )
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
    fn a_retired_entry_is_recognized_and_not_offered() {
        let over = GOOD.replace("name = \"X\"", "name = \"X\"\nretired = true");
        let c = Catalog::parse(&[("x", &over)]).unwrap();
        assert_eq!(c.offered().count(), 0);
        assert!(c.search(&["x".into()]).is_empty());
        assert!(c.find_command("x").is_some());
        assert!(c.by_package("pacman", "x").is_some());
    }

    #[test]
    fn what_is_not_an_app() {
        for name in ["fish", "deno", "oh-my-posh", "python3.13", "lldb-server-18"] {
            assert!(is_not_an_app(name), "{name}");
        }
        for name in ["htop", "k9s", "fishy", "", "3"] {
            assert!(!is_not_an_app(name), "{name}");
        }
        // The catalog would win: one of them would be wrong.
        let catalog = Catalog::embedded();
        for name in not_apps() {
            assert!(catalog.find_command(name).is_none(), "{name}");
        }
    }

    #[test]
    fn repository_from_the_homepage() {
        let of = |homepage: &str| {
            let text = GOOD.replace("https://example.org", homepage);
            let c = Catalog::parse(&[("x", &text)]).unwrap();
            c.entries()[0].repository().map(str::to_owned)
        };
        assert!(of("https://github.com/a/b").is_some());
        assert!(of("https://github.com/a/b/").is_some());
        assert_eq!(of("https://github.com/a"), None);
        assert_eq!(of("https://github.com/a/b/wiki"), None);
        assert_eq!(of("https://example.org/a/b"), None);
    }

    #[test]
    fn files_are_checked_against_the_catalog() {
        if Catalog::parse(ENTRIES).is_err() {
            return; // Said by the test above, with the reason.
        }
        assert!(check(&[("x", GOOD)]).is_ok());
        let clash = GOOD.replace("[\"x\"]", "[\"btop\"]");
        assert!(check(&[("x", &clash)]).unwrap_err()[0].contains("already used"));
        let (stem, text) = ENTRIES[0];
        assert!(check(&[(stem, text)]).is_ok(), "replaces, does not clash");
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
            ("name = \"X\"", "name = \"X\"\nrepository = \"file:///x\""),
            (
                "name = \"X\"",
                "name = \"X\"\nrepository = \"https://a:b@c/d\"",
            ),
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
