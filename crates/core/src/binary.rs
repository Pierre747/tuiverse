//! Static analysis. Files are read, never executed.

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    sync::LazyLock,
};

use aho_corasick::{AhoCorasick, MatchKind};
use goblin::elf::Elf;
use serde::{Deserialize, Serialize};

use crate::model::Evidence;

/// To be increased whenever results can change, so that cached ones are dropped.
pub const ANALYZER_VERSION: u32 = 1;

/// Larger files are only read up to this size.
const MAX_BYTES: u64 = 256 << 20;

/// Functions a program calls to take over the screen. Being linked to ncurses
/// proves nothing: on Arch, `libtinfo` is ncurses, so `tput` and `fdisk` are too.
const FULL_SCREEN_FUNCTIONS: &[&str] = &["initscr", "newterm", "SLsmg_init_smg", "newtInit"];
const TERMINFO_FUNCTIONS: &[&str] = &["setupterm", "tgetent", "tputs", "tigetstr", "tgetstr"];
const TOOLKIT_LIBRARIES: &[(&str, &str)] = &[
    ("libcdk", "cdk"),
    ("libcwidget", "cwidget"),
    ("libfinal", "finalcut"),
    ("libnotcurses", "notcurses"),
    ("libtermbox", "termbox"),
];

const ALT_SCREEN: &str = "?1049h";
const GO_BUILD_INFO: &str = " Go buildinf:";
/// Go keeps the list of modules in the binary.
const GO_MODULES: &[(&str, &str)] = &[
    ("github.com/charmbracelet/bubbletea", "bubbletea"),
    ("charm.land/bubbletea", "bubbletea"),
    ("github.com/gdamore/tcell", "tcell"),
    ("github.com/rivo/tview", "tview"),
    ("jesseduffield/gocui", "gocui"),
    ("jroimartin/gocui", "gocui"),
    ("awesome-gocui/gocui", "gocui"),
    ("nsf/termbox-go", "termbox-go"),
];
/// Rust panic messages keep crate paths such as `/ratatui-0.30.2/src/`.
const RUST_CRATES: &[(&str, &str)] = &[
    ("/ratatui-", "ratatui"),
    ("/tui-", "tui"),
    ("/crossterm-", "crossterm"),
    ("/termion-", "termion"),
    ("/termwiz-", "termwiz"),
    ("/cursive-", "cursive"),
    ("/cursive_core-", "cursive"),
];

static NEEDLES: LazyLock<AhoCorasick> = LazyLock::new(|| {
    let named = GO_MODULES.iter().chain(RUST_CRATES).map(|(n, _)| *n);
    AhoCorasick::builder()
        .match_kind(MatchKind::LeftmostFirst)
        .build([ALT_SCREEN, GO_BUILD_INFO].into_iter().chain(named))
        .expect("static patterns")
});

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Analysis {
    pub evidence: Vec<Evidence>,
}

pub fn analyze(path: &Path) -> Analysis {
    match read(path) {
        Ok(bytes) => Analysis {
            evidence: evidence(&bytes),
        },
        Err(_) => Analysis {
            evidence: vec![Evidence::Unreadable],
        },
    }
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut head = [0; 4];
    let n = file.read(&mut head)?;
    let mut bytes = head[..n].to_vec();
    let limit = match &head[..n] {
        b"\x7fELF" => MAX_BYTES,
        // For scripts and unknown formats, the first line is enough.
        _ => 256,
    };
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn evidence(bytes: &[u8]) -> Vec<Evidence> {
    if let Some(rest) = bytes.strip_prefix(b"#!") {
        return vec![Evidence::Script(interpreter(rest))];
    }
    if !bytes.starts_with(b"\x7fELF") {
        return Vec::new();
    }
    let mut out = Vec::new();
    // The parser gets untrusted input; a bug there must not end the whole scan.
    let symbols = std::panic::catch_unwind(|| dynamic_evidence(bytes)).unwrap_or_default();
    out.extend(symbols.0);
    out.extend(embedded_evidence(bytes));
    if out.is_empty() && symbols.1 {
        out.push(Evidence::TerminfoOnly);
    }
    out
}

/// Evidence from dynamic linking, and whether terminfo functions are used.
fn dynamic_evidence(bytes: &[u8]) -> (Vec<Evidence>, bool) {
    let Ok(elf) = Elf::parse(bytes) else {
        return Default::default();
    };
    let mut out = Vec::new();
    let mut terminfo = false;
    for sym in elf.dynsyms.iter().filter(|s| s.is_import()) {
        let Some(name) = elf.dynstrtab.get_at(sym.st_name) else {
            continue;
        };
        if FULL_SCREEN_FUNCTIONS.contains(&name) {
            out.push(Evidence::CursesFunction(name.to_owned()));
        }
        terminfo |= TERMINFO_FUNCTIONS.contains(&name);
    }
    for lib in &elf.libraries {
        for (prefix, name) in TOOLKIT_LIBRARIES {
            if lib.starts_with(prefix) {
                out.push(Evidence::TuiFramework((*name).to_owned()));
            }
        }
    }
    (out, terminfo)
}

fn embedded_evidence(bytes: &[u8]) -> Vec<Evidence> {
    let (mut alt_screen, mut is_go) = (false, false);
    let (mut go, mut rust) = (Vec::new(), Vec::new());
    for m in NEEDLES.find_iter(bytes) {
        match m.pattern().as_usize() {
            0 => alt_screen = true,
            1 => is_go = true,
            i if i - 2 < GO_MODULES.len() => push_new(&mut go, GO_MODULES[i - 2].1),
            i => {
                // A crate directory carries its version; other paths do not.
                let rest = &bytes[m.end()..];
                let rest = rest.strip_prefix(b"core-").unwrap_or(rest);
                if rest.first().is_some_and(u8::is_ascii_digit) {
                    push_new(&mut rust, RUST_CRATES[i - 2 - GO_MODULES.len()].1);
                }
            }
        }
    }
    let mut names = rust;
    if is_go {
        names.extend(go);
    }
    names
        .into_iter()
        .map(|n| Evidence::TuiFramework(n.to_owned()))
        .chain(alt_screen.then_some(Evidence::AlternateScreen))
        .collect()
}

fn push_new(list: &mut Vec<&'static str>, name: &'static str) {
    if !list.contains(&name) {
        list.push(name);
    }
}

fn interpreter(rest: &[u8]) -> String {
    let line = rest.split(|b| *b == b'\n').next().unwrap_or_default();
    let line = String::from_utf8_lossy(line);
    let mut words = line.split_whitespace();
    let base = |w: &str| w.rsplit('/').next().unwrap_or(w).to_owned();
    match words.next().map(base) {
        Some(w) if w == "env" => words
            .find(|w| !w.starts_with('-') && !w.contains('='))
            .map(base)
            .unwrap_or(w),
        Some(w) => w,
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_elf(body: &str) -> Vec<u8> {
        [b"\x7fELF".as_slice(), body.as_bytes()].concat()
    }

    #[test]
    fn finds_rust_and_go_frameworks() {
        let rust = fake_elf("/registry/ratatui-core-0.1.0/src/lib.rs");
        assert_eq!(evidence(&rust), [Evidence::TuiFramework("ratatui".into())]);

        let go = fake_elf("\u{ff} Go buildinf: dep\tgithub.com/gdamore/tcell/v2 \x1b[?1049h");
        assert_eq!(
            evidence(&go),
            [
                Evidence::TuiFramework("tcell".into()),
                Evidence::AlternateScreen
            ]
        );
    }

    #[test]
    fn a_mention_is_not_a_dependency() {
        assert!(evidence(&fake_elf("see github.com/gdamore/tcell")).is_empty());
        assert!(evidence(&fake_elf("/usr/share/tui-themes /crossterm-doc/")).is_empty());
    }

    #[test]
    fn reads_shebangs() {
        for (line, want) in [
            ("#!/usr/bin/python3 -O\n", "python3"),
            ("#! /usr/bin/env -S A=1 vd -p\nx", "vd"),
            ("#!", ""),
        ] {
            assert_eq!(evidence(line.as_bytes()), [Evidence::Script(want.into())]);
        }
    }

    #[test]
    fn survives_truncated_and_random_files() {
        let real = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        for len in [4, 16, 63, 64, 65, 500, 5000, real.len() / 2] {
            evidence(&real[..len]);
        }
        // Deterministic corruption of the headers.
        for seed in 0..200usize {
            let mut b = real[..real.len().min(200_000)].to_vec();
            for i in 0..16 {
                let at = 4 + (seed * 7919 + i * 104_729) % 1020;
                b[at] = (seed * 31 + i * 17) as u8;
            }
            evidence(&b);
        }
    }
}
