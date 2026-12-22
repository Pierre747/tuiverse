//! Colors and symbols.

use std::env;

use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
};
use tuiverse_core::{
    catalog::Category,
    store::{Colors, Config, Icons},
};

use crate::words::{Text, pair, t};

pub type Rgb = [u8; 3];

const fn hex(n: u32) -> Rgb {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// `a` when `by` is 0, `b` when it is 1.
pub fn mix(a: Rgb, b: Rgb, by: f32) -> Rgb {
    let by = by.clamp(0.0, 1.0);
    let one = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * by).round() as u8;
    [one(a[0], b[0]), one(a[1], b[1]), one(a[2], b[2])]
}

pub fn color(c: Rgb) -> Color {
    Color::Rgb(c[0], c[1], c[2])
}

/// Place in a closed circle of colors; `at` turns once per unit.
pub fn ramp(colors: &[Rgb], at: f32) -> Rgb {
    let at = at.rem_euclid(1.0) * colors.len() as f32;
    let i = at as usize % colors.len();
    mix(colors[i], colors[(i + 1) % colors.len()], at.fract())
}

pub struct Theme {
    pub base: Style,
    pub accent: Style,
    pub dim: Style,
    pub good: Style,
    pub warn: Style,
    pub danger: Style,
    /// Borders and rules.
    pub line: Style,
    pub selected: Style,
    /// Colors to blend. `None`: monochrome.
    pub paint: Option<Paint>,
    pub marks: Marks,
    icons: Icons,
    /// The terminal shows 24-bit colors.
    pub exact: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Paint {
    pub text: Rgb,
    pub bg: Rgb,
    pub accent: Rgb,
    pub row: Rgb,
    pub sky: [Rgb; 4],
    /// How bright the sky may be. 0: the background is left to the terminal.
    pub glow: f32,
    light: bool,
}

/// Symbols of the interface.
#[derive(Debug, Clone, Copy)]
pub struct Marks {
    pub star: &'static str,
    pub up: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub done: &'static str,
    pub spinner: &'static [&'static str],
    pub rounded: bool,
}

const MARKS: Marks = Marks {
    star: "★",
    up: "↑",
    on: "●",
    off: "○",
    done: "✔",
    spinner: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
    rounded: true,
};

/// The console of the kernel has 512 characters at most.
const PLAIN_MARKS: Marks = Marks {
    star: "*",
    up: "^",
    on: "+",
    off: "-",
    done: "+",
    spinner: &["|", "/", "-", "\\"],
    rounded: false,
};

/// Names in `[theme]`, in the order of [`palette`].
const ROLES: [&str; 9] = [
    "text",
    "background",
    "accent",
    "dim",
    "good",
    "warn",
    "danger",
    "selected-text",
    "selected-background",
];

fn palette(colors: Colors) -> [Rgb; 9] {
    match colors {
        Colors::Dark | Colors::Terminal | Colors::None => [
            0xe6f4f1, 0x0a1418, 0x5eead4, 0x87a5a8, 0x4ade80, 0xfbbf24, 0xfb7185, 0xffffff,
            0x17474a,
        ],
        Colors::Light => [
            0x10282c, 0xf6fbfa, 0x0f766e, 0x4d666a, 0x15703a, 0x92400e, 0xbe123c, 0x06262a,
            0xc6ebe5,
        ],
        Colors::Contrast => [
            0xffffff, 0x000000, 0x7ff5e4, 0xd0d8da, 0x6dff9a, 0xffd75e, 0xffa0ae, 0xffffff,
            0x0b4f50,
        ],
    }
    .map(hex)
}

/// Close enough for blending: the terminal chooses its first 16 colors.
fn rgb(c: Color) -> Option<Rgb> {
    let indexed = |n: u8| match n {
        0..=15 => hex([
            0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xc8c8c8,
            0x666666, 0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xffffff,
        ][n as usize]),
        16..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            let n = n - 16;
            [level(n / 36), level(n / 6 % 6), level(n % 6)]
        }
        232.. => [8 + 10 * (n - 232); 3],
    };
    Some(match c {
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Indexed(n) => indexed(n),
        Color::Reset => return None,
        Color::Black => indexed(0),
        Color::Red => indexed(1),
        Color::Green => indexed(2),
        Color::Yellow => indexed(3),
        Color::Blue => indexed(4),
        Color::Magenta => indexed(5),
        Color::Cyan => indexed(6),
        Color::Gray => indexed(7),
        Color::DarkGray => indexed(8),
        Color::LightRed => indexed(9),
        Color::LightGreen => indexed(10),
        Color::LightYellow => indexed(11),
        Color::LightBlue => indexed(12),
        Color::LightMagenta => indexed(13),
        Color::LightCyan => indexed(14),
        Color::White => indexed(15),
    })
}

/// Closest of the 240 colors every terminal shows the same way.
fn nearest(c: Rgb) -> Color {
    let distance = |a: Rgb| -> i32 {
        let one = |i: usize| (i32::from(a[i]) - i32::from(c[i])).pow(2);
        one(0) * 2 + one(1) * 4 + one(2) * 3
    };
    let step = |v: u8| match v {
        0..48 => 0,
        48..115 => 1,
        _ => (v - 35) / 40,
    };
    let cube = 16 + 36 * step(c[0]) + 6 * step(c[1]) + step(c[2]);
    let mean = c.iter().map(|v| u16::from(*v)).sum::<u16>() / 3;
    let gray = 232 + (mean.saturating_sub(3) / 10).min(23) as u8;
    let far = |n: u8| distance(rgb(Color::Indexed(n)).unwrap_or_default());
    Color::Indexed(if far(gray) < far(cube) { gray } else { cube })
}

impl Theme {
    pub fn new(config: &Config) -> Result<Self, String> {
        let mut theme = Self::with(config)?;
        // https://no-color.org
        if env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            theme = Self {
                icons: theme.icons,
                ..Self::monochrome()
            };
        }
        let term = env::var("TERM").unwrap_or_default();
        if term == "linux" {
            (theme.marks, theme.icons) = (PLAIN_MARKS, Icons::None);
        }
        // There is no standard way to ask; most terminals announce it like this.
        theme.exact = env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit")
            || ["direct", "kitty", "alacritty", "ghostty", "foot", "wezterm"]
                .iter()
                .any(|name| term.contains(name));
        // With 256 colors, a faint light is only gray stripes.
        if let (false, Some(paint)) = (theme.exact, &mut theme.paint) {
            paint.glow = 0.0;
        }
        Ok(theme)
    }

    pub fn with(config: &Config) -> Result<Self, String> {
        let base = palette(config.colors);
        let mut p = base.map(|c| Some(color(c)));
        if config.colors == Colors::Terminal {
            (p[0], p[1]) = (None, None);
        }
        for (role, value) in &config.theme {
            let Some(n) = ROLES.iter().position(|r| r == role) else {
                let what = pair(t(Text::BadRole), role);
                return Err(format!("{what}\n{}", ROLES.join(", ")));
            };
            let color = value.parse::<Color>();
            let what = || pair(t(Text::BadColor), format!("{role} = {value}"));
            p[n] = Some(color.map_err(|_| what())?);
        }
        if config.colors == Colors::None {
            return Ok(Self {
                icons: config.icons,
                ..Self::monochrome()
            });
        }
        let style = |fg: Option<Color>, bg: Option<Color>| Style {
            fg,
            bg,
            ..Style::new()
        };
        let known = |n: usize| p[n].and_then(rgb).unwrap_or(base[n]);
        let paint = Paint {
            text: known(0),
            bg: known(1),
            accent: known(2),
            row: known(8),
            sky: match config.colors {
                Colors::Light => [0x0d9488, 0x0284c7, 0x6366f1, 0xc026d3],
                _ => [0x5eead4, 0x38bdf8, 0xa5b4fc, 0xf0abfc],
            }
            .map(hex),
            glow: match (p[1], config.colors) {
                (None | Some(Color::Reset), _) => 0.0,
                (_, Colors::Light) => 0.5,
                _ => 1.0,
            },
            light: config.colors == Colors::Light,
        };
        Ok(Self {
            base: style(p[0], p[1]),
            accent: style(p[2], None),
            dim: style(p[3], None),
            good: style(p[4], None),
            warn: style(p[5], None),
            danger: style(p[6], None),
            line: Style::new().fg(color(mix(paint.bg, known(3), 0.4))),
            selected: style(p[7], p[8]).bold(),
            paint: Some(paint),
            marks: MARKS,
            icons: config.icons,
            exact: true,
        })
    }

    fn monochrome() -> Self {
        let plain = Style::new();
        Self {
            base: plain,
            accent: plain.bold(),
            dim: plain,
            good: plain,
            warn: plain.bold(),
            danger: plain.bold(),
            line: plain,
            selected: plain.add_modifier(Modifier::REVERSED),
            paint: None,
            marks: MARKS,
            icons: Icons::None,
            exact: true,
        }
    }

    /// Color of an application, which is that of its category.
    pub fn hue(&self, category: Option<Category>) -> Option<Rgb> {
        let paint = self.paint?;
        let c = hex(category.map_or(0x9fb4c7, hue));
        Some(match paint.light {
            true => mix(c, [0; 3], 0.62),
            false => mix(c, paint.text, 0.15),
        })
    }

    /// Text on a button of this color.
    pub fn button(&self, role: Style) -> Style {
        match (self.paint, role.fg) {
            (Some(p), Some(bg)) => Style::new().fg(color(p.bg)).bg(bg).bold(),
            _ => Style::new().add_modifier(Modifier::REVERSED),
        }
    }

    /// Replaces the colors the terminal cannot show.
    pub fn adapt(&self, buffer: &mut Buffer) {
        if self.exact {
            return;
        }
        let near = |c: Color| match c {
            Color::Rgb(r, g, b) => nearest([r, g, b]),
            c => c,
        };
        for cell in &mut buffer.content {
            (cell.fg, cell.bg) = (near(cell.fg), near(cell.bg));
        }
    }

    /// Blends everything already drawn into the background, behind a window.
    pub fn fade(&self, buffer: &mut Buffer, by: f32) {
        let Some(p) = self.paint else { return };
        for cell in &mut buffer.content {
            let fg = rgb(cell.fg).unwrap_or(p.text);
            cell.fg = color(mix(fg, p.bg, by));
            if let Some(bg) = rgb(cell.bg) {
                cell.bg = color(mix(bg, p.bg, by));
            }
        }
    }

    /// Symbol and a space; empty when symbols are off.
    pub fn icon(&self, category: Option<Category>) -> String {
        let all = match self.icons {
            Icons::None => return String::new(),
            Icons::Unicode => unicode,
            Icons::Nerd => nerd,
        };
        format!("{} ", category.map_or(' ', all))
    }
}

fn hue(c: Category) -> u32 {
    match c {
        Category::SystemMonitoring => 0x4cc38a,
        Category::FileManagers => 0xffd166,
        Category::Network => 0x4fd1c5,
        Category::Development => 0x74c7ec,
        Category::Git => 0xff8a5c,
        Category::TextEditors => 0xb58cff,
        Category::Multimedia => 0xff7eb6,
        Category::Audio => 0xf38ba8,
        Category::Productivity => 0xa6e3a1,
        Category::Communication => 0xf5c2e7,
        Category::Internet => 0x89b4fa,
        Category::Security => 0xffa07a,
        Category::Databases => 0x8bd5ca,
        Category::WebBrowsing => 0x5cc8ff,
        Category::RadioSdr => 0xd0a8ff,
        Category::Games => 0x7bd88f,
        Category::Utilities => 0xf2b84b,
        Category::Other => 0x9fb4c7,
    }
}

/// Color of the selected line where a light passes, `strength` from 0 to 1.
pub fn glint(p: &Paint, at: f32, strength: f32) -> Rgb {
    mix(p.row, ramp(&p.sky, at), 0.18 * strength)
}

/// One column wide each, and never drawn as emoji.
fn unicode(c: Category) -> char {
    match c {
        Category::SystemMonitoring => '◔',
        Category::FileManagers => '▤',
        Category::Network => '⇄',
        Category::Development => 'λ',
        Category::Git => '±',
        Category::TextEditors => '¶',
        Category::Multimedia => '►',
        Category::Audio => '♪',
        Category::Productivity => '✓',
        Category::Communication => '»',
        Category::Internet => '⊕',
        Category::Security => '⊘',
        Category::Databases => '≡',
        Category::WebBrowsing => '◎',
        Category::RadioSdr => '≋',
        Category::Games => '♞',
        Category::Utilities => '✱',
        Category::Other => '·',
    }
}

/// Font Awesome 4 range, at the same place in every version of Nerd Fonts.
fn nerd(c: Category) -> char {
    match c {
        Category::SystemMonitoring => '\u{f0e4}',
        Category::FileManagers => '\u{f07b}',
        Category::Network => '\u{f0e8}',
        Category::Development => '\u{f121}',
        Category::Git => '\u{f126}',
        Category::TextEditors => '\u{f044}',
        Category::Multimedia => '\u{f008}',
        Category::Audio => '\u{f001}',
        Category::Productivity => '\u{f046}',
        Category::Communication => '\u{f086}',
        Category::Internet => '\u{f0ac}',
        Category::Security => '\u{f023}',
        Category::Databases => '\u{f1c0}',
        Category::WebBrowsing => '\u{f14e}',
        Category::RadioSdr => '\u{f1eb}',
        Category::Games => '\u{f11b}',
        Category::Utilities => '\u{f0ad}',
        Category::Other => '\u{f1b2}',
    }
}

#[cfg(test)]
mod tests {
    use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

    use super::*;

    fn config(colors: Colors, theme: &[(&str, &str)]) -> Config {
        Config {
            colors,
            theme: theme
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            ..Config::default()
        }
    }

    /// Contrast of two colors (WCAG 2).
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let light = |c: Rgb| {
            let [r, g, b] = c.map(|v| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn built_in_themes_are_readable() {
        for (colors, least) in [
            (Colors::Dark, 4.5),
            (Colors::Light, 4.5),
            (Colors::Contrast, 7.0),
        ] {
            let p = palette(colors);
            for (fg, bg) in [(0, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 8)] {
                // As shown, and with the nearest of 256 colors.
                let near = |c: Rgb| rgb(nearest(c)).unwrap();
                let ratio = contrast(p[fg], p[bg]);
                assert!(ratio >= least, "{colors:?} {}: {ratio:.1}", ROLES[fg]);
                let ratio = contrast(near(p[fg]), near(p[bg]));
                assert!(
                    ratio >= least * 0.9,
                    "{colors:?} 256 {}: {ratio:.1}",
                    ROLES[fg]
                );
            }
            let th = Theme::with(&config(colors, &[])).unwrap();
            let paint = th.paint.unwrap();
            for c in Category::LIST {
                let ratio = contrast(th.hue(Some(c)).unwrap(), paint.bg);
                assert!(ratio >= 4.5, "{colors:?} {c:?}: {ratio:.1}");
            }
            // The light that runs along the selected line.
            for i in 0..40 {
                let lit = glint(&paint, i as f32 / 40.0, 1.0);
                let ratio = contrast(p[7], lit);
                assert!(ratio >= 4.5, "{colors:?} selection: {ratio:.1}");
            }
        }
    }

    #[test]
    fn custom_colors() {
        let th = |theme: &[_]| Theme::with(&config(Colors::Dark, theme));
        let ok = th(&[("accent", "#ff79c6"), ("good", "green"), ("warn", "208")]).unwrap();
        assert_eq!(ok.accent.fg, Some(Color::Rgb(0xff, 0x79, 0xc6)));
        assert_eq!(ok.good.fg, Some(Color::Green));
        assert_eq!(ok.warn.fg, Some(Color::Indexed(208)));
        assert!(th(&[("accent", "purplish")]).is_err());
        assert!(th(&[("border", "red")]).is_err());
        let none = config(Colors::None, &[("accent", "red")]);
        assert_eq!(Theme::with(&none).unwrap().accent.fg, None);
    }

    #[test]
    fn nearest_color() {
        for n in 16..=255 {
            let exact = rgb(Color::Indexed(n)).unwrap();
            assert_eq!(rgb(nearest(exact)), Some(exact), "{n}");
        }
    }

    #[test]
    fn symbols_take_one_column() {
        for c in Category::LIST {
            assert_eq!(unicode(c).width(), Some(1), "{c:?}");
            assert_eq!(nerd(c).width(), Some(1), "{c:?}");
        }
        for m in [MARKS, PLAIN_MARKS] {
            for s in [m.star, m.up, m.on, m.off, m.done].iter().chain(m.spinner) {
                assert_eq!(s.width(), 1, "{s}");
            }
        }
    }
}
