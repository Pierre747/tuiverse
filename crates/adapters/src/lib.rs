//! One module per package manager. To add one, implement
//! [`tuiverse_core::adapter::PackageManager`] and register it in [`available`].

mod command;
pub mod pacman;

use std::path::PathBuf;

use tuiverse_core::adapter::PackageManager;

/// Managers `doctor` looks for, and whether this version can read them.
const KNOWN: &[&str] = &[
    "pacman",
    "paru",
    "yay",
    "apt",
    "dnf",
    "zypper",
    "apk",
    "xbps-install",
    "emerge",
    "nix",
    "brew",
    "port",
    "cargo",
    "pipx",
    "uv",
    "npm",
    "go",
    "flatpak",
    "snap",
];

pub fn available() -> Vec<Box<dyn PackageManager>> {
    let mut out: Vec<Box<dyn PackageManager>> = Vec::new();
    if let Some(p) = pacman::Pacman::detect() {
        out.push(Box::new(p));
    }
    out
}

/// Known managers present on this machine: name, path, supported or not.
pub fn detected(dirs: &[PathBuf]) -> Vec<(&'static str, PathBuf, bool)> {
    let supported: Vec<_> = available().iter().map(|m| m.id().0).collect();
    KNOWN
        .iter()
        .filter_map(|name| {
            let path = dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())?;
            Some((*name, path, supported.iter().any(|s| s == name)))
        })
        .collect()
}
