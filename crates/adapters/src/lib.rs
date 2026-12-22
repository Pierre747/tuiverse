//! One module per package manager. To add one, implement
//! [`tuiverse_core::adapter::PackageManager`] and register it in [`available`].

mod aur;
mod command;
pub mod pacman;
pub mod upstream;

use std::path::{Path, PathBuf};

use tuiverse_core::{adapter::PackageManager, store::AurHelper};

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

/// `cache` is a private directory where adapters may keep their own files.
pub fn available(cache: &Path, aur: AurHelper) -> Vec<Box<dyn PackageManager>> {
    let mut out: Vec<Box<dyn PackageManager>> = Vec::new();
    if let Some(p) = pacman::Pacman::detect(cache, aur) {
        out.push(Box::new(p));
    }
    out
}

/// Known managers present on this machine: name, path, supported or not.
pub fn detected(
    dirs: &[PathBuf],
    managers: &[Box<dyn PackageManager>],
) -> Vec<(&'static str, PathBuf, bool)> {
    let supported: Vec<_> = managers.iter().flat_map(|m| m.tools()).collect();
    KNOWN
        .iter()
        .filter_map(|name| {
            let path = dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())?;
            Some((*name, path, supported.iter().any(|s| s == name)))
        })
        .collect()
}
