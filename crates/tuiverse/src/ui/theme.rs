//! Colors and symbols.

use std::env;

use ratatui::style::{Color, Modifier, Style};
use tuiverse_core::{
    catalog::Category,
    store::{Colors, Config, Icons},
};

use crate::lang::{Lang, Text, pair, t};

pub struct Theme {
    pub base: Style,
    pub accent: Style,
    pub dim: Style,
    pub good: Style,
    pub warn: Style,
    pub selected: Style,
    pub star: &'static str,
    pub up: &'static str,
    icons: Icons,
}

/// Names in `[theme]`, in the order of [`palette`].
const ROLES: [&str; 8] = [
    "text",
    "background",
    "accent",
    "dim",
    "good",
    "warn",
    "selected-text",
    "selected-background",
];

/// Palette of 256 colors: works nearly everywhere, unlike 24-bit colors.
fn palette(colors: Colors) -> [Option<Color>; 8] {
    let all = match colors {
        Colors::Dark => [252, 234, 141, 246, 114, 215, 231, 60],
        Colors::Terminal => {
            let mut p = palette(Colors::Dark);
            (p[0], p[1]) = (None, None);
            return p;
        }
        Colors::Light => [236, 231, 91, 241, 22, 94, 231, 91],
        Colors::Contrast => [231, 16, 183, 252, 120, 221, 16, 183],
        Colors::None => return [None; 8],
    };
    all.map(|n| Some(Color::Indexed(n)))
}

impl Theme {
    pub fn new(lang: Lang, config: &Config) -> Result<Self, String> {
        let mut theme = Self::with(lang, config)?;
        // https://no-color.org
        if env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            theme = Self {
                icons: theme.icons,
                ..Self::monochrome()
            };
        }
        // The console of the kernel has 512 characters at most.
        if env::var("TERM").is_ok_and(|t| t == "linux") {
            (theme.star, theme.up, theme.icons) = ("*", "^", Icons::None);
        }
        Ok(theme)
    }

    pub fn with(lang: Lang, config: &Config) -> Result<Self, String> {
        let mut p = palette(config.colors);
        for (role, value) in &config.theme {
            let Some(n) = ROLES.iter().position(|r| r == role) else {
                let what = pair(lang, t(lang, Text::BadRole), role);
                return Err(format!("{what}\n{}", ROLES.join(", ")));
            };
            let color = value.parse::<Color>();
            let what = || pair(lang, t(lang, Text::BadColor), format!("{role} = {value}"));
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
        Ok(Self {
            base: style(p[0], p[1]),
            accent: style(p[2], None),
            dim: style(p[3], None),
            good: style(p[4], None),
            warn: style(p[5], None),
            selected: style(p[6], p[7]).bold(),
            star: "★",
            up: "↑",
            icons: config.icons,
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
            selected: plain.add_modifier(Modifier::REVERSED),
            star: "★",
            up: "↑",
            icons: Icons::None,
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
    use unicode_width::UnicodeWidthChar;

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

    /// Relative luminance (WCAG 2) of a color of the 256 palette.
    fn luminance(c: Option<Color>) -> f64 {
        let Some(Color::Indexed(n)) = c else {
            panic!("not in the palette")
        };
        let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
        let rgb = match n {
            16..=231 => [(n - 16) / 36, (n - 16) / 6 % 6, (n - 16) % 6].map(level),
            232.. => [8 + 10 * (n - 232); 3],
            _ => panic!("the terminal chooses this color"),
        };
        let [r, g, b] = rgb.map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    #[test]
    fn built_in_themes_are_readable() {
        for (colors, least) in [
            (Colors::Dark, 4.5),
            (Colors::Light, 4.5),
            (Colors::Contrast, 7.0),
        ] {
            let p = palette(colors);
            for (fg, bg) in [(0, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 7)] {
                let (a, b) = (luminance(p[fg]), luminance(p[bg]));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= least, "{colors:?} {}: {ratio:.1}", ROLES[fg]);
            }
        }
    }

    #[test]
    fn custom_colors() {
        let th = |theme: &[_]| Theme::with(Lang::En, &config(Colors::Dark, theme));
        let ok = th(&[("accent", "#ff79c6"), ("good", "green"), ("warn", "208")]).unwrap();
        assert_eq!(ok.accent.fg, Some(Color::Rgb(0xff, 0x79, 0xc6)));
        assert_eq!(ok.good.fg, Some(Color::Green));
        assert_eq!(ok.warn.fg, Some(Color::Indexed(208)));
        assert!(th(&[("accent", "purplish")]).is_err());
        assert!(th(&[("border", "red")]).is_err());
        let none = config(Colors::None, &[("accent", "red")]);
        assert_eq!(Theme::with(Lang::En, &none).unwrap().accent.fg, None);
    }

    #[test]
    fn symbols_take_one_column() {
        for c in Category::LIST {
            assert_eq!(unicode(c).width(), Some(1), "{c:?}");
            assert_eq!(nerd(c).width(), Some(1), "{c:?}");
        }
    }
}
