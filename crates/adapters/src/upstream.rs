//! Latest version announced by a project itself: the tags of its repository,
//! read by the `git` of the system. Nothing is downloaded but their names.

use std::{path::Path, time::Duration};

use crate::command::{bounded, quiet, system_program, text};

const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamError {
    NoGit,
    TooSlow,
    Failed(String),
}

/// Tags of the repository at `url`.
pub fn tags(url: &str) -> Result<Vec<String>, UpstreamError> {
    let git = system_program("git").ok_or(UpstreamError::NoGit)?;
    list(&git, url, "https")
}

fn list(git: &Path, url: &str, protocol: &str) -> Result<Vec<String>, UpstreamError> {
    let failed = |e: std::io::Error| UpstreamError::Failed(e.to_string());
    let mut command = quiet(git);
    command
        .args(["ls-remote", "--tags", "--refs", "--", url])
        .env("GIT_ALLOW_PROTOCOL", protocol)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        // A repository that asks for a password is one we cannot read.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "/bin/false");
    let out = bounded(command, PATIENCE, 16 << 20).map_err(failed)?;
    let out = out.ok_or(UpstreamError::TooSlow)?;
    let out = text(Ok(out), false).map_err(UpstreamError::Failed)?;
    Ok(out
        .lines()
        .filter_map(|l| l.split_once("\trefs/tags/"))
        .map(|(_, tag)| tag.to_owned())
        .collect())
}

/// Highest released version among `tags`. `names` are the prefixes the project
/// may use, as in `lazygit-v1.2`. `None` when the tags do not tell: previews
/// and other components are left out, and mixed schemes are not compared.
pub fn latest(tags: &[String], names: &[&str]) -> Option<String> {
    let mut versions: Vec<(Vec<u64>, Option<char>, &str)> = tags
        .iter()
        .filter_map(|t| {
            let shown = version_part(t, names);
            let (numbers, letter) = parse(shown)?;
            Some((numbers, letter, shown))
        })
        .collect();
    // `20190101` then `1.0`, or the reverse: the highest is not the latest.
    let dated = versions.iter().filter(|v| v.0[0] >= 1900).count();
    if dated != 0 && dated != versions.len() {
        return None;
    }
    versions.sort();
    versions.last().map(|v| v.2.to_owned())
}

fn version_part<'a>(tag: &'a str, names: &[&str]) -> &'a str {
    let rest = names
        .iter()
        .chain(&["release", "version"])
        .find_map(|n| {
            let head = tag.get(..n.len())?;
            let rest = tag[n.len()..].strip_prefix(['-', '_', '/'])?;
            head.eq_ignore_ascii_case(n).then_some(rest)
        })
        .unwrap_or(tag);
    rest.strip_prefix(['v', 'V']).unwrap_or(rest)
}

/// Numbers, then at most one letter, as in tmux `3.5a`.
fn parse(version: &str) -> Option<(Vec<u64>, Option<char>)> {
    let letter = version.chars().last().filter(char::is_ascii_lowercase);
    let numbers = match letter {
        Some(_) => &version[..version.len() - 1],
        None => version,
    };
    let numbers = numbers.split('.').map(|n| {
        let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| n.parse().ok()).flatten()
    });
    Some((numbers.collect::<Option<Vec<u64>>>()?, letter))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    fn pick(tags: &[&str], names: &[&str]) -> Option<String> {
        let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
        latest(&tags, names)
    }

    #[test]
    fn highest_release() {
        let v = |tags: &[&str]| pick(tags, &["lazygit"]);
        assert_eq!(v(&["v1.9.0", "v1.10.0", "v1.2"]).unwrap(), "1.10.0");
        assert_eq!(v(&["3.4", "3.5", "3.5a"]).unwrap(), "3.5a");
        assert_eq!(
            v(&["1.0", "2.0-rc1", "2.0-beta", "2.0b1", "nightly"]).unwrap(),
            "1.0"
        );
        assert_eq!(v(&["LazyGit-v2.0", "other-v9.0"]).unwrap(), "2.0");
        assert_eq!(v(&["2024.01", "2023.12"]).unwrap(), "2024.01");
    }

    #[test]
    fn unknown_rather_than_wrong() {
        for tags in [
            &[][..],
            &["latest", "v", "1..2", "é", "99999999999999999999999"],
            &["20190101", "1.0"],
        ] {
            assert_eq!(pick(tags, &["é"]), None, "{tags:?}");
        }
    }

    /// With the real `git`, on a repository made for the occasion.
    #[test]
    fn reads_the_tags_of_a_repository() {
        let Some(git) = system_program("git") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let run = |args: &[&str]| {
            let done = Command::new(&git)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        run(&["init", "-q"]);
        run(&["commit", "-q", "--allow-empty", "--no-gpg-sign", "-m", "x"]);
        run(&["tag", "--no-sign", "v1.0"]);
        run(&["tag", "--no-sign", "-a", "-m", "x", "v1.1"]);
        let url = format!("file://{}", dir.path().display());
        assert_eq!(list(&git, &url, "file").unwrap(), ["v1.0", "v1.1"]);
        // Only https outside tests, whatever the catalog says.
        let refused = list(&git, &url, "https");
        assert!(matches!(refused, Err(UpstreamError::Failed(_))));
        let refused = list(&git, "ext::touch /tmp/x", "https");
        assert!(matches!(refused, Err(UpstreamError::Failed(_))));
    }
}
