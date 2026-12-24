//! The catalog as the project publishes it, read by the `curl` or `wget` of the
//! system. The address is always the same, and nothing about this machine is sent.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use crate::command::{bounded, quiet, system_program, text};

pub const CATALOG: &str = "https://raw.githubusercontent.com/Pierre747/tuiverse/catalog/v1.json";

const PATIENCE: Duration = Duration::from_secs(20);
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
    let (program, curl) = tool().ok_or(DownloadError::NoTool)?;
    let command = match curl {
        true => with_curl(&program, CATALOG),
        false => with_wget(&program, CATALOG),
    };
    let failed = DownloadError::Failed;
    let out = bounded(command, PATIENCE, LIMIT).map_err(|e| failed(e.to_string()))?;
    text(Ok(out.ok_or(DownloadError::TooSlow)?), false).map_err(failed)
}

/// Without the user's settings, redirections, or any protocol but https.
fn with_curl(program: &Path, url: &str) -> Command {
    let mut command = quiet(program);
    command.args(["--disable", "--silent", "--show-error", "--fail"]);
    command.args(["--proto", "=https", "--url", url]);
    command
}

fn with_wget(program: &Path, url: &str) -> Command {
    let mut command = quiet(program);
    command.args(["--no-config", "--no-verbose", "--tries=1"]);
    command.args(["--max-redirect=0", "--output-document=-", url]);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https() {
        if let Some(curl) = system_program("curl") {
            let command = with_curl(&curl, "file:///etc/passwd");
            let out = bounded(command, PATIENCE, LIMIT).unwrap().unwrap();
            assert!(!out.status.success() && out.stdout.is_empty());
        }
        assert!(CATALOG.starts_with("https://"));
    }
}
