//! `tuiverse doctor`: what the engine sees of this machine.

use std::{collections::HashMap, env::consts::ARCH, fs, path::PathBuf};

use serde::Serialize;
use tuiverse_core::{
    adapter::{AdapterWarning, Notice},
    inventory::Inventory,
    path_scan::PathIssue,
    store::Library,
};

use crate::{
    engine::Engine,
    lang::{Lang, Text, pair, t},
    report::{self, Fields},
};

#[derive(Serialize)]
struct Report {
    system: Option<String>,
    distribution: Option<String>,
    architecture: &'static str,
    managers: Vec<Manager>,
    directories: Vec<PathBuf>,
    catalog_entries: usize,
    library: PathBuf,
    cache: PathBuf,
    issues: Vec<String>,
}

#[derive(Serialize)]
struct Manager {
    name: &'static str,
    path: PathBuf,
    supported: bool,
}

pub fn run(app: &Engine, inventory: &Inventory, json: bool) -> String {
    let lang = app.lang;
    let l = |k| t(lang, k);
    let os = os_release();
    let directories: Vec<PathBuf> = app.search.iter().map(|d| d.path.clone()).collect();
    let path_issues = app.issues.iter().map(|i| match i {
        PathIssue::Relative(p) => (p, Text::PathRelative),
        PathIssue::Missing(p) => (p, Text::PathMissing),
        PathIssue::Unreadable(p) => (p, Text::PathUnreadable),
        PathIssue::WorldWritable(p) => (p, Text::PathWritable),
    });
    let mut issues: Vec<String> = path_issues
        .map(|(p, k)| format!("\"{}\": {}", p.display(), l(k)))
        .collect();
    issues.extend(crate::ui::check_config(app).err());
    issues.extend(
        inventory
            .failures
            .iter()
            .map(|(m, e)| format!("{}: {e}", m.0)),
    );
    issues.extend(
        inventory
            .warnings
            .iter()
            .map(|(m, w)| format!("{}: {}", m.0, describe(lang, w))),
    );
    let r = Report {
        system: os.get("PRETTY_NAME").cloned(),
        distribution: os.get("ID").cloned(),
        architecture: ARCH,
        managers: tuiverse_adapters::detected(&directories, app.managers())
            .into_iter()
            .map(|(name, path, supported)| Manager {
                name,
                path,
                supported,
            })
            .collect(),
        directories,
        catalog_entries: app.catalog.len(),
        library: Library::path(&app.dirs),
        cache: app.dirs.cache.clone(),
        issues,
    };
    if json {
        return report::json(r);
    }
    let system = r.system.unwrap_or_else(|| l(Text::Unknown).into());
    let mut f = Fields::new();
    f.add(l(Text::System), format!("{system} ({ARCH})"));
    if r.managers.is_empty() {
        f.add(l(Text::Managers), l(Text::NoIssue).into());
    }
    f.list(
        l(Text::Managers),
        r.managers.iter().map(|m| {
            let state = if m.supported {
                Text::Supported
            } else {
                Text::NotSupported
            };
            format!("{} ({})", m.name, l(state))
        }),
    );
    f.list(
        l(Text::Directories),
        r.directories.iter().map(|d| d.display().to_string()),
    );
    f.add(
        l(Text::Catalog),
        format!("{} {}", r.catalog_entries, l(Text::Entries)),
    );
    f.list(
        l(Text::Files),
        [&r.library, &r.cache]
            .into_iter()
            .map(|p| p.display().to_string()),
    );
    if r.issues.is_empty() {
        f.add(l(Text::Issues), l(Text::NoIssue).into());
    }
    f.list(l(Text::Issues), r.issues.into_iter());
    f.render(0)
}

pub fn describe(lang: Lang, w: &AdapterWarning) -> String {
    match w {
        AdapterWarning::MissingRepositoryDatabases(names) => {
            format!("{} ({})", t(lang, Text::MissingDatabases), names.join(", "))
        }
        AdapterWarning::RepositoriesUnavailable(e) => {
            pair(lang, t(lang, Text::RepositoriesUnavailable), e)
        }
        AdapterWarning::UnreadableEntry(e) => pair(lang, t(lang, Text::UnreadableEntry), e),
    }
}

pub fn notice(lang: Lang, n: &Notice) -> String {
    match n {
        Notice::Failed { source, reason } => format!("{source}: {reason}"),
        Notice::NotRefreshed { missing_tool } => {
            format!("{} {missing_tool}", t(lang, Text::NotRefreshed))
        }
        Notice::NoHelper { packages } => format!("{packages} {}", t(lang, Text::NoHelper)),
    }
}

fn os_release() -> HashMap<String, String> {
    fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.trim_matches(['"', '\'']).to_owned()))
        .collect()
}
