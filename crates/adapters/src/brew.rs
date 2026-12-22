//! Homebrew formulae. Installed ones are read from the Cellar.

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use rustix::process::geteuid;
use serde_json::Value;
use tuiverse_core::{
    adapter::{Found, Ownership, PackageChange, PlanError},
    model::{Package, Repository},
};

use crate::{
    command::{Tool, system_program, words},
    source::{Installed, Latest, Source, head, inside, plain_name},
};

pub struct Brew {
    pub tool: Tool,
    pub prefix: PathBuf,
}

/// Our questions change nothing and are not counted. What the user confirms
/// runs with their own settings.
const ENV: &[(&str, &str)] = &[
    ("HOMEBREW_NO_ANALYTICS", "1"),
    ("HOMEBREW_NO_AUTO_UPDATE", "1"),
    ("HOMEBREW_NO_ENV_HINTS", "1"),
    ("HOMEBREW_NO_COLOR", "1"),
    ("HOMEBREW_NO_EMOJI", "1"),
];

const CORE: &str = "homebrew/core";

fn string(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

/// Value of `key "value"` in a formula, which is Ruby and is not run.
fn field(formula: &str, key: &str) -> Option<String> {
    let mut lines = formula.lines().map(str::trim);
    let rest = lines.find_map(|l| l.strip_prefix(key)?.strip_prefix(" \""))?;
    let end = rest.rfind('"')?;
    Some(rest[..end].replace("\\\"", "\""))
}

/// Name of an installed formula: `me/tap/x` is in the directory `x`.
fn short(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Names under a title such as `==> Would install 2 dependencies for x:`.
pub(crate) fn parse_dry_run(out: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut listing = false;
    for line in out.lines() {
        if line.starts_with("==>") {
            listing = line.contains("Would install") || line.contains("Would upgrade");
        } else if listing {
            // `git pcre2`, `git 2.50`, or `git 2.49 -> 2.50`.
            let mut words = line.split_whitespace();
            names.extend(words.next().map(str::to_owned));
            let more = words.take_while(|w| !w.starts_with(|c: char| c.is_ascii_digit()));
            names.extend(more.map(str::to_owned));
        }
    }
    names
}

pub(crate) fn parse_info(v: &Value) -> Vec<(String, String, String, String)> {
    let all = v.get("formulae").and_then(Value::as_array);
    let all = all.into_iter().flatten().filter_map(|f| {
        let version = f.pointer("/versions/stable")?.as_str()?.to_owned();
        let tap = string(f, "tap").unwrap_or_else(|| CORE.into());
        let name = match tap.as_str() {
            CORE => string(f, "name")?,
            _ => string(f, "full_name")?,
        };
        Some((name, version, tap, string(f, "desc").unwrap_or_default()))
    });
    all.collect()
}

pub(crate) fn parse_outdated(v: &Value) -> BTreeMap<String, String> {
    let all = v.get("formulae").and_then(Value::as_array);
    let all = all.into_iter().flatten().filter_map(|f| {
        let name = string(f, "name")?;
        let short = name.rsplit('/').next()?.to_owned();
        Some((short, string(f, "current_version")?))
    });
    all.collect()
}

impl Brew {
    /// The version in use, with its directory: several can be left there.
    fn current(&self, name: &str) -> Option<PathBuf> {
        let linked = self.prefix.join("opt").join(name).canonicalize().ok();
        linked.filter(|d| d.join("INSTALL_RECEIPT.json").is_file())
    }

    fn read(&self, dir: &Path, name: &str) -> Option<Package> {
        let mut p = self.package(name);
        p.version = dir.file_name()?.to_str().map(str::to_owned);
        let receipt = fs::read(dir.join("INSTALL_RECEIPT.json")).ok()?;
        let v: Value = serde_json::from_slice(&receipt).ok()?;
        p.repository = match v.pointer("/source/tap").and_then(Value::as_str) {
            Some(tap) => Repository::Known(tap.to_owned()),
            None => Repository::Foreign,
        };
        p.installed_at = v.get("time").and_then(Value::as_i64);
        let deps = v.get("runtime_dependencies").and_then(Value::as_array);
        let deps = deps.into_iter().flatten();
        p.dependencies = deps.filter_map(|d| string(d, "full_name")).collect();
        let formula = fs::read_to_string(dir.join(".brew").join(format!("{name}.rb")));
        let formula = formula.unwrap_or_default();
        p.description = field(&formula, "desc");
        p.homepage = field(&formula, "homepage");
        p.licenses = field(&formula, "license").into_iter().collect();
        Some(p)
    }

    fn json(&self, args: &[&str]) -> Result<Value, String> {
        let out = self.tool.output(args, ENV).map_err(|e| e.to_string())?;
        match serde_json::from_slice(&out.stdout) {
            Ok(v) => Ok(v),
            Err(_) => crate::command::text(Ok(out), false).map(|_| Value::Null),
        }
    }

    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        match geteuid().is_root() {
            true => Err(PlanError::NotAsRoot),
            false => Ok(words(&[&self.tool.path], args)),
        }
    }
}

impl Source for Brew {
    fn id(&self) -> &'static str {
        "brew"
    }

    fn source(&self) -> &'static str {
        CORE
    }

    fn open(&self) -> bool {
        false
    }

    /// `name`, or `owner/tap/name`.
    fn valid(&self, name: &str) -> bool {
        let parts: Vec<&str> = name.split('/').collect();
        [1, 3].contains(&parts.len()) && parts.iter().all(|p| plain_name(p, "-_.+@"))
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let cellar = self.prefix.join("Cellar");
        let mut o = Ownership::default();
        let mut known: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for (file, inner) in inside(wanted, &cellar) {
            // `name/version/bin/command`
            let dir: PathBuf = inner.components().take(2).collect();
            let i = match known.get(&dir) {
                Some(i) => *i,
                None => {
                    let read = head(&inner).and_then(|n| self.read(&cellar.join(&dir), &n));
                    let Some(p) = read else { continue };
                    o.packages.push(p);
                    known.insert(dir, o.packages.len() - 1);
                    o.packages.len() - 1
                }
            };
            o.files.insert(file.clone(), i);
        }
        o
    }

    fn installed(&self) -> Result<BTreeMap<String, Installed>, String> {
        let all = fs::read_dir(self.prefix.join("Cellar"))
            .into_iter()
            .flatten()
            .flatten();
        let names = all.filter_map(|e| e.file_name().into_string().ok());
        let all = names.filter_map(|name| {
            let p = self.read(&self.current(&name)?, &name)?;
            let installed = Installed {
                version: p.version?,
                foreign: p.repository == Repository::Foreign,
                pinned: self.prefix.join("var/homebrew/pinned").join(&name).exists(),
            };
            Some((name, installed))
        });
        Ok(all.collect())
    }

    fn search(&self, terms: &[String]) -> Result<Vec<Found>, String> {
        let first = terms.first().map(String::as_str).unwrap_or_default();
        // Between slashes, it would be a regular expression.
        if !self.valid(first) {
            return Ok(Vec::new());
        }
        let out = self.tool.output(&["search", "--formula", "--", first], ENV);
        let out = out.map_err(|e| e.to_string())?;
        // Finding nothing is a failure for brew.
        let names = String::from_utf8_lossy(&out.stdout).into_owned();
        let names = names.split_whitespace().filter(|n| self.valid(n));
        let names: Vec<String> = names.take(30).map(str::to_owned).collect();
        let mut found = self.named(&names)?;
        found.retain(|f| {
            let text = format!("{} {}", f.name, f.description).to_lowercase();
            terms.iter().all(|t| text.contains(&t.to_lowercase()))
        });
        Ok(found)
    }

    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["info", "--json=v2", "--formula", "--"];
        args.extend(names.iter().map(String::as_str));
        let answer = match self.json(&args) {
            // One unknown name is enough to get no answer about the others.
            Err(_) if names.len() > 1 => {
                let each = names.iter().map(|n| self.named(std::slice::from_ref(n)));
                return Ok(each.filter_map(Result::ok).flatten().collect());
            }
            Err(e) if e.contains("No available formula") => return Ok(Vec::new()),
            answer => answer?,
        };
        let all = parse_info(&answer).into_iter();
        let found = all.map(|(name, version, tap, description)| Found {
            repository: tap,
            ..self.found(&name, &version, &description)
        });
        Ok(found.collect())
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let newer = parse_outdated(&self.json(&["outdated", "--json=v2", "--formula"])?);
        let all = installed.iter().map(|(name, i)| {
            let version = newer.get(name).unwrap_or(&i.version);
            (name.clone(), version.clone())
        });
        Ok((all.collect(), None))
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        self.command(&["install", "--formula", "--", &found.name])
    }

    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        let mut args = vec!["upgrade", "--formula"];
        args.extend(name.into_iter().flat_map(|n| ["--", n]));
        self.command(&args)
    }

    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        let brew = self.command(&["uninstall", "--formula", "--", name])?;
        // Otherwise brew also removes dependencies, and no option says no.
        let env = system_program("env").ok_or_else(|| PlanError::MissingTool("env".into()))?;
        let mut command = words(&[env], &["HOMEBREW_NO_AUTOREMOVE=1"]);
        command.extend(brew);
        Ok(command)
    }

    /// Read from the receipts, which list everything a formula needs. `brew`
    /// itself can miss some when a formula changed since.
    fn needed_by(&self, name: &str) -> Vec<String> {
        let all = self.installed().unwrap_or_default();
        let others = all.into_keys().filter(|n| n != name);
        let users = others.filter(|n| {
            let p = self.current(n).and_then(|d| self.read(&d, n));
            p.is_some_and(|p| p.dependencies.iter().any(|d| short(d) == name))
        });
        users.collect()
    }

    fn installed_name<'a>(&self, name: &'a str) -> &'a str {
        short(name)
    }

    fn along(&self, command: &[String], name: &str) -> Vec<PackageChange> {
        let mut args: Vec<&str> = command[1..].iter().map(String::as_str).collect();
        args.insert(1, "--dry-run");
        let out = self.tool.text(&args, ENV).unwrap_or_default();
        let others = parse_dry_run(&out);
        let others = others.into_iter().filter(|n| short(n) != short(name));
        let change = |name: String| PackageChange {
            from: self.current(short(&name)).and_then(|d| {
                let version = d.file_name()?.to_str()?;
                Some(version.to_owned())
            }),
            name,
            repository: None,
            to: Some(String::new()),
        };
        others.map(change).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cellar() {
        let tmp = tempfile::tempdir().unwrap();
        let prefix = tmp.path().canonicalize().unwrap();
        let dir = prefix.join("Cellar/lazygit/0.50.0");
        fs::create_dir_all(dir.join(".brew")).unwrap();
        fs::write(
            dir.join("INSTALL_RECEIPT.json"),
            r#"{"time":1700000000,"source":{"tap":"homebrew/core","versions":{"stable":"0.50.0"}},
                "runtime_dependencies":[{"full_name":"git","version":"2"}]}"#,
        )
        .unwrap();
        fs::write(
            dir.join(".brew/lazygit.rb"),
            "class Lazygit < Formula\n  desc \"Simple \\\"terminal\\\" UI\"\n  homepage \"https://x.org\"\n  license \"MIT\"\nend\n",
        )
        .unwrap();
        fs::create_dir(prefix.join("opt")).unwrap();
        std::os::unix::fs::symlink(&dir, prefix.join("opt/lazygit")).unwrap();
        let b = Brew {
            tool: Tool {
                path: "/none".into(),
            },
            prefix,
        };
        let exe = dir.join("bin/lazygit");
        let o = b.owners(&[exe.clone()].into());
        let p = &o.packages[o.files[&exe]];
        assert_eq!(p.version.as_deref(), Some("0.50.0"));
        assert_eq!(p.description.as_deref(), Some("Simple \"terminal\" UI"));
        assert_eq!(
            (&p.dependencies[..], p.installed_at),
            (&["git".to_owned()][..], Some(1_700_000_000))
        );
        assert_eq!(b.installed().unwrap()["lazygit"].version, "0.50.0");
        assert!(b.valid("python@3.13") && b.valid("me/tap/x"));
        assert!(!b.valid("/re/") && !b.valid("a/b") && !b.valid("--x"));
    }

    #[test]
    fn answers() {
        let v = serde_json::json!({"formulae": [
            {"name": "btop", "full_name": "btop", "tap": "homebrew/core", "desc": "D", "versions": {"stable": "1.4.8"}},
            {"name": "x", "full_name": "me/t/x", "tap": "me/t", "versions": {"stable": "2"}},
        ]});
        let all = parse_info(&v);
        assert_eq!(
            all[0],
            ("btop".into(), "1.4.8".into(), CORE.into(), "D".into())
        );
        assert_eq!(all[1].0, "me/t/x");
        let v = serde_json::json!({"formulae": [{"name": "me/t/x", "installed_versions": ["1"], "current_version": "2"}], "casks": []});
        assert_eq!(parse_outdated(&v)["x"], "2");
        let out = "==> Would install 1 formula:\nlazygit\n==> Would install 2 dependencies for lazygit:\ngit pcre2\n==> Caveats\nnothing here\n";
        assert_eq!(parse_dry_run(out), ["lazygit", "git", "pcre2"]);
        let out = "==> Would upgrade 1 outdated package:\nme/t/x 1.0 -> 2.0\n==> Would install 1 dependency for x:\nme/t/y 1.0\n";
        assert_eq!(parse_dry_run(out), ["me/t/x", "me/t/y"]);
    }
}
