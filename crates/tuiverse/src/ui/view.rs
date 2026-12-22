//! Drawing. Reads the state, and only writes sizes and scroll limits back.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
};
use tuiverse_core::{
    adapter::{Checked, Operation},
    catalog::Category,
    model::{AppId, Confidence, Interface},
    store::{AppChoices, Updates},
    text::printable,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{
    keys::Keymap,
    state::{Edited, Filter, Form, Item, Listed, Popup, Sort, State, TYPES},
    theme::Theme,
};
use crate::{
    engine::Hit,
    lang::{Lang, Text, category, confidence, evidence, interface, pair, t},
    report,
};

/// From this width, list and details are side by side.
const WIDE: u16 = 100;

pub fn draw(f: &mut Frame, s: &mut State, th: &Theme) {
    let area = f.area();
    f.render_widget(Block::new().style(th.base), area);
    if area.width < 30 || area.height < 8 {
        f.render_widget(Paragraph::new(t(s.lang, Text::TooSmall)), area);
        return;
    }
    let [tabs, search, _, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(area.inner(ratatui::layout::Margin::new(1, 0)));

    f.render_widget(tab_line(s, th, tabs.width), tabs);
    draw_search(f, s, th, search);
    let list = if area.width >= WIDE {
        let [list, _, details] = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .areas(body);
        draw_details(f, s, th, details);
        Some(list)
    } else if s.reading {
        draw_details(f, s, th, body);
        None
    } else {
        Some(body)
    };
    if let Some(list) = list {
        draw_list(f, s, th, list);
    }
    f.render_widget(footer_line(s, th), footer);
    match &s.popup {
        Some(Popup::Help(_)) => draw_help(f, s, th),
        Some(Popup::Edit(id, what, input)) => {
            let name = s.items.iter().find(|i| i.app.id == *id);
            let name = name.map_or(String::new(), |i| i.app.name.clone());
            let label = match what {
                Edited::Note => Text::Note,
                Edited::Collections => Text::Collections,
            };
            let title = printable(&pair(s.lang, t(s.lang, label), name));
            let width = 76.min(area.width);
            let room = (width as usize).saturating_sub(5);
            let shown = tail(&printable(&input.0), room);
            let x = shown.width() as u16;
            let mut lines = vec![Line::raw(shown)];
            if *what == Edited::Collections {
                let mut known: Vec<&str> = s
                    .choices
                    .values()
                    .flat_map(|c| c.collections.iter().map(String::as_str))
                    .collect();
                known.sort_unstable();
                known.dedup();
                let known = printable(&known.join(", "));
                lines.push(Line::raw(""));
                let known = wrap(&known, room).into_iter().take(4);
                lines.extend(known.map(|l| Line::styled(l, th.dim)));
            }
            let inside = popup(f, th, &title, lines, width);
            f.set_cursor_position(((inside.x + x).min(area.right() - 1), inside.y));
        }
        Some(Popup::Dashboard(all)) => {
            let label = all.iter().map(|(k, _)| k.width()).max().unwrap_or(0) + 2;
            let width = 76.min(area.width);
            let room = (width as usize).saturating_sub(label + 4);
            let lines = all.iter().map(|(k, v)| {
                Line::from(vec![
                    Span::styled(fit(k, label), th.accent),
                    Span::raw(fit(&printable(v), room)),
                ])
            });
            popup(f, th, t(s.lang, Text::Dashboard), lines.collect(), width);
        }
        Some(Popup::Classify(_, i)) => {
            let lines = TYPES.iter().enumerate().map(|(n, k)| {
                let label = k.map_or(t(s.lang, Text::Automatic), |k| interface(s.lang, k));
                let style = if n == *i { th.selected } else { Style::new() };
                Line::styled(format!(" {label} "), style)
            });
            popup(f, th, t(s.lang, Text::KeyClassify), lines.collect(), 34);
        }
        Some(Popup::Launch(form)) => draw_form(f, s.lang, th, form),
        Some(Popup::Preparing(o)) => {
            let title = match o {
                Some(o) => printable(&report::plan_title(s.lang, o)),
                None => t(s.lang, Text::Install).to_owned(),
            };
            let wait = Line::raw(t(s.lang, Text::Preparing));
            popup(f, th, &title, vec![wait], 76);
        }
        Some(Popup::Confirm(..)) => draw_plan(f, s, th),
        None => {}
    }
}

fn tab_line(s: &State, th: &Theme, width: u16) -> Line<'static> {
    let count = |f: Filter| match f {
        Filter::Catalog => s.catalog.len(),
        _ => s.items.iter().filter(|i| f.accepts(i)).count(),
    };
    let tab = |f: Filter| {
        let mut text = t(s.lang, f.label()).to_owned();
        if f != Filter::Online {
            text = format!("{text} {}", count(f));
        }
        let style = if f == s.filter {
            th.accent.bold().underlined()
        } else {
            th.dim
        };
        Span::styled(text, style)
    };
    let all: Vec<Span> = Filter::LIST.into_iter().map(tab).collect();
    let needed: usize = all.iter().map(|s| s.width() + 3).sum();
    let mut line = vec![];
    // The brand first, tabs if they fit, else only the current one.
    if needed + 11 <= width as usize {
        line.extend([Span::styled("TUIverse", th.accent.bold()), "   ".into()]);
    }
    if needed <= width as usize + 3 {
        for tab in all {
            line.extend([tab, "   ".into()]);
        }
    } else {
        // As many neighbours as possible around the current tab.
        let widths: Vec<usize> = all.iter().map(Span::width).collect();
        let current = Filter::LIST.iter().position(|f| *f == s.filter);
        let (mut a, mut b) = (current.unwrap_or(0), current.unwrap_or(0) + 1);
        let room = (width as usize).saturating_sub(4);
        let fits =
            |a: usize, b: usize| widths[a..b].iter().sum::<usize>() + 3 * (b - a - 1) <= room;
        loop {
            let left = a > 0 && fits(a - 1, b);
            let right = b < all.len() && fits(a, b + 1);
            let center = current.unwrap_or(0);
            match (left, right) {
                (false, false) => break,
                (true, true) if center - a > b - 1 - center => b += 1,
                (true, _) => a -= 1,
                (_, true) => b += 1,
            }
        }
        line.push(if a > 0 { "‹ ".into() } else { "".into() });
        for (n, tab) in all[a..b].iter().enumerate() {
            line.extend([if n > 0 { "   " } else { "" }.into(), tab.clone()]);
        }
        line.push(if b < all.len() {
            " ›".into()
        } else {
            "".into()
        });
    }
    Line::from(line)
}

fn draw_search(f: &mut Frame, s: &State, th: &Theme, area: Rect) {
    let query = printable(&s.query().0);
    let sort = match (s.query().0.trim().is_empty(), s.filter) {
        (_, Filter::Online) | (false, _) => Text::Relevance,
        (true, Filter::Recent) => Text::SortRecent,
        (true, Filter::Catalog) if s.sort != Sort::Category => Text::SortName,
        _ => s.sort.label(),
    };
    let mut right = format!("{} {}", t(s.lang, Text::SortedBy), t(s.lang, sort));
    if s.filter == Filter::Updates
        && let Some(at) = s.updates.checked_at.values().min()
    {
        let total = s.updates.available().count();
        let checked = t(s.lang, Text::CheckedOn);
        let label = pair(s.lang, t(s.lang, Text::UpdatesFound), total);
        right = format!("{label}, {checked} {}", report::date(*at as i64));
    }
    for (busy, text) in [
        (s.scanning, Text::Scanning),
        (s.checking, Text::Checking),
        (s.asking, Text::Asking),
        (s.online.running, Text::SearchingOnline),
    ] {
        if busy {
            right = t(s.lang, text).to_owned();
        }
    }
    let left = if s.searching || !query.is_empty() {
        let style = if s.searching { th.accent } else { th.dim };
        let room = (area.width as usize).saturating_sub(3);
        let shown = tail(&query, room);
        if s.searching {
            let x = area.x + 2 + shown.width() as u16;
            f.set_cursor_position((x.min(area.right() - 1), area.y));
        }
        Line::from(vec![Span::styled("/ ", style), shown.into()])
    } else {
        Line::styled(format!("/ {}", t(s.lang, Text::KeySearch)), th.dim)
    };
    let free = (area.width as usize).saturating_sub(left.width() + 2);
    f.render_widget(left, area);
    if right.width() <= free {
        f.render_widget(Line::styled(right, th.dim).right_aligned(), area);
    }
}

fn draw_list(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    s.page = area.height as usize;
    let count = s.count();
    if count == 0 {
        f.render_widget(Paragraph::new(s.empty_text()).style(th.dim), area);
        return;
    }
    // Keeps the selection in sight, with the neighbours it can have.
    let height = area.height as usize;
    let top = s
        .cursor
        .saturating_sub(height / 2)
        .min(count.saturating_sub(height));
    let width = area.width as usize;
    let lines: Vec<Line> = (top..count)
        .take(height)
        .map(|n| match s.filter {
            Filter::Online => hit_row(s.lang, &s.online.hits[n], n == s.cursor, th, width),
            Filter::Catalog => {
                let l = &s.catalog[s.listed[n]];
                let here = s.installed(l).is_some();
                listed_row(s.lang, l, here, n == s.cursor, th, width)
            }
            _ => row(s.lang, &s.items[s.visible[n]], n == s.cursor, th, width),
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn row(lang: Lang, i: &Item, selected: bool, th: &Theme, width: usize) -> Line<'static> {
    let c = &i.app.classification;
    let plain = |style: Style| if selected { Style::new() } else { style };
    let star = if i.app.favorite { th.star } else { " " };
    let newer = |c: &Checked| c.available.is_some() && !c.ignored;
    let up = if i.update.as_ref().is_some_and(newer) {
        th.up
    } else {
        " "
    };
    let name = (width / 3).clamp(12, 24);
    let category = i.app.categories.first();
    let icon = th.icon(category.and_then(|c| Category::from_key(c)));
    let mut used = 3 + icon.width() + name + 10;
    let mut spans = vec![
        Span::styled(star, plain(th.warn)),
        Span::styled(format!("{up} "), plain(th.good)),
        Span::styled(icon, plain(th.accent)),
        Span::raw(fit(&printable(&i.app.name), name)),
        Span::styled(
            format!(" {}", fit(interface(lang, c.interface), 9)),
            plain(th.accent),
        ),
    ];
    // The description says more; the details show both.
    if width >= used + 40 {
        let style = match c.confidence {
            Confidence::Confirmed | Confidence::Manual => th.good,
            _ => th.dim,
        };
        spans.push(Span::styled(
            fit(confidence(lang, c.confidence), 11),
            plain(style),
        ));
        used += 11;
    }
    let rest = if i.description.is_empty() {
        i.app.default_executable.display().to_string()
    } else {
        i.description.clone()
    };
    let rest = fit(&printable(&rest), width.saturating_sub(used));
    spans.push(Span::styled(rest, plain(th.dim)));
    let line = Line::from(spans);
    if selected {
        line.style(th.selected)
    } else {
        line
    }
}

fn hit_row(lang: Lang, h: &Hit, selected: bool, th: &Theme, width: usize) -> Line<'static> {
    let f = &h.found;
    let plain = |style: Style| if selected { Style::new() } else { style };
    let kind = if h.application.is_some() { "TUI" } else { "" };
    let name = (width / 3).clamp(12, 24);
    let mut spans = vec![
        Span::raw(format!("   {} ", fit(&printable(&f.name), name))),
        Span::styled(fit(kind, 4), plain(th.accent)),
        Span::styled(fit(&printable(&report::origin(f)), 9), plain(th.dim)),
    ];
    let mut used = 3 + name + 1 + 4 + 9;
    if f.installed.is_some() {
        let mark = format!("{} ", t(lang, Text::InstalledMark));
        used += mark.width();
        spans.push(Span::styled(mark, plain(th.good)));
    }
    let rest = fit(&printable(&f.description), width.saturating_sub(used));
    spans.push(Span::styled(rest, plain(th.dim)));
    let line = Line::from(spans);
    if selected {
        line.style(th.selected)
    } else {
        line
    }
}

fn listed_row(
    lang: Lang,
    l: &Listed,
    installed: bool,
    selected: bool,
    th: &Theme,
    width: usize,
) -> Line<'static> {
    let plain = |style: Style| if selected { Style::new() } else { style };
    let name = (width / 3).clamp(12, 24);
    let icon = th.icon(Some(l.symbol));
    let mut used = 3 + icon.width() + name;
    let mut spans = vec![
        Span::raw("   "),
        Span::styled(icon, plain(th.accent)),
        Span::raw(fit(&l.name, name)),
    ];
    if width >= 50 {
        let label = format!(" {}", fit(l.category, 17));
        used += label.width();
        spans.push(Span::styled(label, plain(th.accent)));
    }
    spans.push(" ".into());
    used += 1;
    if installed {
        let mark = format!("{} ", t(lang, Text::InstalledMark));
        used += mark.width();
        spans.push(Span::styled(mark, plain(th.good)));
    }
    let rest = fit(&l.description, width.saturating_sub(used));
    spans.push(Span::styled(rest, plain(th.dim)));
    let line = Line::from(spans);
    if selected {
        line.style(th.selected)
    } else {
        line
    }
}

fn listed_details(s: &State, l: &Listed, th: &Theme, width: usize) -> Vec<Line<'static>> {
    let mut out = vec![(l.name.clone(), th.accent.bold())];
    let fields = l
        .fields
        .iter()
        .map(|(label, value)| match label.is_empty() {
            true => (value.clone(), Style::new()),
            false => (pair(s.lang, label, value), Style::new()),
        });
    out.extend(fields);
    out.push((String::new(), Style::new()));
    for (key, text) in [("i", Text::KeyInstallShort), ("U", Text::KeyUpstream)] {
        let key = s.keys.label(key);
        out.push((format!("{key} {}", t(s.lang, text)), th.accent));
    }
    lines(out, width)
}

fn lines(all: Vec<(String, Style)>, width: usize) -> Vec<Line<'static>> {
    all.into_iter()
        .flat_map(|(text, style)| {
            let lines = wrap(&printable(&text), width);
            lines.into_iter().map(move |w| Line::styled(w, style))
        })
        .collect()
}

fn hit_details(lang: Lang, keys: &Keymap, h: &Hit, th: &Theme, width: usize) -> Vec<Line<'static>> {
    let l = |k| t(lang, k);
    let f = &h.found;
    let kind = match h.application {
        Some(_) => "TUI",
        None => l(Text::TypeUnknown),
    };
    let package = format!("{} {}/{}", f.manager.0, f.repository, f.name);
    let version = match f.version.as_str() {
        "" => l(Text::Unknown),
        v => v,
    };
    let mut out = vec![
        (
            h.application.clone().unwrap_or_else(|| f.name.clone()),
            th.accent.bold(),
        ),
        (f.description.clone(), Style::new()),
        (String::new(), Style::new()),
        (pair(lang, l(Text::Type), kind), Style::new()),
        (pair(lang, l(Text::Package), package), Style::new()),
        (pair(lang, l(Text::Version), version), Style::new()),
    ];
    if let Some(v) = &f.installed {
        out.push((format!("{} ({v})", l(Text::InstalledMark)), th.good));
    }
    if let Some(v) = f.votes {
        out.push((pair(lang, l(Text::Votes), v), Style::new()));
    }
    if f.out_of_date {
        out.push((l(Text::OutOfDate).into(), th.warn));
    }
    if f.installed.is_none() {
        out.push((String::new(), Style::new()));
        let key = keys.label("i");
        out.push((format!("{key} {}", l(Text::KeyInstallShort)), th.accent));
    }
    lines(out, width)
}

fn draw_details(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    let width = area.width as usize;
    let mut lines = match (s.selected_hit(), s.selected(), s.selected_entry()) {
        (Some(hit), ..) => hit_details(s.lang, &s.keys, hit, th, width),
        (_, Some(item), _) => details(s.lang, item, s.chosen(&item.app.id), &s.updates, th, width),
        (.., Some(l)) => listed_details(s, l, th, width),
        _ => return,
    };
    if let Some(AppId::Catalog(id)) = s.selected_id()
        && let Some(a) = s.upstream.0.get(&id)
    {
        let text = report::announced(s.lang, a);
        let text = pair(s.lang, t(s.lang, Text::UpstreamVersion), text);
        lines.push(Line::raw(""));
        lines.extend(self::lines(vec![(text, Style::new())], width));
    }
    let max = (lines.len() as u16).saturating_sub(area.height);
    s.detail_scroll = s.detail_scroll.min(max);
    f.render_widget(Paragraph::new(lines).scroll((s.detail_scroll, 0)), area);
}

fn details(
    lang: Lang,
    i: &Item,
    choices: Option<&AppChoices>,
    updates: &Updates,
    th: &Theme,
    width: usize,
) -> Vec<Line<'static>> {
    let l = |k| t(lang, k);
    let a = &i.app;
    let c = &a.classification;
    let mut out = vec![Line::styled(printable(&a.name), th.accent.bold())];
    let mut text = |s: &str, style: Style| {
        out.extend(
            wrap(&printable(s), width)
                .into_iter()
                .map(|w| Line::styled(w, style)),
        );
    };
    text(&i.description, Style::new());
    if let Some(c) = choices {
        let names: Vec<&str> = c.collections.iter().map(String::as_str).collect();
        let profiles: Vec<&str> = c.profiles.iter().map(|p| p.name.as_str()).collect();
        for (label, value) in [
            (Text::Note, c.note.clone()),
            (Text::Collections, names.join(", ")),
            (Text::Profiles, profiles.join(", ")),
        ] {
            if !value.is_empty() {
                text(&pair(lang, l(label), value), th.accent);
            }
        }
    }
    text("", Style::new());
    let kind = format!(
        "{} ({})",
        interface(lang, c.interface),
        confidence(lang, c.confidence)
    );
    text(&pair(lang, l(Text::Type), kind), Style::new());
    for e in &c.evidence {
        text(&format!("· {}", evidence(lang, e)), th.dim);
    }
    if let Some(at) = i.last_launch {
        text(
            &pair(lang, l(Text::LastLaunch), report::date(at as i64)),
            Style::new(),
        );
    }
    if !a.categories.is_empty() {
        let name = |k: &'_ String| match Category::from_key(k) {
            Some(c) => category(lang, c).to_owned(),
            None => k.clone(),
        };
        let names: Vec<String> = a.categories.iter().map(name).collect();
        text(
            &pair(lang, l(Text::Categories), names.join(", ")),
            Style::new(),
        );
    }
    if let Some(h) = &a.homepage {
        text(&pair(lang, l(Text::Homepage), h), Style::new());
    }
    for (n, copy) in a.installations.iter().enumerate() {
        text("", Style::new());
        let title = match a.installations.len() {
            1 => l(Text::Installation).to_owned(),
            _ => format!("{} {}", l(Text::Installation), n + 1),
        };
        text(&title, th.accent);
        match &copy.package {
            Some(p) => {
                text(
                    &pair(lang, l(Text::Package), report::short_origin(lang, p)),
                    Style::new(),
                );
                let version = p.version.as_deref().unwrap_or(l(Text::Unknown));
                text(&pair(lang, l(Text::Version), version), Style::new());
                let update = report::update(lang, updates, p);
                let style = if updates.has_update(p) {
                    th.good
                } else {
                    Style::new()
                };
                let update = update.unwrap_or_else(|| l(Text::Unknown).into());
                text(&pair(lang, l(Text::Update), update), style);
                if !p.licenses.is_empty() {
                    text(
                        &pair(lang, l(Text::License), p.licenses.join(", ")),
                        Style::new(),
                    );
                }
                if let Some(size) = p.installed_size {
                    text(
                        &pair(lang, l(Text::Size), report::size(lang, size)),
                        Style::new(),
                    );
                }
                if let Some(at) = p.installed_at {
                    text(
                        &pair(lang, l(Text::InstalledOn), report::date(at)),
                        Style::new(),
                    );
                }
            }
            None => text(
                &pair(lang, l(Text::Package), l(Text::Unmanaged)),
                Style::new(),
            ),
        }
        for e in &copy.executables {
            text(&format!("· {}", report::executable(lang, e)), th.dim);
        }
    }
    if let AppId::Catalog(_) = a.id {
    } else if c.interface == Interface::Unknown && c.evidence.is_empty() {
        text(&pair(lang, l(Text::Why), l(Text::NoEvidence)), th.dim);
    }
    out
}

fn footer_line(s: &State, th: &Theme) -> Line<'static> {
    if let Some(m) = &s.message {
        return Line::styled(printable(m), th.warn);
    }
    let hints: &[(&str, Text)] = match (&s.popup, s.searching, s.reading) {
        (Some(Popup::Launch(form)), ..) => &[
            ("Enter", Text::KeyLaunch),
            ("Tab", Text::KeyNextField),
            ("Esc", Text::KeyBack),
            ("Ctrl-S", Text::KeySaveProfile),
            ("Ctrl-D", Text::KeyDeleteProfile),
        ][..if form.profile > 0 { 5 } else { 4 }],
        (Some(Popup::Edit(..)), ..) => &[("Enter", Text::KeySave), ("Esc", Text::KeyBack)],
        (Some(Popup::Help(_)), ..) => &[("j k", Text::KeyMove), ("Esc", Text::KeyBack)],
        (Some(Popup::Dashboard(_)), ..) => &[("Esc", Text::KeyBack)],
        (Some(Popup::Preparing(_)), ..) => &[("Esc", Text::KeyCancel)],
        (Some(Popup::Confirm(plan, _)), ..) => &[
            ("y", Text::KeyConfirm),
            ("Esc", Text::KeyCancel),
            (
                "Tab",
                match plan.alternative {
                    Some(Operation::Upgrade { aur: true, .. }) => Text::KeyWithAur,
                    Some(Operation::Upgrade { aur: false, .. }) => Text::KeyWithoutAur,
                    Some(Operation::Remove { unneeded: true, .. }) => Text::KeyUnneeded,
                    Some(Operation::Remove { .. }) => Text::KeyKeepDependencies,
                    _ => Text::KeyMove,
                },
            ),
        ][..if plan.alternative.is_some() { 3 } else { 2 }],
        (Some(_), ..) => &[("Enter", Text::KeyChoose), ("Esc", Text::KeyBack)],
        (_, true, _) => &[
            ("Enter", Text::KeyLaunch),
            ("↑↓", Text::KeyMove),
            ("Esc", Text::KeyBack),
        ],
        (_, _, true) => &[
            ("Enter", Text::KeyLaunch),
            ("j k", Text::KeyMove),
            ("h", Text::KeyBack),
        ],
        _ if s.filter == Filter::Catalog && s.selected().is_none() => &[
            ("/", Text::KeySearch),
            ("i", Text::KeyInstallShort),
            ("Enter", Text::KeyDetails),
            ("s", Text::KeySort),
            ("?", Text::KeyHelp),
            ("q", Text::KeyQuit),
        ],
        _ if s.filter == Filter::Online => &[
            ("/", Text::KeySearch),
            ("i", Text::KeyInstallShort),
            ("Enter", Text::KeyDetails),
            ("Tab", Text::KeyFilter),
            ("?", Text::KeyHelp),
            ("q", Text::KeyQuit),
        ],
        _ => &[
            ("Enter", Text::KeyLaunch),
            ("/", Text::KeySearch),
            ("f", Text::KeyFavorite),
            ("?", Text::KeyHelp),
            ("q", Text::KeyQuit),
        ],
    };
    // Keys inside popups never change.
    let shown = |key: &'static str| match s.popup {
        Some(_) => key_name(s.lang, key).to_owned(),
        None => s.keys.label(key_name(s.lang, key)),
    };
    let spans = hints.iter().flat_map(|(key, text)| {
        [
            Span::styled(shown(key), th.accent),
            Span::styled(format!(" {}  ", t(s.lang, *text)), th.dim),
        ]
    });
    Line::from_iter(spans)
}

fn key_name(lang: Lang, key: &'static str) -> &'static str {
    match (lang, key) {
        (Lang::Fr, "Enter") => "Entrée",
        (Lang::Fr, "Esc") => "Échap",
        (Lang::Fr, "y") => "o",
        _ => key,
    }
}

fn draw_help(f: &mut Frame, s: &mut State, th: &Theme) {
    let lang = s.lang;
    let Some(Popup::Help(scroll)) = &mut s.popup else {
        return;
    };
    let keys = [
        ("Enter", Text::KeyLaunch),
        ("a", Text::KeyLaunchWith),
        ("/", Text::KeySearch),
        ("j k ↑ ↓", Text::KeyMove),
        ("g G", Text::KeyEnds),
        ("PgUp PgDn", Text::KeyPage),
        ("l h → ←", Text::KeyDetails),
        ("Tab S-Tab", Text::KeyFilter),
        ("s", Text::KeySort),
        ("f", Text::KeyFavorite),
        ("c", Text::KeyClassify),
        ("x", Text::KeyHide),
        ("r", Text::KeyRefresh),
        ("v", Text::KeyCheck),
        ("i", Text::KeyInstall),
        ("u", Text::KeyUpgrade),
        ("d", Text::KeyRemove),
        ("U", Text::KeyUpstream),
        ("n", Text::KeyNote),
        ("t", Text::KeyCollections),
        ("D", Text::Dashboard),
        ("Ctrl-Z", Text::KeySuspend),
        ("Esc", Text::KeyBack),
        ("q", Text::KeyQuit),
    ];
    let lines = keys.into_iter().map(|(key, text)| {
        Line::from(vec![
            Span::styled(fit(&s.keys.label(key_name(lang, key)), 11), th.accent),
            t(lang, text).into(),
        ])
    });
    // The footer keeps the keys.
    let height = f.area().height.saturating_sub(4);
    let total = lines.len() as u16;
    *scroll = (*scroll).min(total.saturating_sub(height));
    let mut title = t(lang, Text::KeyHelp).to_owned();
    if total > height {
        title = format!("{title}  {}/{total} ↓", (*scroll + height).min(total));
    }
    let lines = lines.skip(*scroll as usize).take(height as usize);
    popup(f, th, &title, lines.collect(), 76);
}

fn draw_plan(f: &mut Frame, s: &mut State, th: &Theme) {
    let Some(Popup::Confirm(plan, scroll)) = &mut s.popup else {
        return;
    };
    // Everything but the list of packages; the footer keeps the keys.
    let (width, height) = (76.min(f.area().width), f.area().height.saturating_sub(4));
    let lines: Vec<Line> = report::plan(s.lang, plan)
        .iter()
        .flat_map(|l| wrap(l, (width as usize).saturating_sub(4)))
        .map(Line::raw)
        .collect();
    let total = lines.len() as u16;
    *scroll = (*scroll).min(total.saturating_sub(height));
    let shown = lines
        .into_iter()
        .skip(*scroll as usize)
        .take(height as usize);
    let mut title = printable(&report::plan_title(s.lang, &plan.operation));
    if total > height {
        title = format!("{title}  {}/{total} ↓", (*scroll + height).min(total));
    }
    popup(f, th, &title, shown.collect(), width);
}

fn draw_form(f: &mut Frame, lang: Lang, th: &Theme, form: &Form) {
    let program = printable(&form.programs[form.program].display().to_string());
    let program = match form.programs.len() {
        1 => program,
        n => format!("{program}  ‹{}/{n}›", form.program + 1),
    };
    let profile = match form.profile.checked_sub(1) {
        Some(n) => &form.profiles[n].name,
        None => t(lang, Text::NoProfile),
    };
    let profile = match form.profiles.len() {
        0 => profile.to_owned(),
        n => format!("{}  ‹{}/{n}›", printable(profile), form.profile),
    };
    let fields = [
        (Text::Profile, profile),
        (Text::Program, program),
        (Text::Arguments, printable(&form.args.0)),
        (Text::Directory, printable(&form.dir.0)),
        (Text::Variables, printable(&form.env.0)),
        (Text::SaveAs, printable(&form.name.0)),
    ];
    let labels = fields.each_ref().map(|(k, _)| t(lang, *k).width());
    let label = labels.into_iter().max().unwrap_or(0) + 2;
    let width = 76.min(f.area().width);
    let room = (width as usize).saturating_sub(label + 5);
    let mut lines: Vec<Line> = Vec::new();
    let mut cursor = None;
    for (n, (key, value)) in fields.iter().enumerate() {
        let active = n == form.field;
        let shown = tail(value, room);
        if active && n > 1 {
            cursor = Some((label + shown.width(), n));
        }
        let style = if active { th.accent.bold() } else { th.dim };
        let value = match active && n <= 1 {
            true => Span::styled(shown, th.selected),
            false => Span::raw(shown),
        };
        lines.push(Line::from(vec![
            Span::styled(fit(t(lang, *key), label), style),
            value,
        ]));
    }
    let error = form.error.map(|e| t(lang, e)).unwrap_or_default();
    lines.push(Line::styled(error, th.warn));
    let inside = popup(f, th, t(lang, Text::KeyLaunch), lines, width);
    if let Some((x, y)) = cursor {
        let at = (inside.x + x as u16, inside.y + y as u16);
        f.set_cursor_position((at.0.min(inside.right().saturating_sub(1)), at.1));
    }
}

/// Centered box; returns its inside.
fn popup(f: &mut Frame, th: &Theme, title: &str, lines: Vec<Line>, width: u16) -> Rect {
    let area = f.area();
    let (w, h) = (
        width.min(area.width),
        (lines.len() as u16 + 2).min(area.height),
    );
    let rect = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);
    let block = Block::bordered()
        .title(format!(" {title} "))
        .border_style(th.accent)
        .style(th.base)
        .padding(ratatui::widgets::Padding::horizontal(1));
    let inside = block.inner(rect);
    f.render_widget(Clear, rect);
    f.render_widget(Paragraph::new(lines).block(block), rect);
    inside
}

/// Exactly `width` columns: cut with an ellipsis, or padded.
fn fit(s: &str, width: usize) -> String {
    if s.width() <= width {
        return format!("{s}{}", " ".repeat(width - s.width()));
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    if used < width {
        out.push('…');
        used += 1;
    }
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

/// The end of the text, which is where it is edited.
fn tail(s: &str, width: usize) -> String {
    let mut start = s.len();
    let mut used = 0;
    for (i, c) in s.char_indices().rev() {
        used += c.width().unwrap_or(0);
        if used > width {
            break;
        }
        start = i;
    }
    s[start..].to_owned()
}

/// Word wrap; words longer than a line are cut.
fn wrap(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = vec![String::new()];
    let mut used = 0;
    for word in s.split(' ') {
        let w = word.width();
        if used > 0 && used + 1 + w > width {
            lines.push(String::new());
            used = 0;
        } else if used > 0 {
            lines.last_mut().expect("never empty").push(' ');
            used += 1;
        }
        for c in word.chars() {
            let cw = c.width().unwrap_or(0);
            if used + cw > width {
                lines.push(String::new());
                used = 0;
            }
            lines.last_mut().expect("never empty").push(c);
            used += cw;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};
    use tuiverse_core::store::{Colors, Config, Profile};

    use super::super::state::tests::{hit, press, state};
    use super::*;

    fn render(s: &mut State, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let config = Config {
            colors: Colors::None,
            ..Config::default()
        };
        let theme = Theme::with(Lang::En, &config).unwrap();
        term.draw(|f| draw(f, s, &theme)).unwrap();
        term.backend().to_string()
    }

    #[test]
    fn eighty_columns() {
        let mut s = state();
        let out = render(&mut s, 80, 24);
        assert!(out.contains("Applications 4"), "{out}");
        assert!(out.contains("btop") && out.contains("Moniteur"), "{out}");
        assert!(out.contains("Entrée lancer"), "{out}");
        assert!(!out.contains("Installation"), "{out}");
        press(&mut s, "l");
        let out = render(&mut s, 80, 24);
        assert!(
            out.contains("Installation") && !out.contains("gitui"),
            "{out}"
        );
    }

    #[test]
    fn wide_shows_both() {
        let out = render(&mut state(), 150, 30);
        assert!(out.contains("TUIverse") && out.contains("Installation") && out.contains("gitui"));
    }

    #[test]
    fn updates_and_repositories() {
        let mut s = state();
        press(&mut s, "\t\t");
        let out = render(&mut s, 80, 24);
        assert!(out.contains("Pas encore vérifié"), "{out}");
        assert!(out.contains("Dépôts") && out.contains("Favoris"), "{out}");
        s.items[0].update = Some(Checked {
            installed: "1".into(),
            available: Some("2".into()),
            ignored: false,
        });
        press(&mut s, "\t\t\t\t\t\t\t");
        assert!(render(&mut s, 80, 24).contains("↑ btop"));
        press(&mut s, "\t\t\t\t");
        s.set_hits(vec![hit("zellij", true), hit("other", false)]);
        press(&mut s, "j");
        let out = render(&mut s, 130, 24);
        assert!(
            out.contains("zellij") && out.contains("inconnu, hors catalogue"),
            "{out}"
        );
    }

    #[test]
    fn any_size_and_any_popup() {
        for keys in [
            "",
            "?",
            "c",
            "a",
            "n",
            "t",
            "/gi",
            "l",
            "/zzz",
            "\t",
            "\t\t",
            "\t\t\t",
            "\t\t\tjl",
            "\t\t\t\t",
            "\t\t\t\tjl",
        ] {
            let mut s = state();
            s.set_hits(vec![hit("zellij", true), hit("other", false)]);
            press(&mut s, keys);
            for w in [1, 5, 29, 30, 31, 60, 99, 100, 200] {
                for h in [1, 7, 8, 12, 50] {
                    render(&mut s, w, h);
                }
            }
        }
    }

    #[test]
    fn help_shows_every_key() {
        for lang in [Lang::Fr, Lang::En] {
            let mut s = state();
            s.lang = lang;
            press(&mut s, "?");
            assert!(render(&mut s, 80, 24).contains(t(lang, Text::KeyLaunchWith)));
            press(&mut s, "jjjjjjjjjjjj");
            let out = render(&mut s, 80, 24);
            assert!(
                out.contains("Ctrl-Z") && out.contains(t(lang, Text::KeyQuit)),
                "{out}"
            );
        }
    }

    #[test]
    fn chosen_keys_are_shown_and_obeyed() {
        let mut s = state();
        let config = [("help".to_owned(), 'H'), ("quit".to_owned(), 'Q')].into();
        s.keys = Keymap::new(Lang::Fr, &config).unwrap();
        let out = render(&mut s, 80, 24);
        assert!(out.contains("H aide") && out.contains("Q quitter"), "{out}");
        press(&mut s, "?");
        assert!(s.popup.is_none());
        press(&mut s, "H");
        assert!(render(&mut s, 80, 24).contains("j k"));
        assert!(matches!(s.popup, Some(Popup::Help(_))));
    }

    #[test]
    fn profile_variables_stay_out_of_the_details() {
        let mut s = state();
        let id = s.selected().unwrap().app.id.to_string();
        let choices = s.choices.entry(id).or_default();
        choices.note = "à essayer".into();
        choices.save_profile(Profile {
            name: "maison".into(),
            env: "TOKEN=secret".into(),
            ..Profile::default()
        });
        let out = render(&mut s, 150, 30);
        assert!(out.contains("à essayer") && out.contains("maison"), "{out}");
        assert!(!out.contains("secret"), "{out}");
    }

    #[test]
    fn selection_is_always_on_screen() {
        let mut s = state();
        press(&mut s, "G");
        assert!(render(&mut s, 60, 8).contains("watch"));
    }

    #[test]
    fn widths() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("日本語", 4).width(), 4);
        assert_eq!(fit("a", 0), "");
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(wrap("un deux trois", 7), ["un deux", "trois"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    }
}
