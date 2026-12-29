//! What the project publishes, read by the `curl` or `wget` of the system: its
//! catalog and its releases. The addresses are the same for everyone, and nothing
//! about this machine is sent.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use crate::command::{bounded, quiet, system_program, text};

pub const CATALOG: &str = "https://raw.githubusercontent.com/Pierre747/tuiverse/catalog/v1.json";

const RELEASES: &str = "https://github.com/Pierre747/tuiverse/releases";

pub(crate) const PATIENCE: Duration = Duration::from_secs(20);
/// For a release. Curl gives up sooner when nothing comes.
const LONG: Duration = Duration::from_secs(300);
/// About ten times today's files, unpacked.
pub(crate) const LARGEST: u64 = 64 << 20;
/// About seventy times today's catalog.
const LIMIT: u64 = 4 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    NoTool,
    TooSlow,
    Failed(String),
}

fn tool() -> Option<(PathBuf, bool)> {
    let curl = system_program("curl").map(|p| (p, true));
    curl.or_else(|| system_program("wget").map(|p| (p, false)))
}

/// Whether the system has what it takes.
pub fn possible() -> bool {
    tool().is_some()
}

pub fn catalog() -> Result<String, DownloadError> {
    fetch(CATALOG, false, PATIENCE, LIMIT).map(plain)
}

/// Checksums of the latest release: the names of its files tell its version.
pub fn sums() -> Result<String, DownloadError> {
    let url = format!("{RELEASES}/latest/download/SHA256SUMS");
    fetch(&url, true, PATIENCE, LIMIT).map(plain)
}

/// One file of a release.
pub fn asset(version: &str, name: &str) -> Result<Vec<u8>, DownloadError> {
    let url = format!("{RELEASES}/download/v{version}/{name}");
    fetch(&url, true, LONG, LARGEST)
}

fn plain(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `follow`: GitHub keeps the files of releases at another address.
fn fetch(url: &str, follow: bool, wait: Duration, max: u64) -> Result<Vec<u8>, DownloadError> {
    let (program, curl) = tool().ok_or(DownloadError::NoTool)?;
    let command = match curl {
        true => with_curl(&program, url, follow),
        false => with_wget(&program, url, follow),
    };
    let failed = DownloadError::Failed;
    let out = bounded(command, wait, max).map_err(|e| failed(e.to_string()))?;
    let out = out.ok_or(DownloadError::TooSlow)?;
    match out.status.success() {
        true => Ok(out.stdout),
        false => Err(failed(text(Ok(out), false).err().unwrap_or_default())),
    }
}

/// Without the user's settings, or any protocol but https.
fn with_curl(program: &Path, url: &str, follow: bool) -> Command {
    let mut command = quiet(program);
    command.args(["--disable", "--silent", "--show-error", "--fail"]);
    command.args(["--connect-timeout", "15"]);
    command.args(["--speed-limit", "1000", "--speed-time", "20"]);
    if follow {
        command.args(["--location", "--max-redirs", "5"]);
    }
    command.args(["--proto", "=https", "--proto-redir", "=https", "--url", url]);
    command
}

fn with_wget(program: &Path, url: &str, follow: bool) -> Command {
    let mut command = quiet(program);
    command.args(["--no-config", "--no-verbose", "--tries=1", "--timeout=20"]);
    let redirections = if follow { 5 } else { 0 };
    command.arg(format!("--max-redirect={redirections}"));
    command.args(["--output-document=-", url]);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https() {
        if let Some(curl) = system_program("curl") {
            let command = with_curl(&curl, "file:///etc/passwd", true);
            let out = bounded(command, PATIENCE, LIMIT).unwrap().unwrap();
            assert!(!out.status.success() && out.stdout.is_empty());
        }
        assert!(
            [CATALOG, RELEASES]
                .iter()
                .all(|u| u.starts_with("https://"))
        );
    }
}
