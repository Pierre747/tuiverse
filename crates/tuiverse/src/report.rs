//! Text and JSON output. Everything read from the system goes through
//! [`printable`] before it reaches the terminal.

use std::{collections::HashMap, fmt::Write};

use serde::Serialize;
use tuiverse_core::{
    adapter::{Checked, Found, Operation, Plan, PlanError, PlanNote},
    catalog::Entry,
    model::*,
    store::{Announced, AppChoices, Performed, Updates},
    text::printable,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    engine::{Engine, Hit, now},
    lang::{Lang, Text, category, confidence, evidence, interface, pair, t},
};

/// Raised when a field changes meaning or disappears, not when one is added.
const JSON_SCHEMA: u32 = 1;

#[derive(Serialize)]
struct Envelope<T> {
    schema: u32,
    generated_at: u64,
    #[serde(flatten)]
    body: T,
}

pub fn json<T: Serialize>(body: T) -> String {
    let generated_at = now();
    let mut s = serde_json::to_string_pretty(&Envelope {
        schema: JSON_SCHEMA,
        generated_at,
        body,
    })
    .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }).to_string());
    s.push('\n');
    s
}

#[derive(Serialize)]
pub struct Applications<'a> {
    pub applications: Vec<&'a Application>,
}

pub fn list(lang: Lang, apps: &[&Application]) -> String {
    if apps.is_empty() {
        return format!("{}\n", t(lang, Text::NoneFound));
    }
    let header = [
        Text::ColName,
        Text::ColType,
        Text::ColConfidence,
        Text::ColVersion,
        Text::ColOrigin,
    ]
    .map(|k| t(lang, k).to_owned());
    let rows: Vec<[String; 5]> = std::iter::once(header)
        .chain(apps.iter().map(|a| {
            let c = &a.classification;
            let package = a.installations[0].package.as_ref();
            let mut origin = package.map_or_else(
                || {
                    a.installations[0]
                        .main_executable()
                        .path
                        .display()
                        .to_string()
                },
                |p| short_origin(lang, p),
            );
            if a.installations.len() > 1 {
                let _ = write!(origin, " (+{})", a.installations.len() - 1);
            }
            [
                a.name.clone(),
                interface(lang, c.interface).to_owned(),
                confidence(lang, c.confidence).to_owned(),
                package
                    .and_then(|p| p.version.clone())
                    .unwrap_or_else(|| t(lang, Text::Unknown).into()),
                origin,
            ]
            .map(|s| printable(&s))
        }))
        .collect();
    table(&rows)
}

fn table<const N: usize>(rows: &[[String; N]]) -> String {
    let width = |i: usize| rows.iter().map(|r| r[i].width()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..N).map(width).collect();
    let mut out = String::new();
    for row in rows {
        let mut line = String::new();
        for (cell, w) in row.iter().zip(&widths) {
            line.push_str(cell);
            line.push_str(&" ".repeat(w - cell.width() + 2));
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

pub fn short_origin(lang: Lang, p: &Package) -> String {
    match &p.repository {
        Repository::Known(r) => format!("{} {r}/{}", p.manager.0, p.name),
        Repository::Foreign => {
            format!(
                "{} {} ({})",
                p.manager.0,
                p.name,
                t(lang, Text::ForeignShort)
            )
        }
        Repository::Unknown => format!("{} {}", p.manager.0, p.name),
    }
}

pub fn summary(lang: Lang, apps: &[&Application], examined: usize) -> String {
    let count = |c| {
        apps.iter()
            .filter(|a| a.classification.confidence == c)
            .count()
    };
    let detail: Vec<String> = [
        Confidence::Confirmed,
        Confidence::Probable,
        Confidence::Manual,
    ]
    .into_iter()
    .map(|c| pair(lang, confidence(lang, c), count(c)))
    .collect();
    let mut f = Fields::new();
    f.add(
        t(lang, Text::Applications),
        format!("{} ({})", apps.len(), detail.join(", ")),
    );
    f.add(t(lang, Text::Examined), examined.to_string());
    f.render(0)
}

/// `None` when the answer is unknown.
pub fn update(lang: Lang, updates: &Updates, p: &Package) -> Option<String> {
    let checked = updates.of(p)?;
    let mut s = match &checked.available {
        Some(v) => v.clone(),
        None => t(lang, Text::UpToDate).to_owned(),
    };
    if checked.ignored {
        let _ = write!(s, ", {}", t(lang, Text::Ignored));
    }
    if let Some(at) = updates.checked_at.get(&p.manager.0) {
        let _ = write!(s, " ({} {})", t(lang, Text::CheckedOn), date(*at as i64));
    }
    Some(s)
}

/// Where a package comes from, in one word.
pub fn origin(f: &Found) -> String {
    match f.manager.0.as_str() {
        // Their repositories are known by name.
        "pacman" | "apt" | "dnf" => f.repository.clone(),
        other => other.to_owned(),
    }
}

pub fn hits(lang: Lang, hits: &[Hit]) -> String {
    if hits.is_empty() {
        return format!("{}\n", t(lang, Text::EmptySearch));
    }
    let header = [
        Text::ColName,
        Text::ColType,
        Text::ColVersion,
        Text::ColOrigin,
        Text::ColInstalled,
        Text::ColDescription,
    ]
    .map(|k| t(lang, k).to_owned());
    let rows = hits.iter().map(|h| {
        let f = &h.found;
        let kind = h.application.as_ref().map_or("", |_| "TUI");
        [
            f.name.clone(),
            kind.into(),
            f.version.clone(),
            origin(f),
            f.installed.clone().unwrap_or_default(),
            f.description.clone(),
        ]
        .map(|s| printable(&s))
    });
    table(&std::iter::once(header).chain(rows).collect::<Vec<_>>())
}

#[derive(Serialize)]
pub struct UpdateLine {
    pub manager: String,
    pub name: String,
    /// It provides a terminal application.
    pub application: bool,
    #[serde(flatten)]
    pub checked: Checked,
}

pub fn updates(lang: Lang, lines: &[UpdateLine], all: bool) -> String {
    let apps = lines.iter().filter(|l| l.application).count();
    let label = t(lang, Text::UpdatesFound);
    let which = pair(lang, t(lang, Text::OfWhichApps), apps);
    let mut out = pair(lang, label, format!("{} ({which})\n", lines.len()));
    let header =
        [Text::ColName, Text::ColInstalled, Text::ColAvailable].map(|k| t(lang, k).to_owned());
    let mut rows = vec![header];
    for l in lines.iter().filter(|l| all || l.application) {
        let mut available = l.checked.available.clone().unwrap_or_default();
        if l.checked.ignored {
            let _ = write!(available, " ({})", t(lang, Text::Ignored));
        }
        let row = [l.name.clone(), l.checked.installed.clone(), available];
        rows.push(row.map(|s| printable(&s)));
    }
    if rows.len() > 1 {
        out.push('\n');
        out.push_str(&table(&rows));
    }
    out
}

pub fn choices(lang: Lang, c: &AppChoices) -> String {
    let mut f = Fields::new();
    f.add_opt(
        t(lang, Text::Note),
        (!c.note.is_empty()).then(|| c.note.clone()),
    );
    f.list(t(lang, Text::Collections), c.collections.iter().cloned());
    f.list(
        t(lang, Text::Profiles),
        c.profiles.iter().map(|p| p.name.clone()),
    );
    f.render(2)
}

pub fn info(lang: Lang, a: &Application, description: Option<&str>, updates: &Updates) -> String {
    let l = |k| t(lang, k);
    let c = &a.classification;
    let mut out = format!("{}\n", printable(&a.name));
    let mut f = Fields::new();
    f.add(l(Text::Identifier), a.id.to_string());
    f.add_opt(l(Text::Description), description.map(str::to_owned));
    f.add(
        l(Text::Type),
        format!(
            "{} ({})",
            interface(lang, c.interface),
            confidence(lang, c.confidence)
        ),
    );
    if c.evidence.is_empty() {
        f.add(l(Text::Why), l(Text::NoEvidence).into());
    }
    f.list(l(Text::Why), c.evidence.iter().map(|e| evidence(lang, e)));
    f.list(l(Text::Categories), a.categories.iter().cloned());
    f.add_opt(l(Text::Homepage), a.homepage.clone());
    if a.hidden {
        f.add(l(Text::Hidden), l(Text::Yes).into());
    }
    out.push_str(&f.render(2));

    for (n, i) in a.installations.iter().enumerate() {
        let _ = writeln!(out, "\n{} {}", l(Text::Installation), n + 1);
        let mut f = Fields::new();
        match &i.package {
            Some(p) => {
                package(lang, p, &mut f);
                let update = update(lang, updates, p);
                let unknown = || t(lang, Text::Unknown).to_owned();
                f.add(l(Text::Update), update.unwrap_or_else(unknown));
            }
            None => {
                f.add(l(Text::Package), l(Text::Unmanaged).into());
                f.add(l(Text::Version), l(Text::Unknown).into());
            }
        }
        f.list(
            l(Text::Commands),
            i.executables.iter().map(|e| executable(lang, e)),
        );
        out.push_str(&f.render(2));
    }
    out
}

fn package(lang: Lang, p: &Package, f: &mut Fields) {
    let l = |k| t(lang, k);
    let known = |v: &Option<String>| v.clone().unwrap_or_else(|| l(Text::Unknown).into());
    f.add(l(Text::Package), format!("{} ({})", p.name, p.manager.0));
    f.add(l(Text::Version), known(&p.version));
    f.add(
        l(Text::Repository),
        match &p.repository {
            Repository::Known(r) => r.clone(),
            Repository::Foreign => l(Text::Foreign).into(),
            Repository::Unknown => l(Text::Unknown).into(),
        },
    );
    f.add(l(Text::Architecture), known(&p.architecture));
    f.add_opt(
        l(Text::License),
        (!p.licenses.is_empty()).then(|| p.licenses.join(", ")),
    );
    f.add_opt(l(Text::Size), p.installed_size.map(|s| size(lang, s)));
    f.add_opt(l(Text::InstalledOn), p.installed_at.map(date));
    f.add_opt(
        l(Text::Dependencies),
        (!p.dependencies.is_empty()).then(|| p.dependencies.join(", ")),
    );
}

pub fn executable(lang: Lang, e: &Executable) -> String {
    let mut s = e.path.display().to_string();
    if e.canonical != e.path {
        let _ = write!(s, ", {} {}", t(lang, Text::LinkTo), e.canonical.display());
    }
    if !e.in_path {
        let _ = write!(s, ", {}", t(lang, Text::OutsidePath));
    }
    if let Some(by) = &e.shadowed_by {
        let _ = write!(s, ", {} {}", t(lang, Text::Shadowed), by.display());
    }
    s
}

/// Aligned `label  value` lines; repeated labels are printed once.
pub struct Fields(pub Vec<(String, String)>);

impl Fields {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn add(&mut self, label: &str, value: String) {
        self.0.push((label.into(), value));
    }

    fn add_opt(&mut self, label: &str, value: Option<String>) {
        if let Some(v) = value {
            self.add(label, v);
        }
    }

    pub fn list(&mut self, label: &str, values: impl Iterator<Item = String>) {
        for (i, v) in values.enumerate() {
            self.add(if i == 0 { label } else { "" }, v);
        }
    }

    pub fn render(&self, indent: usize) -> String {
        let w = self.0.iter().map(|(l, _)| l.width()).max().unwrap_or(0);
        self.0
            .iter()
            .fold(String::new(), |mut out, (label, value)| {
                let pad = " ".repeat(w - label.width() + 2);
                let _ = writeln!(
                    out,
                    "{}{label}{pad}{}",
                    " ".repeat(indent),
                    printable(value)
                );
                out
            })
    }
}

pub fn size(lang: Lang, bytes: u64) -> String {
    let units = match lang {
        Lang::En => ["B", "KiB", "MiB", "GiB"],
        Lang::Fr => ["o", "Kio", "Mio", "Gio"],
    };
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = usize::from(unit > 0);
    let number = format!("{value:.digits$}");
    match lang {
        Lang::En => format!("{number} {}", units[unit]),
        Lang::Fr => format!("{} {}", number.replace('.', ","), units[unit]),
    }
}

/// UTC date, from the algorithm of Howard Hinnant (`civil_from_days`).
pub fn date(epoch: i64) -> String {
    let z = epoch.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn plan_title(lang: Lang, o: &Operation) -> String {
    match o {
        Operation::Install { packages, .. } => {
            let mut names = packages.iter().map(|p| match p.repository.as_str() {
                "" => p.name.clone(),
                r => format!("{r}/{}", p.name),
            });
            let first = names.next().unwrap_or_default();
            let more = match names.len() {
                0 => String::new(),
                n => format!(" + {n}"),
            };
            format!("{} {first}{more}", t(lang, Text::Install))
        }
        Operation::Upgrade {
            name: Some(name), ..
        } => format!("{} {name}", t(lang, Text::UpgradeOne)),
        Operation::Upgrade { manager, aur, .. } => match (manager.0.as_str(), aur) {
            ("pacman", false) => t(lang, Text::UpgradeNoAur).into(),
            ("pacman" | "apt" | "dnf", _) => t(lang, Text::Upgrade).into(),
            (other, _) => pair(lang, t(lang, Text::UpgradeAllOf), other),
        },
        Operation::Remove { name, .. } => format!("{} {name}", t(lang, Text::Remove)),
    }
}

/// Everything to know before confirming: command, warnings, then packages.
pub fn plan(lang: Lang, p: &Plan) -> Vec<String> {
    let l = |k| t(lang, k);
    let first = p.first.iter().chain([&p.command]);
    let mut out: Vec<String> = first
        .map(|c| pair(lang, l(Text::CommandLine), c.join(" ")))
        .collect();
    for n in &p.notes {
        out.push(match n {
            PlanNote::WithFullUpgrade => l(Text::NoteFullUpgrade).into(),
            PlanNote::BuiltFromAur { tool } => pair(lang, l(Text::NoteAur), tool),
            PlanNote::PendingUpdates(n) => pair(lang, l(Text::NotePending), n),
            PlanNote::OldDatabases(why) => pair(lang, l(Text::NoteOldDatabases), why),
            PlanNote::Incomplete(why) => pair(lang, l(Text::NoteIncomplete), why),
            PlanNote::OpenRegistry(name) => pair(lang, l(Text::NoteOpen), name),
            PlanNote::RemovedCommands(c) => pair(lang, l(Text::NoteCommands), c.join(", ")),
        });
    }
    if let Operation::Remove { .. } = p.operation {
        out.push(l(Text::NoteDataKept).into());
    }
    out.push(String::new());
    out.push(pair(lang, l(Text::Changes), p.changes.len()));
    out.extend(p.changes.iter().map(|c| {
        let (mark, version) = match (&c.from, &c.to) {
            (Some(from), Some(to)) if to.is_empty() => ('*', format!("{from} → …")),
            (Some(from), Some(to)) => ('*', format!("{from} → {to}")),
            (None, Some(to)) => ('+', to.clone()),
            (from, None) => ('-', from.clone().unwrap_or_default()),
        };
        let origin = c.repository.as_ref().map(|r| format!(" ({r})"));
        format!("{mark} {} {version}{}", c.name, origin.unwrap_or_default())
    }));
    out.iter()
        .flat_map(|text| text.split('\n').map(printable))
        .collect()
}

pub fn plan_error(lang: Lang, e: &PlanError) -> String {
    let l = |k| t(lang, k);
    match e {
        PlanError::Refused(why) => pair(lang, l(Text::PlanRefused), why),
        PlanError::Locked(path) => pair(lang, l(Text::PlanLocked), path.display()),
        PlanError::AlreadyInstalled { name, version } => {
            pair(lang, l(Text::AlreadyInstalled), format!("{name} {version}"))
        }
        PlanError::NothingToDo => l(Text::NothingToDo).into(),
        PlanError::NotInstalled(name) => pair(lang, l(Text::NotInstalledHere), name),
        PlanError::NeededBy(names) => pair(lang, l(Text::NeededBy), names.join(", ")),
        PlanError::PartialUpgrade => l(Text::UpgradeInstead).into(),
        PlanError::OneByOne => l(Text::OneByOne).into(),
        PlanError::Pinned(name) => pair(lang, l(Text::Pinned), name),
        PlanError::NotWritable(path) => pair(lang, l(Text::NotWritable), path.display()),
        PlanError::NotAsRoot => l(Text::NotAsRoot).into(),
        PlanError::MissingTool(name) => pair(lang, l(Text::MissingTool), name),
        PlanError::NoPrivilege => l(Text::NoPrivilege).into(),
        PlanError::NoAurHelper => l(Text::NoAurHelper).into(),
        PlanError::AurAsRoot => l(Text::AurAsRoot).into(),
        PlanError::InvalidName(name) => pair(lang, l(Text::InvalidName), name),
    }
}

pub fn log(lang: Lang, all: &[Performed]) -> String {
    if all.is_empty() {
        return format!("{}\n", t(lang, Text::LogEmpty));
    }
    let lines = all.iter().rev().map(|p| {
        let end = match p.exit_code {
            Some(0) => t(lang, Text::LogDone).to_owned(),
            Some(code) => format!("{} ({code})", t(lang, Text::LogFailed)),
            None => t(lang, Text::LogFailed).to_owned(),
        };
        let command = printable(&p.command.join(" "));
        format!("{}  {end}  {command}\n", date(p.at as i64))
    });
    lines.collect()
}

/// Version of each installed application of the catalog, by identifier.
pub fn installed_versions(apps: &[Application]) -> HashMap<&str, String> {
    let known = |a: &Application| a.package().and_then(|p| p.version.clone());
    apps.iter()
        .filter_map(|a| match &a.id {
            AppId::Catalog(id) => Some((id.as_str(), known(a).unwrap_or_default())),
            _ => None,
        })
        .collect()
}

pub fn catalog(engine: &Engine, entries: &[&Entry], installed: &HashMap<&str, String>) -> String {
    let lang = engine.lang;
    if entries.is_empty() {
        return format!("{}\n", t(lang, Text::EmptySearch));
    }
    let header = [
        Text::ColId,
        Text::ColCategory,
        Text::ColInstalled,
        Text::ColDescription,
    ]
    .map(|k| t(lang, k).to_owned());
    let rows = entries.iter().map(|e| {
        let version = installed.get(e.id.as_str()).map(|v| match v.as_str() {
            "" => t(lang, Text::InstalledMark).to_owned(),
            v => printable(v),
        });
        [
            e.id.clone(),
            category(lang, e.categories[0]).into(),
            version.unwrap_or_default(),
            engine.entry_description(e).into(),
        ]
    });
    table(&std::iter::once(header).chain(rows).collect::<Vec<_>>())
}

/// An application of the catalog that is not installed: label and value.
pub fn entry(engine: &Engine, e: &Entry, upstream: Option<&Announced>) -> Fields {
    let lang = engine.lang;
    let l = |k| t(lang, k);
    let mut f = Fields::new();
    f.add(l(Text::Identifier), e.id.clone());
    f.add(l(Text::Installation), l(Text::NotInstalled).into());
    f.add(l(Text::Description), engine.entry_description(e).to_owned());
    f.add(l(Text::Type), interface(lang, e.interface).into());
    let names: Vec<&str> = e.categories.iter().map(|c| category(lang, *c)).collect();
    f.add(l(Text::Categories), names.join(", "));
    f.add_opt(l(Text::Language), e.language.clone());
    f.add(l(Text::Homepage), e.homepage.clone());
    f.add(l(Text::Commands), e.commands.join(", "));
    f.list(
        l(Text::Packages),
        e.packages
            .iter()
            .map(|(manager, names)| format!("{} ({manager})", names.join(", "))),
    );
    if let Some(a) = upstream {
        f.add(l(Text::UpstreamVersion), announced(lang, a));
    }
    f
}

pub fn announced(lang: Lang, a: &Announced) -> String {
    let version = a.version.as_deref().unwrap_or(t(lang, Text::Unknown));
    let when = date(a.checked_at as i64);
    format!("{version} ({} {when})", t(lang, Text::CheckedOn))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_sizes() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(1_798_761_599), "2026-12-31");
        assert_eq!(size(Lang::En, 1023), "1023 B");
        assert_eq!(size(Lang::Fr, 1_572_864), "1,5 Mio");
    }

    #[test]
    fn output_never_carries_control_characters() {
        let mut f = Fields::new();
        f.add("x", "a\x1b[2Jb".into());
        assert!(!f.render(0).contains('\x1b'));
    }
}
