//! Being opened with the mouse: a window when there is no terminal, and an entry
//! in the applications menu for a file that no package manager installed.

use std::{
    env, fs, io,
    io::IsTerminal,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
};

use tuiverse_core::store::Dirs;

use crate::launch;

const ENTRY: &str = include_str!("../desktop/tuiverse.desktop");
const ICON: &str = include_str!("../desktop/tuiverse.svg");

/// Terminals, with what comes before the command to run in them.
const TERMINALS: [(&str, &[&str]); 21] = [
    // What the user chose for the whole desktop.
    ("xdg-terminal-exec", &[]),
    ("konsole", &["-e"]),
    ("ptyxis", &["--"]),
    ("gnome-terminal", &["--"]),
    ("kgx", &["--"]),
    ("xfce4-terminal", &["-x"]),
    ("mate-terminal", &["-x"]),
    ("cosmic-term", &["--"]),
    ("ghostty", &["-e"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("wezterm", &["start", "--"]),
    ("tilix", &["-e"]),
    ("terminator", &["-x"]),
    ("qterminal", &["-e"]),
    ("lxterminal", &["-e"]),
    ("deepin-terminal", &["-e"]),
    ("urxvt", &["-e"]),
    ("st", &["-e"]),
    ("xterm", &["-e"]),
];

fn has_screen() -> bool {
    let set = |k| env::var_os(k).is_some_and(|v| !v.is_empty());
    set("WAYLAND_DISPLAY") || set("DISPLAY")
}

/// Opened by a file manager or a menu, not by a shell or a script.
pub fn needs_window() -> bool {
    let shell = io::stdin().is_terminal() || io::stdout().is_terminal();
    has_screen() && !shell && !io::stderr().is_terminal()
}

/// First program of that name in the `PATH`.
fn in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let mut all = env::split_paths(&path).filter(|d| d.is_absolute());
    all.find_map(|d| Some(d.join(name)).filter(|p| is_program(p)))
}

/// Whether its name is enough to start it.
fn is_known(program: &Path) -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path).any(|d| Some(&*d) == program.parent())
}

fn is_program(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
}

/// Terminals to try, the preferred ones first.
fn terminals() -> Vec<(PathBuf, &'static [&'static str])> {
    let mut all: Vec<_> = TERMINALS.to_vec();
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let own: &[&str] = match desktop.to_lowercase() {
        d if d.contains("kde") => &["konsole"],
        d if d.contains("gnome") => &["ptyxis", "gnome-terminal", "kgx"],
        d if d.contains("xfce") => &["xfce4-terminal"],
        d if d.contains("mate") => &["mate-terminal"],
        d if d.contains("cosmic") => &["cosmic-term"],
        _ => &[],
    };
    all.sort_by_key(|(n, _)| *n != "xdg-terminal-exec" && !own.contains(n));
    let found = all
        .into_iter()
        .filter_map(|(n, before)| Some((in_path(n)?, before)));
    mine().into_iter().chain(found).collect()
}

/// `TERMINAL`: a name or a path, without arguments.
fn mine() -> Option<(PathBuf, &'static [&'static str])> {
    let mine = PathBuf::from(env::var_os("TERMINAL")?);
    let name = mine.file_name()?.to_str()?;
    let known = TERMINALS.iter().find(|(n, _)| name == *n);
    let path = match mine.is_absolute() {
        true => Some(mine.clone()).filter(|p| is_program(p)),
        false => in_path(name),
    };
    Some((path?, known.map_or(&["-e"], |(_, before)| before)))
}

/// Becomes a terminal window that runs TUIverse. Only returns if there is none.
pub fn open_window() {
    let Some(own) = launch::own_file() else {
        return;
    };
    for (terminal, before) in terminals() {
        let mut command = Command::new(terminal);
        launch::forget_appimage(&mut command);
        // It only returns after a failure: the next one may work.
        let _ = command.args(before).arg(&own).exec();
    }
}

/// The three files of the menu entry.
pub struct Menu {
    pub program: PathBuf,
    pub entry: PathBuf,
    pub icon: PathBuf,
}

impl Menu {
    pub fn new(dirs: &Dirs) -> Option<Self> {
        let data = &dirs.data_home;
        Some(Self {
            program: dirs.home.as_ref()?.join(".local/bin/tuiverse"),
            entry: data.join("applications/tuiverse.desktop"),
            icon: data.join("icons/hicolor/scalable/apps/tuiverse.svg"),
        })
    }

    /// Whether to propose it: a downloaded file, opened on a desktop, unless
    /// TUIverse is installed in another way or the answer was no.
    pub fn is_useful(&self, dirs: &Dirs) -> bool {
        let Some(own) = launch::own_file().filter(|_| has_screen()) else {
            return false;
        };
        let elsewhere = in_path("tuiverse").is_some_and(|p| p != self.program);
        let refused = fs::read_to_string(refusal(dirs)).unwrap_or_default();
        !(own == self.program || is_known(&own) || elsewhere)
            && refused.trim() != env!("CARGO_PKG_VERSION")
            && !(self.entry.exists() && same(&own, &self.program))
    }

    /// Copies this file where programs of the user go, unless it is already in
    /// the `PATH`, and declares it. Returns what was written.
    pub fn add(&self) -> io::Result<Vec<&Path>> {
        let own = launch::own_file().ok_or(io::ErrorKind::NotFound)?;
        let mut written: Vec<&Path> = vec![&self.entry, &self.icon];
        let program = match is_known(&own) {
            true => &own,
            false => {
                put(&self.program, &fs::read(&own)?, 0o755)?;
                written.push(&self.program);
                &self.program
            }
        };
        let program = program.to_str().ok_or(io::ErrorKind::InvalidData)?;
        put(&self.icon, ICON.as_bytes(), 0o644)?;
        put(&self.entry, entry(program).as_bytes(), 0o644)?;
        Ok(written)
    }

    /// Deletes what [`Self::add`] wrote, and nothing if it never did.
    pub fn remove(&self) -> io::Result<Vec<&Path>> {
        let Ok(text) = fs::read_to_string(&self.entry) else {
            return Ok(vec![]);
        };
        let copied = self.program.to_str().is_some_and(|p| text == entry(p));
        let mut files: Vec<&Path> = vec![&self.entry, &self.icon];
        files.extend(copied.then_some(&*self.program));
        files.retain(|f| f.exists());
        files.iter().try_for_each(fs::remove_file)?;
        Ok(files)
    }
}

/// Not asked again until the next version.
pub fn refuse(dirs: &Dirs) -> io::Result<()> {
    put(&refusal(dirs), env!("CARGO_PKG_VERSION").as_bytes(), 0o600)
}

fn refusal(dirs: &Dirs) -> PathBuf {
    dirs.state.join("menu-refused")
}

fn same(a: &Path, b: &Path) -> bool {
    let size = |p| fs::metadata(p).map(|m: fs::Metadata| m.len()).ok();
    size(a) == size(b) && matches!((fs::read(a), fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// The entry of the packages, with the full path: `~/.local/bin` is not in the
/// `PATH` of every desktop.
fn entry(program: &str) -> String {
    let mut quoted = String::new();
    for c in program.chars() {
        match c {
            // Escaped for the quotes, then for the file.
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => quoted.extend([r"\\", &c.to_string()]),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    ENTRY.replace("Exec=tuiverse\n", &format!("Exec=\"{quoted}\"\n"))
}

/// Replaces the file at once: the old one may be running.
fn put(to: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let dir = to.parent().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(dir)?;
    let new = dir.join(format!(".tuiverse.{}.tmp", std::process::id()));
    let done = fs::write(&new, bytes)
        .and_then(|()| fs::set_permissions(&new, fs::Permissions::from_mode(mode)))
        .and_then(|()| fs::rename(&new, to));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_in_the_entry() {
        assert!(
            entry("/home/me/.local/bin/tuiverse")
                .contains("\nExec=\"/home/me/.local/bin/tuiverse\"\n")
        );
        assert!(entry("/a b/$x%").contains("\nExec=\"/a b/\\\\$x%%\"\n"));
    }
}
