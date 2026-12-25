//! The playhead of the 3D playback (#2587): the moves cut and how far the
//! tool is along the next one. It runs along the path length at a display
//! speed. That is not machine time: the rapid speeds are not known.
//! Provenance: our own transport.

/// The path length played in one second at factor 1, in mm.
pub const SPEED: f64 = 50.0;

/// The speed factors that the window offers.
pub const FACTORS: [u32; 4] = [1, 4, 16, 64];

#[derive(Clone, Debug)]
pub struct Transport {
    /// The path length of each move, in mm.
    lengths: Vec<f64>,
    at: usize,
    frac: f64,
    playing: bool,
    factor: u32,
}

impl Transport {
    #[must_use]
    pub fn new(lengths: Vec<f64>) -> Self {
        let lengths = lengths.into_iter().map(|l| if l.is_finite() { l.max(0.0) } else { 0.0 }).collect();
        Self { lengths, at: 0, frac: 0.0, playing: false, factor: 4 }
    }

    /// Moves in the program.
    #[must_use]
    pub fn total(&self) -> usize {
        self.lengths.len()
    }

    /// Whole moves cut.
    #[must_use]
    pub fn at(&self) -> usize {
        self.at
    }

    /// How far the tool is along move [`Transport::at`], under 1.
    #[must_use]
    pub fn frac(&self) -> f64 {
        self.frac
    }

    /// `at` and `frac` as one number: what a scrub slider shows.
    #[must_use]
    pub fn position(&self) -> f64 {
        self.at as f64 + self.frac
    }

    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    #[must_use]
    pub fn factor(&self) -> u32 {
        self.factor
    }

    pub fn set_factor(&mut self, factor: u32) {
        self.factor = factor.max(1);
    }

    /// Run from the playhead, or from the start when it stands at the end.
    pub fn play(&mut self) {
        if self.at >= self.total() {
            self.at = 0;
            self.frac = 0.0;
        }
        self.playing = self.total() > 0;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Stand just before move `at` (the end past the last move), paused.
    pub fn seek(&mut self, at: usize) {
        self.at = at.min(self.total());
        self.frac = 0.0;
        self.playing = false;
    }

    /// Stand at `position` moves, paused.
    pub fn scrub(&mut self, position: f64) {
        let position = if position.is_finite() { position.clamp(0.0, self.total() as f64) } else { return };
        self.seek(position.floor() as usize);
        if self.at < self.total() {
            self.frac = position.fract();
        }
    }

    /// To the end of the move in flight, or of the next one.
    pub fn step_forward(&mut self) {
        self.seek(self.at.saturating_add(1));
    }

    /// To the start of the move in flight, or of the one before.
    pub fn step_back(&mut self) {
        self.seek(if self.frac > 0.0 { self.at } else { self.at.saturating_sub(1) });
    }

    /// Let `seconds` pass. Playing stops at the end.
    pub fn advance(&mut self, seconds: f64) {
        if !self.playing || !seconds.is_finite() {
            return;
        }
        let mut left = seconds.max(0.0) * SPEED * f64::from(self.factor);
        while let Some(&length) = self.lengths.get(self.at) {
            let rest = length * (1.0 - self.frac);
            if left < rest {
                self.frac += left / length;
                return;
            }
            left -= rest;
            self.at += 1;
            self.frac = 0.0;
        }
        self.playing = false;
    }
}
