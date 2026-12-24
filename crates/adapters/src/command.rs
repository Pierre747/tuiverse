//! Runs the few system programs adapters need. No shell, no `PATH` lookup.

use std::{
    env,
    ffi::OsStr,
    fs,
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use rustix::process::geteuid;
use tuiverse_core::adapter::PlanError;

pub const SYSTEM_PATH: &str = "/usr/bin:/usr/sbin:/bin:/sbin";

/// Finds `name` in system directories only, so that a homonym placed earlier in
/// the `PATH` is never used. The file must belong to root and be writable by no one else.
pub fn system_program(name: &str) -> Option<PathBuf> {
    ["/usr/bin", "/usr/sbin", "/bin", "/sbin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| {
            fs::metadata(p).is_ok_and(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o022 == 0)
        })
}

/// Output in English, whatever the locale, because it is parsed.
pub fn output<S: AsRef<OsStr>>(program: &Path, args: &[S]) -> io::Result<Output> {
    output_with(program, args, &[])
}

pub fn output_with<S: AsRef<OsStr>>(
    program: &Path,
    args: &[S],
    env: &[(&str, &OsStr)],
) -> io::Result<Output> {
    Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        // These programs call others by name: only those of the system.
        .env("PATH", SYSTEM_PATH)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .output()
}

/// What a proxy or a private certificate authority needs. Nothing else of the
/// environment reaches a program that goes online by itself: neither
/// credentials nor redirections.
const KEPT: &[&str] = &[
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
    "NO_PROXY",
    "no_proxy",
    "GIT_SSL_CAINFO",
    "CURL_CA_BUNDLE",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

/// `program` in an empty environment, away from the settings of any project.
pub fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir("/")
        .env_clear()
        .envs(KEPT.iter().filter_map(|k| Some((k, env::var_os(k)?))))
        .env("PATH", SYSTEM_PATH)
        .env("LC_ALL", "C");
    command
}

/// Runs `command` without input, for a limited time and size of answer.
/// `None` when it was too slow, and killed.
pub fn bounded(mut command: Command, patience: Duration, limit: u64) -> io::Result<Option<Output>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Both are read at once: a full pipe would block the program.
    let (tx, rx) = mpsc::channel();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|p| Box::new(p) as _),
        child.stderr.take().map(|p| Box::new(p) as _),
    ];
    for (n, pipe) in pipes.into_iter().enumerate() {
        let (tx, mut bytes) = (tx.clone(), Vec::new());
        thread::spawn(move || {
            if let Some(p) = pipe {
                let _ = p.take(limit).read_to_end(&mut bytes);
            }
            let _ = tx.send((n == 0, bytes));
        });
    }
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        match rx.recv_timeout(patience) {
            Ok((true, bytes)) => stdout = bytes,
            Ok((false, bytes)) => stderr = bytes,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(None);
            }
        }
    }
    Ok(Some(Output {
        status: child.wait()?,
        stdout,
        stderr,
    }))
}

/// `program` with the tool that gives it root's rights, if it needs one.
pub fn privileged(program: &Path) -> Result<Vec<PathBuf>, PlanError> {
    if geteuid().is_root() {
        return Ok(vec![program.to_owned()]);
    }
    let mut tools = ["sudo", "doas"].iter().filter_map(|n| system_program(n));
    let tool = tools.next().ok_or(PlanError::NoPrivilege)?;
    Ok(vec![tool, program.to_owned()])
}

pub fn words<P: AsRef<OsStr>>(programs: &[P], args: &[&str]) -> Vec<String> {
    let programs = programs.iter().map(|p| p.as_ref().to_string_lossy().into());
    programs
        .chain(args.iter().map(|a| (*a).to_owned()))
        .collect()
}

/// A manager the user installed for themselves, such as `cargo`. It never gets
/// more rights than theirs, and is the one a shell would start.
#[derive(Debug, Clone)]
pub struct Tool {
    pub path: PathBuf,
}

impl Tool {
    /// Ignores files that someone else could have written.
    pub fn find(name: &str, dirs: &[PathBuf]) -> Option<Self> {
        let me = geteuid().as_raw();
        let safe = |p: &Path| {
            fs::metadata(p).is_ok_and(|m| [0, me].contains(&m.uid()) && m.mode() & 0o002 == 0)
        };
        let mut all = dirs.iter().filter(|d| safe(d)).map(|d| d.join(name));
        let path = all.find(|p| {
            safe(p) && fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
        })?;
        Some(Self { path })
    }

    /// Runs it at the root, away from the settings of any project. It needs the
    /// `PATH` of the user, to find a compiler or an interpreter.
    pub fn output(&self, args: &[&str], env: &[(&str, &str)]) -> io::Result<Output> {
        Command::new(&self.path)
            .args(args)
            .env("LC_ALL", "C")
            .env("NO_COLOR", "1")
            .envs(env.iter().copied())
            .current_dir("/")
            .stdin(Stdio::null())
            .output()
    }

    pub fn text(&self, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        text(self.output(args, env), false)
    }
}

/// Standard output, or the first error line. Some programs answer "nothing"
/// with a failure code: `quiet_failure` accepts it when no error is written.
pub fn text(out: io::Result<Output>, quiet_failure: bool) -> Result<String, String> {
    let out = out.map_err(|e| e.to_string())?;
    if !out.status.success() {
        let errors = plain(&String::from_utf8_lossy(&out.stderr));
        let mut lines = errors.lines().map(str::trim).filter(|l| !l.is_empty());
        let first = lines.clone().find(|l| !l.starts_with("warning:"));
        match first.or_else(|| lines.next()) {
            Some(line) => return Err(line.to_owned()),
            None if !quiet_failure => return Err(out.status.to_string()),
            None => {}
        }
    }
    Ok(plain(&String::from_utf8_lossy(&out.stdout)))
}

/// Without colors and links, in case a configuration file forces them.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                chars.by_ref().find(|c| ('@'..='~').contains(c));
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn decorations_are_removed() {
        let s = "\x1b]8;;https://x\x1b\\\x1b[1;35maur\x1b[0m\x1b]8;;\x07/a\x1b[";
        assert_eq!(super::plain(s), "aur/a");
    }
}
