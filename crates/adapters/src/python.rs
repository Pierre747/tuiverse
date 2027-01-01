//! pipx and uv: each Python program lives in an environment of its own.

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use tuiverse_core::{
    adapter::{Found, Ownership, PlanError},
    catalog::{bare, extras},
    model::{Package, Repository},
};

use crate::{
    command::{Tool, words},
    source::{Installed, Latest, Source, head, inside, plain_name},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pipx,
    Uv,
}

pub struct Python {
    pub kind: Kind,
    /// One directory per program.
    pub root: PathBuf,
    pub tool: Option<Tool>,
}

/// What was asked for: from the index or not, and one version or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    foreign: bool,
    pinned: bool,
}

pub(crate) fn asked_pipx(text: &str) -> Option<Asked> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let main = v.get("main_package")?;
    let spec = main.get("package_or_url")?.as_str()?;
    let pinned = |v: &serde_json::Value| v.get("pinned").and_then(|p| p.as_bool()) == Some(true);
    Some(Asked {
        foreign: spec.contains(['/', '@', ':']),
        pinned: spec.contains("==") || pinned(main) || pinned(&v),
    })
}

pub(crate) fn asked_uv(text: &str) -> Option<Asked> {
    let v: toml::Table = text.parse().ok()?;
    let first = v.get("tool")?.get("requirements")?.get(0)?.as_table()?;
    // Everything else names another source: `git`, `path`, `url`, `editable`…
    let index = ["name", "specifier", "extras", "marker"];
    let version = first.get("specifier").and_then(|s| s.as_str());
    Some(Asked {
        foreign: first.keys().any(|k| !index.contains(&k.as_str())),
        pinned: version.is_some_and(|s| s.contains("==")),
    })
}

/// Names are the same with any case, and with `-`, `_` or `.`.
fn normal(name: &str) -> String {
    name.to_lowercase().replace(['_', '.'], "-")
}

/// Fills `p` from the headers of a `METADATA` file.
pub(crate) fn read_metadata(text: &str, p: &mut Package) {
    for line in text.lines().take_while(|l| !l.is_empty()) {
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        let value = value.trim().to_owned();
        match key {
            "Version" => p.version = Some(value),
            "Summary" if value != "UNKNOWN" => p.description = Some(value),
            "Home-page" if value.starts_with("http") => p.homepage = Some(value),
            "Project-URL" if p.homepage.is_none() => {
                let url = value.split_once(", ").map(|(_, url)| url.to_owned());
                p.homepage = url.filter(|u| u.starts_with("http"));
            }
            "License-Expression" => p.licenses = vec![value],
            "License" if p.licenses.is_empty() && value.len() < 60 => p.licenses.push(value),
            "Requires-Dist" => {
                let end = value.find(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c));
                p.dependencies
                    .push(normal(&value[..end.unwrap_or(value.len())]));
            }
            _ => {}
        }
    }
}

/// Directory where the package itself says what it is.
fn dist_info(environment: &Path, name: &str) -> Option<PathBuf> {
    let versions = fs::read_dir(environment.join("lib")).ok()?.flatten();
    let mut dirs = versions
        .filter_map(|v| fs::read_dir(v.path().join("site-packages")).ok())
        .flat_map(|d| d.flatten().map(|e| e.path()));
    dirs.find(|d| {
        let base = d.file_name().and_then(|n| n.to_str());
        let base = base.and_then(|n| n.strip_suffix(".dist-info"));
        base.and_then(|n| n.rsplit_once('-'))
            .is_some_and(|(n, _)| normal(n) == normal(name))
    })
}

impl Python {
    fn read(&self, name: &str) -> Option<(Package, Asked)> {
        let dir = self.root.join(name);
        let (asked, package_name) = match self.kind {
            Kind::Uv => {
                let text = fs::read_to_string(dir.join("uv-receipt.toml")).ok()?;
                (asked_uv(&text)?, name.to_owned())
            }
            Kind::Pipx => {
                let text = fs::read_to_string(dir.join("pipx_metadata.json")).ok()?;
                let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                let package = v.pointer("/main_package/package")?.as_str()?;
                (asked_pipx(&text)?, package.to_owned())
            }
        };
        // Named after the environment: this is what the tool expects.
        let mut p = self.package(name);
        if asked.foreign {
            p.repository = Repository::Foreign;
        }
        let metadata = dist_info(&dir, &package_name).map(|d| d.join("METADATA"));
        if let Some(text) = metadata.and_then(|m| fs::read(m).ok()) {
            read_metadata(&String::from_utf8_lossy(&text), &mut p);
        }
        Some((p, asked))
    }

    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        let tool = self.tool.as_ref();
        let tool = tool.ok_or_else(|| PlanError::MissingTool(self.id().into()))?;
        Ok(match self.kind {
            Kind::Pipx => words(&[&tool.path], args),
            Kind::Uv => words(&[&tool.path], &[&["tool"], args].concat()),
        })
    }
}

/// pipx: `name: 1.0 -> 2.0`. uv: `name v1.0 [latest: 2.0]`.
pub(crate) fn parse_outdated(line: &str) -> Option<(String, String)> {
    let parsed = if let Some((old, new)) = line.split_once(" -> ") {
        (old.split_once(": ")?.0, new)
    } else {
        let (name, rest) = line.split_once(" v")?;
        (name, rest.split_once("[latest: ")?.1.split(']').next()?)
    };
    let (name, version) = (parsed.0.trim(), parsed.1.split_whitespace().next()?);
    Some((name.to_owned(), version.to_owned()))
}

impl Source for Python {
    fn id(&self) -> &'static str {
        match self.kind {
            Kind::Pipx => "pipx",
            Kind::Uv => "uv",
        }
    }

    fn source(&self) -> &'static str {
        "pypi"
    }

    fn valid(&self, name: &str) -> bool {
        extras(name).is_some_and(|(name, _)| plain_name(name, "-_."))
    }

    fn installed_name<'a>(&self, name: &'a str) -> &'a str {
        bare(name)
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let mut o = Ownership::default();
        let mut known: BTreeMap<String, usize> = BTreeMap::new();
        for (file, inner) in inside(wanted, &self.root) {
            let Some(name) = head(&inner) else { continue };
            let i = match known.get(&name) {
                Some(i) => *i,
                None => {
                    let Some((p, _)) = self.read(&name) else {
                        continue;
                    };
                    o.packages.push(p);
                    known.insert(name, o.packages.len() - 1);
                    o.packages.len() - 1
                }
            };
            o.files.insert(file.clone(), i);
        }
        o
    }

    fn installed(&self) -> Result<BTreeMap<String, Installed>, String> {
        let entries = fs::read_dir(&self.root).into_iter().flatten().flatten();
        let names = entries.filter_map(|e| e.file_name().into_string().ok());
        let all = names.filter_map(|name| {
            let (p, asked) = self.read(&name)?;
            let installed = Installed {
                version: p.version?,
                foreign: asked.foreign,
                pinned: asked.pinned,
            };
            Some((name, installed))
        });
        Ok(all.collect())
    }

    /// PyPI offers no search.
    fn search(&self, _: &[String]) -> Result<Vec<Found>, String> {
        Ok(Vec::new())
    }

    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        Ok(names.iter().map(|n| self.found(n, "", "")).collect())
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let tool = self.tool.as_ref();
        let tool = tool.ok_or_else(|| format!("{} not found", self.id()))?;
        let out = match self.kind {
            Kind::Pipx => tool.text(&["list", "--outdated"], &[]),
            Kind::Uv => tool.text(&["tool", "list", "--outdated"], &[]),
        }?;
        // The whole list was compared: what is absent is up to date.
        let mut all: BTreeMap<String, String> = installed
            .iter()
            .map(|(n, i)| (n.clone(), i.version.clone()))
            .collect();
        for (name, version) in out.lines().filter_map(parse_outdated) {
            all.insert(name, version);
        }
        Ok((all, None))
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        self.command(&["install", "--", &found.name])
    }

    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        match (name, self.kind) {
            (Some(name), _) => self.command(&["upgrade", "--", name]),
            (None, Kind::Pipx) => self.command(&["upgrade-all"]),
            (None, Kind::Uv) => self.command(&["upgrade", "--all"]),
        }
    }

    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        self.command(&["uninstall", "--", name])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METADATA: &str = "Metadata-Version: 2.4\nName: Harlequin_X\nVersion: 2.18.0\nSummary: SQL IDE\nProject-URL: Homepage, https://harlequin.sh\nLicense-Expression: MIT\nRequires-Dist: textual[syntax]>=6; python_version > '3'\nRequires-Dist: click>=8\n\nVersion: 9\n";

    fn install(root: &Path, name: &str, receipt: (&str, &str)) -> PathBuf {
        let dir = root.join(name);
        let info = dir.join("lib/python3.13/site-packages/harlequin_x-2.18.0.dist-info");
        fs::create_dir_all(&info).unwrap();
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(info.join("METADATA"), METADATA).unwrap();
        fs::write(dir.join(receipt.0), receipt.1).unwrap();
        dir.join("bin/harlequin")
    }

    fn python(kind: Kind, root: &Path) -> Python {
        Python {
            kind,
            root: root.to_owned(),
            tool: Some(Tool {
                path: "/u/tool".into(),
            }),
        }
    }

    #[test]
    fn both_tools() {
        for (kind, receipt) in [
            (
                Kind::Uv,
                (
                    "uv-receipt.toml",
                    "[tool]\nrequirements = [{ name = \"harlequin-x\", extras = [\"s3\"] }]\n",
                ),
            ),
            (
                Kind::Pipx,
                (
                    "pipx_metadata.json",
                    r#"{"main_package":{"package":"harlequin-x","package_or_url":"harlequin-x[s3]"}}"#,
                ),
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap();
            let exe = install(&root, "harlequin-x", receipt);
            let o = python(kind, &root).owners(&[exe.clone(), "/usr/bin/x".into()].into());
            assert_eq!(o.files.len(), 1);
            let p = &o.packages[o.files[&exe]];
            assert_eq!(p.version.as_deref(), Some("2.18.0"));
            assert_eq!(p.homepage.as_deref(), Some("https://harlequin.sh"));
            assert_eq!(p.dependencies, ["textual", "click"]);
            assert_eq!(p.repository, Repository::Known("pypi".into()));
        }
    }

    #[test]
    fn optional_parts() {
        let p = python(Kind::Uv, Path::new("/nowhere"));
        assert!(p.valid("x[tui]") && p.valid("x[a,b]") && p.valid("x"));
        for bad in ["x[]", "x[a", "x[a]==1", "[a]", "x[a b]", "-x[a]", "x[--a]"] {
            assert!(!p.valid(bad), "{bad}");
        }
        let command = p.install(&p.found("x[tui]", "", "")).unwrap();
        assert_eq!(command, ["/u/tool", "tool", "install", "--", "x[tui]"]);
        assert_eq!(p.installed_name("x[tui]"), "x");
    }

    #[test]
    fn what_was_asked_for() {
        let uv = |r: &str| {
            let a = asked_uv(&format!("[tool]\nrequirements = [{{ name = \"x\"{r} }}]")).unwrap();
            (a.foreign, a.pinned)
        };
        assert_eq!(uv(""), (false, false));
        assert_eq!(uv(", specifier = \"==5.0\""), (false, true));
        assert_eq!(uv(", specifier = \">=5.0\""), (false, false));
        assert_eq!(uv(", git = \"https://x/y\""), (true, false));
        let pipx = |s: &str| {
            let text = format!("{{\"main_package\":{{\"package_or_url\":\"{s}\"}}}}");
            let a = asked_pipx(&text).unwrap();
            (a.foreign, a.pinned)
        };
        assert_eq!(pipx("x"), (false, false));
        assert_eq!(pipx("x==1"), (false, true));
        assert_eq!(pipx("git+https://x/y"), (true, false));
        assert_eq!(pipx("/home/me/x"), (true, false));
    }

    #[test]
    fn outdated() {
        let two = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(
            parse_outdated("pycowsay: 0.0.0.1 -> 0.0.0.2"),
            two("pycowsay", "0.0.0.2")
        );
        assert_eq!(
            parse_outdated("cowsay v5.0 [latest: 6.1]"),
            two("cowsay", "6.1")
        );
        assert_eq!(parse_outdated("- cowsay"), None);
        assert_eq!(parse_outdated("black v26.5.1"), None);
    }
}
