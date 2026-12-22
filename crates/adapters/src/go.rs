//! Go: programs built with `go install`. No list exists: each binary says which
//! module it comes from, and `go version -m` reads it without running it.

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::PathBuf,
};

use tuiverse_core::{
    adapter::{Found, Ownership, PlanError},
    model::Repository,
};

use crate::{
    command::{Tool, system_program, words},
    source::{Installed, Latest, Source, plain_name},
};

pub struct Go {
    pub tool: Tool,
}

/// Never fetches another version of Go only to read.
const ENV: &[(&str, &str)] = &[("GOTOOLCHAIN", "local"), ("GOFLAGS", "")];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Binary {
    file: PathBuf,
    /// What `go install` takes.
    package: String,
    module: String,
    version: String,
}

pub(crate) fn parse(out: &str) -> Vec<Binary> {
    let mut all: Vec<Binary> = Vec::new();
    for line in out.lines() {
        let Some(info) = line.strip_prefix('\t') else {
            // `/path/to/file: go1.27.5`
            if let Some((file, _)) = line.rsplit_once(": ") {
                all.push(Binary {
                    file: file.into(),
                    package: String::new(),
                    module: String::new(),
                    version: String::new(),
                });
            }
            continue;
        };
        let Some(b) = all.last_mut() else { continue };
        let mut parts = info.split('\t');
        match (parts.next(), parts.next(), parts.next()) {
            (Some("path"), Some(p), _) => b.package = p.to_owned(),
            (Some("mod"), Some(m), Some(v)) => {
                (b.module, b.version) = (m.to_owned(), v.to_owned());
            }
            _ => {}
        }
    }
    all.retain(|b| !b.package.is_empty());
    all
}

/// Built from a directory, or from a commit without a published version.
fn local(version: &str) -> bool {
    !version.starts_with('v') || version.contains("+dirty")
}

impl Go {
    fn bin(&self) -> Result<PathBuf, String> {
        let out = self.tool.text(&["env", "GOBIN", "GOPATH"], ENV)?;
        let mut lines = out.lines();
        let (bin, path) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
        let first = path.split(':').next().unwrap_or("");
        Ok(match bin {
            "" => PathBuf::from(first).join("bin"),
            bin => bin.into(),
        })
    }

    fn read(&self, files: &[PathBuf]) -> Result<Vec<Binary>, String> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let files: Vec<&str> = files.iter().filter_map(|f| f.to_str()).collect();
        // Fails as soon as one file is not from Go, but reads the others.
        let out = self
            .tool
            .output(&[&["version", "-m"], &files[..]].concat(), ENV);
        let out = out.map_err(|e| e.to_string())?;
        Ok(parse(&String::from_utf8_lossy(&out.stdout)))
    }

    fn all(&self) -> Result<Vec<Binary>, String> {
        let entries = fs::read_dir(self.bin()?).into_iter().flatten().flatten();
        let files: Vec<PathBuf> = entries.map(|e| e.path()).filter(|p| p.is_file()).collect();
        self.read(&files)
    }

    /// Version of the module that holds this package.
    fn ask(&self, package: &str) -> Result<String, String> {
        let mut error = None;
        for module in std::path::Path::new(package).ancestors() {
            let module = module.to_str().filter(|m| m.contains('/'));
            let Some(module) = module else { break };
            let query = format!("{module}@latest");
            let args = ["list", "-m", "-f", "{{.Version}}", "--", &query];
            match self.tool.text(&args, ENV) {
                Ok(v) => return Ok(v.trim().to_owned()),
                Err(e) => error = error.or(Some(e)),
            }
        }
        Err(error.unwrap_or_else(|| format!("{package}: not found")))
    }
}

impl Source for Go {
    fn id(&self) -> &'static str {
        "go"
    }

    fn source(&self) -> &'static str {
        "go modules"
    }

    /// `example.org/path/to/program`
    fn valid(&self, name: &str) -> bool {
        let mut parts = name.split('/');
        let host = parts.next().unwrap_or("");
        let mut rest = parts.peekable();
        host.contains('.')
            && plain_name(host, "-.")
            && rest.peek().is_some()
            && rest.all(|p| plain_name(p.trim_start_matches('~'), "-_."))
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Ownership {
        let mut o = Ownership::default();
        let Ok(bin) = self
            .bin()
            .and_then(|b| b.canonicalize().map_err(|e| e.to_string()))
        else {
            return o;
        };
        let files = wanted.iter().filter(|p| p.parent() == Some(&bin));
        let files: Vec<PathBuf> = files.cloned().collect();
        for b in self.read(&files).unwrap_or_default() {
            let mut p = self.package(&b.package);
            p.homepage = Some(format!("https://{}", b.module));
            if local(&b.version) {
                p.repository = Repository::Foreign;
            }
            p.version = b.version.starts_with('v').then_some(b.version);
            o.files.insert(b.file, o.packages.len());
            o.packages.push(p);
        }
        o
    }

    fn installed(&self) -> Result<BTreeMap<String, Installed>, String> {
        let all = self.all()?.into_iter().map(|b| {
            let installed = Installed {
                foreign: local(&b.version),
                version: b.version,
                pinned: false,
            };
            (b.package, installed)
        });
        Ok(all.collect())
    }

    /// Module proxies offer no search.
    fn search(&self, _: &[String]) -> Result<Vec<Found>, String> {
        Ok(Vec::new())
    }

    fn named(&self, names: &[String]) -> Result<Vec<Found>, String> {
        let ask = |n: &String| Some(self.found(n, &self.ask(n).ok()?, ""));
        Ok(names.iter().filter_map(ask).collect())
    }

    fn latest(&self, installed: &BTreeMap<String, Installed>) -> Result<Latest, String> {
        let mut out = Latest::default();
        for name in installed.keys() {
            match self.ask(name) {
                Ok(v) => _ = out.0.insert(name.clone(), v),
                Err(e) => out.1 = Some(e),
            }
        }
        Ok(out)
    }

    fn install(&self, found: &Found) -> Result<Vec<String>, PlanError> {
        self.upgrade(Some(&found.name))
    }

    fn upgrade(&self, name: Option<&str>) -> Result<Vec<String>, PlanError> {
        let name = name.ok_or(PlanError::OneByOne)?;
        let target = format!("{name}@latest");
        Ok(words(&[&self.tool.path], &["install", "--", &target]))
    }

    /// Go has no command for this: its only file is deleted.
    fn remove(&self, name: &str) -> Result<Vec<String>, PlanError> {
        let all = self.all().map_err(PlanError::Refused)?;
        let file = all.into_iter().find(|b| b.package == name).map(|b| b.file);
        let file = file.ok_or_else(|| PlanError::NotInstalled(name.to_owned()))?;
        let rm = system_program("rm").ok_or_else(|| PlanError::MissingTool("rm".into()))?;
        Ok(words(&[rm], &["--", &file.to_string_lossy()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binaries_say_where_they_come_from() {
        let out = "/home/a: b/go/bin/hey: go1.27.5-X:nodwarf5\n\tpath\tgithub.com/rakyll/hey/cmd/hey\n\tmod\tgithub.com/rakyll/hey\tv0.1.3\th1:Ox=\n\tdep\tgolang.org/x/text\tv0.3.0\th1:g=\n\tbuild\tGOOS=linux\n/go/bin/mine: go1.27.5\n\tpath\tcommand-line-arguments\n";
        let all = parse(out);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].file, PathBuf::from("/home/a: b/go/bin/hey"));
        assert_eq!(all[0].package, "github.com/rakyll/hey/cmd/hey");
        assert_eq!(
            (all[0].module.as_str(), all[0].version.as_str()),
            ("github.com/rakyll/hey", "v0.1.3")
        );
        assert!(local(&all[1].version) && !local("v1.2.3"));
        assert!(local("(devel)") && local("v1.2.3+dirty"));
    }

    #[test]
    fn names() {
        let go = Go {
            tool: Tool {
                path: "/u/go".into(),
            },
        };
        assert!(go.valid("github.com/jesseduffield/lazygit") && go.valid("git.sr.ht/~x/y"));
        for bad in [
            "", "lazygit", "./x/y", "/x.y/z", "-x.y/z", "a.b/../c", "a.b/c@v1", "a.b/", "a.b",
        ] {
            assert!(!go.valid(bad), "{bad}");
        }
        assert_eq!(
            go.upgrade(Some("a.b/c")).unwrap()[1..],
            ["install", "--", "a.b/c@latest"]
        );
    }
}
