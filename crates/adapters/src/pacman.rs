//! Pacman, for Arch Linux and derivatives.
//!
//! Installed packages are read from the local database, a documented set of text
//! files; repositories come from `pacman -Sl`, which copes with any compression.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use tuiverse_core::{
    adapter::{AdapterError, AdapterWarning, Ownership, PackageManager},
    model::{ManagerId, Package, Repository},
};

use crate::command::{output, system_program};

const DEFAULT_DB: &str = "/var/lib/pacman";

pub struct Pacman {
    program: PathBuf,
    db: PathBuf,
}

impl Pacman {
    pub fn detect() -> Option<Self> {
        let program = system_program("pacman")?;
        let db = system_program("pacman-conf")
            .and_then(|p| output(&p, &["DBPath"]).ok())
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| PathBuf::from(s.trim()))
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| DEFAULT_DB.into());
        Some(Self { program, db })
    }
}

impl PackageManager for Pacman {
    fn id(&self) -> ManagerId {
        ManagerId("pacman".into())
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError> {
        let mut o = read_local(&self.db.join("local"), wanted, &self.id())?;
        match output(&self.program, &["-Sl"]) {
            Ok(out) => {
                let repos = SyncList::parse(
                    &String::from_utf8_lossy(&out.stdout),
                    &String::from_utf8_lossy(&out.stderr),
                );
                for p in &mut o.packages {
                    if p.repository == Repository::Unknown {
                        p.repository = repos.origin(&p.name);
                    }
                }
                if !repos.missing.is_empty() {
                    o.warnings
                        .push(AdapterWarning::MissingRepositoryDatabases(repos.missing));
                }
            }
            Err(e) => o
                .warnings
                .push(AdapterWarning::RepositoriesUnavailable(e.to_string())),
        }
        Ok(o)
    }
}

fn read_local(
    dir: &Path,
    wanted: &HashSet<PathBuf>,
    manager: &ManagerId,
) -> Result<Ownership, AdapterError> {
    let error = |e| AdapterError::Io(dir.to_owned(), e);
    // The database stores paths without the leading slash.
    let wanted: HashSet<&str> = wanted
        .iter()
        .filter_map(|p| p.to_str()?.strip_prefix('/'))
        .collect();
    let mut o = Ownership::default();
    for entry in fs::read_dir(dir).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if !path.is_dir() {
            continue;
        }
        match read_package(&path, &wanted, manager) {
            Ok(Some((package, files))) => {
                let i = o.packages.len();
                o.packages.push(package);
                o.files.extend(files.into_iter().map(|f| (f, i)));
            }
            Ok(None) => {}
            Err(_) => o.warnings.push(AdapterWarning::UnreadableEntry(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
            )),
        }
    }
    Ok(o)
}

/// `None` when the package owns none of the wanted files.
fn read_package(
    dir: &Path,
    wanted: &HashSet<&str>,
    manager: &ManagerId,
) -> io::Result<Option<(Package, Vec<PathBuf>)>> {
    let files = read_lossy(&dir.join("files"))?;
    let owned: Vec<PathBuf> = section(&files, "%FILES%")
        .filter(|f| wanted.contains(f))
        .map(|f| Path::new("/").join(f))
        .collect();
    if owned.is_empty() {
        return Ok(None);
    }
    let desc = read_lossy(&dir.join("desc"))?;
    let one = |key| {
        section(&desc, key)
            .next()
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let names = |key| {
        section(&desc, key)
            .map(|d| bare_name(d).to_owned())
            .collect()
    };
    let name = one("%NAME%").ok_or(io::ErrorKind::InvalidData)?;
    let package = Package {
        manager: manager.clone(),
        name,
        version: one("%VERSION%"),
        // Written by the pacman of CachyOS; elsewhere, `pacman -Sl` has to tell.
        repository: one("%INSTALLED_DB%").map_or(Repository::Unknown, Repository::Known),
        description: one("%DESC%"),
        homepage: one("%URL%"),
        architecture: one("%ARCH%"),
        licenses: section(&desc, "%LICENSE%").map(str::to_owned).collect(),
        dependencies: names("%DEPENDS%"),
        provides: names("%PROVIDES%"),
        installed_size: one("%SIZE%").and_then(|v| v.parse().ok()),
        installed_at: one("%INSTALLDATE%").and_then(|v| v.parse().ok()),
    };
    Ok(Some((package, owned)))
}

fn read_lossy(path: &Path) -> io::Result<String> {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Lines between a `%KEY%` header and the next blank line.
fn section<'a>(text: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .skip_while(move |l| *l != key)
        .skip(1)
        .take_while(|l| !l.is_empty())
}

/// `glibc>=2.38` becomes `glibc`.
fn bare_name(dep: &str) -> &str {
    dep.split(['<', '>', '=']).next().unwrap_or(dep)
}

#[derive(Debug, Default)]
struct SyncList {
    /// Package to repositories, with whether the installed version is that one.
    repos: HashMap<String, Vec<(String, bool)>>,
    missing: Vec<String>,
}

impl SyncList {
    /// Lines look like `extra htop 3.4.1-1 [installed]` or `[installed: 3.4.0-1]`.
    fn parse(stdout: &str, stderr: &str) -> Self {
        let mut list = Self::default();
        for line in stdout.lines() {
            let mut words = line.splitn(4, ' ');
            if let (Some(repo), Some(name), Some(_)) = (words.next(), words.next(), words.next()) {
                let same = words.next() == Some("[installed]");
                let repos = list.repos.entry(name.to_owned()).or_default();
                repos.push((repo.to_owned(), same));
            }
        }
        list.missing = stderr
            .lines()
            .filter_map(|l| {
                l.split_once("database file for '")?
                    .1
                    .split_once("' does not exist")
            })
            .map(|(repo, _)| repo.to_owned())
            .collect();
        list
    }

    /// Several repositories may carry the same name (CachyOS rebuilds Arch
    /// packages): without a single candidate, the answer is "unknown".
    fn origin(&self, name: &str) -> Repository {
        let Some(repos) = self.repos.get(name) else {
            return match self.missing.is_empty() && !self.repos.is_empty() {
                true => Repository::Foreign,
                false => Repository::Unknown,
            };
        };
        let same: Vec<_> = repos.iter().filter(|(_, same)| *same).collect();
        match (same.as_slice(), repos.as_slice()) {
            ([(repo, _)], _) => Repository::Known(repo.clone()),
            // Installed in another version: only certain if no other repository can have it.
            ([], [(repo, _)]) if self.missing.is_empty() => Repository::Known(repo.clone()),
            _ => Repository::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(root: &Path, dir: &str, desc: &str, files: &str) {
        let d = root.join(dir);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("desc"), desc).unwrap();
        fs::write(d.join("files"), files).unwrap();
    }

    #[test]
    fn package_and_command_names_are_not_confused() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("ALPM_DB_VERSION"), "9\n").unwrap();
        package(
            t.path(),
            "bottom-0.11-1",
            "%NAME%\nbottom\n\n%VERSION%\n0.11-1\n\n%SIZE%\n42\n\n%INSTALLED_DB%\ncachyos\n\n%DEPENDS%\nglibc>=2.38\ngcc-libs\n\n%LICENSE%\nMIT\n\n",
            "%FILES%\nusr/\nusr/bin/\nusr/bin/btm\n\n%BACKUP%\nusr/bin/evil\tabc\n",
        );
        package(
            t.path(),
            "btm-1-1",
            "%NAME%\nbtm\n\n",
            "%FILES%\nusr/share/btm\n\n",
        );
        package(t.path(), "empty-1-1", "", "%FILES%\nusr/bin/evil\n\n");

        let wanted = ["/usr/bin/btm", "/usr/bin/evil", "/usr/bin/none"].map(PathBuf::from);
        let o = read_local(t.path(), &wanted.into(), &ManagerId("pacman".into())).unwrap();
        assert_eq!(o.packages.len(), 1);
        let p = &o.packages[o.files[Path::new("/usr/bin/btm")]];
        assert_eq!(
            (p.name.as_str(), p.version.as_deref()),
            ("bottom", Some("0.11-1"))
        );
        assert_eq!(p.dependencies, ["glibc", "gcc-libs"]);
        assert_eq!(p.installed_size, Some(42));
        assert_eq!(p.homepage, None);
        assert_eq!(p.repository, Repository::Known("cachyos".into()));
        // A nameless entry is reported instead of being invented.
        assert_eq!(
            o.warnings,
            [AdapterWarning::UnreadableEntry("empty-1-1".into())]
        );
    }

    #[test]
    fn origin_is_never_guessed() {
        let out = "cachyos-extra-v3 nvim 1-1.1 [installed]\nextra nvim 1-1 [installed: 1-1.1]\nextra htop 2-1 [installed: 1-1]\na dup 1 [installed]\nb dup 1 [installed]\n";
        let l = SyncList::parse(out, "");
        assert_eq!(
            l.origin("nvim"),
            Repository::Known("cachyos-extra-v3".into())
        );
        assert_eq!(l.origin("htop"), Repository::Known("extra".into()));
        assert_eq!(l.origin("dup"), Repository::Unknown);
        assert_eq!(l.origin("yay"), Repository::Foreign);

        let l = SyncList::parse(
            out,
            "warning: database file for 'core' does not exist (use '-Sy' to download)\n",
        );
        assert_eq!(l.missing, ["core"]);
        assert_eq!(l.origin("yay"), Repository::Unknown);
        assert_eq!(l.origin("htop"), Repository::Unknown);

        // No repository data at all: everything would otherwise look foreign.
        assert_eq!(SyncList::parse("", "").origin("bash"), Repository::Unknown);
    }
}
