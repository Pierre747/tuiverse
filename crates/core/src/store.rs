//! Files on disk, following the XDG base directory specification.

use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use rustix::fs::{FlockOperation, flock};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    binary::{ANALYZER_VERSION, Analysis},
    model::Interface,
};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub home: Option<PathBuf>,
    pub config: PathBuf,
    pub data: PathBuf,
    pub data_home: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn from_env() -> Option<Self> {
        Self::resolve(|k| env::var_os(k))
    }

    fn resolve(var: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        // The specification says relative values must be ignored.
        let absolute = |k: &str| var(k).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = absolute("HOME");
        let base =
            |k: &str, default: &str| absolute(k).or_else(|| home.as_ref().map(|h| h.join(default)));
        let data_home = base("XDG_DATA_HOME", ".local/share")?;
        Some(Self {
            config: base("XDG_CONFIG_HOME", ".config")?.join("tuiverse"),
            data: data_home.join("tuiverse"),
            data_home,
            cache: base("XDG_CACHE_HOME", ".cache")?.join("tuiverse"),
            home,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}: {1}")]
    Io(PathBuf, #[source] io::Error),
    #[error("{0}: {1}")]
    Syntax(PathBuf, String),
}

/// `config.toml`: written by the user, only read here.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// More directories to look for executables in.
    pub extra_paths: Vec<PathBuf>,
    /// `en` or `fr`; the locale decides when absent.
    pub language: Option<String>,
}

impl Config {
    pub fn load(dirs: &Dirs) -> Result<Self, StoreError> {
        read_toml(&dirs.config.join("config.toml"))
    }
}

/// `library.toml`: the user's own choices. The only file that cannot be rebuilt.
///
/// Unknown fields are an error, so that an older version never rewrites the
/// file without data it does not understand.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Library {
    /// Programs added by hand.
    pub programs: Vec<PathBuf>,
    /// Keyed by application id.
    pub apps: BTreeMap<String, AppChoices>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppChoices {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<Interface>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl Library {
    pub fn path(dirs: &Dirs) -> PathBuf {
        dirs.data.join("library.toml")
    }

    pub fn load(dirs: &Dirs) -> Result<Self, StoreError> {
        read_toml(&Self::path(dirs))
    }

    /// Reads, changes and writes under a lock, so that two instances cannot
    /// overwrite each other. A file that does not parse is left untouched.
    pub fn update(dirs: &Dirs, change: impl FnOnce(&mut Self)) -> Result<(), StoreError> {
        let path = Self::path(dirs);
        let io = |e| StoreError::Io(path.clone(), e);
        fs::create_dir_all(&dirs.data).map_err(io)?;
        let lock = File::create(dirs.data.join(".lock")).map_err(io)?;
        flock(&lock, FlockOperation::LockExclusive).map_err(|e| io(e.into()))?;
        let mut library: Self = read_toml(&path)?;
        change(&mut library);
        library.apps.retain(|_, c| *c != AppChoices::default());
        let text = toml::to_string_pretty(&library)
            .map_err(|e| StoreError::Syntax(path.clone(), e.to_string()))?;
        write_atomic(&path, text.as_bytes()).map_err(io)
    }
}

/// Results of static analysis, valid as long as the file does not change.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct AnalysisCache {
    version: u32,
    files: BTreeMap<PathBuf, (Stamp, Analysis)>,
}

/// The change time is what a file replaced with a forged date cannot hide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

impl Stamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        let m = fs::metadata(path)?;
        Ok(Self {
            dev: m.dev(),
            ino: m.ino(),
            size: m.size(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        })
    }
}

impl AnalysisCache {
    fn path(dirs: &Dirs) -> PathBuf {
        dirs.cache.join("binaries.json")
    }

    /// An absent, damaged or outdated cache is simply empty.
    pub fn load(dirs: &Dirs) -> Self {
        fs::read(Self::path(dirs))
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|c| c.version == ANALYZER_VERSION)
            .unwrap_or_default()
    }

    pub fn get(&self, path: &Path, stamp: &Stamp) -> Option<&Analysis> {
        self.files
            .get(path)
            .filter(|(s, _)| s == stamp)
            .map(|(_, a)| a)
    }

    pub fn from_files(files: BTreeMap<PathBuf, (Stamp, Analysis)>) -> Self {
        Self {
            version: ANALYZER_VERSION,
            files,
        }
    }

    pub fn save(&self, dirs: &Dirs) -> io::Result<()> {
        fs::create_dir_all(&dirs.cache)?;
        write_atomic(&Self::path(dirs), &serde_json::to_vec(self)?)
    }
}

fn read_toml<T: DeserializeOwned + Default>(path: &Path) -> Result<T, StoreError> {
    match fs::read_to_string(path) {
        Ok(text) => {
            toml::from_str(&text).map_err(|e| StoreError::Syntax(path.to_owned(), e.to_string()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(StoreError::Io(path.to_owned(), e)),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Keep a link to a dotfiles repository instead of replacing it.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let result = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, &target));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(root: &Path) -> Dirs {
        let root = root.to_owned();
        Dirs::resolve(|k| (k == "HOME").then(|| root.clone().into_os_string())).unwrap()
    }

    #[test]
    fn relative_xdg_values_are_ignored() {
        let d = Dirs::resolve(|k| match k {
            "HOME" => Some("/h".into()),
            "XDG_CACHE_HOME" => Some("rel".into()),
            "XDG_CONFIG_HOME" => Some("/c".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(d.cache, Path::new("/h/.cache/tuiverse"));
        assert_eq!(d.config, Path::new("/c/tuiverse"));
    }

    #[test]
    fn library_round_trip_and_cleanup() {
        let t = tempfile::tempdir().unwrap();
        let d = dirs(t.path());
        Library::update(&d, |l| {
            l.apps.entry("path:/a \"b\"".into()).or_default().hidden = true;
            l.apps.entry("noop".into()).or_default();
        })
        .unwrap();
        let l = Library::load(&d).unwrap();
        assert_eq!(l.apps.len(), 1);
        assert!(l.apps["path:/a \"b\""].hidden);
    }

    #[test]
    fn library_from_the_future_is_not_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let d = dirs(t.path());
        fs::create_dir_all(&d.data).unwrap();
        fs::write(Library::path(&d), "notes = 'precious'").unwrap();
        assert!(Library::update(&d, |_| ()).is_err());
        assert_eq!(
            fs::read_to_string(Library::path(&d)).unwrap(),
            "notes = 'precious'"
        );
    }

    #[test]
    fn damaged_cache_is_empty() {
        let t = tempfile::tempdir().unwrap();
        let d = dirs(t.path());
        fs::create_dir_all(&d.cache).unwrap();
        fs::write(d.cache.join("binaries.json"), "{oops").unwrap();
        assert!(AnalysisCache::load(&d).files.is_empty());
    }
}
