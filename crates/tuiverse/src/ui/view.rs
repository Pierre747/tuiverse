//! Drawing. Reads the state; writes into it only what depends on the size of the
//! terminal: scrolling, and the places that can be clicked.

use ratatui::{
    Frame,
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Margin, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Padding, Paragraph, Widget},
};
use tuiverse_core::{
    adapter::Operation,
    catalog::Category,
    model::{AppId, Interface},
    text::printable,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{
    sky,
    state::{Click, Edited, Filter, Form, Item, Popup, Row, Sort, State, TYPES, Tab},
    theme::{Rgb, Theme, color, glint, mix, ramp},
};
use crate::{
    engine::Hit,
    engine::names,
    report,
    words::{Text, category, confidence, evidence, interface, pair, t},
};

/// From here on, the list and the details are side by side.
const WIDE: u16 = 96;
const WINDOW: u16 = 78;

struct Button {
    key: String,
    label: &'static str,
    role: Style,
    event: KeyEvent,
}

impl Button {
    fn new(key: impl Into<String>, label: Text, role: Style, code: KeyCode) -> Self {
        Self {
            key: key.into(),
            label: t(label),
            role,
            event: KeyEvent::from(code),
        }
    }

    fn control(key: char, label: Text, role: Style) -> Self {
        Self {
            event: KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL),
            ..Self::new(
                format!("Ctrl-{}", key.to_ascii_uppercase()),
                label,
                role,
                KeyCode::Null,
            )
        }
    }

    fn width(&self) -> u16 {
        (self.key.width() + self.label.width() + 3) as u16
    }
}

pub fn draw(f: &mut Frame, s: &mut State, th: &Theme) {
    let area = f.area();
    s.motion.tick();
    s.places.clear();
    f.render_widget(Block::new().style(th.base), area);
    if area.width < 30 || area.height < 8 {
        f.render_widget(Paragraph::new(t(Text::TooSmall)), area);
        th.adapt(f.buffer_mut());
        return;
    }
    let title = match (area.width, area.height) {
        (60.., 32..) => 7,
        (50.., 22..) => 5,
        _ => 1,
    };
    let tabs = if area.height >= 20 { 3 } else { 1 };
    let wide = area.width >= WIDE;
    let actions = u16::from(!wide && area.height >= 12 && s.count() > 0);
    let [top, tabs, status, body, actions, _, footer] = Layout::vertical([
        Constraint::Length(title),
        Constraint::Length(tabs),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(actions),
        Constraint::Length(u16::from(area.height >= 32)),
        Constraint::Length(1),
    ])
    .areas(area);
    let time = s.motion.time;
    if title > 1 {
        sky::draw(f.buffer_mut(), top, th, time);
    } else {
        sky::small(f.buffer_mut(), top.x + 2, top.y, th, time);
    }
    draw_tabs(f, s, th, tabs);
    draw_status(f, s, th, status.inner(Margin::new(2, 0)));
    let body = body.inner(Margin::new(1, 0));
    if wide && s.count() > 0 {
        let side = (area.width * 38 / 100).clamp(38, 64);
        let [list, _, card] = Layout::horizontal([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(side),
        ])
        .areas(body);
        draw_list(f, s, th, list);
        draw_card(f, s, th, card, true);
    } else if s.reading {
        draw_card(f, s, th, body, false);
    } else {
        draw_list(f, s, th, body);
    }
    if actions.height > 0 {
        let all = buttons(s, th);
        draw_buttons(
            f.buffer_mut(),
            &mut s.places,
            th,
            actions.inner(Margin::new(2, 0)),
            &all,
        );
    }
    draw_footer(f, s, th, footer.inner(Margin::new(2, 0)));
    draw_message(f, s, th);
    draw_popup(f, s, th);
    if let Some(start) = s.motion.cheered {
        let part = s.motion.since(start, 1.2);
        if part < 1.0 {
            sky::cheer(f.buffer_mut(), th, part);
        } else {
            s.motion.cheered = None;
        }
    }
    th.adapt(f.buffer_mut());
}

/// Writes at most `room` columns; returns the column after the text.
fn put(b: &mut Buffer, x: u16, y: u16, text: &str, room: usize, style: Style) -> u16 {
    b.set_stringn(x, y, text, room, style).0
}

/// Light of the northern lights at a column, for lines that shine.
fn shine(th: &Theme, x: u16, time: f32) -> Style {
    match &th.paint {
        Some(p) => Style::new().fg(color(mix(
            ramp(&p.sky, f32::from(x) / 60.0 + time * 0.2),
            p.accent,
            0.35,
        ))),
        None => th.accent,
    }
}

fn draw_tabs(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    let tall = area.height >= 3;
    let counts = [
        s.items.iter().filter(|i| Filter::Apps.accepts(i)).count(),
        s.catalog.len(),
        s.updatable().count() + usize::from(s.own_update().is_some()),
    ];
    // Zero would say that everything is up to date.
    let shown = |n: usize, tab: Tab| match tab {
        Tab::Updates if n == 0 && s.updates.checked_at.is_empty() => "–".to_owned(),
        _ => n.to_string(),
    };
    let labels: Vec<String> = Tab::LIST
        .iter()
        .zip(counts)
        .map(|(tab, n)| match area.width {
            0..42 => format!(" {} ", t(tab.label())),
            42..60 => format!(" {} {} ", t(tab.label()), shown(n, *tab)),
            _ => format!("  {}  {}  ", t(tab.label()), shown(n, *tab)),
        })
        .collect();
    let left = area.x + 1 + if area.width >= 60 { 1 } else { 0 };
    // On one line, the title is above and the search takes the place of the tabs.
    let used: u16 = labels.iter().map(|l| l.width() as u16 + 1).sum();
    let free = area.width.saturating_sub(left - area.x + used + 2);
    let active = s.searching || s.finding();
    let search = match free {
        20.. => {
            let w = free.min((area.width * 38 / 100).clamp(20, 64));
            Some(Rect::new(area.right() - 1 - w, area.y, w, area.height))
        }
        _ if active => Some(Rect::new(area.x + 1, area.y, area.width - 2, area.height)),
        _ => None,
    };
    let y = area.y + u16::from(tall);
    let buffer = f.buffer_mut();
    if tall {
        for x in area.x..area.right() {
            put(buffer, x, y + 1, "─", 1, th.line);
        }
    }
    if free >= 20 || !active {
        let now = Tab::LIST.iter().position(|tab| *tab == s.tab).unwrap_or(0);
        s.motion.tab = s.motion.glide(s.motion.tab, now as f32);
        let mut x = left;
        let mut spans = vec![];
        for (n, (tab, label)) in Tab::LIST.into_iter().zip(&labels).enumerate() {
            let width = label.width() as u16;
            let style = match (n == now && !active, tall) {
                (true, true) => th.base.bold(),
                (true, false) => th.accent.bold().underlined(),
                (false, _) => th.dim,
            };
            put(buffer, x, y, label, area.width as usize, style);
            // An update is worth a color.
            if tab == Tab::Updates && counts[2] > 0 && area.width >= 42 {
                let n = counts[2].to_string();
                let at = x + label.trim_end().width() as u16 - n.width() as u16;
                put(buffer, at, y, &n, 9, th.warn.bold());
            }
            let place = Rect::new(x, area.y, width, area.height);
            s.places.push((place, Click::Tab(tab)));
            spans.push((f32::from(x), f32::from(width)));
            x += width + 1;
        }
        if tall && !active {
            // The line under the current tab, on its way from the last one.
            let at = s.motion.tab;
            let (a, b) = (spans[at as usize], spans[(at.ceil() as usize).min(2)]);
            let part = at.fract();
            let start = (a.0 + (b.0 - a.0) * part).round() as u16;
            let width = (a.1 + (b.1 - a.1) * part).round() as u16;
            for x in start..(start + width).min(area.right()) {
                put(buffer, x, y + 1, "━", 1, shine(th, x, s.motion.time));
            }
        }
    }
    if let Some(place) = search {
        draw_search(f, s, th, place, tall);
        s.places.push((place, Click::Search));
    }
}

fn draw_search(f: &mut Frame, s: &State, th: &Theme, area: Rect, boxed: bool) {
    let on = s.searching || s.finding();
    let inside = if boxed {
        let border = if on { th.accent } else { th.line };
        let block = frame(th, border);
        let inside = block.inner(area);
        f.render_widget(Clear, area);
        f.render_widget(block.style(th.base), area);
        inside
    } else {
        area
    };
    let buffer = f.buffer_mut();
    let key = s.keys.label("/");
    let x = put(buffer, inside.x, inside.y, &key, 2, th.accent.bold()) + 1;
    let room = inside.right().saturating_sub(x) as usize;
    if !on {
        put(buffer, x, inside.y, t(Text::SearchHint), room, th.dim);
        return;
    }
    let shown = tail(&printable(&s.query.0), room.saturating_sub(1));
    let end = put(buffer, x, inside.y, &shown, room, th.base);
    if s.searching && s.popup.is_none() {
        f.set_cursor_position((end.min(inside.right() - 1), inside.y));
    }
}

/// What the list is, and what is going on.
fn draw_status(f: &mut Frame, s: &State, th: &Theme, area: Rect) {
    let sort = match s.sort {
        _ if s.tab == Tab::Installed && s.filter == Filter::Recent => Sort::Recent,
        Sort::Category => Sort::Category,
        _ if s.tab == Tab::Catalog => Sort::Name,
        sort => sort,
    };
    let sort = format!("{} {}", t(Text::SortedBy), t(sort.label()));
    let left = match s.tab {
        _ if s.finding() => t(Text::SearchEverywhere).to_owned(),
        Tab::Installed => format!("{}, {sort}", t(s.filter.label())),
        Tab::Catalog => format!("{}, {sort}", t(Text::CatalogIntro)),
        Tab::Updates => match s.updates.checked_at.values().min() {
            Some(at) => format!(
                "{} {}. {}: {}",
                t(Text::CheckedOnTitle),
                report::date(*at as i64),
                t(Text::EveryPackage),
                s.updates.available().count()
            ),
            None => String::new(),
        },
    };
    let busy = [
        (s.scanning, Text::Scanning),
        (s.checking, Text::Checking),
        (s.asking, Text::Asking),
        (s.refreshing, Text::CatalogRefreshing),
        (s.online.running, Text::SearchingOnline),
    ];
    let busy = busy.into_iter().find(|(on, _)| *on).map(|(_, text)| {
        let all = th.marks.spinner;
        let mark = all[(s.motion.time * 11.0) as usize % all.len()];
        let who = match text {
            Text::Checking => names(&s.waiting).join(", "),
            _ => String::new(),
        };
        format!("{mark} {} {who}", t(text)).trim_end().to_owned()
    });
    let right = busy.unwrap_or_default();
    let width = area.width as usize;
    let room = width.saturating_sub(right.width() + 2);
    let buffer = f.buffer_mut();
    put(buffer, area.x, area.y, &fit(&left, room), room, th.dim);
    let x = area.right() - (right.width() as u16).min(area.width);
    put(buffer, x, area.y, &right, width, th.accent);
}

/// Green when installed: the same everywhere.
fn mark(th: &Theme, installed: bool, newer: bool) -> (String, Style) {
    let m = &th.marks;
    match (installed, newer) {
        (_, true) => (format!("{} {}", m.up, t(Text::MarkUpdate)), th.warn.bold()),
        (true, _) => (
            format!("{} {}", m.on, t(Text::MarkInstalled)),
            th.good.bold(),
        ),
        _ => (format!("{} {}", m.off, t(Text::MarkAvailable)), th.dim),
    }
}

fn first_category(i: &Item) -> Option<Category> {
    i.app.categories.first().and_then(|c| Category::from_key(c))
}

/// What a line of the list shows.
struct Shown {
    star: bool,
    icon: String,
    name: String,
    hue: Option<Rgb>,
    description: String,
    mark: (String, Style),
}

impl Shown {
    fn item(i: &Item, th: &Theme) -> Self {
        let category = first_category(i);
        let description = match i.description.as_str() {
            "" => i.app.default_executable.display().to_string(),
            d => d.to_owned(),
        };
        Self {
            star: i.app.favorite,
            icon: th.icon(category),
            name: i.app.name.clone(),
            hue: th.hue(category),
            description,
            mark: mark(th, true, i.newer().is_some()),
        }
    }

    fn of(s: &State, row: Row, th: &Theme) -> Self {
        match row {
            Row::App(n) => Self::item(&s.items[n], th),
            Row::Listed(n) => {
                let l = &s.catalog[n];
                match s.installed(l) {
                    Some(i) => Self {
                        description: l.description.clone(),
                        ..Self::item(i, th)
                    },
                    None => Self {
                        star: false,
                        icon: th.icon(Some(l.symbol)),
                        name: l.name.clone(),
                        hue: th.hue(Some(l.symbol)),
                        description: l.description.clone(),
                        mark: mark(th, false, false),
                    },
                }
            }
            Row::Own => Self {
                star: false,
                icon: th.icon(None),
                name: "TUIverse".to_owned(),
                hue: th.hue(None),
                description: s.own_change(),
                mark: mark(th, true, true),
            },
            Row::Ask => {
                let asked = s.online.asked.is_some()
                    && !s.online.running
                    && s.rows.iter().any(|r| matches!(r, Row::Hit(_)));
                Self {
                    star: false,
                    icon: String::new(),
                    name: String::new(),
                    hue: None,
                    description: t(match (s.online.running, asked) {
                        (true, _) => Text::SearchingOnline,
                        (_, true) => Text::FoundOnline,
                        _ => Text::AskOnline,
                    })
                    .to_owned(),
                    mark: (String::new(), th.dim),
                }
            }
            Row::Hit(n) => {
                let h = &s.online.hits[n];
                let origin = report::origin(&h.found);
                Self {
                    star: false,
                    icon: th.icon(None),
                    name: h.found.name.clone(),
                    hue: th.hue(None),
                    description: format!("{origin}  {}", h.found.description),
                    mark: mark(th, h.found.installed.is_some(), false),
                }
            }
        }
    }
}

fn draw_list(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    let height = area.height as usize;
    s.page = height;
    let count = s.count();
    if count == 0 {
        s.top = 0;
        return draw_empty(f, s, th, area);
    }
    // Keeps the selection in sight, with the neighbors it can have.
    let near = (height / 5).min(3);
    s.top = s
        .top
        .max((s.cursor + near + 1).saturating_sub(height))
        .min(s.cursor.saturating_sub(near))
        .min(count.saturating_sub(height));
    let motion = &mut s.motion;
    motion.select(s.cursor);
    motion.top = motion.glide(motion.top, s.top as f32);
    motion.cursor = motion.glide(motion.cursor, s.cursor as f32);
    let top = (motion.top.round() as usize).min(count - 1);
    let bar = (motion.cursor.round() as usize).clamp(top, top + height - 1);
    let bar = bar.min(count - 1);
    // Lines come in one after the other.
    let arrived = motion.since(motion.entered, 0.45) * (height as f32 + 6.0);
    let time = motion.time;

    let scroll = u16::from(count > height);
    let width = area.width - scroll;
    let name = (width as usize / 3).clamp(12, 24);
    // Without its word when there is little room.
    let state = if width >= 48 { 11 } else { 1 };
    for (line, n) in (top..count).take(height).enumerate() {
        let y = area.y + line as u16;
        let here = Rect::new(area.x, y, area.width, 1);
        s.places.push((here, Click::Row(n)));
        let left = arrived - line as f32;
        if left <= 0.0 {
            continue;
        }
        let shift = (6.0 - left).max(0.0) as u16;
        let selected = n == bar;
        let shown = Shown::of(s, s.rows[n], th);
        let buffer = f.buffer_mut();
        if selected {
            buffer.set_style(Rect { width, ..here }, th.selected);
            if let Some(p) = &th.paint {
                for x in (0..width).filter(|_| th.exact) {
                    let at = f32::from(x) / 64.0 + time * 0.15;
                    let pulse = 0.5 + 0.5 * (f32::from(x) * 0.12 - time * 3.0).sin();
                    buffer[(area.x + x, y)].set_bg(color(glint(p, at, pulse)));
                }
                put(buffer, area.x, y, "▌", 1, th.accent);
            }
        }
        // Colors chosen for the background are harder to read on the bar.
        let on = |style: Style| match (selected, &th.paint, style.fg) {
            (true, Some(_), Some(ratatui::style::Color::Rgb(r, g, b))) => {
                let text = match th.selected.fg {
                    Some(ratatui::style::Color::Rgb(r, g, b)) => [r, g, b],
                    _ => [r, g, b],
                };
                style.fg(color(mix([r, g, b], text, 0.45)))
            }
            (true, ..) => Style::new(),
            _ => style,
        };
        let mut x = area.x + 1 + shift;
        if shown.star {
            put(buffer, x, y, th.marks.star, 1, on(th.warn));
        }
        x += 2;
        x = put(buffer, x, y, &shown.icon, 2, on(th.accent));
        let end = area.x + width - 1;
        let room = |x: u16| end.saturating_sub(x) as usize;
        if s.rows[n] == Row::Ask {
            let style = if selected { Style::new() } else { th.accent };
            put(buffer, x, y, &shown.description, room(x), style);
            continue;
        }
        let hue = shown
            .hue
            .map_or(th.base, |c| Style::new().fg(color(c)))
            .bold();
        let hue = if selected { Style::new() } else { hue };
        put(
            buffer,
            x,
            y,
            &fit(&printable(&shown.name), name),
            room(x),
            hue,
        );
        x += name as u16 + 1;
        let wide = room(x).saturating_sub(state + 1);
        let description = printable(&shown.description);
        let description = match selected {
            true => s.motion.roll(&description, wide),
            false => description,
        };
        let style = if selected { Style::new() } else { th.dim };
        put(buffer, x, y, &fit(&description, wide), wide, style);
        let (word, style) = &shown.mark;
        put(buffer, end - state as u16, y, word, state, on(*style));
    }
    if scroll > 0 {
        let size = (height * height / count).max(1);
        let first = (height - size) * top / (count - height).max(1);
        for y in 0..height {
            let (symbol, style) = match (first..first + size).contains(&y) {
                true => ("┃", th.accent),
                false => ("│", th.line),
            };
            let at = (area.right() - 1, area.y + y as u16);
            f.buffer_mut()[at].set_symbol(symbol).set_style(style);
        }
    }
}

fn draw_empty(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    let room = (area.width as usize).saturating_sub(6).min(60);
    let lines = wrap(s.empty_text(), room);
    let y = area.y + area.height.saturating_sub(lines.len() as u16 + 2) / 3;
    let buffer = f.buffer_mut();
    let count = lines.len() as u16;
    for (n, line) in (0..).zip(lines) {
        if y + n < area.bottom() {
            put(buffer, area.x + 3, y + n, &line, room, th.dim);
        }
    }
    let place = Rect::new(area.x + 3, y + count + 1, room as u16, 1).intersection(area);
    if place.height > 0 {
        let all = buttons(s, th);
        draw_buttons(buffer, &mut s.places, th, place, &all);
    }
}

/// What can be done with the selection.
fn buttons(s: &State, th: &Theme) -> Vec<Button> {
    let key = |k: char| s.keys.shown(k).to_string();
    let plain = |k: char, text, role| Button::new(key(k), text, role, KeyCode::Char(k));
    let enter = |text, role| Button::new("Enter", text, role, KeyCode::Enter);
    let mut out = vec![];
    if s.row() == Some(Row::Ask) {
        return vec![enter(Text::DoSearch, th.accent)];
    }
    let own = s.row() == Some(Row::Own);
    let hit = s
        .selected_hit()
        .is_some_and(|h| h.found.installed.is_some());
    if let Some(i) = s.selected() {
        out.push(enter(Text::DoOpen, th.accent));
        // Letters go to the search while it is being typed.
        if i.newer().is_some() && !s.searching {
            out.push(plain('u', Text::DoUpdate, th.warn));
        }
        if i.app.package().is_some() {
            out.push(match s.searching {
                true => Button::new("Del", Text::DoUninstall, th.danger, KeyCode::Delete),
                false => plain('d', Text::DoUninstall, th.danger),
            });
        }
    } else if hit {
        out.push(plain('d', Text::DoUninstall, th.danger));
    } else if own {
        out.push(enter(Text::DoUpdate, th.warn));
    } else if s.row().is_some() {
        out.push(enter(Text::DoInstall, th.good));
    }
    if s.tab == Tab::Updates && !s.finding() && !s.searching {
        // Other packages may have updates when no application has.
        if s.count() > 0 || s.updates.available().count() > 0 {
            out.push(plain('U', Text::DoUpdateAll, th.warn));
        }
        if !s.checking {
            out.push(plain('v', Text::DoCheck, th.accent));
        }
    }
    out
}

/// Buttons from left to right, on as many lines as needed and possible.
fn draw_buttons(
    b: &mut Buffer,
    places: &mut Vec<(Rect, Click)>,
    th: &Theme,
    area: Rect,
    all: &[Button],
) {
    let (mut x, mut y) = (area.x, area.y);
    for button in all {
        let width = button.width();
        if x > area.x && x + width > area.right() {
            (x, y) = (area.x, y + 2);
        }
        if y >= area.bottom() {
            return;
        }
        let text = format!(" {} {} ", button.key, button.label);
        let room = area.right().saturating_sub(x) as usize;
        put(b, x, y, &text, room, th.button(button.role));
        let place = Rect::new(x, y, width.min(room as u16), 1);
        places.push((place, Click::Key(button.event)));
        x += width + 1;
    }
}

/// Lines [`draw_buttons`] needs.
fn button_lines(all: &[Button], width: u16) -> u16 {
    let (mut x, mut lines) = (0, u16::from(!all.is_empty()));
    for button in all {
        if x > 0 && x + button.width() > width {
            (x, lines) = (0, lines + 2);
        }
        x += button.width() + 1;
    }
    lines
}

fn frame(th: &Theme, border: Style) -> Block<'static> {
    Block::bordered()
        .border_type(match th.marks.rounded {
            true => BorderType::Rounded,
            false => BorderType::Plain,
        })
        .border_style(border)
        .padding(Padding::horizontal(1))
}

fn draw_card(f: &mut Frame, s: &mut State, th: &Theme, area: Rect, wide: bool) {
    let block = frame(th, th.line);
    let inside = block.inner(area);
    f.render_widget(block, area);
    s.places.push((area, Click::Details));
    if th.paint.is_some() {
        // Light runs around the card.
        let (w, h) = (area.width, area.height);
        for at in area.positions() {
            let (x, y) = (at.x - area.x, at.y - area.y);
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let turn = if y == 0 || x == w - 1 {
                    x + y
                } else {
                    2 * (w + h) - x - y
                };
                let style = shine(th, turn, s.motion.time);
                f.buffer_mut()[at].set_style(style);
            }
        }
    }
    let all = if wide { buttons(s, th) } else { vec![] };
    let below = button_lines(&all, inside.width);
    let below = if below > 0 { below + 1 } else { 0 };
    let [text, actions] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(below)]).areas(inside);
    let actions = Rect {
        y: (actions.y + 1).min(actions.bottom()),
        height: actions.height.saturating_sub(1),
        ..actions
    };
    draw_buttons(f.buffer_mut(), &mut s.places, th, actions, &all);
    let lines = card(s, th, text.width as usize);
    let max = (lines.len() as u16).saturating_sub(text.height);
    s.detail_scroll = s.detail_scroll.min(max);
    f.render_widget(Paragraph::new(lines).scroll((s.detail_scroll, 0)), text);
    if s.detail_scroll < max {
        let at = (area.right() - 4, text.bottom().min(area.bottom() - 1));
        f.buffer_mut()[at].set_symbol("↓").set_style(th.accent);
    }
}

/// Paragraphs and `label  value` lines of a card.
struct Card<'a> {
    th: &'a Theme,
    width: usize,
    lines: Vec<Line<'static>>,
}

const LABEL: usize = 13;

impl Card<'_> {
    fn gap(&mut self) {
        self.lines.push(Line::raw(""));
    }

    fn text(&mut self, text: &str, style: Style) {
        let lines = wrap(&printable(text), self.width);
        self.lines
            .extend(lines.into_iter().map(|l| Line::styled(l, style)));
    }

    fn field(&mut self, label: Text, value: impl AsRef<str>, style: Style) {
        let value = printable(value.as_ref());
        if value.is_empty() {
            return;
        }
        let mut label = t(label);
        for line in wrap(&value, self.width.saturating_sub(LABEL)) {
            self.lines.push(Line::from(vec![
                Span::styled(fit(label, LABEL), self.th.dim),
                Span::styled(line, style),
            ]));
            label = "";
        }
    }

    /// Colored tile with initials, name, category and state.
    fn head(&mut self, name: &str, hue: Option<Rgb>, kind: &str, mark: (String, Style)) {
        let name = printable(name);
        let initials: String = name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect();
        let tile = match hue {
            Some(c) => self.th.button(Style::new().fg(color(c))),
            None => self.th.button(self.th.accent),
        };
        let room = self.width.saturating_sub(9);
        let rows = [
            (
                "      ".to_owned(),
                Span::styled(fit(&name, room), self.th.base.bold()),
            ),
            (
                format!("  {} ", fit(&initials, 3)),
                Span::styled(fit(kind, room), self.th.dim),
            ),
            ("      ".to_owned(), Span::styled(mark.0, mark.1)),
        ];
        for (left, right) in rows {
            self.lines.push(Line::from(vec![
                Span::styled(left, tile),
                "  ".into(),
                right,
            ]));
        }
        self.gap();
    }
}

fn card(s: &State, th: &Theme, width: usize) -> Vec<Line<'static>> {
    let mut c = Card {
        th,
        width,
        lines: vec![],
    };
    match (s.selected(), s.selected_entry(), s.selected_hit()) {
        (Some(i), ..) => item_card(&mut c, s, i),
        (_, Some(l), _) => {
            c.head(
                &l.name,
                th.hue(Some(l.symbol)),
                l.category,
                mark(th, false, false),
            );
            c.text(&l.description, th.base);
            c.gap();
            c.field(Text::Website, &l.homepage, th.base);
            c.field(Text::Commands, &l.commands, th.base);
            for (n, package) in l.packages.iter().enumerate() {
                let label = if n == 0 { Text::Packages } else { Text::Blank };
                c.field(label, package, th.base);
            }
            c.field(Text::Language, &l.language, th.base);
        }
        (.., Some(h)) => hit_card(&mut c, h),
        _ if s.row() == Some(Row::Own) => {
            c.head("TUIverse", th.hue(None), "", mark(th, true, true));
            c.text(t(Text::OwnNewer), th.base);
            c.gap();
            c.field(Text::Version, s.own_change(), th.base);
        }
        _ if s.row() == Some(Row::Ask) => {
            c.text(t(Text::AskTitle), th.base.bold());
            c.gap();
            c.text(t(Text::AskExplained), th.base);
        }
        _ => return c.lines,
    }
    if let Some(AppId::Catalog(id)) = s.selected_id()
        && let Some(a) = s.upstream.0.get(&id)
    {
        c.gap();
        c.field(Text::UpstreamShort, report::announced(a), th.base);
    }
    c.lines
}

fn hit_card(c: &mut Card, h: &Hit) {
    let th = c.th;
    let f = &h.found;
    let known = h.application.is_some();
    let kind = t(if known {
        Text::KnownApp
    } else {
        Text::TypeUnknown
    });
    let name = h.application.as_ref().unwrap_or(&f.name);
    c.head(
        name,
        th.hue(None),
        kind,
        mark(th, f.installed.is_some(), false),
    );
    c.text(&f.description, th.base);
    c.gap();
    let version = match f.version.as_str() {
        "" => t(Text::Unknown),
        v => v,
    };
    c.field(Text::Version, version, th.base);
    c.field(Text::From, report::origin(f), th.base);
    c.field(Text::Package, &f.name, th.base);
    if let Some(v) = f.votes {
        c.field(Text::Votes, v.to_string(), th.base);
    }
    if f.out_of_date {
        c.text(t(Text::OutOfDate), th.warn);
    }
}

fn item_card(c: &mut Card, s: &State, i: &Item) {
    let th = c.th;
    let plain = th.base;
    let a = &i.app;
    let first = first_category(i);
    let kind = first.map_or(t(Text::TypeUnknown), category);
    let state = mark(th, true, i.newer().is_some());
    c.head(&a.name, th.hue(first), kind, state);
    if !i.description.is_empty() {
        c.text(&i.description, plain);
        c.gap();
    }
    let single = a.installations.len() == 1;
    for (n, copy) in a.installations.iter().enumerate() {
        if !single {
            if n > 0 {
                c.gap();
            }
            c.text(&format!("{} {}", t(Text::Copy), n + 1), th.accent);
        }
        let Some(p) = &copy.package else {
            c.field(Text::From, t(Text::Unmanaged), plain);
            continue;
        };
        let version = p.version.as_deref().unwrap_or(t(Text::Unknown));
        let checked = s.updates.of(p);
        let available = checked.and_then(|c| c.available.as_deref());
        match available {
            Some(new) => {
                c.field(Text::Version, format!("{version} → {new}"), th.warn);
                if checked.is_some_and(|c| c.ignored) {
                    c.field(Text::Blank, t(Text::Ignored), th.dim);
                }
            }
            None if checked.is_some() => {
                c.field(
                    Text::Version,
                    format!("{version} ({})", t(Text::Latest)),
                    plain,
                );
            }
            None => c.field(Text::Version, version, plain),
        }
        if let Some(size) = p.installed_size {
            c.field(Text::Size, report::size(size), plain);
        }
        c.field(Text::From, report::short_origin(p), plain);
        if let Some(at) = p.installed_at {
            c.field(Text::InstalledOn, report::date(at), plain);
        }
        c.field(Text::License, p.licenses.join(", "), plain);
    }
    if let Some(at) = i.last_launch {
        c.field(Text::LastOpened, report::date(at as i64), plain);
    }
    c.field(
        Text::Website,
        a.homepage.as_deref().unwrap_or_default(),
        plain,
    );
    if let Some(mine) = s.chosen(&a.id) {
        let names: Vec<&str> = mine.collections.iter().map(String::as_str).collect();
        let profiles: Vec<&str> = mine.profiles.iter().map(|p| p.name.as_str()).collect();
        c.field(Text::Note, &mine.note, th.accent);
        c.field(Text::Collections, names.join(", "), th.accent);
        c.field(Text::ProfilesShort, profiles.join(", "), th.accent);
    }
    c.gap();
    let found = &a.classification;
    let (kind, sure) = (interface(found.interface), confidence(found.confidence));
    // Among the applications, the evidence below says enough.
    let kind = match a.is_certain() {
        true => kind.to_owned(),
        false => format!("{kind}, {sure}"),
    };
    c.field(Text::Type, kind, th.dim);
    for e in &found.evidence {
        c.field(Text::Blank, evidence(e), th.dim);
    }
    if found.interface == Interface::Unknown && found.evidence.is_empty() {
        c.field(Text::Blank, t(Text::NoEvidence), th.dim);
    }
    let mut label = Text::Files;
    for e in a.executables() {
        c.field(label, report::executable(e), th.dim);
        label = Text::Blank;
    }
}

fn draw_footer(f: &mut Frame, s: &mut State, th: &Theme, area: Rect) {
    let hints: &[(&str, Text)] = match (&s.popup, s.searching, s.reading) {
        (Some(_), ..) => return,
        (_, true, _) => &[("↑ ↓", Text::KeyMove), ("Esc", Text::KeyStopTyping)],
        (_, _, true) => &[
            ("j k", Text::KeyScroll),
            ("h", Text::KeyBack),
            ("?", Text::KeyHelp),
        ],
        _ if s.finding() => &[
            ("↑ ↓", Text::KeyMove),
            ("/", Text::KeyEditSearch),
            ("Esc", Text::KeyClearSearch),
            ("?", Text::KeyHelp),
        ],
        _ if s.tab == Tab::Installed => &[
            ("↑ ↓", Text::KeyMove),
            ("← →", Text::KeyTabs),
            ("/", Text::KeySearch),
            ("o", Text::KeyView),
            ("?", Text::KeyHelp),
            ("q", Text::KeyQuit),
        ],
        _ => &[
            ("↑ ↓", Text::KeyMove),
            ("← →", Text::KeyTabs),
            ("/", Text::KeySearch),
            ("s", Text::KeySort),
            ("?", Text::KeyHelp),
            ("q", Text::KeyQuit),
        ],
    };
    let buffer = f.buffer_mut();
    let mut x = area.x;
    for (usual, text) in hints {
        let key = s.keys.label(usual);
        let width = (key.width() + t(*text).width() + 1) as u16;
        if x + width > area.right() {
            break;
        }
        let place = Rect::new(x, area.y, width, 1);
        let after = put(buffer, x, area.y, &key, 9, th.accent.bold());
        put(buffer, after + 1, area.y, t(*text), 30, th.dim);
        if let (Some(c), None) = (usual.chars().next(), usual.chars().nth(1))
            && c != 'q'
        {
            let click = Click::Key(KeyEvent::from(KeyCode::Char(c)));
            s.places.push((place, click));
        }
        x += width + 3;
    }
}

/// News, above the footer, until the next key.
fn draw_message(f: &mut Frame, s: &State, th: &Theme) {
    let (text, style) = match (&s.message, &s.success) {
        (Some(m), _) => (printable(m), th.warn),
        (_, Some(m)) => (
            format!("{} {}", th.marks.done, printable(m)),
            th.good.bold(),
        ),
        _ => return,
    };
    let area = f.area();
    let room = area.width.saturating_sub(8).min(64) as usize;
    let mut lines = wrap(&text, room);
    lines.truncate(area.height.saturating_sub(4).min(6) as usize);
    let width = lines.iter().map(|l| l.width()).max().unwrap_or(0) as u16 + 4;
    let height = lines.len() as u16 + 2;
    let place = Rect::new(
        area.right().saturating_sub(width + 1),
        area.bottom().saturating_sub(height + 1),
        width,
        height,
    );
    let lines: Vec<Line> = lines.into_iter().map(Line::raw).collect();
    f.render_widget(Clear, place);
    let text = Paragraph::new(lines).style(style);
    f.render_widget(text.block(frame(th, style).style(th.base)), place);
}

fn draw_popup(f: &mut Frame, s: &mut State, th: &Theme) {
    if s.popup.is_none() {
        s.motion.opened = None;
        return;
    }
    let started = *s.motion.opened.get_or_insert(s.motion.time);
    let open = s.motion.since(started, 0.18);
    th.fade(f.buffer_mut(), 0.55 * open);
    // Nothing behind the window answers any more.
    s.places.clear();
    s.places.push((f.area(), Click::Outside));
    let mut popup = s.popup.take().expect("checked above");
    let mut w = Window {
        th,
        open,
        color: th.accent,
        width: WINDOW.min(f.area().width),
        places: &mut s.places,
    };
    let close = |text| Button::new("Esc", text, th.dim, KeyCode::Esc);
    let enter = |text| Button::new("Enter", text, th.accent, KeyCode::Enter);
    match &mut popup {
        Popup::Help(scroll) => {
            let lines = help(s.keys.clone(), th);
            w.scrolled(
                f,
                t(Text::HelpTitle),
                lines,
                scroll,
                &[close(Text::KeyClose)],
            );
        }
        Popup::Edit(id, what, input) => {
            let name = s.items.iter().find(|i| i.app.id == *id);
            let name = name.map_or(String::new(), |i| i.app.name.clone());
            let label = match what {
                Edited::Note => Text::Note,
                Edited::Collections => Text::Collections,
            };
            let title = printable(&pair(t(label), name));
            let room = (w.width as usize).saturating_sub(5);
            let shown = tail(&printable(&input.0), room);
            let x = shown.width() as u16;
            let mut lines = vec![Line::raw(shown), Line::raw("")];
            if *what == Edited::Collections {
                let all = s.choices.values().flat_map(|c| &c.collections);
                let mut known: Vec<&str> = all.map(String::as_str).collect();
                known.sort_unstable();
                known.dedup();
                let mut help = t(Text::CollectionsHelp).to_owned();
                if !known.is_empty() {
                    help = format!("{help} {}: {}", t(Text::KnownNames), known.join(", "));
                }
                let help = wrap(&printable(&help), room).into_iter().take(4);
                lines.extend(help.map(|l| Line::styled(l, th.dim)));
            }
            let all = [enter(Text::KeySave), close(Text::KeyCancel)];
            if let Some(inside) = w.show(f, &title, lines, &all) {
                f.set_cursor_position(((inside.x + x).min(inside.right() - 1), inside.y));
            }
        }
        Popup::Dashboard(all) => {
            let label = all.iter().map(|(k, _)| k.width()).max().unwrap_or(0) + 2;
            let room = (w.width as usize).saturating_sub(label + 4);
            let lines = all.iter().map(|(k, v)| {
                Line::from(vec![
                    Span::styled(fit(k, label), th.accent),
                    Span::raw(fit(&printable(v), room)),
                ])
            });
            w.show(
                f,
                t(Text::Dashboard),
                lines.collect(),
                &[close(Text::KeyClose)],
            );
        }
        Popup::Classify(_, now) => {
            let label = |k: &Option<Interface>| k.map_or(t(Text::Automatic), interface);
            let labels = TYPES.iter().map(|k| label(k).to_owned()).collect();
            w.menu(f, t(Text::ClassifyTitle), labels, *now);
        }
        Popup::Show(now) => {
            let count = |f: &Filter| s.items.iter().filter(|i| f.accepts(i)).count();
            let labels = Filter::LIST
                .iter()
                .map(|f| format!("{}  {}", fit(t(f.label()), 30), count(f)))
                .collect();
            w.menu(f, t(Text::ViewTitle), labels, *now);
        }
        Popup::Launch(form) => draw_form(f, w, form),
        Popup::Menu { copies, replaces } => {
            let room = (w.width as usize).saturating_sub(4);
            let mut lines = wrap(t(Text::MenuExplained), room);
            for (shown, text) in [(copies, Text::MenuCopies), (replaces, Text::MenuReplaces)] {
                if *shown {
                    lines.push(String::new());
                    lines.extend(wrap(t(text), room));
                }
            }
            lines.push(String::new());
            let lines = lines.into_iter().map(Line::raw).collect();
            let all = [
                Button::new("Enter", Text::DoAdd, th.good, KeyCode::Enter),
                close(Text::DoNotNow),
            ];
            w.show(f, t(Text::MenuTitle), lines, &all);
        }
        Popup::Own(own) => {
            w.color = th.warn;
            let room = (w.width as usize).saturating_sub(4);
            let mut lines = own.lines();
            lines.extend([
                String::new(),
                t(Text::OwnRestarts).to_owned(),
                String::new(),
            ]);
            let lines = lines.iter().flat_map(|l| wrap(l, room));
            let lines = lines.map(Line::raw).collect();
            let all = [
                Button::new("y", Text::DoUpdate, th.warn, KeyCode::Char('y')),
                close(Text::KeyCancel),
            ];
            w.show(f, t(Text::OwnTitle), lines, &all);
        }
        Popup::Copies(c) => {
            w.color = th.warn;
            let room = (w.width as usize).saturating_sub(4);
            let mut lines = vec![t(Text::CopiesExplained).to_owned(), String::new()];
            lines.extend([&c.old, &c.new].map(|c| {
                let path = c.path.display().to_string();
                format!("  {}  {}", c.version, printable(&path))
            }));
            lines.push(String::new());
            if c.first {
                lines.push(t(Text::CopiesFirst).to_owned());
            }
            let (next, all): (_, &[_]) = match c.deletable {
                true => (
                    Text::CopiesDelete,
                    &[
                        Button::new("y", Text::DoDelete, th.danger, KeyCode::Char('y')),
                        close(Text::DoKeep),
                    ],
                ),
                false => (Text::CopiesBelong, &[close(Text::KeyClose)]),
            };
            lines.extend([t(next).to_owned(), String::new()]);
            let lines = lines.iter().flat_map(|l| wrap(l, room));
            let lines = lines.map(Line::raw).collect();
            w.show(f, t(Text::CopiesTitle), lines, all);
        }
        Popup::Catalog => {
            let room = (w.width as usize).saturating_sub(4);
            let mut lines = wrap(t(Text::CatalogExplained), room);
            lines.push(String::new());
            lines.extend(wrap(t(Text::CatalogLater), room));
            lines.push(String::new());
            let lines = lines.into_iter().map(Line::raw).collect();
            let all = [
                Button::new("Enter", Text::DoKeepUpdated, th.good, KeyCode::Enter),
                close(Text::DoNotNow),
            ];
            w.show(f, t(Text::CatalogTitle), lines, &all);
        }
        Popup::Preparing(operation) => {
            let title = match operation {
                Some(o) => printable(&report::plan_title(o)),
                None => t(Text::Install).to_owned(),
            };
            let all = th.marks.spinner;
            let mark = all[(s.motion.time * 11.0) as usize % all.len()];
            let wait = Line::raw(format!("{mark} {}", t(Text::Preparing)));
            w.show(f, &title, vec![wait], &[close(Text::KeyCancel)]);
        }
        Popup::Confirm(plan, scroll) => {
            let (go, color) = match &plan.operation {
                Operation::Install { .. } => (Text::DoInstall, th.good),
                Operation::Upgrade { .. } => (Text::DoUpdate, th.warn),
                Operation::Remove { .. } => (Text::DoUninstall, th.danger),
            };
            w.color = color;
            let mut all = vec![
                Button::new("y", go, color, KeyCode::Char('y')),
                close(Text::KeyCancel),
            ];
            if let Some(other) = &plan.alternative {
                let text = match other {
                    Operation::Upgrade { aur: true, .. } => Text::KeyWithAur,
                    Operation::Upgrade { aur: false, .. } => Text::KeyWithoutAur,
                    Operation::Remove { unneeded: true, .. } => Text::KeyUnneeded,
                    Operation::Remove { .. } => Text::KeyKeepDependencies,
                    Operation::Install { .. } => Text::KeyChoose,
                };
                all.push(Button::new("Tab", text, th.dim, KeyCode::Tab));
            }
            let room = (w.width as usize).saturating_sub(4);
            let lines = report::plan(plan)
                .iter()
                .flat_map(|l| wrap(l, room))
                .map(Line::raw)
                .collect();
            let title = format!("{}?", printable(&report::plan_title(&plan.operation)));
            w.scrolled(f, &title, lines, scroll, &all);
        }
    }
    s.popup = Some(popup);
}

/// A window over the interface, which opens in a moment.
struct Window<'a> {
    th: &'a Theme,
    /// 1 once fully open: only then is there something to read or click.
    open: f32,
    color: Style,
    width: u16,
    places: &'a mut Vec<(Rect, Click)>,
}

impl Window<'_> {
    /// Returns the place of the lines once the window is open.
    fn show(
        &mut self,
        f: &mut Frame,
        title: &str,
        lines: Vec<Line>,
        buttons: &[Button],
    ) -> Option<Rect> {
        let area = f.area();
        let below = button_lines(buttons, self.width.saturating_sub(4));
        let (w, h) = (
            self.width,
            (lines.len() as u16 + below + 3).min(area.height),
        );
        let h = ((f32::from(h) * self.open) as u16).max(2.min(area.height));
        let place = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);
        let title = Span::styled(format!(" {title} "), self.color.bold());
        let block = frame(self.th, self.color).title(title).style(self.th.base);
        let inside = block.inner(place);
        f.render_widget(Clear, place);
        f.render_widget(block, place);
        if self.open < 1.0 {
            return None;
        }
        self.places.push((place, Click::Nothing));
        let [text, actions] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(below)]).areas(inside);
        Paragraph::new(lines).render(text, f.buffer_mut());
        draw_buttons(f.buffer_mut(), self.places, self.th, actions, buttons);
        Some(text)
    }

    fn scrolled(
        &mut self,
        f: &mut Frame,
        title: &str,
        lines: Vec<Line>,
        scroll: &mut u16,
        buttons: &[Button],
    ) {
        let below = button_lines(buttons, self.width.saturating_sub(4));
        let height = f.area().height.saturating_sub(below + 3);
        let total = lines.len() as u16;
        *scroll = (*scroll).min(total.saturating_sub(height));
        let mut title = title.to_owned();
        if total > height {
            title = format!("{title}  {}/{total} ↓", (*scroll + height).min(total));
        }
        let lines = lines
            .into_iter()
            .skip(*scroll as usize)
            .take(height as usize);
        self.show(f, &title, lines.collect(), buttons);
    }

    fn menu(&mut self, f: &mut Frame, title: &str, labels: Vec<String>, now: usize) {
        self.width = 44.min(f.area().width);
        let room = (self.width as usize).saturating_sub(4);
        let count = labels.len();
        let lines = labels.into_iter().enumerate().map(|(n, label)| {
            let style = if n == now {
                self.th.selected
            } else {
                Style::new()
            };
            Line::styled(fit(&format!(" {label}"), room), style)
        });
        let lines = lines.collect();
        let all = [
            Button::new("Enter", Text::KeyChoose, self.th.accent, KeyCode::Enter),
            Button::new("Esc", Text::KeyCancel, self.th.dim, KeyCode::Esc),
        ];
        if let Some(inside) = self.show(f, title, lines, &all) {
            for (n, y) in (inside.y..inside.bottom()).enumerate().take(count) {
                let place = Rect::new(inside.x, y, inside.width, 1);
                self.places.push((place, Click::Pick(n)));
            }
        }
    }
}

fn help(keys: super::keys::Keymap, th: &Theme) -> Vec<Line<'static>> {
    let all = [
        ("Enter", Text::HelpEnter),
        ("/", Text::HelpSearch),
        ("d Del", Text::HelpRemove),
        ("i", Text::HelpInstall),
        ("u", Text::HelpUpdate),
        ("U", Text::HelpUpdateAll),
        ("v", Text::HelpCheck),
        ("", Text::Blank),
        ("↑ ↓ j k", Text::HelpMove),
        ("← → 1 2 3", Text::HelpTabs),
        ("PgUp PgDn", Text::HelpPage),
        ("g G", Text::HelpEnds),
        ("l h", Text::HelpDetails),
        ("o", Text::HelpView),
        ("s", Text::HelpSort),
        ("", Text::Blank),
        ("a", Text::HelpLaunchWith),
        ("f", Text::HelpFavorite),
        ("x", Text::HelpHide),
        ("n", Text::HelpNote),
        ("t", Text::HelpCollections),
        ("c", Text::HelpClassify),
        ("p", Text::HelpUpstream),
        ("D", Text::HelpDashboard),
        ("r", Text::HelpRefresh),
        ("Ctrl-Z", Text::HelpSuspend),
        ("q", Text::HelpQuit),
    ];
    let line = |(key, text): (&str, Text)| {
        let shown = if key.is_empty() {
            String::new()
        } else {
            keys.label(key)
        };
        Line::from(vec![
            Span::styled(fit(&shown, 12), th.accent.bold()),
            t(text).into(),
        ])
    };
    all.into_iter().map(line).collect()
}

fn draw_form(f: &mut Frame, mut w: Window, form: &Form) {
    let th = w.th;
    let program = printable(&form.programs[form.program].display().to_string());
    let program = match form.programs.len() {
        1 => program,
        n => format!("{program}  ‹{}/{n}›", form.program + 1),
    };
    let profile = match form.profile.checked_sub(1) {
        Some(n) => &form.profiles[n].name,
        None => t(Text::NoProfile),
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
    let labels = fields.each_ref().map(|(k, _)| t(*k).width());
    let label = labels.into_iter().max().unwrap_or(0) + 2;
    let room = (w.width as usize).saturating_sub(label + 5);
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
            Span::styled(fit(t(*key), label), style),
            value,
        ]));
    }
    let error = form.error.map(t).unwrap_or_default();
    lines.push(Line::styled(error, th.warn));
    let mut all = vec![
        Button::new("Enter", Text::DoOpen, th.accent, KeyCode::Enter),
        Button::new("Tab", Text::KeyNextField, th.dim, KeyCode::Tab),
        Button::control('s', Text::KeySaveProfile, th.good),
    ];
    if form.profile > 0 {
        all.push(Button::control('d', Text::KeyDeleteProfile, th.danger));
    }
    all.push(Button::new("Esc", Text::KeyCancel, th.dim, KeyCode::Esc));
    let inside = w.show(f, t(Text::LaunchTitle), lines, &all);
    if let (Some(inside), Some((x, y))) = (inside, cursor) {
        let at = (inside.x + x as u16, inside.y + y as u16);
        f.set_cursor_position((at.0.min(inside.right().saturating_sub(1)), at.1));
    }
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
    use tuiverse_core::{
        adapter::Checked,
        store::{Colors, Config, Profile},
    };

    use super::super::{
        keys::Keymap,
        motion::Motion,
        state::tests::{hit, press, state},
    };
    use super::*;

    fn draw_with(s: &mut State, w: u16, h: u16, colors: Colors) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let config = Config {
            colors,
            ..Config::default()
        };
        let theme = Theme::with(&config).unwrap();
        term.draw(|f| draw(f, s, &theme)).unwrap();
        term.backend().to_string()
    }

    fn render(s: &mut State, w: u16, h: u16) -> String {
        draw_with(s, w, h, Colors::None)
    }

    #[test]
    fn eighty_columns() {
        let mut s = state();
        let out = render(&mut s, 80, 24);
        for text in [
            "Installed  4",
            "Catalog  3",
            "Updates  –",
            "Resource monitor",
            "● Installed",
            "Enter Open",
            "/ Search",
        ] {
            assert!(out.contains(text), "{text}\n{out}");
        }
        press(&mut s, "l");
        let out = render(&mut s, 80, 24);
        assert!(out.contains("From") && !out.contains("gitui"), "{out}");
    }

    #[test]
    fn wide_shows_both() {
        let out = render(&mut state(), 150, 40);
        assert!(out.contains("From") && out.contains("gitui"), "{out}");
    }

    #[test]
    fn each_tab_says_what_can_be_done() {
        let mut s = state();
        press(&mut s, "2");
        let out = render(&mut s, 120, 30);
        assert!(
            out.contains("○ Available") && out.contains("Enter Install"),
            "{out}"
        );
        press(&mut s, "3");
        let out = render(&mut s, 120, 30);
        assert!(out.contains("v Check for updates"), "{out}");
        s.items[0].update = Some(Checked {
            installed: "1".into(),
            available: Some("2".into()),
            ignored: false,
        });
        press(&mut s, "13");
        let out = render(&mut s, 120, 30);
        assert!(
            out.contains("↑ Update") && out.contains("u Update"),
            "{out}"
        );
        assert!(out.contains("U Update everything"), "{out}");
    }

    #[test]
    fn found_online() {
        let mut s = state();
        press(&mut s, "/zel");
        assert!(render(&mut s, 120, 30).contains("Not here?"));
        press(&mut s, "x\n");
        s.set_hits(vec![hit("zellij", true), hit("other", false)]);
        press(&mut s, "j");
        let out = render(&mut s, 130, 30);
        assert!(out.contains("Found online"), "{out}");
        assert!(out.contains("Not in the catalog"), "{out}");
    }

    #[test]
    fn a_click_does_what_it_shows() {
        for (w, h) in [(40, 12), (80, 24), (150, 40)] {
            let mut s = state();
            render(&mut s, w, h);
            let place = |s: &State, wanted: &Click| {
                let mut all = s.places.iter();
                all.find(|(_, c)| c == wanted).map(|(r, _)| *r)
            };
            let catalog = place(&s, &Click::Tab(Tab::Catalog)).unwrap();
            assert!(catalog.width > 0 && catalog.right() <= w);
            assert!(place(&s, &Click::Row(3)).is_some());
            let open = Click::Key(KeyEvent::from(KeyCode::Enter));
            assert!(place(&s, &open).is_some(), "{w}x{h}");
            // Only the window answers.
            press(&mut s, "o");
            render(&mut s, w, h);
            assert!(place(&s, &Click::Row(3)).is_none());
            assert!(place(&s, &Click::Pick(1)).is_some(), "{w}x{h}");
        }
    }

    #[test]
    fn any_size_any_popup_any_colors() {
        for keys in [
            "", "?", "c", "a", "n", "t", "o", "U", "/gi", "l", "/zzz", "/zzz\nj", "2", "2l", "3",
            "D", "2Gi",
        ] {
            let mut s = state();
            press(&mut s, keys);
            s.message = Some("Something long enough to need several lines ".repeat(5));
            if s.online.running {
                s.set_hits(vec![hit("zellij", true), hit("other", false)]);
            }
            for w in [1, 5, 29, 30, 31, 44, 60, 95, 96, 200] {
                for h in [1, 7, 8, 12, 20, 22, 32, 60] {
                    render(&mut s, w, h);
                    draw_with(&mut s, w, h, Colors::Dark);
                }
            }
        }
    }

    #[test]
    fn moving_images_are_drawn_too() {
        let mut s = state();
        s.motion = Motion::new(true);
        s.motion.cheered = Some(0.0);
        for keys in ["", "2", "G", "3", "1", "?", "", ""] {
            press(&mut s, keys);
            s.motion.time += 0.07;
            for (w, h) in [(30, 8), (80, 24), (150, 40)] {
                draw_with(&mut s, w, h, Colors::Light);
            }
        }
        // It settles where it would be without movement.
        s.popup = None;
        s.motion.time += 60.0;
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(draw_with(&mut s, 80, 24, Colors::Dark).contains("gitui"));
    }

    #[test]
    fn help_shows_every_key() {
        let mut s = state();
        press(&mut s, "?");
        assert!(render(&mut s, 80, 24).contains(t(Text::HelpEnter)));
        press(&mut s, "jjjjjjjjjjjjjj");
        let out = render(&mut s, 80, 24);
        assert!(
            out.contains("Ctrl-Z") && out.contains(t(Text::HelpQuit)),
            "{out}"
        );
    }

    #[test]
    fn chosen_keys_are_shown_and_obeyed() {
        let mut s = state();
        let config = [("help".to_owned(), 'H'), ("quit".to_owned(), 'Q')].into();
        s.keys = Keymap::new(&config).unwrap();
        let out = render(&mut s, 80, 24);
        assert!(out.contains("H help") && out.contains("Q quit"), "{out}");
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
        choices.note = "to try".into();
        choices.save_profile(Profile {
            name: "home".into(),
            env: "TOKEN=secret".into(),
            ..Profile::default()
        });
        let out = render(&mut s, 150, 40);
        assert!(out.contains("to try") && out.contains("home"), "{out}");
        assert!(!out.contains("secret"), "{out}");
    }

    #[test]
    fn selection_is_always_on_screen() {
        let mut s = state();
        press(&mut s, "G");
        assert!(render(&mut s, 60, 8).contains("watch"));
        press(&mut s, "g");
        assert!(render(&mut s, 60, 8).contains("btop"));
    }

    #[test]
    fn widths() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("日本語", 4).width(), 4);
        assert_eq!(fit("a", 0), "");
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    }
}
