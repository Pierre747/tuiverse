//! Several TUIverse on one machine: an old one may open instead of the new one.
//! Their version is read in the file. None of them is run to find out.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use rustix::fs::{Access, access};
use tuiverse_core::store::{Dirs, numbers};

use crate::{
    desktop::{self, Menu},
    engine::{Engine, may_write},
    launch,
    own::VERSION,
    words::{Text, pair, t},
};

/// Larger than any published file.
const LARGEST: u64 = 64 << 20;

/// Before 1.1.0, a program does not hold its number.
const FIRST: &str = "1.0.x";

/// When the archive of each AppImage was made, for those without their number.
const MADE: [(u32, &str); 8] = [
    (1_797_970_908, "1.0.0"),
    (1_797_975_087, "1.0.1"),
    (1_797_977_822, "1.0.2"),
    (1_798_092_431, "1.0.3"),
    (1_798_129_956, "1.1.0"),
    (1_798_579_260, "1.1.1"),
    (1_798_585_212, "1.1.2"),
    (1_798_840_585, "1.1.3"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub version: String,
    pub path: PathBuf,
}

/// Two copies, one older than the other. This program is one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copies {
    pub old: Copy,
    pub new: Copy,
    /// The name alone opens the old one.
    pub first: bool,
    /// The old one is a file of the user that no package manager put there.
    pub deletable: bool,
}

impl Copies {
    /// Looks where programs are. Nothing to say about a file tried from
    /// elsewhere, such as a download.
    pub fn find(engine: &Engine) -> Option<Self> {
        let own = launch::own_file()?;
        let real = fs::canonicalize(&own).ok()?;
        let dirs = engine.search.iter();
        let all: Vec<(PathBuf, PathBuf, bool)> = dirs
            .filter_map(|d| {
                let path = d.path.join("tuiverse");
                let real = fs::canonicalize(&path).ok()?;
                Some((path, real, d.in_path))
            })
            .collect();
        let (mine, ..) = all.iter().find(|(_, r, _)| *r == real)?;
        let mine = Copy {
            version: VERSION.to_owned(),
            path: mine.clone(),
        };
        let others = all.iter().filter(|(_, r, _)| *r != real);
        let others = others.filter_map(|(path, ..)| {
            let version = version(path)?;
            (version != VERSION).then(|| Copy {
                version,
                path: path.clone(),
            })
        });
        let (newer, older): (Vec<_>, Vec<_>) =
            others.partition(|c| numbers(&c.version) > numbers(VERSION));
        let newest = newer.into_iter().max_by_key(|c| numbers(&c.version));
        let (old, new) = match newest {
            Some(new) => (mine, new),
            None => (older.into_iter().next()?, mine),
        };
        let first = all.iter().find(|(.., in_path)| *in_path);
        Some(Self {
            first: first.is_some_and(|(p, ..)| *p == old.path),
            deletable: deletable(engine, &old.path),
            old,
            new,
        })
    }

    /// The same, unless the user already said to leave them.
    pub fn to_tell(engine: &Engine) -> Option<Self> {
        let found = may_write().then(|| Self::find(engine)).flatten()?;
        let kept = fs::read_to_string(answer(&engine.dirs)).unwrap_or_default();
        (kept != found.summary()).then_some(found)
    }

    /// Not told again until one of them changes.
    pub fn keep(&self, dirs: &Dirs) -> io::Result<()> {
        desktop::put(&answer(dirs), self.summary().as_bytes(), 0o600)
    }

    fn summary(&self) -> String {
        let line = |c: &Copy| format!("{} {}\n", c.version, c.path.display());
        line(&self.old) + &line(&self.new)
    }

    /// Deletes the old one, if it is still the same. Its entry in the menu now
    /// opens the new one.
    pub fn delete(&self, engine: &Engine) -> Result<(), String> {
        let path = &self.old.path;
        // The one in use has this version, whatever its file says.
        let same = version(path).is_none_or(|v| v == self.old.version);
        if !(self.deletable && same && deletable(engine, path)) {
            return Err(t(Text::CopiesChanged).to_owned());
        }
        fs::remove_file(path).map_err(|e| pair(&path.display().to_string(), e))?;
        let menu = Menu::new(&engine.dirs);
        menu.map_or(Ok(()), |m| m.moved(path, &self.new.path))
            .map_err(|e| pair(t(Text::CopiesMenu), e))
    }

    /// In one line.
    pub fn describe(&self) -> String {
        let (old, new) = (&self.old, &self.new);
        let old = pair(
            &format!("{} ({})", old.path.display(), old.version),
            t(Text::CopiesOld),
        );
        format!("{old} {} ({})", new.path.display(), new.version)
    }
}

fn answer(dirs: &Dirs) -> PathBuf {
    dirs.state.join("copies-kept")
}

/// A plain file in the directory of the user, that no package manager knows.
fn deletable(engine: &Engine, path: &Path) -> bool {
    let home = engine.dirs.home.as_ref();
    let home = home.and_then(|h| fs::canonicalize(h).ok());
    let plain = fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    let writable = path
        .parent()
        .is_some_and(|d| access(d, Access::WRITE_OK).is_ok());
    if !(plain && writable && home.is_some_and(|h| path.starts_with(h))) {
        return false;
    }
    let wanted = [path.to_owned()].into();
    let mut managers = engine.managers().iter();
    // In doubt, it belongs to someone.
    managers.all(|m| m.owners(&wanted).is_ok_and(|o| !o.files.contains_key(path)))
}

/// Version of a TUIverse. `None`: it is something else, or cannot be told.
fn version(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    let file = File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    file.take(LARGEST).read_to_end(&mut bytes).ok()?;
    version_of(&bytes)
}

fn version_of(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"\x7fELF") {
        return None;
    }
    if let Some(archive) = archive(bytes) {
        let made = archive.get(8..12)?.try_into().ok()?;
        let made = u32::from_le_bytes(made);
        let known = MADE.iter().find(|(at, _)| *at == made);
        // Since 1.1.4, the number follows the archive.
        let size = archive.get(40..48)?.try_into().ok()?;
        let size = usize::try_from(u64::from_le_bytes(size)).ok()?;
        let after = || archive.get(size..).and_then(number);
        return known.map(|(_, v)| (*v).to_owned()).or_else(after);
    }
    if !contains(bytes, b"Name=TUIverse\n") && !contains(bytes, b"crates/tuiverse/src/") {
        return None;
    }
    Some(number(bytes).unwrap_or_else(|| FIRST.to_owned()))
}

/// What an AppImage holds, right after its program.
fn archive(bytes: &[u8]) -> Option<&[u8]> {
    let word = |at: usize| {
        let b = bytes.get(at..at + 2)?;
        Some(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let sections = bytes.get(0x28..0x30)?.try_into().ok()?;
    let sections = usize::try_from(u64::from_le_bytes(sections)).ok()?;
    let end = sections.checked_add(word(0x3a)? * word(0x3c)?)?;
    bytes.get(end..).filter(|a| a.starts_with(b"hsqs"))
}

/// The number in `catalog-1.2.3.json`, a file name every version since 1.1.0
/// holds.
fn number(bytes: &[u8]) -> Option<String> {
    const BEFORE: &[u8] = b"catalog-";
    let mut places = bytes.windows(BEFORE.len()).enumerate();
    places.find_map(|(at, w)| {
        let rest = (w == BEFORE).then(|| &bytes[at + BEFORE.len()..])?;
        let end = rest.iter().take(20).position(|b| *b == b'j')?;
        let text = std::str::from_utf8(&rest[..end]).ok()?.strip_suffix('.')?;
        let is_json = rest[end..].starts_with(b"json");
        (is_json && numbers(text).is_some()).then(|| text.to_owned())
    })
}

fn contains(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|w| w == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that looks like an AppImage.
    fn image(made: u32, after: &str) -> Vec<u8> {
        let mut b = vec![0; 64];
        b[..4].copy_from_slice(b"\x7fELF");
        b[0x28] = 64;
        let mut archive = vec![0; 96];
        archive[..4].copy_from_slice(b"hsqs");
        archive[8..12].copy_from_slice(&made.to_le_bytes());
        archive[40] = 96;
        [b, archive, after.into()].concat()
    }

    #[test]
    fn versions_are_read_in_the_files() {
        let of = |b: &[u8]| version_of(b);
        let elf = |s: &str| [b"\x7fELF".to_vec(), vec![0; 64], s.into()].concat();
        let name = "Name=TUIverse\n";
        let marked = format!("catalog-.json catalog-9.json {name}catalog-1.1.0.json");
        assert_eq!(of(&elf(&marked)).as_deref(), Some("1.1.0"));
        assert_eq!(of(&elf(name)).as_deref(), Some(FIRST));
        assert_eq!(of(&elf("catalog-1.1.0.json")), None, "another program");
        assert_eq!(of(marked.as_bytes()), None, "a script");

        let old = image(1_798_129_956, "");
        assert_eq!(of(&old).as_deref(), Some("1.1.0"));
        assert_eq!(
            of(&image(5, "\0\0catalog-2.0.1.json\n")).as_deref(),
            Some("2.0.1")
        );
        assert_eq!(of(&image(5, "")), None, "another AppImage");
        for end in 0..old.len() {
            let _ = of(&old[..end]);
        }
        assert!(numbers(FIRST) < numbers("1.0.0"));
    }
}
