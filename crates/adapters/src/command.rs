//! Runs the few system programs adapters need. No shell, no `PATH` lookup.

use std::{
    ffi::OsStr,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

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
