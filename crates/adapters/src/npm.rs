//! npm: packages installed globally.

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use rustix::fs::{Access, access};
use serde_json::Value;
use tuiverse_core::{
    adapter::{Found, Ownership, PlanError},
    model::Package,
};

use crate::{
    command::{Tool, text, words},
    source::{Installed, Latest, Source, plain_name},
};

pub struct Npm {
    pub tool: Option<Tool>,
}

/// Quiet, and nothing sent but the question itself.
const ENV: &[(&str, &str)] = &[
    ("npm_config_update_notifier", "false"),
    ("npm_config_audit", "false"),
    ("npm_config_fund", "false"),
    // Without a network, answers in seconds rather than minutes.
    ("npm_config_fetch_retries", "0"),
];

fn string(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

/// Directory of the package that holds `file`, and its name. Any prefix will do,
/// such as those of nvm; packages inside packages are not programs of their own.
fn split(file: &Path) -> Option<(PathBuf, String)> {
    let text = file.to_str()?;
    let at = text.find("/lib/node_modules/")? + "/lib/node_modules/".len();
    let mut parts = text[at..].split('/');
    let first = parts.next()?;
    let name = match first.starts_with('@') {
        true => format!("{first}/{}", parts.next()?),
        false => first.to_owned(),
    };
    parts.next()?;
    Some((PathBuf::from(&text[..at]).join(&name), name))
}

/// Packages there come with the system, whose own manager updates them.
fn of_system(root: &Path) -> bool {
    let existing = root.ancestors().find(|d| d.is_dir()).unwrap_or(root);
    root.starts_with("/usr/lib") || access(existing, Access::WRITE_OK).is_err()
}

impl Npm {
    fn read(&self, dir: &Path, name: &str) -> Option<Package> {
        let v: Value = serde_json::from_slice(&fs::read(dir.join("package.json")).ok()?).ok()?;
        let mut p = self.package(name);
        p.version = string(&v, "version");
        p.description = string(&v, "description");
        p.homepage = string(&v, "homepage");
        p.licenses = string(&v, "license").into_iter().collect();
        let deps = v.get("dependencies").and_then(Value::as_object);
        p.dependencies = deps
            .map(|d| d.keys().cloned().collect())
            .unwrap_or_default();
        Some(p)
    }

    fn tool(&self) -> Result<&Tool, String> {
        self.tool.as_ref().ok_or_else(|| "npm not found".into())
    }

    /// Where this npm installs.
    fn root(&self) -> Result<PathBuf, String> {
        let out = self.tool()?.text(&["root", "--global"], ENV)?;
        Ok(PathBuf::from(out.trim()))
    }

    /// Never as root: the packages of a system belong to its own manager.
    fn command(&self, args: &[&str]) -> Result<Vec<String>, PlanError> {
        let tool = self.tool.as_ref();
        let tool = tool.ok_or_else(|| PlanError::MissingTool("npm".into()))?;
        let root = self.root().map_err(PlanError::Refused)?;
        if of_system(&root) {
            return Err(PlanError::NotWritable(root));
        }
        Ok(words(&[&tool.path], args))
    }

    fn json(&self, args: &[&str]) -> Result<Value, String> {
        let out = self.tool()?.output(args, ENV);
        let out = out.map_err(|e| e.to_string())?;
        let v: Option<Value> = serde_json::from_slice(&out.stdout).ok();
        // Some answers come with a failure code: `outdated`, a missing name.
        match v {
            Some(v) if v.get("error").is_none() => Ok(v),
            Some(v) if v.pointer("/error/code").is_some_and(|c| c == "E404") => Ok(Value::Null),
            Some(v) => {
                let summary = v.pointer("/error/summary").and_then(Value::as_str);
                Err(summary.unwrap_or("npm: error").to_owned())
            }
            None => text(Ok(out), true).map(|_| Value::Null),
        }
    }
}

impl Source for Npm {
    fn id(&self) -> &'static str {
        "npm"
    }

    fn source(&self) -> &'static str {
        "npmjs"
    }

    /// Anything else would be a directory, an address or a repository.
    fn valid(&self, name: &str) -> bool {
        match name.strip_prefix('@') {
            Some(rest) => rest
                .split_once('/')
                .is_some_and(|(a, b)| plain_name(a, "-_.~") && plain_name(b, "-_.~")),
            None => plain_name(name, "-_.~"),
        }
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let mut o = Ownership::default();
        let mut known: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for file in wanted {
            let Some((dir, name)) = split(file) else {
                continue;
            };
            let i = match known.get(&dir) {
                Some(i) => *i,
                None => {
                    let Some(p) = self.read(&dir, &name) else {
                        continue;
                    };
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
        if self.tool.is_none() {
            return Ok(BTreeMap::new());
        }
        let root = self.root()?;
        if of_system(&root) {
            return Ok(BTreeMap::new());
        }
        let list = |dir: &Path| -> Vec<String> {
            let all = fs::read_dir(dir).into_iter().flatten().flatten();
            all.filter_map(|e| e.file_name().into_string().ok())
                .collect()
        };
        let mut names = Vec::new();
        for n in list(&root) {
            match n.starts_with('@') {
                true => names.extend(list(&root.join(&n)).iter().map(|m| format!("{n}/{m}"))),
                false => names.push(n),
            }
        }
        let all = names.into_iter().filter_map(|name| {
            let dir = root.join(&name);
            let installed = Installed {
                version: self.read(&dir, &name)?.version?,
                // `npm link`: a directory of the user.
                foreign: dir.is_symlink(),
                pinned: false,
            };
            Some((name, installed))
        });
        Ok(all.collect())
    }

    fn search(&self, terms: &[String]) -> Result<Vec<Found>, String> {
        let mut args = vec!["search", "--json", "--searchlimit", "20", "--"];
        args.extend(terms.iter().map(String::as_str));
        let v = self.json(&args)?;
        let all = v.as_array().into_iter().flatten().filter_map(|p| {
            let description = string(p, "description").unwrap_or_default();
            Some(self.found(&string(p, "name")?, &string(p, "version")?, &description))
        });
        Ok(all.collect())
    }

    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        let mut out = Vec::new();
        for n in names {
            let fields = ["name", "version", "description"];
            let v = self.json(&[&["view", "--json", "--", n], &fields[..]].concat())?;
            // An object, or a list of one since npm 11.
            let v = v.get(0).unwrap_or(&v);
            if let Some(version) = string(v, "version") {
                let description = string(v, "description").unwrap_or_default();
                out.push(self.found(n, &version, &description));
            }
        }
        Ok(out)
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let v = self.json(&["outdated", "--global", "--json"])?;
        // The whole list was compared: what is absent is up to date.
        let all = installed.iter().map(|(name, i)| {
            let newer = v.get(name).and_then(|o| string(o, "latest"));
            (name.clone(), newer.unwrap_or_else(|| i.version.clone()))
        });
        Ok((all.collect(), None))
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        self.command(&["install", "--global", "--", &found.name])
    }

    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        let name = name.ok_or(PlanError::OneByOne)?;
        self.command(&["install", "--global", "--", &format!("{name}@latest")])
    }

    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        self.command(&["uninstall", "--global", "--", name])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let npm = Npm { tool: None };
        for (name, inner) in [("cowsay", "cli.js"), ("@me/tool", "bin/x.js")] {
            let dir = root.join("nvm/v22/lib/node_modules").join(name);
            let file = dir.join(inner);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("package.json"),
                r#"{"version":"1.5.0","license":"MIT","description":"d","dependencies":{"blessed":"1"}}"#,
            )
            .unwrap();
            let o = npm.owners(&[file.clone(), "/usr/bin/node".into()].into());
            let p = &o.packages[o.files[&file]];
            assert_eq!(
                (p.name.as_str(), p.version.as_deref()),
                (name, Some("1.5.0"))
            );
            assert_eq!(p.dependencies, ["blessed"]);
        }
    }

    #[test]
    fn only_names_of_the_registry() {
        let npm = Npm { tool: None };
        for ok in ["cowsay", "@me/tool", "left-pad.js"] {
            assert!(npm.valid(ok), "{ok}");
        }
        for bad in [
            "",
            "-g",
            "./x",
            "me/tool",
            "x@1",
            "git+https://x",
            "@me",
            "@me/../x",
            "x y",
        ] {
            assert!(!npm.valid(bad), "{bad}");
        }
    }
}
