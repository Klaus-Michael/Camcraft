//! Modal state of a mill control while it reads a program, and the motion that
//! each block commands. Follows the modal groups of RS-274 / ISO 6983 (motion,
//! plane, distance mode, cutter compensation, canned cycles).
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use serde::Deserialize;

use crate::token::{Block, Code};

/// Axis letters, in the order of [`Pos`].
pub const AXES: [char; 6] = ['X', 'Y', 'Z', 'A', 'B', 'C'];

/// A position; `None` where the position is not known (start, after G28, ...).
pub type Pos = [Option<f64>; 6];

const G: char = 'G';
const MOTION: [i64; 4] = [0, 10, 20, 30];
/// The usual canned cycles, read as such for every control; a rule set names the others
/// of its control (`cycles`).
const CYCLES: [i64; 15] = [
    730, 740, 760, 770, 810, 820, 830, 840, 842, 843, 850, 860, 870, 880, 890,
];
/// Codes after which the position of the named axes is not known to us
/// (reference return, machine coordinates, probing skip).
const LOSE_NAMED: [i64; 5] = [270, 280, 290, 300, 530];
/// Codes that do not move the named axes (dwell, data setting, macro call,
/// coordinate shift); a coordinate shift also loses every position.
const NO_MOVE: [i64; 5] = [40, 100, 650, 520, 920];
/// Probing (skip) moves: G31 (Fanuc, Haas) and G38.2 to G38.5 (LinuxCNC). The
/// position of the named axes after them is the trip point, not known to us.
const PROBE: [i64; 5] = [310, 382, 383, 384, 385];

/// What kind of motion a block commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    Rapid,
    Feed,
    /// An arc; `cw` is G02.
    Arc {
        cw: bool,
    },
    /// A drilling cycle at one hole; the end is the hole bottom.
    Cycle,
    /// A probing (skip) move: G31 on Fanuc and Haas, G38.x on LinuxCNC.
    Probe,
}

/// The motion of one block.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub line: usize,
    pub kind: MoveKind,
    pub start: Pos,
    pub end: Pos,
    /// Arc centre (absolute, in the arc plane's axes X/Y/Z), when given by I/J/K.
    pub center: Option<[Option<f64>; 3]>,
    /// Arc radius word R, when given.
    pub radius: Option<f64>,
    pub feed: Option<f64>,
    pub inverse_time: bool,
    /// Plane code times ten (170, 180, 190).
    pub plane: i64,
}

impl Step {
    /// Indices (into X/Y/Z) of the two axes of the arc plane.
    pub fn plane_axes(&self) -> (usize, usize) {
        match self.plane {
            180 => (2, 0),
            190 => (1, 2),
            _ => (0, 1),
        }
    }
}

/// The plane that a control has active when a program starts.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub enum Plane {
    #[default]
    G17,
    G18,
    G19,
}

/// The modal state.
#[derive(Debug, Clone)]
pub struct Modal {
    pub motion: Option<Code>,
    pub plane: i64,
    /// A block has selected the plane (until then, `plane` is the G17 of a mill).
    pub plane_set: bool,
    /// G99 is active: a canned cycle returns to the R point (until G98).
    pub r_return: bool,
    pub absolute: bool,
    pub comp: bool,
    /// G43 is on (tool length, or P/Q/R vector compensation on the A2100Di).
    pub g43: bool,
    pub inverse_time: bool,
    /// Constant surface speed: G96 is active (a lathe; G97 ends it).
    pub css: bool,
    pub pos: Pos,
    pub feed: Option<f64>,
    /// Last value of each letter seen so far (for modal words).
    pub seen: [Option<f64>; 26],
    /// G80 cancelled the motion mode and no motion code has been given since.
    pub cancelled: bool,
    /// The control's own canned cycles, besides the usual ones.
    pub cycles: Vec<Code>,
    /// The control's own motion codes, besides G00 to G03. Their path is not followed: a block
    /// in such a mode gives no [`Step`].
    pub motions: Vec<Code>,
    cycle_z: Option<f64>,
}

impl Default for Modal {
    fn default() -> Self {
        Modal {
            motion: None,
            plane: 170,
            plane_set: false,
            r_return: false,
            absolute: true,
            comp: false,
            g43: false,
            inverse_time: false,
            css: false,
            pos: [None; 6],
            feed: None,
            seen: [None; 26],
            cancelled: false,
            cycles: Vec::new(),
            motions: Vec::new(),
            cycle_z: None,
        }
    }
}

/// Index of a letter in [`Modal::seen`].
pub fn letter_index(c: char) -> Option<usize> {
    c.is_ascii_uppercase().then(|| (c as u8 - b'A') as usize)
}

/// The block moves an axis.
pub fn moves_axis(block: &Block) -> bool {
    AXES.iter().any(|&a| block.has(a))
}

impl Modal {
    /// The state at program start of a control with its own cycles and motion codes.
    pub fn for_control(cycles: Vec<Code>, motions: Vec<Code>) -> Self {
        Modal {
            cycles,
            motions,
            ..Modal::default()
        }
    }

    /// The code can be the active motion mode: a move or a canned cycle of the control.
    pub fn follows(&self, code: Code) -> bool {
        (code.0 == G && MOTION.contains(&code.1))
            || self.motions.contains(&code)
            || self.is_cycle(code)
    }

    /// The axis words belong to a code of the block that is not the modal motion: a
    /// dwell, an offset, a scale, a macro call, a reference return or a probing move.
    /// G53 is not one of them: `G53 X1` is a move of the active motion mode.
    pub fn own_axis_words(&self, block: &Block) -> bool {
        const SCALE: i64 = 510;
        self.block_motion(block).is_none()
            && block.codes(G).any(|(_, n)| {
                n == SCALE
                    || NO_MOVE.contains(&n)
                    || PROBE.contains(&n)
                    || (LOSE_NAMED.contains(&n) && n != 530)
            })
    }

    /// The motion or cycle code written in the block, if any (`G80` gives `Some(None)`).
    pub fn block_motion(&self, block: &Block) -> Option<Option<Code>> {
        let mut out = None;
        for c in block.codes(G) {
            if self.follows(c) {
                out = Some(Some(c));
            } else if c.1 == 800 {
                out = Some(None);
            }
        }
        out
    }

    /// A canned-cycle code of the control.
    fn is_cycle(&self, code: Code) -> bool {
        (code.0 == G && CYCLES.contains(&code.1)) || self.cycles.contains(&code)
    }

    /// A canned cycle is active.
    pub fn in_cycle(&self) -> bool {
        self.motion.is_some_and(|c| self.is_cycle(c))
    }

    /// The motion mode that applies to this block (written in it, or modal).
    pub fn effective_motion(&self, block: &Block) -> Option<Code> {
        self.block_motion(block).unwrap_or(self.motion)
    }

    /// The code of the active plane; `start` is the control's plane until a block selects one.
    pub fn active_plane(&self, start: Plane) -> Code {
        match (self.plane_set, start) {
            (true, _) => (G, self.plane),
            (false, Plane::G17) => (G, 170),
            (false, Plane::G18) => (G, 180),
            (false, Plane::G19) => (G, 190),
        }
    }

    /// The cycle of `cycles` that is active with G99 after this block, when the block writes
    /// the cycle or G99 (a later hole of the same cycle is not a new finding).
    pub fn cycle_with_r_return(&self, block: &Block, cycles: &[Code]) -> Option<Code> {
        let cycle = self.motion.filter(|m| cycles.contains(m))?;
        (self.r_return && (block.has_code(cycle) || block.has_code((G, 990)))).then_some(cycle)
    }

    /// False for a G41 or G42 while compensation is on already (a change of side, or a
    /// repeat) and for a G40 while it is off; true for every other code.
    pub fn changes_comp(&self, code: Code) -> bool {
        match code {
            (G, 410 | 420) => !self.comp,
            (G, 400) => self.comp,
            _ => true,
        }
    }

    /// The block has a code that stops it from being a normal move.
    fn special(block: &Block) -> Option<i64> {
        block
            .codes(G)
            .map(|c| c.1)
            .find(|n| LOSE_NAMED.contains(n) || NO_MOVE.contains(n) || PROBE.contains(n))
    }

    /// Reads one block: updates the state and returns the motion it commands.
    pub fn apply(&mut self, block: &Block) -> Option<Step> {
        if block.is_macro || block.is_percent {
            return None;
        }
        let motion = self.effective_motion(block);
        for (_, n) in block.codes(G) {
            match n {
                170 | 180 | 190 => (self.plane, self.plane_set) = (n, true),
                980 | 990 => self.r_return = n == 990,
                900 => self.absolute = true,
                910 => self.absolute = false,
                400 => (self.comp, self.g43) = (false, false),
                410 | 420 | 411 | 421 => (self.comp, self.g43) = (true, false),
                430 => self.g43 = true,
                490 => self.g43 = false,
                930 => self.inverse_time = true,
                940 | 950 => self.inverse_time = false,
                960 => self.css = true,
                970 => self.css = false,
                // G54-G59, G54.1, and G59.1-G59.3 (LinuxCNC, PathPilot)
                540..=593 => self.pos = [None; 6],
                _ => {}
            }
        }
        if let Some(m) = self.block_motion(block) {
            if m.is_none_or(|c| !self.is_cycle(c)) {
                self.cycle_z = None;
            }
            self.motion = m;
            self.cancelled = m.is_none();
        }
        for w in &block.words {
            if let (Some(i), Some(v)) = (letter_index(w.letter), w.value) {
                self.seen[i] = Some(v);
            }
        }
        if let Some(f) = block.word('F').and_then(|w| w.value) {
            self.feed = Some(f);
        }
        let start = self.pos;
        match Self::special(block) {
            Some(n) if LOSE_NAMED.contains(&n) || PROBE.contains(&n) => {
                let end = self.target(block);
                self.forget_named(block);
                return PROBE
                    .contains(&n)
                    .then(|| self.step(block, MoveKind::Probe, start, end));
            }
            Some(n) => {
                if n == 920 || n == 520 {
                    self.pos = [None; 6];
                }
                return None;
            }
            None => {}
        }
        if !moves_axis(block) {
            return None;
        }
        let end = self.target(block);
        let kind = match motion {
            Some((_, 0)) => MoveKind::Rapid,
            Some((_, 10)) => MoveKind::Feed,
            Some((_, n)) if n == 20 || n == 30 => MoveKind::Arc { cw: n == 20 },
            Some(c) if self.is_cycle(c) => MoveKind::Cycle,
            _ => {
                self.pos = end;
                return None;
            }
        };
        let mut step = self.step(block, kind, start, end);
        if kind == MoveKind::Cycle {
            if let Some(z) = block.word('Z').and_then(|w| w.value) {
                self.cycle_z = Some(z);
            }
            // The hole bottom; Z after the cycle depends on G98/G99 and is not tracked.
            step.end = start;
            step.end[0] = end[0];
            step.end[1] = end[1];
            step.end[2] = self.cycle_z;
            self.pos = end;
            self.pos[2] = None;
        } else {
            self.pos = end;
        }
        Some(step)
    }

    fn step(&self, block: &Block, kind: MoveKind, start: Pos, end: Pos) -> Step {
        let mut center = None;
        if matches!(kind, MoveKind::Arc { .. }) {
            let off = ['I', 'J', 'K'].map(|l| block.word(l).and_then(|w| w.value));
            if off.iter().any(Option::is_some) {
                // Fanuc and Haas read I/J/K as incremental from the start point.
                let mut c = [None; 3];
                for i in 0..3 {
                    c[i] = start[i].map(|s| s + off[i].unwrap_or(0.0));
                }
                center = Some(c);
            }
        }
        Step {
            line: block.line,
            kind,
            start,
            end,
            center,
            radius: block.word('R').and_then(|w| w.value),
            feed: self.feed,
            inverse_time: self.inverse_time,
            plane: self.plane,
        }
    }

    /// The position after the block's axis words.
    fn target(&self, block: &Block) -> Pos {
        let mut end = self.pos;
        for (i, a) in AXES.iter().enumerate() {
            if let Some(v) = block.word(*a).and_then(|w| w.value) {
                end[i] = if self.absolute {
                    Some(v)
                } else {
                    self.pos[i].map(|p| p + v)
                };
            }
        }
        end
    }

    fn forget_named(&mut self, block: &Block) {
        for (i, a) in AXES.iter().enumerate() {
            if block.has(*a) {
                self.pos[i] = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
