//! Runs the few system programs adapters need. No shell, no `PATH` lookup.

use std::{
    ffi::OsStr,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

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
    Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
}
