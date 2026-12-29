//! One module per package manager. To add one, implement
//! [`tuiverse_core::adapter::PackageManager`] and register it in [`available`].

mod apt;
mod aur;
mod brew;
mod cargo;
mod command;
mod dnf;
pub mod download;
mod flatpak;
#[cfg(fuzzing)]
pub mod fuzzing;
mod go;
mod npm;
pub mod own;
pub mod pacman;
mod python;
mod source;
pub mod upstream;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use tuiverse_core::{adapter::PackageManager, store::AurHelper};

pub use command::within;
use command::{Tool, system_program};
use source::Adapter;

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

/// Where to look for managers and their packages.
pub struct Places<'a> {
    /// Private directory where adapters may keep their own files.
    pub cache: &'a Path,
    pub home: Option<&'a Path>,
    /// `~/.local/share`, or what replaces it.
    pub data: &'a Path,
    /// Directories of programs, in the order of the `PATH`.
    pub dirs: &'a [PathBuf],
    /// Variables that move the files of a manager. Absolute paths only.
    pub env: HashMap<&'a str, PathBuf>,
}

/// Variables [`Places::env`] may hold.
pub const VARIABLES: &[&str] = &[
    "CARGO_HOME",
    "CARGO_INSTALL_ROOT",
    "PIPX_HOME",
    "UV_TOOL_DIR",
];

/// The manager of the system first: at most one, the one that owns its files.
pub fn available(p: &Places, aur: AurHelper) -> Vec<Box<dyn PackageManager>> {
    let mut out: Vec<Box<dyn PackageManager>> = Vec::new();
    if let Some(m) = pacman::Pacman::detect(p.cache, aur) {
        out.push(Box::new(m));
    } else if let Some(m) = apt::Apt::detect(p.cache) {
        out.push(Box::new(m));
    } else if let Some(m) = dnf::Dnf::detect() {
        out.push(Box::new(m));
    }
    let tool = |name| Tool::find(name, p.dirs);
    if let Some(program) = system_program("flatpak") {
        let roots = flatpak::roots(p.data);
        out.push(Box::new(Adapter(flatpak::Flatpak { program, roots })));
    }
    if let Some(tool) = tool("brew")
        // `prefix/bin/brew`: also where everything else is.
        && let Some(prefix) = tool.path.ancestors().nth(2)
    {
        let prefix = prefix.to_owned();
        out.push(Box::new(Adapter(brew::Brew { tool, prefix })));
    }
    if let Some(home) = p.home {
        let root = cargo::root(&p.env, home);
        let tool = tool("cargo");
        if tool.is_some() || root.join(".crates2.json").is_file() {
            out.push(Box::new(Adapter(cargo::Cargo { root, tool })));
        }
    }
    let pipx = match (p.env.get("PIPX_HOME"), p.home) {
        (Some(dir), _) => dir.join("venvs"),
        // Its directory before 1.3, still used when it exists.
        (None, Some(home)) if home.join(".local/pipx/venvs").is_dir() => {
            home.join(".local/pipx/venvs")
        }
        _ => p.data.join("pipx/venvs"),
    };
    let uv = p.env.get("UV_TOOL_DIR").cloned();
    let uv = uv.unwrap_or_else(|| p.data.join("uv/tools"));
    for (kind, name, root) in [
        (python::Kind::Pipx, "pipx", pipx),
        (python::Kind::Uv, "uv", uv),
    ] {
        let tool = tool(name);
        if tool.is_some() || root.is_dir() {
            out.push(Box::new(Adapter(python::Python { kind, root, tool })));
        }
    }
    if let Some(tool) = tool("npm") {
        out.push(Box::new(Adapter(npm::Npm { tool: Some(tool) })));
    }
    if let Some(tool) = tool("go") {
        out.push(Box::new(Adapter(go::Go { tool })));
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
