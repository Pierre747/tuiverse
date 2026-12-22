//! Lists executables from the `PATH` and a few well-known directories.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::model::Executable;

/// Looked at even when missing from the `PATH`; relative ones are under `$HOME`.
const WELL_KNOWN: &[&str] = &[
    "/usr/local/bin",
    "/usr/bin",
    ".local/bin",
    ".cargo/bin",
    ".npm-global/bin",
    "go/bin",
    "/var/lib/flatpak/exports/bin",
    ".local/share/flatpak/exports/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "/opt/homebrew/bin",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchDir {
    /// Canonical, so that `/bin` and `/usr/bin` are not counted twice.
    pub path: PathBuf,
    pub in_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathIssue {
    /// Depends on the current directory: ignored, as it would make results random.
    Relative(PathBuf),
    Missing(PathBuf),
    Unreadable(PathBuf),
    WorldWritable(PathBuf),
}

pub fn search_dirs(
    path_var: Option<&OsStr>,
    home: Option<&Path>,
    extra: &[PathBuf],
    standard: bool,
) -> (Vec<SearchDir>, Vec<PathIssue>) {
    let mut dirs: Vec<SearchDir> = Vec::new();
    let mut issues = Vec::new();
    let mut seen = HashSet::new();
    let from_path = path_var.map(std::env::split_paths).into_iter().flatten();
    let known =
        WELL_KNOWN
            .iter()
            .filter(|_| standard)
            .filter_map(|d| match Path::new(d).is_absolute() {
                true => Some(PathBuf::from(d)),
                false => home.map(|h| h.join(d)),
            });
    let all = from_path
        .map(|p| (p, true, true))
        .chain(extra.iter().map(|p| (p.clone(), false, true)))
        .chain(known.map(|p| (p, false, false)));

    for (dir, in_path, report) in all {
        if !dir.is_absolute() {
            issues.push(PathIssue::Relative(dir));
            continue;
        }
        let real = match fs::canonicalize(&dir) {
            Ok(real) => real,
            Err(e) => {
                if report {
                    issues.push(match e.kind() {
                        io::ErrorKind::NotFound => PathIssue::Missing(dir),
                        _ => PathIssue::Unreadable(dir),
                    });
                }
                continue;
            }
        };
        if !seen.insert(real.clone()) {
            continue;
        }
        let mode = fs::metadata(&real).map_or(0, |m| m.permissions().mode());
        if mode & 0o002 != 0 {
            issues.push(PathIssue::WorldWritable(real.clone()));
        }
        dirs.push(SearchDir {
            path: real,
            in_path,
        });
    }
    (dirs, issues)
}

/// Executable regular files of `dirs`, in lookup order.
pub fn executables(dirs: &[SearchDir]) -> Vec<Executable> {
    let mut found = Vec::new();
    let mut first_in_path: HashMap<String, PathBuf> = HashMap::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir.path) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let Some(exe) = inspect(path, dir.in_path) else {
                continue;
            };
            let shadowed_by = first_in_path.get(&exe.command).cloned();
            if dir.in_path && shadowed_by.is_none() {
                first_in_path.insert(exe.command.clone(), exe.path.clone());
            }
            found.push(Executable { shadowed_by, ..exe });
        }
    }
    found
}

/// Describes `path` if it is an executable regular file, following links.
pub fn inspect(path: PathBuf, in_path: bool) -> Option<Executable> {
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return None;
    }
    Some(Executable {
        command: path.file_name()?.to_str()?.to_owned(),
        canonical: fs::canonicalize(&path).ok()?,
        path,
        in_path,
        shadowed_by: None,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn exe(p: &Path) {
        fs::write(p, "#!/bin/sh\n").unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn deduplicates_linked_dirs_and_reports_shadowing() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        symlink(&a, root.join("a-link")).unwrap();
        exe(&a.join("tool"));
        exe(&b.join("tool"));
        fs::write(b.join("data"), "x").unwrap();
        symlink("/nonexistent", b.join("broken")).unwrap();

        let path = std::env::join_paths([
            &a,
            &root.join("a-link"),
            Path::new("rel"),
            &b,
            &root.join("none"),
        ])
        .unwrap();
        let (dirs, issues) = search_dirs(Some(&path), None, &[], false);
        assert!(issues.contains(&PathIssue::Relative("rel".into())));
        assert!(issues.contains(&PathIssue::Missing(root.join("none"))));

        let found = executables(&dirs);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].shadowed_by, None);
        assert_eq!(found[1].shadowed_by, Some(a.join("tool")));
    }
}
