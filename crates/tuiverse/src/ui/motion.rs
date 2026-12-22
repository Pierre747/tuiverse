//! What moves: positions that glide, and the clock of the animations.
//!
//! Nothing here changes what the program does. Without animations, everything
//! is at its final place at once.

use std::time::{Duration, Instant};

/// Untouched for this long, the interface stops moving.
const REST: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct Motion {
    enabled: bool,
    /// The window of the terminal has the focus, as far as we know.
    pub focused: bool,
    touched: Instant,
    last: Instant,
    /// Seconds of movement; stops while the interface rests.
    pub time: f32,
    step: f32,
    /// Line of the selection, first line shown and tab, on their way.
    pub cursor: f32,
    pub top: f32,
    pub tab: f32,
    /// When the current list, window and success message appeared.
    pub entered: f32,
    pub opened: Option<f32>,
    pub cheered: Option<f32>,
    /// When the selection last moved, and where to.
    settled: f32,
    selected: usize,
    gliding: bool,
}

impl Motion {
    pub fn new(enabled: bool) -> Self {
        let now = Instant::now();
        Self {
            enabled,
            focused: true,
            touched: now,
            last: now,
            time: 0.0,
            step: 0.0,
            cursor: 0.0,
            top: 0.0,
            tab: 0.0,
            entered: 0.0,
            opened: None,
            cheered: None,
            settled: 0.0,
            selected: 0,
            gliding: false,
        }
    }

    /// The user did something.
    pub fn touch(&mut self) {
        self.touched = Instant::now();
    }

    fn awake(&self) -> bool {
        self.enabled && self.focused && self.touched.elapsed() < REST
    }

    /// Time until the next image; `None` when nothing moves.
    pub fn next(&self) -> Option<Duration> {
        self.awake()
            .then(|| Duration::from_millis(if self.gliding { 33 } else { 90 }))
    }

    /// Begins an image.
    pub fn tick(&mut self) {
        // After a pause, movements go on where they were.
        self.step = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        self.gliding = false;
        if self.awake() {
            self.time += self.step;
        }
    }

    pub fn select(&mut self, line: usize) {
        if self.selected != line {
            (self.selected, self.settled) = (line, self.time);
        }
    }

    pub fn glide(&mut self, from: f32, to: f32) -> f32 {
        let next = from + (to - from) * (1.0 - (-self.step * 16.0).exp());
        if !self.awake() || (to - next).abs() < 0.05 {
            return to;
        }
        self.gliding = true;
        next
    }

    /// From 0 to 1 in `length` seconds after `start`, slowing down.
    pub fn since(&mut self, start: f32, length: f32) -> f32 {
        let part = (self.time - start) / length;
        if !self.awake() || part >= 1.0 {
            return 1.0;
        }
        self.gliding = true;
        1.0 - (1.0 - part.max(0.0)).powi(3)
    }

    /// Part of a text longer than its place, which moves after a moment.
    pub fn roll(&self, text: &str, width: usize) -> String {
        let count = text.chars().count();
        let waited = self.time - self.entered.max(self.settled) - 1.5;
        if !self.enabled || count <= width || waited <= 0.0 {
            return text.to_owned();
        }
        let gap = "     ";
        let from = (waited * 6.0) as usize % (count + gap.len());
        let all = text.chars().chain(gap.chars()).cycle();
        all.skip(from).take(width).collect()
    }
}
