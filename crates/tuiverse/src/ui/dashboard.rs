//! Overview of what is installed and of what happened.

use std::collections::HashSet;

use tuiverse_core::store::{History, Journal, Snapshot};

use super::state::{Filter, State};
use crate::{
    engine::Engine,
    lang::{Text, t},
    report::date,
};

/// What the dashboard says: label and value.
pub fn lines(engine: &Engine, s: &State) -> Vec<(String, String)> {
    let l = |k| t(engine.lang, k);
    let all = |f: Filter| s.items.iter().filter(move |i| f.accepts(i));
    let apps = all(Filter::Apps).count();
    let (mut current, mut unknown) = (0, 0);
    for i in all(Filter::Apps) {
        match &i.update {
            Some(c) if c.available.is_none() => current += 1,
            Some(_) => {}
            None => unknown += 1,
        }
    }
    let updates = all(Filter::Updates).count();
    let outside = all(Filter::Outside).count();
    let managers: Vec<String> = engine.managers().iter().flat_map(|m| m.tools()).collect();
    let scanned = Snapshot::saved_at(&engine.dirs).map(date);
    let mut out = vec![
        (Text::Applications, apps.to_string()),
        (Text::DashUpToDate, current.to_string()),
        (Text::FilterUpdates, updates.to_string()),
        (Text::DashNotKnown, unknown.to_string()),
        (Text::FilterOutside, outside.to_string()),
        (
            Text::LastScan,
            scanned.unwrap_or_else(|| l(Text::Unknown).into()),
        ),
        (Text::Managers, managers.join(", ")),
    ];
    let launches = History::load(&engine.dirs);
    let mut seen = HashSet::new();
    let launches = launches.iter().rev().filter(|h| seen.insert(&h.id)).take(3);
    out.extend(launches.map(|h| {
        (
            Text::LastLaunches,
            format!("{}  {}", date(h.at as i64), h.id),
        )
    }));
    let operations = Journal::load(&engine.dirs);
    let operations = operations.iter().rev().take(3);
    out.extend(operations.map(|o| {
        let line = format!("{}  {}", date(o.at as i64), o.command.join(" "));
        (Text::LastOperations, line)
    }));
    let mut last = None;
    // A label once, for all its lines.
    let label = |(k, v)| {
        let shown = if last == Some(k) { "" } else { l(k) };
        last = Some(k);
        (shown.to_owned(), v)
    };
    out.into_iter().map(label).collect()
}
