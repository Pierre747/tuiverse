//! Entry point of `fuzz/`: every reader of text that comes from a manager.

use tuiverse_core::model::{ManagerId, Package, Repository};

use crate::{apt, aur, brew, cargo, dnf, flatpak, go, pacman, python, upstream};

pub fn text(s: &str) {
    apt::parse_status(s);
    apt::parse_policy(s);
    apt::parse_simulation(s);
    aur::parse_info(s);
    brew::parse_dry_run(s);
    if let Ok(v) = serde_json::from_str(s) {
        brew::parse_info(&v);
        brew::parse_outdated(&v);
    }
    let _ = cargo::parse(s);
    dnf::parse_needed(s);
    flatpak::parse_list(s);
    go::parse(s);
    pacman::parse_search(&ManagerId("pacman".into()), s);
    pacman::SyncList::parse(s, s);
    let mut package = Package {
        manager: ManagerId("pipx".into()),
        name: String::new(),
        version: None,
        repository: Repository::Unknown,
        description: None,
        homepage: None,
        architecture: None,
        licenses: Vec::new(),
        dependencies: Vec::new(),
        provides: Vec::new(),
        installed_size: None,
        installed_at: None,
    };
    python::asked_uv(s);
    python::asked_pipx(s);
    python::read_metadata(s, &mut package);
    for line in s.lines() {
        cargo::parse_search(line);
        pacman::parse_print(line);
        pacman::parse_upgrade(line);
        python::parse_outdated(line);
    }
    let tags: Vec<String> = s.lines().map(str::to_owned).collect();
    upstream::latest(&tags, &["name", "é"]);
}
