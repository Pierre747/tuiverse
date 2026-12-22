//! Cargo: programs installed with `cargo install`.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::PathBuf,
};

use serde::Deserialize;
use tuiverse_core::{
    adapter::{AdapterWarning, Found, Ownership, PlanError},
    model::Repository,
};

use crate::{
    command::{Tool, words},
    source::{Installed, Latest, Source, plain_name},
};

const CRATES_IO: &str = "crates.io-index";

pub struct Cargo {
    /// Holds `bin` and the list of installed crates.
    pub root: PathBuf,
    pub tool: Option<Tool>,
}

/// `.crates2.json`
#[derive(Default, Deserialize)]
struct List {
    /// By `name version (source)`.
    installs: BTreeMap<String, Install>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Install {
    bins: Vec<String>,
    features: Vec<String>,
    all_features: bool,
    no_default_features: bool,
}

pub(crate) struct Crate {
    name: String,
    version: String,
    source: String,
    install: Install,
}

pub(crate) fn parse(text: &str) -> Result<Vec<Crate>, String> {
    let list: List = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let all = list.installs.into_iter().filter_map(|(key, install)| {
        let mut parts = key.splitn(3, ' ').map(str::to_owned);
        Some(Crate {
            name: parts.next()?,
            version: parts.next()?,
            source: parts.next()?.trim_matches(['(', ')']).to_owned(),
            install,
        })
    });
    Ok(all.collect())
}

/// `name = "1.2.3"    # description`
pub(crate) fn parse_search(line: &str) -> Option<(&str, &str, &str)> {
    let (name, rest) = line.split_once(" = \"")?;
    let (version, rest) = rest.split_once('"')?;
    let description = rest.trim_start().strip_prefix('#').unwrap_or_default();
    Some((name, version, description.trim()))
}

impl Cargo {
    fn crates(&self) -> Result<Vec<Crate>, String> {
        let path = self.root.join(".crates2.json");
        match fs::read_to_string(&path) {
            Ok(text) => parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    fn tool(&self) -> Result<&Tool, String> {
        self.tool.as_ref().ok_or_else(|| "cargo not found".into())
    }

    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        let tool = self.tool.as_ref();
        let tool = tool.ok_or_else(|| PlanError::MissingTool("cargo".into()))?;
        Ok(words(&[&tool.path], args))
    }

    fn ask(&self, limit: &str, terms: &[&str]) -> Result<Vec<Found>, String> {
        let mut args = vec!["search", "--limit", limit, "--"];
        args.extend(terms);
        let out = self.tool()?.text(&args, &[])?;
        let lines = out.lines().filter_map(parse_search);
        Ok(lines.map(|(n, v, d)| self.found(n, v, d)).collect())
    }
}

impl Source for Cargo {
    fn id(&self) -> &'static str {
        "cargo"
    }

    fn source(&self) -> &'static str {
        "crates.io"
    }

    fn valid(&self, name: &str) -> bool {
        plain_name(name, "-_")
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let mut o = Ownership::default();
        let crates = self.crates().unwrap_or_else(|e| {
            o.warnings.push(AdapterWarning::UnreadableEntry(e));
            Vec::new()
        });
        let Ok(bin) = self.root.join("bin").canonicalize() else {
            return o;
        };
        for c in crates {
            let mut package = self.package(&c.name);
            package.version = Some(c.version);
            if !c.source.contains(CRATES_IO) {
                package.repository = Repository::Foreign;
            }
            let i = o.packages.len();
            o.packages.push(package);
            let files = c.install.bins.iter().map(|b| bin.join(b));
            o.files
                .extend(files.filter(|f| wanted.contains(f)).map(|f| (f, i)));
        }
        o
    }

    fn installed(&self) -> Result<BTreeMap<String, Installed>, String> {
        let crates = self.crates()?.into_iter().map(|c| {
            let foreign = !c.source.contains(CRATES_IO);
            let installed = Installed {
                version: c.version,
                foreign,
                pinned: false,
            };
            (c.name, installed)
        });
        Ok(crates.collect())
    }

    fn search(&self, terms: &[String]) -> Result<Vec<Found>, String> {
        let terms: Vec<&str> = terms.iter().map(String::as_str).collect();
        self.ask("20", &terms)
    }

    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        let mut out = Vec::new();
        for n in names {
            out.extend(self.ask("5", &[n])?.into_iter().filter(|f| f.name == *n));
        }
        Ok(out)
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let mut out = Latest::default();
        for name in installed.keys() {
            match self.named(std::slice::from_ref(name)) {
                Ok(found) => out.0.extend(
                    // A preview is not what `cargo install` would choose.
                    found
                        .into_iter()
                        .filter(|f| !f.version.contains('-'))
                        .map(|f| (f.name, f.version)),
                ),
                Err(e) => out.1 = Some(e),
            }
        }
        Ok(out)
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        self.command(&["install", "--locked", "--", &found.name])
    }

    /// Asks again for the features chosen the first time.
    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        let name = name.ok_or(PlanError::OneByOne)?;
        let crates = self.crates().map_err(PlanError::Refused)?;
        let chosen = crates.into_iter().find(|c| c.name == name);
        let chosen = chosen.map(|c| c.install).unwrap_or_default();
        let features = format!("--features={}", chosen.features.join(","));
        let mut args = vec!["install", "--locked"];
        if chosen.all_features {
            args.push("--all-features");
        }
        if chosen.no_default_features {
            args.push("--no-default-features");
        }
        if !chosen.features.is_empty() {
            args.push(&features);
        }
        args.extend(["--", name]);
        self.command(&args)
    }

    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        self.command(&["uninstall", "--", name])
    }
}

/// `CARGO_INSTALL_ROOT`, else the home of Cargo.
pub fn root(env: &HashMap<&str, PathBuf>, home: &std::path::Path) -> PathBuf {
    let chosen = env.get("CARGO_INSTALL_ROOT").or(env.get("CARGO_HOME"));
    chosen.cloned().unwrap_or_else(|| home.join(".cargo"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = include_str!("../tests/fixtures/crates2.json");

    fn cargo(dir: &std::path::Path) -> Cargo {
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(dir.join(".crates2.json"), LIST).unwrap();
        Cargo {
            root: dir.canonicalize().unwrap(),
            tool: Some(Tool {
                path: "/u/cargo".into(),
            }),
        }
    }

    #[test]
    fn files_come_from_the_list_of_cargo() {
        let tmp = tempfile::tempdir().unwrap();
        let c = cargo(tmp.path());
        let fd = c.root.join("bin/fd");
        let wanted = [fd.clone(), c.root.join("bin/rustup"), "/usr/bin/fd".into()].into();
        let o = c.owners(&wanted);
        assert_eq!(o.files.len(), 1);
        let p = &o.packages[o.files[&fd]];
        assert_eq!(
            (p.name.as_str(), p.version.as_deref()),
            ("fd-find", Some("10.1.0"))
        );
        assert_eq!(p.repository, Repository::Known("crates.io".into()));
        let installed = c.installed().unwrap();
        assert!(installed["mine"].foreign && !installed["fd-find"].foreign);
    }

    #[test]
    fn features_are_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let c = cargo(tmp.path());
        assert_eq!(
            c.upgrade(Some("fd-find")).unwrap()[1..],
            [
                "install",
                "--locked",
                "--no-default-features",
                "--features=a,b",
                "--",
                "fd-find"
            ]
        );
        assert_eq!(c.upgrade(None), Err(PlanError::OneByOne));
        assert!(!c.valid("--root=/") && !c.valid("a/b") && c.valid("fd-find"));
    }

    #[test]
    fn search() {
        let lines = "bottom = \"0.15.0\"      # A monitor, \"nice\"\n... and 5146 crates more\nbare = \"1.0.0\"";
        let all: Vec<_> = lines.lines().filter_map(parse_search).collect();
        assert_eq!(
            all,
            [
                ("bottom", "0.15.0", "A monitor, \"nice\""),
                ("bare", "1.0.0", "")
            ]
        );
    }
}
