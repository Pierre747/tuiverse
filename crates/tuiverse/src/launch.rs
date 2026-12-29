//! Starts programs directly: absolute path, separate arguments, no shell.

use std::{
    ffi::OsString,
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    time::{Duration, Instant},
};

use crate::words::Text;
use rustix::process::{Pid, Signal, WaitOptions, getpid, kill_process, waitpid};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// `None`: where TUIverse was started.
    pub dir: Option<PathBuf>,
    pub env: Vec<(String, String)>,
}

pub struct Outcome {
    pub status: ExitStatus,
    pub duration: Duration,
}

impl Request {
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            args: Vec::new(),
            dir: None,
            env: Vec::new(),
        }
    }

    /// Adds what a profile says to what is already there.
    pub fn with(mut self, args: &str, dir: &str, env: &str) -> Result<Self, Text> {
        let args = split_args(args).ok_or(Text::UnclosedQuote)?;
        self.args.extend(args.into_iter().map(OsString::from));
        for v in split_args(env).ok_or(Text::UnclosedQuote)? {
            let (name, value) = v.split_once('=').ok_or(Text::BadVariable)?;
            let first = name.chars().next().is_some_and(|c| !c.is_ascii_digit());
            let valid = |c: char| c.is_ascii_alphanumeric() || c == '_';
            if !first || !name.chars().all(valid) {
                return Err(Text::BadVariable);
            }
            self.env.push((name.to_owned(), value.to_owned()));
        }
        let dir = dir.trim();
        if !dir.is_empty() {
            let home = std::env::home_dir().unwrap_or_default();
            let dir = match dir.strip_prefix('~') {
                Some("") => home,
                Some(rest) if rest.starts_with('/') => home.join(&rest[1..]),
                _ => PathBuf::from(dir),
            };
            if !dir.is_dir() {
                return Err(Text::NotDirectory);
            }
            self.dir = Some(dir);
        }
        Ok(self)
    }

    /// `program`, as it is.
    pub fn plain(program: &Path) -> Self {
        Self {
            program: program.to_owned(),
            args: Vec::new(),
            dir: None,
            env: Vec::new(),
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args);
        forget_appimage(&mut command);
        command.envs(self.env.iter().map(|(k, v)| (k, v)));
        if let Some(dir) = &self.dir {
            command.current_dir(dir);
        }
        command
    }
}

/// These variables describe our own AppImage, and confuse some programs.
pub fn forget_appimage(command: &mut Command) {
    if appimage().is_some() {
        for name in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
            command.env_remove(name);
        }
    }
}

/// The AppImage this program runs from. The variables alone prove nothing: they
/// may come from a terminal that is itself an AppImage.
fn appimage() -> Option<PathBuf> {
    let mounted = std::env::var_os("APPDIR").filter(|d| !d.is_empty())?;
    let inside = std::env::current_exe().ok()?.starts_with(mounted);
    let file = std::env::var_os("APPIMAGE").filter(|_| inside)?;
    Some(PathBuf::from(file))
}

pub fn is_appimage() -> bool {
    appimage().is_some()
}

/// The file the user knows as TUIverse.
pub fn own_file() -> Option<PathBuf> {
    appimage().or_else(|| std::env::current_exe().ok())
}

/// Becomes the program. Only returns, with the reason, if that fails.
pub fn replace(request: &Request) -> String {
    let e = request.command().exec();
    format!("{}: {e}", request.program.display())
}

/// Runs the program on the current terminal and waits for it. The terminal must
/// already be back in the state a shell would leave it in.
pub fn run(request: &Request) -> io::Result<Outcome> {
    let start = Instant::now();
    let child = request.command().spawn()?;
    let pid = Pid::from_child(&child);
    loop {
        match waitpid(Some(pid), WaitOptions::UNTRACED) {
            Ok(Some((_, status))) if status.stopped() => follow_stop(pid),
            Ok(Some((_, status))) => {
                return Ok(Outcome {
                    status: ExitStatus::from_raw(status.as_raw()),
                    duration: start.elapsed(),
                });
            }
            Ok(None) | Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// The program was suspended (Ctrl-Z): give the shell back too, then resume
/// both. Without a shell to go back to, the kernel ignores our own stop and the
/// program simply resumes, instead of freezing the terminal.
fn follow_stop(pid: Pid) {
    // When the whole group got the signal, we were stopped as well and are only
    // running because `fg` already resumed everyone.
    if is_stopped(pid) {
        suspend_self();
        let _ = kill_process(pid, Signal::CONT);
    }
}

pub fn suspend_self() {
    let _ = kill_process(getpid(), Signal::TSTP);
}

fn is_stopped(pid: Pid) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.as_raw_nonzero()));
    // The command name, in parentheses, may itself contain parentheses.
    match stat.as_deref().map(|s| s.rsplit_once(") ")) {
        Ok(Some((_, rest))) => rest.starts_with(['T', 't']),
        _ => true,
    }
}

/// Splits like a shell would for quotes and backslashes, but expands nothing.
/// `None` when a quote is not closed.
pub fn split_args(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => out.extend(word.take()),
            '\'' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            c @ ('"' | '\\') => w.push(c),
                            c => w.extend(['\\', c]),
                        },
                        c => w.push(c),
                    }
                }
            }
            '\\' => word.get_or_insert_default().push(chars.next()?),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_and_directories() {
        let with = |dir: &str, env: &str| Request::new("/x".into()).with("a 'b c'", dir, env);
        let r = with("/", "A=1 _B='x y' C=").unwrap();
        assert_eq!(r.args, ["a", "b c"]);
        assert_eq!(r.dir, Some("/".into()));
        let env: Vec<_> = r.env.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        assert_eq!(env, ["A:1", "_B:x y", "C:"]);
        for bad in ["A", "=x", "1A=x", "A-B=x", "A='"] {
            assert!(with("", bad).is_err(), "{bad}");
        }
        assert!(with("/nonexistent", "").is_err());
    }

    #[test]
    fn arguments_are_split_but_never_expanded() {
        let split = |s| split_args(s).unwrap();
        assert_eq!(split("  -a  b\tc "), ["-a", "b", "c"]);
        assert_eq!(
            split(r#"'a b' "c \" d" e\ f x"y"z"#),
            ["a b", "c \" d", "e f", "xyz"]
        );
        assert_eq!(
            split("$HOME `id` $(id) ; rm *"),
            ["$HOME", "`id`", "$(id)", ";", "rm", "*"]
        );
        assert_eq!(split("''"), [""]);
        assert_eq!(split(""), Vec::<String>::new());
        assert_eq!(split_args("'open"), None);
        assert_eq!(split_args("end\\"), None);
    }
}
