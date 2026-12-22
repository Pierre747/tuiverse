//! AUR, through Paru or Yay. Both take the same options and answer in nearly
//! the same form. They run as the user and are only asked for information.

use std::{collections::BTreeMap, path::PathBuf};

use tuiverse_core::{
    adapter::{Checked, Found},
    model::ManagerId,
    store::AurHelper,
};

use crate::{
    command::{output, system_program, text},
    pacman::{newer, parse_search},
};

pub struct Aur {
    pub name: &'static str,
    pub program: PathBuf,
}

/// One package as `-Si` describes it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Info {
    name: String,
    version: String,
    description: String,
    votes: Option<u32>,
    out_of_date: bool,
}

impl Aur {
    pub fn detect(choice: AurHelper) -> Option<Self> {
        let names: &[&'static str] = match choice {
            AurHelper::Auto => &["paru", "yay"],
            AurHelper::Paru => &["paru"],
            AurHelper::Yay => &["yay"],
            AurHelper::None => &[],
        };
        names.iter().find_map(|name| {
            let program = system_program(name)?;
            Some(Self { name, program })
        })
    }

    pub fn search(&self, manager: &ManagerId, terms: &[String]) -> Result<Vec<Found>, String> {
        let mut args = vec![
            "-Ss",
            "--aur",
            "--color",
            "never",
            "--searchby",
            "name-desc",
        ];
        if self.name == "yay" {
            args.push("--doublelineresults");
        }
        args.push("--");
        args.extend(terms.iter().map(String::as_str));
        let out = text(output(&self.program, &args), true)?;
        Ok(parse_search(manager, &out))
    }

    /// Packages the AUR does not have are left out.
    pub fn named(&self, manager: &ManagerId, names: &[String]) -> Result<Vec<Found>, String> {
        let info = self.info(names)?;
        Ok(info
            .into_iter()
            .map(|i| Found {
                manager: manager.clone(),
                repository: "aur".into(),
                name: i.name,
                version: i.version,
                description: i.description,
                installed: None,
                votes: i.votes,
                out_of_date: i.out_of_date,
            })
            .collect())
    }

    /// `installed`: name to version.
    pub fn check(
        &self,
        installed: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, Checked>, String> {
        let names: Vec<String> = installed.keys().cloned().collect();
        let mut out = BTreeMap::new();
        for i in self.info(&names)? {
            let Some(current) = installed.get(&i.name) else {
                continue;
            };
            let available = newer(&i.version, current)?.then(|| i.version.clone());
            if available.is_none() && follows_a_repository(&i.name) {
                // The AUR shows the version of the day the recipe was edited.
                continue;
            }
            out.insert(
                i.name,
                Checked {
                    installed: current.clone(),
                    available,
                    ignored: false,
                },
            );
        }
        Ok(out)
    }

    fn info(&self, names: &[String]) -> Result<Vec<Info>, String> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["-Si", "--aur", "--color", "never", "--"];
        args.extend(names.iter().map(String::as_str));
        let out = output(&self.program, &args);
        // A missing package makes the whole command fail: keep the others.
        let found = out
            .as_ref()
            .map(|o| parse_info(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default();
        if found.is_empty() {
            text(out, false)?;
        }
        Ok(found)
    }
}

/// Built from the latest commit, so that version numbers prove nothing.
pub fn follows_a_repository(name: &str) -> bool {
    ["-git", "-svn", "-hg", "-bzr", "-cvs", "-darcs", "-fossil"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

pub(crate) fn parse_info(out: &str) -> Vec<Info> {
    let mut all: Vec<Info> = Vec::new();
    for line in out.lines() {
        // Continued values are indented.
        let Some((key, value)) = line.split_once(':').filter(|_| !line.starts_with(' ')) else {
            continue;
        };
        let value = value.trim();
        if key.trim() == "Name" {
            all.push(Info {
                name: value.into(),
                ..Info::default()
            });
        }
        let Some(i) = all.last_mut() else { continue };
        match key.trim().to_ascii_lowercase().replace(' ', "-").as_str() {
            "version" => i.version = value.into(),
            "description" if value != "None" => i.description = value.into(),
            "votes" => i.votes = value.parse().ok(),
            "out-of-date" => i.out_of_date = value != "No",
            _ => {}
        }
    }
    all.retain(|i| !i.name.is_empty() && !i.version.is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Form taken from `printInfo` (Yay) and `print_aur_info` (Paru).
    #[test]
    fn both_helpers_are_understood() {
        let paru = "Repository      : aur\nName            : a-bin\nVersion         : 2:1.0-1\nDescription     : Tool: small\nURL             : https://x\nDepends On      : glibc\n                  Name : trap\nVotes           : 12\nOut Of Date     : No\n\nRepository      : aur\nName            : b\nVersion         : 3-1\nVotes           : 0\nOut Of Date     : Sun, 1 Jan 2025\n";
        let yay = "Repository                    : aur\nName                          : a-bin\nVersion                       : 2:1.0-1\nDescription                   : Tool: small\nVotes                         : 12\nOut-of-date                   : No\n\nRepository                    : aur\nName                          : b\nVersion                       : 3-1\nDescription                   : None\nVotes                         : 0\nOut-of-date                   : 2025-01-01\n";
        assert_eq!(parse_info(paru), parse_info(yay));
        let all = parse_info(paru);
        assert_eq!(all.len(), 2);
        assert_eq!(
            all[0],
            Info {
                name: "a-bin".into(),
                version: "2:1.0-1".into(),
                description: "Tool: small".into(),
                votes: Some(12),
                out_of_date: false,
            }
        );
        assert!(all[1].out_of_date);
    }
}
