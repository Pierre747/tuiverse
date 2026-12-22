//! Starts programs directly: absolute path, separate arguments, no shell.

use std::{
    ffi::OsString,
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, WaitOptions, getpid, kill_process, waitpid};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// `None`: where TUIverse was started.
    pub dir: Option<PathBuf>,
}

pub struct Outcome {
    pub status: ExitStatus,
    pub duration: Duration,
}

/// Becomes the program. Only returns, with the reason, if that fails.
pub fn replace(program: &Path, args: &[OsString]) -> String {
    let e = Command::new(program).args(args).exec();
    format!("{}: {e}", program.display())
}

/// Runs the program on the current terminal and waits for it. The terminal must
/// already be back in the state a shell would leave it in.
pub fn run(request: &Request) -> io::Result<Outcome> {
    let mut command = Command::new(&request.program);
    command.args(&request.args);
    if let Some(dir) = &request.dir {
        command.current_dir(dir);
    }
    let start = Instant::now();
    let child = command.spawn()?;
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
