//! Files on disk, following the XDG base directory specification.

use std::{
    collections::{BTreeMap, BTreeSet},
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
    adapter::{Checked, UpdateCheck},
    binary::{ANALYZER_VERSION, Analysis},
    catalog::Catalog,
    model::{Application, Interface, ManagerId, Package},
};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub home: Option<PathBuf>,
    pub config: PathBuf,
    pub data: PathBuf,
    pub data_home: PathBuf,
    pub cache: PathBuf,
    pub state: PathBuf,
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
            state: base("XDG_STATE_HOME", ".local/state")?.join("tuiverse"),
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
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// More directories to look for executables in.
    pub extra_paths: Vec<PathBuf>,
    /// Also look in usual directories that are missing from the `PATH`.
    pub standard_paths: bool,
    /// No longer means anything: accepted so that older files still load.
    pub language: Option<String>,
    pub colors: Colors,
    /// Role to color, over those of `colors`: `accent = "#ff79c6"`.
    pub theme: BTreeMap<String, String>,
    pub icons: Icons,
    /// Moving colors and lists. By default, yes, except through SSH.
    pub animations: Option<bool>,
    /// Clicks and wheel. Selecting text then needs Shift in most terminals.
    pub mouse: bool,
    /// Command to key: `remove = "D"`.
    pub keys: BTreeMap<String, char>,
    pub aur_helper: AurHelper,
    /// Managers to leave alone, such as `npm`.
    pub disabled_managers: Vec<String>,
    /// Download the catalog once a day. Without it, the interface asks once.
    pub catalog_updates: Option<bool>,
}

/// Symbol of the category in lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Icons {
    #[default]
    None,
    /// Characters most fonts have.
    Unicode,
    /// Needs a font from <https://www.nerdfonts.com>.
    Nerd,
}

/// Which program answers for the AUR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AurHelper {
    /// Paru, else Yay.
    #[default]
    Auto,
    Paru,
    Yay,
    /// Leave the AUR alone.
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colors {
    /// Northern lights on a dark background, whatever the terminal uses.
    #[default]
    Dark,
    /// Same accents on the background of the terminal.
    Terminal,
    /// The same on a light background.
    Light,
    /// Bright on black, for low vision or a bad screen.
    Contrast,
    /// Monochrome.
    None,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            extra_paths: Vec::new(),
            standard_paths: true,
            language: None,
            colors: Colors::default(),
            theme: BTreeMap::new(),
            icons: Icons::default(),
            animations: None,
            mouse: true,
            keys: BTreeMap::new(),
            aur_helper: AurHelper::default(),
            disabled_managers: Vec::new(),
            catalog_updates: None,
        }
    }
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub collections: BTreeSet<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
}

/// A way to launch an application. Never written to logs or exports: variables
/// and arguments may hold secrets.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    /// As typed; quotes group words, nothing is expanded.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub args: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dir: String,
    /// `NAME=value`, separated by spaces.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub env: String,
}

impl AppChoices {
    /// Replaces the profile of the same name.
    pub fn save_profile(&mut self, profile: Profile) {
        match self.profiles.iter_mut().find(|p| p.name == profile.name) {
            Some(p) => *p = profile,
            None => self.profiles.push(profile),
        }
    }
}

/// Names of collections as typed: separated by commas.
pub fn collection_names(text: &str) -> BTreeSet<String> {
    text.split(',')
        .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|n| !n.is_empty())
        .collect()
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

/// The catalog downloaded by this version of the program. Another version has
/// its own: the catalog it contains may be newer.
pub struct Downloaded;

impl Downloaded {
    fn path(dirs: &Dirs) -> PathBuf {
        let name = concat!("catalog-", env!("CARGO_PKG_VERSION"), ".json");
        dirs.cache.join(name)
    }

    /// Absent or damaged, the one in the program is used.
    pub fn load(dirs: &Dirs) -> Option<Catalog> {
        let text = fs::read_to_string(Self::path(dirs)).ok()?;
        Catalog::published(&text).ok()
    }

    /// When it was downloaded, in seconds since the Unix epoch.
    pub fn saved_at(dirs: &Dirs) -> Option<i64> {
        fs::metadata(Self::path(dirs)).ok().map(|m| m.mtime())
    }

    pub fn save(dirs: &Dirs, catalog: &Catalog) -> io::Result<()> {
        fs::create_dir_all(&dirs.cache)?;
        let path = Self::path(dirs);
        write_atomic(&path, catalog.publish().as_bytes())?;
        for old in fs::read_dir(&dirs.cache)?.flatten() {
            let name = old.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("catalog-") && name.ends_with(".json") && old.path() != path {
                fs::remove_file(old.path())?;
            }
        }
        Ok(())
    }

    fn answer(dirs: &Dirs) -> PathBuf {
        dirs.state.join("catalog-updates")
    }

    /// Whether the user wants it every day, once asked.
    pub fn wanted(dirs: &Dirs) -> Option<bool> {
        match fs::read_to_string(Self::answer(dirs)).ok()?.trim() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        }
    }

    pub fn want(dirs: &Dirs, yes: bool) -> io::Result<()> {
        fs::create_dir_all(&dirs.state)?;
        write_atomic(&Self::answer(dirs), if yes { b"yes" } else { b"no" })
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

/// Last known inventory, shown while a new scan runs. Can be lost at any time.
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    version: u32,
    pub applications: Vec<Application>,
}

impl Snapshot {
    /// To be increased when [`Application`] changes in an incompatible way.
    const VERSION: u32 = 1;

    fn path(dirs: &Dirs) -> PathBuf {
        dirs.cache.join("inventory.json")
    }

    /// When the last scan was saved, in seconds since the Unix epoch.
    pub fn saved_at(dirs: &Dirs) -> Option<i64> {
        fs::metadata(Self::path(dirs)).ok().map(|m| m.mtime())
    }

    pub fn load(dirs: &Dirs) -> Option<Self> {
        let bytes = fs::read(Self::path(dirs)).ok()?;
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|s| s.version == Self::VERSION)
    }

    pub fn save(dirs: &Dirs, applications: &[Application]) -> io::Result<()> {
        fs::create_dir_all(&dirs.cache)?;
        let body = serde_json::json!({ "version": Self::VERSION, "applications": applications });
        let (path, bytes) = (Self::path(dirs), serde_json::to_vec(&body)?);
        // Most scans find nothing new: spare the disk.
        if fs::read(&path).is_ok_and(|old| old == bytes) {
            return Ok(());
        }
        write_atomic(&path, &bytes)
    }
}

/// Latest versions announced by the projects, by catalog identifier. Can be lost
/// at any time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Upstream(pub BTreeMap<String, Announced>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Announced {
    /// `None`: the tags of the project do not tell.
    pub version: Option<String>,
    pub checked_at: u64,
}

impl Upstream {
    fn path(dirs: &Dirs) -> PathBuf {
        dirs.cache.join("upstream.json")
    }

    pub fn load(dirs: &Dirs) -> Self {
        let bytes = fs::read(Self::path(dirs)).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save(&self, dirs: &Dirs) -> io::Result<()> {
        fs::create_dir_all(&dirs.cache)?;
        write_atomic(&Self::path(dirs), &serde_json::to_vec(self)?)
    }
}

/// Result of the last update checks. Can be lost at any time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Updates {
    version: u32,
    /// Seconds since the Unix epoch, by manager.
    pub checked_at: BTreeMap<String, u64>,
    managers: BTreeMap<String, BTreeMap<String, Checked>>,
    /// Latest version of TUIverse itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuiverse: Option<Release>,
}

/// A release of TUIverse.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// SHA-256 of each file, in hexadecimal.
    pub sums: BTreeMap<String, String>,
}

impl Release {
    /// Reads its `SHA256SUMS`. `None` if this is something else.
    pub fn parse(text: &str) -> Option<Self> {
        let hexadecimal = |c: char| matches!(c, '0'..='9' | 'a'..='f');
        let simple = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        let mut sums = BTreeMap::new();
        for line in text.lines() {
            let (sum, name) = line.split_once(' ')?;
            let name = name.trim_start_matches([' ', '*']);
            if sum.len() != 64 || !sum.chars().all(hexadecimal) || !name.chars().all(simple) {
                return None;
            }
            sums.insert(name.to_owned(), sum.to_owned());
        }
        let version = sums.keys().find_map(|n| {
            let rest = n.strip_prefix("tuiverse-")?;
            let (version, _) = rest.split_once('-')?;
            numbers(version).map(|_| version.to_owned())
        })?;
        Some(Self { version, sums })
    }

    pub fn is_newer(&self, than: &str) -> bool {
        matches!((numbers(&self.version), numbers(than)), (Some(a), Some(b)) if a > b)
    }
}

/// `1.2.3`, and nothing else.
pub fn numbers(version: &str) -> Option<[u32; 3]> {
    let digits = |p: &str| p.chars().all(|c| c.is_ascii_digit());
    let parts = version.split('.').filter(|p| digits(p));
    let all: Vec<u32> = parts.map_while(|p| p.parse().ok()).collect();
    let all: [u32; 3] = all.try_into().ok()?;
    (all.map(|n| n.to_string()).join(".") == version).then_some(all)
}

impl Updates {
    const VERSION: u32 = 1;

    fn path(dirs: &Dirs) -> PathBuf {
        dirs.cache.join("updates.json")
    }

    pub fn load(dirs: &Dirs) -> Self {
        fs::read(Self::path(dirs))
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|u| u.version == Self::VERSION)
            .unwrap_or_default()
    }

    pub fn save(&mut self, dirs: &Dirs) -> io::Result<()> {
        self.version = Self::VERSION;
        fs::create_dir_all(&dirs.cache)?;
        write_atomic(&Self::path(dirs), &serde_json::to_vec(self)?)
    }

    /// An incomplete check does not erase what an earlier one found.
    pub fn record(&mut self, manager: &ManagerId, check: &UpdateCheck, at: u64) {
        let known = self.managers.entry(manager.0.clone()).or_default();
        if check.notices.is_empty() {
            known.clear();
        }
        known.extend(check.packages.clone());
        if !check.packages.is_empty() {
            self.checked_at.insert(manager.0.clone(), at);
        }
    }

    /// `None` is "unknown": never checked, or updated since.
    pub fn of(&self, p: &Package) -> Option<&Checked> {
        self.managers
            .get(&p.manager.0)?
            .get(&p.name)
            .filter(|c| Some(&c.installed) == p.version.as_ref())
    }

    pub fn has_update(&self, p: &Package) -> bool {
        self.of(p)
            .is_some_and(|c| c.available.is_some() && !c.ignored)
    }

    /// Manager, package, answer; packages with something newer only.
    pub fn available(&self) -> impl Iterator<Item = (&str, &str, &Checked)> {
        self.managers.iter().flat_map(|(m, packages)| {
            packages
                .iter()
                .filter(|(_, c)| c.available.is_some())
                .map(move |(name, c)| (m.as_str(), name.as_str(), c))
        })
    }
}

/// One launch. Arguments are left out: they may contain secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launch {
    /// Seconds since the Unix epoch.
    pub at: u64,
    pub id: String,
    pub program: PathBuf,
}

/// `history.jsonl`, oldest first.
pub struct History;

impl History {
    fn path(dirs: &Dirs) -> PathBuf {
        dirs.state.join("history.jsonl")
    }

    pub fn load(dirs: &Dirs) -> Vec<Launch> {
        read_lines(&Self::path(dirs))
    }

    pub fn add(dirs: &Dirs, launch: &Launch) -> io::Result<()> {
        add_line(&Self::path(dirs), launch)
    }
}

/// One operation on the system, as it ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Performed {
    /// Seconds since the Unix epoch.
    pub at: u64,
    pub command: Vec<String>,
    /// `None`: ended by a signal, or never started.
    pub exit_code: Option<i32>,
}

/// `operations.jsonl`, oldest first.
pub struct Journal;

impl Journal {
    fn path(dirs: &Dirs) -> PathBuf {
        dirs.state.join("operations.jsonl")
    }

    pub fn load(dirs: &Dirs) -> Vec<Performed> {
        read_lines(&Self::path(dirs))
    }

    pub fn add(dirs: &Dirs, performed: &Performed) -> io::Result<()> {
        add_line(&Self::path(dirs), performed)
    }
}

const KEPT_LINES: usize = 2000;

/// Damaged lines are skipped.
fn read_lines<T: for<'a> Deserialize<'a>>(path: &Path) -> Vec<T> {
    let bytes = fs::read(path).unwrap_or_default();
    bytes
        .split(|b| *b == b'\n')
        .filter_map(|l| serde_json::from_slice(l).ok())
        .collect()
}

fn add_line<T: Serialize + for<'a> Deserialize<'a>>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    // A single small write in append mode: concurrent instances do not mix lines.
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)?
        .write_all(&line)?;
    let all: Vec<T> = read_lines(path);
    if all.len() > 2 * KEPT_LINES {
        let mut kept = Vec::new();
        for l in &all[all.len() - KEPT_LINES..] {
            serde_json::to_writer(&mut kept, l)?;
            kept.push(b'\n');
        }
        write_atomic(path, &kept)?;
    }
    Ok(())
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

    #[test]
    fn releases_of_tuiverse() {
        let sum = "a".repeat(64);
        let text =
            format!("{sum}  tuiverse-1.10.0-x86_64-linux.tar.gz\n{sum} *tuiverse-x86_64.deb\n");
        let r = Release::parse(&text).unwrap();
        assert_eq!((r.version.as_str(), r.sums.len()), ("1.10.0", 2));
        assert!(r.is_newer("1.9.9") && !r.is_newer("1.10.0") && !r.is_newer("2.0.0"));
        assert!(!r.is_newer("unknown"));
        for bad in [
            String::new(),
            "<html>".into(),
            format!("{sum}  tuiverse-x86_64.deb"),
            format!("{sum}  tuiverse-1.2-x86_64-linux.tar.gz"),
            format!("{sum}  tuiverse-1.2.3-../x"),
            text.replace("aaaa", "AAAA"),
        ] {
            assert_eq!(Release::parse(&bad), None, "{bad}");
        }
    }

    #[test]
    fn downloaded_catalog() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().as_os_str().to_owned();
        let dirs = Dirs::resolve(|k| (k == "HOME").then(|| home.clone())).unwrap();
        assert!(Downloaded::load(&dirs).is_none() && Downloaded::saved_at(&dirs).is_none());
        fs::create_dir_all(&dirs.cache).unwrap();
        let old = dirs.cache.join("catalog-0.1.0.json");
        fs::write(&old, "x").unwrap();
        let catalog = Catalog::embedded();
        Downloaded::save(&dirs, &catalog).unwrap();
        assert!(!old.exists());
        let read = Downloaded::load(&dirs).unwrap();
        assert_eq!(read.publish(), catalog.publish());

        assert_eq!(Downloaded::wanted(&dirs), None);
        for answer in [true, false] {
            Downloaded::want(&dirs, answer).unwrap();
            assert_eq!(Downloaded::wanted(&dirs), Some(answer));
        }
    }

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
    fn history_survives_damage_and_stays_bounded() {
        let t = tempfile::tempdir().unwrap();
        let d = dirs(t.path());
        let launch = |at| Launch {
            at,
            id: "x".into(),
            program: "/x".into(),
        };
        History::add(&d, &launch(1)).unwrap();
        let mut text = fs::read_to_string(History::path(&d)).unwrap();
        text.push_str("{broken\n");
        for at in 2..=4000 {
            text.push_str(&serde_json::to_string(&launch(at)).unwrap());
            text.push('\n');
        }
        fs::write(History::path(&d), text).unwrap();
        History::add(&d, &launch(4001)).unwrap();
        let all = History::load(&d);
        assert_eq!((all.len(), all.last()), (2000, Some(&launch(4001))));
    }

    #[test]
    fn an_answer_is_only_about_the_version_it_compared() {
        let checked = |available: Option<&str>| Checked {
            installed: "1-1".into(),
            available: available.map(str::to_owned),
            ignored: false,
        };
        let check = |name: &str, c, notices| UpdateCheck {
            packages: [(name.to_owned(), c)].into(),
            notices,
        };
        let mut p: Package = serde_json::from_value(serde_json::json!({
            "manager": "pacman", "name": "a", "version": "1-1", "repository": { "kind": "unknown" },
            "licenses": [], "dependencies": [], "provides": [],
        }))
        .unwrap();
        let id = p.manager.clone();
        let mut u = Updates::default();
        assert_eq!(u.of(&p), None);
        u.record(&id, &check("a", checked(Some("2-1")), vec![]), 5);
        assert!(u.has_update(&p));
        // A failure elsewhere keeps what is known, a full check replaces it.
        let failed = crate::adapter::Notice::NoHelper { packages: 1 };
        u.record(&id, &check("b", checked(None), vec![failed]), 6);
        assert!(u.has_update(&p));
        p.version = Some("2-1".into());
        assert_eq!(u.of(&p), None, "updated since: unknown, not up to date");
        let t = tempfile::tempdir().unwrap();
        u.save(&dirs(t.path())).unwrap();
        assert_eq!(Updates::load(&dirs(t.path())), u);
        u.record(&id, &check("b", checked(None), vec![]), 7);
        assert_eq!(u.available().count(), 0);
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
