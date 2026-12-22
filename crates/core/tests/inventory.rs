//! Whole pipeline on a made-up system, with a made-up package manager.

use std::{
    collections::HashSet,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use tuiverse_core::{
    adapter::{
        AdapterError, Operation, Ownership, PackageManager, Plan, PlanError, Query, Search,
        UpdateCheck,
    },
    catalog::Catalog,
    desktop::DesktopEntry,
    inventory::{Inventory, Sources, scan},
    model::*,
    path_scan::SearchDir,
    store::{AnalysisCache, AppChoices, Library},
};

const RATATUI: &[u8] = b"\x7fELF junk /reg/ratatui-0.30.2/src/lib.rs";
const PLAIN: &[u8] = b"\x7fELF nothing to see";

const CATALOG: &str = r#"
id = "bottom"
name = "Bottom"
interface = "tui"
commands = ["btm"]
categories = ["system-monitoring"]
homepage = "https://example.org"
description.en = "Monitor"
packages.fake = ["bottom"]
"#;

struct Fake(Vec<(Package, Vec<PathBuf>)>);

impl PackageManager for Fake {
    fn id(&self) -> ManagerId {
        ManagerId("fake".into())
    }

    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError> {
        let mut o = Ownership::default();
        for (package, files) in &self.0 {
            for f in files.iter().filter(|f| wanted.contains(*f)) {
                o.files.insert(f.clone(), o.packages.len());
            }
            o.packages.push(package.clone());
        }
        Ok(o)
    }

    fn search(&self, _: &Query) -> Search {
        Search::default()
    }

    fn check_updates(&self) -> UpdateCheck {
        UpdateCheck::default()
    }

    fn plan(&self, _: &Operation) -> Result<Plan, PlanError> {
        Err(PlanError::NothingToDo)
    }
}

fn package(name: &str, provides: &[&str], deps: &[&str]) -> Package {
    let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    Package {
        manager: ManagerId("fake".into()),
        name: name.into(),
        version: Some("1-1".into()),
        repository: Repository::Unknown,
        description: None,
        homepage: None,
        architecture: None,
        licenses: vec![],
        dependencies: list(deps),
        provides: list(provides),
        installed_size: None,
        installed_at: None,
    }
}

struct System {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    packages: Vec<(Package, Vec<PathBuf>)>,
    desktop: Vec<DesktopEntry>,
    library: Library,
}

impl System {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for d in ["local", "usr"] {
            fs::create_dir(root.join(d)).unwrap();
        }
        Self {
            _tmp: tmp,
            root,
            packages: vec![],
            desktop: vec![],
            library: Library::default(),
        }
    }

    fn file(&self, path: &str, content: &[u8]) -> PathBuf {
        let p = self.root.join(path);
        fs::write(&p, content).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn scan(&self, cache: &AnalysisCache) -> Inventory {
        let dirs = ["local", "usr"].map(|d| SearchDir {
            path: self.root.join(d),
            in_path: true,
        });
        let managers: Vec<Box<dyn PackageManager>> = vec![Box::new(Fake(self.packages.clone()))];
        scan(&Sources {
            dirs: &dirs,
            desktop: &self.desktop,
            managers: &managers,
            catalog: &Catalog::parse(&[("bottom", CATALOG)]).unwrap(),
            library: &self.library,
            cache,
            exclude: Some(&self.root.join("usr/self")),
        })
    }

    fn apps(&self) -> Vec<Application> {
        self.scan(&AnalysisCache::default()).applications
    }
}

fn by_id<'a>(apps: &'a [Application], id: &str) -> &'a Application {
    apps.iter()
        .find(|a| a.id.to_string() == id)
        .unwrap_or_else(|| {
            let ids: Vec<_> = apps.iter().map(|a| a.id.to_string()).collect();
            panic!("{id} not in {ids:?}")
        })
}

fn verdict(a: &Application) -> (Interface, Confidence) {
    (a.classification.interface, a.classification.confidence)
}

#[test]
fn confirmed_needs_both_package_and_command() {
    let mut s = System::new();
    let btm = s.file("usr/btm", PLAIN);
    let helper = s.file("usr/btm-helper", PLAIN);
    s.packages
        .push((package("bottom-git", &["bottom"], &[]), vec![btm, helper]));
    let apps = s.apps();
    let a = by_id(&apps, "bottom");
    assert_eq!(verdict(a), (Interface::Tui, Confidence::Confirmed));
    assert_eq!(
        a.installations[0].package.as_ref().unwrap().name,
        "bottom-git"
    );
    // Another command of the same package is not the application.
    let h = by_id(&apps, "fake:bottom-git/btm-helper");
    assert_eq!(verdict(h), (Interface::Unknown, Confidence::Unknown));
}

#[test]
fn same_name_from_elsewhere_is_only_probable_and_kept_apart() {
    let mut s = System::new();
    let copy = s.file("local/btm", PLAIN);
    let btm = s.file("usr/btm", PLAIN);
    s.packages
        .push((package("bottom", &[], &[]), vec![btm.clone()]));
    let apps = s.apps();
    assert_eq!(apps.len(), 2);
    let stray = by_id(&apps, &format!("path:{}", copy.display()));
    assert_eq!(verdict(stray), (Interface::Tui, Confidence::Probable));
    let shadowed = &by_id(&apps, "bottom").installations[0].executables[0];
    assert_eq!(
        (&shadowed.path, shadowed.shadowed_by.as_ref()),
        (&btm, Some(&copy))
    );
}

#[test]
fn links_join_the_file_they_point_to() {
    let mut s = System::new();
    let real = s.file("usr/zed.real", RATATUI);
    let link = s.root.join("usr/a-link");
    symlink(&real, &link).unwrap();
    s.packages
        .push((package("zed", &[], &[]), vec![real, link]));
    let apps = s.apps();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name, "zed.real");
    assert_eq!(apps[0].installations[0].executables.len(), 2);
}

#[test]
fn desktop_entries_scripts_and_corrections() {
    let mut s = System::new();
    let term = s.file("usr/term", PLAIN);
    s.file("usr/window", RATATUI);
    let script = s.file("usr/script", b"#!/usr/bin/python3\n");
    s.file("usr/other", b"#!/usr/bin/python3\n");
    s.packages
        .push((package("s", &[], &["python-urwid"]), vec![script]));
    s.desktop = vec![
        DesktopEntry {
            file: "/t.desktop".into(),
            program: term.display().to_string(),
            terminal: true,
        },
        DesktopEntry {
            file: "/w.desktop".into(),
            program: "window".into(),
            terminal: false,
        },
    ];
    let id = |n: &str| format!("path:{}", s.root.join("usr").join(n).display());
    let apps = s.apps();
    let probable = |i| (i, Confidence::Probable);
    assert_eq!(verdict(by_id(&apps, &id("term"))), probable(Interface::Tui));
    assert_eq!(
        verdict(by_id(&apps, &id("window"))),
        probable(Interface::Gui)
    );
    assert_eq!(
        verdict(by_id(&apps, "fake:s/script")),
        probable(Interface::Tui)
    );
    assert_eq!(
        verdict(by_id(&apps, &id("other"))),
        (Interface::Unknown, Confidence::Unknown)
    );

    let choice = AppChoices {
        interface: Some(Interface::Cli),
        hidden: true,
        ..Default::default()
    };
    let term_id = id("term");
    s.library.apps.insert(term_id.clone(), choice);
    let apps = s.apps();
    let a = by_id(&apps, &term_id);
    assert_eq!(
        (verdict(a), a.hidden),
        ((Interface::Cli, Confidence::Manual), true)
    );
}

#[test]
fn cache_is_reused_until_the_file_changes() {
    let s = System::new();
    s.file("usr/x", PLAIN);
    s.file("usr/self", RATATUI);
    let first = s.scan(&AnalysisCache::default());
    assert!(first.cache_changed);
    assert_eq!(first.executables, 1, "the running program is left out");
    let second = s.scan(&first.cache);
    assert!(!second.cache_changed);

    s.file("usr/x", RATATUI);
    let third = s.scan(&second.cache);
    assert!(third.cache_changed);
    assert_eq!(
        verdict(&third.applications[0]),
        (Interface::Tui, Confidence::Probable)
    );
}

#[test]
fn programs_added_by_hand_and_unreadable_ones() {
    let mut s = System::new();
    fs::create_dir(s.root.join("opt")).unwrap();
    s.library.programs = vec![s.file("opt/tool", RATATUI), Path::new("/gone").into()];
    let apps = s.apps();
    assert_eq!(apps.len(), 1);
    assert!(!apps[0].installations[0].executables[0].in_path);
}
