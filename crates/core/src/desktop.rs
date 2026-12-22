//! Desktop entries: `Terminal=true` is the best available hint for a TUI.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

/// Launchers and interpreters: an entry that starts with one says nothing about it.
const WRAPPERS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "env",
    "python",
    "python3",
    "perl",
    "ruby",
    "node",
    "java",
    "flatpak",
    "snap",
    "sudo",
    "doas",
    "pkexec",
    "nohup",
    "setsid",
    "systemd-run",
    "xdg-open",
    "xdg-terminal-exec",
    "gtk-launch",
    "wine",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub file: PathBuf,
    /// Bare command or absolute path.
    pub program: String,
    pub terminal: bool,
}

pub fn application_dirs(data_home: &Path, data_dirs: Option<&OsStr>) -> Vec<PathBuf> {
    let system = data_dirs
        .filter(|d| !d.is_empty())
        .unwrap_or(OsStr::new("/usr/local/share:/usr/share"));
    std::iter::once(data_home.to_path_buf())
        .chain(std::env::split_paths(system))
        .filter(|d| d.is_absolute())
        .map(|d| d.join("applications"))
        .collect()
}

/// Reads entries; as the specification asks, the first directory wins for a given file name.
pub fn read(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        files.sort();
        for file in files {
            if file.extension() != Some(OsStr::new("desktop"))
                || !seen.insert(file.file_name().map(OsStr::to_owned))
            {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&file) {
                out.extend(parse(&file, &text));
            }
        }
    }
    out
}

pub fn parse(file: &Path, text: &str) -> Option<DesktopEntry> {
    let main: HashMap<&str, &str> = text
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    if main.get("Type") != Some(&"Application") || main.get("Hidden") == Some(&"true") {
        return None;
    }
    let program = program(main.get("Exec")?)?;
    Some(DesktopEntry {
        file: file.to_owned(),
        program,
        terminal: main.get("Terminal") == Some(&"true"),
    })
}

fn program(exec: &str) -> Option<String> {
    let mut words = words(exec).into_iter().peekable();
    if words.peek().is_some_and(|w| base(w) == "env") {
        words.next();
        while words
            .peek()
            .is_some_and(|w| w.contains('=') || w.starts_with('-'))
        {
            words.next();
        }
    }
    let first = words.next()?;
    (!WRAPPERS.contains(&base(&first))).then_some(first)
}

fn base(w: &str) -> &str {
    w.rsplit('/').next().unwrap_or(w)
}

/// Splits on spaces, honouring double quotes and backslashes.
fn words(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' => cur.extend(chars.next()),
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(body: &str) -> Option<DesktopEntry> {
        parse(
            Path::new("/x.desktop"),
            &format!("[Desktop Entry]\nType=Application\n{body}"),
        )
    }

    #[test]
    fn reads_main_section_only() {
        let e = p("Exec=htop %F\nTerminal=true\n[Desktop Action x]\nExec=other\nTerminal=false")
            .unwrap();
        assert_eq!((e.program.as_str(), e.terminal), ("htop", true));
    }

    #[test]
    fn skips_wrappers_and_env() {
        assert_eq!(p("Exec=env A=1 /opt/x/app").unwrap().program, "/opt/x/app");
        assert_eq!(
            p("Exec=\"/opt/my app/run\" %u").unwrap().program,
            "/opt/my app/run"
        );
        assert_eq!(p("Exec=sh -c foo"), None);
        assert_eq!(p("Exec=/usr/bin/python3 /x.py"), None);
        assert_eq!(p("Hidden=true\nExec=foo"), None);
    }
}
