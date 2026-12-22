//! Keys the user may change. The interface knows each command by its usual key;
//! a [`Keymap`] translates what is typed, and what is shown.

use std::collections::{BTreeMap, HashMap};

use crate::lang::{Lang, Text, pair, t};

/// Name in `[keys]`, usual key. Enter, Tab, Esc and arrows never change.
const COMMANDS: [(&str, char); 23] = [
    ("quit", 'q'),
    ("help", '?'),
    ("search", '/'),
    ("down", 'j'),
    ("up", 'k'),
    ("first", 'g'),
    ("last", 'G'),
    ("details", 'l'),
    ("list", 'h'),
    ("sort", 's'),
    ("scan", 'r'),
    ("check", 'v'),
    ("install", 'i'),
    ("upgrade", 'u'),
    ("upstream", 'U'),
    ("remove", 'd'),
    ("favorite", 'f'),
    ("hide", 'x'),
    ("classify", 'c'),
    ("launch-with", 'a'),
    ("note", 'n'),
    ("collections", 't'),
    ("dashboard", 'D'),
];

#[derive(Debug, Clone, Default)]
pub struct Keymap {
    /// Usual key to the chosen one; only what differs.
    chosen: HashMap<char, char>,
}

impl Keymap {
    /// Two commands on one key are refused: one of them removes software.
    pub fn new(lang: Lang, config: &BTreeMap<String, char>) -> Result<Self, String> {
        let mut chosen = HashMap::new();
        for (name, key) in config {
            let usual = COMMANDS.iter().find(|(n, _)| n == name);
            let Some((_, usual)) = usual else {
                let all: Vec<&str> = COMMANDS.iter().map(|(n, _)| *n).collect();
                let what = pair(lang, t(lang, Text::UnknownCommand), name);
                return Err(format!("{what}\n{}", all.join(", ")));
            };
            if key.is_control() || key.is_whitespace() {
                return Err(pair(lang, t(lang, Text::BadKey), name));
            }
            chosen.insert(*usual, *key);
        }
        let map = Self { chosen };
        let mut used: HashMap<char, &str> = HashMap::new();
        for (name, usual) in COMMANDS {
            let key = map.shown(usual);
            if let Some(other) = used.insert(key, name) {
                let both = format!("{key} ({other}, {name})");
                return Err(pair(lang, t(lang, Text::KeyTwice), both));
            }
        }
        Ok(map)
    }

    pub fn shown(&self, usual: char) -> char {
        self.chosen.get(&usual).copied().unwrap_or(usual)
    }

    /// Usual key of the command `typed` stands for.
    pub fn command(&self, typed: char) -> Option<char> {
        let mut all = COMMANDS.iter().map(|(_, usual)| *usual);
        all.find(|usual| self.shown(*usual) == typed)
    }

    /// Same as `keys`, separated by spaces, with those the user chose.
    pub fn label(&self, keys: &str) -> String {
        let word = |w: &str| match (w.chars().next(), w.chars().count()) {
            (Some(c), 1) => self.shown(c).to_string(),
            _ => w.to_owned(),
        };
        keys.split(' ').map(word).collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, char)]) -> Result<Keymap, String> {
        let config = pairs.iter().map(|(n, k)| ((*n).to_owned(), *k)).collect();
        Keymap::new(Lang::En, &config)
    }

    #[test]
    fn changed_keys() {
        let m = map(&[("remove", 'X'), ("favorite", 'd')]).unwrap();
        assert_eq!(m.command('X'), Some('d'));
        assert_eq!(m.command('d'), Some('f'), "never removes any more");
        assert_eq!(m.command('f'), None);
        assert_eq!(m.command('q'), Some('q'));
        assert_eq!(m.label("d ↑ PgUp"), "X ↑ PgUp");
    }

    #[test]
    fn refused() {
        assert!(map(&[]).is_ok());
        assert!(map(&[("remove", 'f')]).is_err());
        assert!(map(&[("explode", 'e')]).is_err());
        assert!(map(&[("remove", '\n')]).is_err());
    }
}
