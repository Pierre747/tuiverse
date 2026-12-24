//! Assembles executables, packages, catalog and evidence into applications.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use crate::{
    adapter::{AdapterError, AdapterWarning, PackageManager},
    binary::{self, Analysis},
    catalog::{Catalog, Entry},
    classify::classify,
    desktop::DesktopEntry,
    model::*,
    path_scan::{self, SearchDir},
    store::{AnalysisCache, Library, Stamp},
};

/// Libraries that let a script draw a full-screen interface.
const TUI_DEPENDENCIES: &[&str] = &[
    "python-textual",
    "python-urwid",
    "python-asciimatics",
    "python-npyscreen",
    // Debian, then PyPI and npm.
    "python3-textual",
    "python3-urwid",
    "textual",
    "urwid",
    "asciimatics",
    "npyscreen",
    "blessed",
    "neo-blessed",
];

pub struct Sources<'a> {
    pub dirs: &'a [SearchDir],
    pub desktop: &'a [DesktopEntry],
    pub managers: &'a [Box<dyn PackageManager>],
    pub catalog: &'a Catalog,
    pub library: &'a Library,
    pub cache: &'a AnalysisCache,
    /// Left out of the inventory: the running program itself.
    pub exclude: Option<&'a Path>,
}

pub struct Inventory {
    /// Sorted by name.
    pub applications: Vec<Application>,
    pub executables: usize,
    pub cache: AnalysisCache,
    /// Whether `cache` differs from the one given.
    pub cache_changed: bool,
    pub warnings: Vec<(ManagerId, AdapterWarning)>,
    pub failures: Vec<(ManagerId, AdapterError)>,
}

struct Program<'a> {
    exe: Executable,
    package: Option<Package>,
    entry: Option<&'a Entry>,
}

pub fn scan(sources: &Sources) -> Inventory {
    let mut executables = path_scan::executables(sources.dirs);
    let known: HashSet<PathBuf> = executables.iter().map(|e| e.path.clone()).collect();
    executables.extend(
        sources
            .library
            .programs
            .iter()
            .filter(|p| !known.contains(*p))
            .filter_map(|p| path_scan::inspect(p.clone(), false)),
    );
    let exclude = sources.exclude.and_then(|p| p.canonicalize().ok());
    executables.retain(|e| Some(&e.canonical) != exclude.as_ref());
    let count = executables.len();

    let wanted: HashSet<PathBuf> = executables
        .iter()
        .flat_map(|e| [e.path.clone(), e.canonical.clone()])
        .collect();
    let (mut warnings, mut failures, mut owners) = (Vec::new(), Vec::new(), Vec::new());
    for manager in sources.managers {
        match manager.owners(&wanted) {
            Ok(mut o) => {
                warnings.extend(o.warnings.drain(..).map(|w| (manager.id(), w)));
                owners.push(o);
            }
            Err(e) => failures.push((manager.id(), e)),
        }
    }
    let owner = |path: &Path| {
        owners
            .iter()
            .find_map(|o| o.files.get(path).map(|&i| o.packages[i].clone()))
    };

    let (analyses, cache_changed) = analyze_all(&executables, sources.cache);
    let desktop = desktop_evidence(sources.desktop, &executables);

    let mut groups: BTreeMap<AppId, Vec<Program>> = BTreeMap::new();
    let mut names: HashMap<(Option<String>, PathBuf), AppId> = HashMap::new();
    // Real files first, so that a group is named after them and not after a link.
    executables.sort_by_key(|e| e.path != e.canonical);
    for exe in executables {
        let package = owner(&exe.path).or_else(|| owner(&exe.canonical));
        let entry = package
            .as_ref()
            .and_then(|p| sources.catalog.find(p, &exe.command));
        let id = match (entry, &package) {
            (Some(e), _) => AppId::Catalog(e.id.clone()),
            (None, p) => names
                .entry((p.as_ref().map(|p| p.name.clone()), exe.canonical.clone()))
                .or_insert_with(|| match p {
                    Some(p) => AppId::Package {
                        manager: p.manager.clone(),
                        package: p.name.clone(),
                        command: exe.command.clone(),
                    },
                    None => AppId::Path(exe.path.clone()),
                })
                .clone(),
        };
        groups.entry(id).or_default().push(Program {
            exe,
            package,
            entry,
        });
    }

    let mut applications: Vec<Application> = groups
        .into_iter()
        .map(|(id, programs)| application(id, programs, sources, &analyses, &desktop))
        .collect();
    applications.sort_by_cached_key(|a| (a.name.to_lowercase(), a.id.to_string()));

    Inventory {
        applications,
        executables: count,
        cache: AnalysisCache::from_files(analyses),
        cache_changed,
        warnings,
        failures,
    }
}

fn application(
    id: AppId,
    programs: Vec<Program>,
    sources: &Sources,
    analyses: &BTreeMap<PathBuf, (Stamp, Analysis)>,
    desktop: &HashMap<PathBuf, Vec<Evidence>>,
) -> Application {
    let choices = sources.library.apps.get(&id.to_string());
    let entry = programs.iter().find_map(|p| p.entry);
    let mut evidence: Vec<Evidence> = Vec::new();
    let mut add = |e: Evidence| {
        if !evidence.contains(&e) {
            evidence.push(e);
        }
    };
    if choices.is_some_and(|c| c.interface.is_some()) {
        add(Evidence::UserOverride);
    }
    if let Some(e) = entry {
        add(Evidence::CatalogMatch(e.id.clone()));
    }
    for p in &programs {
        // A homonym only counts where the catalog could not have been certain.
        if p.entry.is_none()
            && let Some(e) = sources.catalog.find_command(&p.exe.command)
            && p.package
                .as_ref()
                .is_none_or(|p| !e.packages.contains_key(&p.manager.0))
        {
            add(Evidence::CatalogCommandName(e.id.clone()));
        }
        if p.entry.is_none() && sources.catalog.is_not_an_app(&p.exe.command) {
            add(Evidence::KnownNotApp(p.exe.command.clone()));
        }
        for e in desktop.get(&p.exe.path).into_iter().flatten() {
            add(e.clone());
        }
        let found = analyses.get(&p.exe.canonical).map(|(_, a)| &a.evidence);
        for e in found.into_iter().flatten() {
            if let (Evidence::Script(_), Some(package)) = (e, &p.package) {
                let deps = package.dependencies.iter();
                for d in deps.filter(|d| TUI_DEPENDENCIES.contains(&d.as_str())) {
                    add(Evidence::TuiDependency(d.clone()));
                }
            }
            add(e.clone());
        }
    }

    // One installation per package, or per real file when nothing owns it.
    let mut installations: Vec<Installation> = Vec::new();
    for Program { exe, package, .. } in programs {
        let same = installations
            .iter_mut()
            .find(|i| match (&i.package, &package) {
                (Some(a), Some(b)) => a.manager == b.manager && a.name == b.name,
                (None, None) => i.executables[0].canonical == exe.canonical,
                _ => false,
            });
        match same {
            Some(i) => i.executables.push(exe),
            None => installations.push(Installation {
                package,
                executables: vec![exe],
            }),
        }
    }
    for i in &mut installations {
        i.executables.sort_by(|a, b| a.command.cmp(&b.command));
    }
    let active = |e: &Executable| e.in_path && e.shadowed_by.is_none();
    installations.sort_by_key(|i| !i.executables.iter().any(active));

    let default_executable = default_executable(&installations[0], entry);
    let package = installations.iter().find_map(|i| i.package.as_ref());
    Application {
        name: match (&id, entry) {
            (_, Some(e)) => e.name.clone(),
            (AppId::Package { command, .. }, _) => command.clone(),
            _ => installations[0].main_executable().command.clone(),
        },
        description: package.and_then(|p| p.description.clone()),
        categories: entry
            .map(|e| e.categories.iter().map(|c| c.key()).collect())
            .unwrap_or_default(),
        homepage: entry
            .map(|e| e.homepage.clone())
            .or_else(|| package.and_then(|p| p.homepage.clone())),
        classification: classify(
            choices.and_then(|c| c.interface),
            entry.map(|e| e.interface),
            evidence,
        ),
        hidden: choices.is_some_and(|c| c.hidden),
        favorite: choices.is_some_and(|c| c.favorite),
        default_executable,
        installations,
        id,
    }
}

/// The catalog lists the main command first; otherwise the real file is used.
fn default_executable(installation: &Installation, entry: Option<&Entry>) -> PathBuf {
    entry
        .into_iter()
        .flat_map(|e| &e.commands)
        .find_map(|c| installation.executables.iter().find(|e| e.command == *c))
        .unwrap_or_else(|| installation.main_executable())
        .path
        .clone()
}

/// Links each entry to the file it would start.
fn desktop_evidence(
    entries: &[DesktopEntry],
    executables: &[Executable],
) -> HashMap<PathBuf, Vec<Evidence>> {
    let by_command: HashMap<&str, &Path> = executables
        .iter()
        .filter(|e| e.in_path && e.shadowed_by.is_none())
        .map(|e| (e.command.as_str(), e.path.as_path()))
        .collect();
    let mut out: HashMap<PathBuf, Vec<Evidence>> = HashMap::new();
    for entry in entries {
        let program = Path::new(&entry.program);
        let path = if program.is_absolute() {
            // Same form as in the scan: resolved directory, literal file name.
            match (
                program.parent().map(Path::canonicalize),
                program.file_name(),
            ) {
                (Some(Ok(dir)), Some(name)) => dir.join(name),
                _ => continue,
            }
        } else {
            match by_command.get(entry.program.as_str()) {
                Some(p) => p.to_path_buf(),
                None => continue,
            }
        };
        out.entry(path).or_default().push(match entry.terminal {
            true => Evidence::DesktopTerminal(entry.file.clone()),
            false => Evidence::DesktopGraphical(entry.file.clone()),
        });
    }
    out
}

fn analyze_all(
    executables: &[Executable],
    cache: &AnalysisCache,
) -> (BTreeMap<PathBuf, (Stamp, Analysis)>, bool) {
    let files: Vec<&PathBuf> = executables
        .iter()
        .map(|e| &e.canonical)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let next = AtomicUsize::new(0);
    let missed = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    // Reading is what costs; more threads would only hold more files in memory.
    let threads = thread::available_parallelism().map_or(2, |n| n.get().min(8));
    thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut mine = Vec::new();
                while let Some(&path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Taken before reading: a file changed meanwhile is read again next time.
                    let Ok(stamp) = Stamp::of(path) else { continue };
                    let analysis = cache.get(path, &stamp).cloned().unwrap_or_else(|| {
                        missed.fetch_add(1, Ordering::Relaxed);
                        binary::analyze(path)
                    });
                    mine.push((path.clone(), (stamp, analysis)));
                }
                done.lock().unwrap_or_else(|e| e.into_inner()).extend(mine);
            });
        }
    });
    let done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    (done, missed.into_inner() > 0)
}
