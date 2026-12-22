//! A selection of applications, to install again on another machine.
//!
//! It names packages, never commands. Profiles stay out: they may hold secrets.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    model::Application,
    store::{AppChoices, Library},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub version: u32,
    #[serde(default)]
    pub applications: Vec<Selected>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selected {
    pub id: String,
    pub manager: String,
    pub package: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub collections: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Selection {
    const VERSION: u32 = 1;

    /// Also returns the names of applications no package manager installed.
    pub fn of(apps: &[&Application], library: &Library, notes: bool) -> (Self, Vec<String>) {
        let mut left_out = Vec::new();
        let applications = apps.iter().filter_map(|a| {
            let id = a.id.to_string();
            let Some(p) = a.package() else {
                left_out.push(a.name.clone());
                return None;
            };
            let choices = library.apps.get(&id).cloned().unwrap_or_default();
            Some(Selected {
                id,
                manager: p.manager.0.clone(),
                package: p.name.clone(),
                favorite: choices.favorite,
                collections: choices.collections,
                note: if notes { choices.note } else { String::new() },
            })
        });
        let applications = applications.collect();
        let version = Self::VERSION;
        (
            Self {
                version,
                applications,
            },
            left_out,
        )
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let s: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if s.version != Self::VERSION {
            return Err(format!("version {}", s.version));
        }
        let name = |c: char| c.is_ascii_alphanumeric() || "@._+-".contains(c);
        for a in &s.applications {
            let bad_name = a.package.is_empty()
                || a.package.starts_with(['-', '.'])
                || !a.package.chars().all(name);
            let mut texts = a.collections.iter().chain([&a.id, &a.manager, &a.note]);
            if bad_name || a.id.is_empty() || texts.any(|t| t.chars().any(char::is_control)) {
                return Err(format!("{:?}: {:?}", a.id, a.package));
            }
        }
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("plain strings always serialize")
    }
}

impl Selected {
    /// Adds what the file says; what the user already chose stays.
    pub fn merge_into(&self, choices: &mut AppChoices) {
        choices.favorite |= self.favorite;
        choices.collections.extend(self.collections.iter().cloned());
        if choices.note.is_empty() {
            choices.note.clone_from(&self.note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_merge() {
        let one = Selected {
            id: "btop".into(),
            manager: "pacman".into(),
            package: "btop".into(),
            favorite: true,
            collections: ["work".to_owned()].into(),
            note: "\"quoted\" \\ #".into(),
        };
        let s = Selection {
            version: 1,
            applications: vec![one.clone()],
        };
        assert_eq!(Selection::parse(&s.to_toml()).unwrap(), s);
        let mut mine = AppChoices {
            note: "mine".into(),
            collections: ["home".to_owned()].into(),
            ..Default::default()
        };
        one.merge_into(&mut mine);
        assert!(mine.favorite && mine.note == "mine" && mine.collections.len() == 2);
        for bad in ["", "version = 2", "version = 1\ncommand = \"x\"", "\0"] {
            assert!(Selection::parse(bad).is_err(), "{bad}");
        }
        for package in ["", "-R", "--root=/", "a b", "../x", "a\n"] {
            let mut s = s.clone();
            s.applications[0].package = package.into();
            assert!(Selection::parse(&s.to_toml()).is_err(), "{package}");
        }
    }
}
