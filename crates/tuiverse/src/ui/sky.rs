//! The title: large letters over northern lights. Two square pixels per
//! character, thanks to half blocks.

use ratatui::{buffer::Buffer, layout::Rect, style::Style};

use super::theme::{Paint, Rgb, Theme, color, mix, ramp};

const LETTERS: [[&str; 6]; 8] = [
    ["11111", "11111", "00100", "00100", "00100", "00100"],
    ["10001", "10001", "10001", "10001", "11111", "01110"],
    ["111", "010", "010", "010", "010", "111"],
    ["10001", "10001", "10001", "01010", "01110", "00100"],
    ["11111", "10000", "11110", "10000", "10000", "11111"],
    ["11110", "10001", "11110", "10100", "10010", "10001"],
    ["01111", "10000", "01110", "00001", "00001", "11110"],
    ["11111", "10000", "11110", "10000", "10000", "11111"],
];

/// Columns of the title.
pub const WIDTH: u16 = 45;

struct Pixels {
    width: usize,
    all: Vec<Option<Rgb>>,
}

impl Pixels {
    fn set(&mut self, x: usize, y: usize, c: Rgb) {
        if x < self.width
            && let Some(p) = self.all.get_mut(y * self.width + x)
        {
            *p = Some(c);
        }
    }
}

/// Color of the letters at a column, with the light that crosses them.
fn letter(p: &Paint, x: f32, y: f32, time: f32) -> Rgb {
    let base = ramp(&p.sky, x / 70.0 - time * 0.12);
    // White letters would vanish on a light background.
    let base = if p.glow < 1.0 && p.text[0] < 128 {
        mix(base, p.text, 0.25)
    } else {
        mix(p.text, base, 0.6)
    };
    let flash = (1.0 - ((time * 26.0).rem_euclid(150.0) - x - y * 2.0).abs() / 5.0).max(0.0);
    mix(base, p.text, flash)
}

fn lights(p: &Paint, area: Rect, time: f32, pixels: &mut Pixels) {
    let height = f32::from(area.height) * 2.0;
    for x in 0..pixels.width {
        let fx = x as f32;
        let center = height * 0.42
            + height * 0.21 * (fx * 0.06 + time * 0.7).sin()
            + height * 0.14 * (fx * 0.13 - time * 0.5).sin();
        let hue = ramp(&p.sky, fx / f32::from(area.width) * 0.8 + time * 0.04);
        let flicker = 0.46 + 0.16 * (fx * 0.5 + time * 2.0).sin();
        for y in 0..area.height as usize * 2 {
            let far = y as f32 - center;
            let light = if far < 0.0 {
                (far * 0.9).exp()
            } else {
                (-far * 0.28).exp()
            };
            // Fades out before the bottom, so that there is no edge.
            let light = light * flicker * p.glow * (1.0 - y as f32 / height);
            pixels.set(x, y, mix(p.bg, hue, light));
        }
    }
}

pub fn draw(buffer: &mut Buffer, area: Rect, th: &Theme, time: f32) {
    let width = area.width as usize;
    let mut pixels = Pixels {
        width,
        all: vec![None; width * area.height as usize * 2],
    };
    if let Some(p) = th.paint.filter(|p| p.glow > 0.0) {
        lights(&p, area, time, &mut pixels);
    }
    let left = (area.width.saturating_sub(WIDTH) / 2) as usize;
    let top = if area.height >= 7 { 4 } else { 2 };
    for shadow in [true, false] {
        let mut x = left;
        for rows in LETTERS {
            for (y, row) in rows.iter().enumerate() {
                for (i, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'1') {
                    match th.paint {
                        Some(p) if shadow && p.glow == 1.0 => {
                            pixels.set(x + i + 1, top + y + 1, mix(p.bg, [0; 3], 0.4));
                        }
                        _ if shadow => {}
                        Some(p) => {
                            let c = letter(&p, (x + i - left) as f32, y as f32, time);
                            pixels.set(x + i, top + y, c);
                        }
                        None => pixels.set(x + i, top + y, [0; 3]),
                    }
                }
            }
            x += rows[0].len() + 1;
        }
    }
    let shown = |c: Rgb| match th.paint {
        Some(_) => Style::new().fg(color(c)),
        None => th.accent,
    };
    for y in 0..area.height as usize {
        for x in 0..width {
            let up = pixels.all[2 * y * width + x];
            let down = pixels.all[(2 * y + 1) * width + x];
            let (symbol, style) = match (up, down) {
                (None, None) => continue,
                (Some(a), Some(b)) if a == b => ("█", shown(a)),
                (Some(a), Some(b)) => ("▀", shown(a).bg(color(b))),
                (Some(a), None) => ("▀", shown(a)),
                (None, Some(b)) => ("▄", shown(b)),
            };
            let at = (area.x + x as u16, area.y + y as u16);
            buffer[at].set_symbol(symbol).set_style(style);
        }
    }
}

/// The name on one line, when there is no room for more.
pub fn small(buffer: &mut Buffer, x: u16, y: u16, th: &Theme, time: f32) {
    for (i, c) in "TUIverse".chars().enumerate() {
        let style = match &th.paint {
            Some(p) => Style::new().fg(color(letter(p, i as f32 * 5.0, 0.0, time))),
            None => th.accent,
        };
        buffer[(x + i as u16, y)]
            .set_char(c)
            .set_style(style.bold());
    }
}

/// Sparks over the interface after a success, `part` of the way out.
pub fn cheer(buffer: &mut Buffer, th: &Theme, part: f32) {
    let Some(p) = &th.paint else { return };
    let (w, h) = (f32::from(buffer.area.width), f32::from(buffer.area.height));
    for i in 0..46_u16 {
        let n = f32::from(i);
        let far = part * (0.4 + (n * 37.0 % 60.0) / 100.0);
        let x = w / 2.0 + (n * 2.4).cos() * far * w / 2.0;
        let y = h / 2.0 + (n * 2.4).sin() * far * h / 2.0;
        if x < 0.0 || y < 0.0 {
            continue;
        }
        let hue = mix(ramp(&p.sky, n / 46.0), p.bg, part);
        // Never over something to read.
        let cell = buffer.cell_mut((x as u16, y as u16));
        if let Some(cell) = cell.filter(|c| c.symbol() == " ") {
            cell.set_symbol(["*", "•", "·"][i as usize % 3])
                .set_fg(color(hue));
        }
    }
}
