//! Rule `plan-match`, part two: hole motion of the planned cycles (judged by column and lowest Z, not by peck count), and the compare of tool and work offset for each section and operation.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556) canned cycles G81-G89 and tool and work-offset semantics (T/M6, G54-G59); machine-tool handbook drilling practice.

use std::collections::HashSet;

use camcraft_cl::cl::{CycleKind, Move};

use super::compared::{Compared, Quantity};
use super::matcher::MatchOut;
use super::report::RuleId;
use super::space::{window_end, Ctx, Space};
use super::trace::{motion_code, motion_name, ReadMove};
use super::trace_klartext::klartext_cycle_of;
use crate::types::{ParsedSection, SpindleDir};

/// The hole motion found for each planned cycle, in the order of `Space::holes`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Holes {
    /// The lowest Z cut in the hole.
    pub low: Vec<Option<f64>>,
    /// The line of the last hole move.
    pub line: Vec<Option<usize>>,
}

pub(crate) struct HoleWalk {
    cursor: usize,
    holes: Holes,
    compared: HashSet<(usize, usize)>,
}

impl HoleWalk {
    pub fn new(space: &Space<'_>) -> Self {
        let n = space.holes.len();
        HoleWalk { cursor: 0, holes: Holes { low: vec![None; n], line: vec![None; n] }, compared: HashSet::new() }
    }

    pub fn done(self) -> Holes {
        self.holes
    }

    /// A cut of op `op` was matched: the holes of earlier ops are behind.
    pub fn enter_op(&mut self, space: &Space<'_>, op: usize) {
        if let Some(&first) = space.first_hole.get(op) {
            self.cursor = self.cursor.max(first);
        }
    }

    /// A read cutting move that is vertical at the XY of one of the next planned cycles, with its top at
    /// or below that cycle's start height, is hole motion of that cycle. Returns the cycle's op.
    /// A hole cut deeper than the planned bottom is a finding.
    pub fn hole_motion(&mut self, ctx: &mut Ctx<'_>, space: &Space<'_>, m: &Move, r: &ReadMove, out: &mut MatchOut) -> Option<usize> {
        if m.arc.is_some() {
            return None;
        }
        let (a, b) = (m.from, m.to);
        if !r.start_unknown && (b.x - a.x).hypot(b.y - a.y) > ctx.tol {
            return None;
        }
        let (top, low) = if r.start_unknown { (b.z, b.z) } else { (a.z.max(b.z), a.z.min(b.z)) };
        let n = space.holes.len();
        if self.cursor >= n {
            return None;
        }
        let tol = ctx.tol;
        let found = (self.cursor..=window_end(self.cursor, n)).find(|&k| {
            ctx.work = ctx.work.saturating_add(1);
            let Some(h) = space.holes.get(k) else { return false };
            let Some(op) = space.op(h.op) else { return false };
            let Some(c) = op.cycles.get(h.ci) else { return false };
            (b.x - c.xy[0]).hypot(b.y - c.xy[1]) <= tol && top <= c.r_z.max(op.clearance_z) + tol
        })?;
        self.cursor = found;
        let h = space.holes.get(found)?;
        let op = space.op(h.op)?;
        let c = op.cycles.get(h.ci)?;
        let slot = self.holes.low.get_mut(found)?;
        let first = slot.is_none();
        *slot = Some(slot.map_or(low, |z| z.min(low)));
        if first {
            let spindle = ctx.prog.sections.get(r.sec).map(|s| s.spindle_dir);
            compare_cycle(ctx, c.kind, &op.name, r, spindle, out);
        }
        if let Some(l) = self.holes.line.get_mut(found) {
            *l = Some(r.line);
        }
        if low < c.bottom_z - tol {
            let what = format!("drills to Z{low:.3}; the plan's hole bottom is Z{:.3} ({})", c.bottom_z, op.name);
            let compared = Compared::mm(Quantity::HoleBottom, c.bottom_z, low);
            out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
        }
        Some(h.op)
    }

    /// Compare the tool and the work offset of `section` with op `op`, once for each pair.
    pub fn compare_unit(
        &mut self,
        ctx: &Ctx<'_>,
        space: &Space<'_>,
        section: Option<&ParsedSection>,
        r: &ReadMove,
        op: usize,
        out: &mut MatchOut,
    ) {
        if !self.compared.insert((r.sec, op)) {
            return;
        }
        let (Some(s), Some(plan)) = (section, space.op(op)) else { return };
        match s.tool_number {
            None => {
                out.unjudged.get_or_insert_with(|| format!("line {}: the program states no tool for this cut", r.line.max(1)));
            }
            Some(t) if t != plan.tool_number => {
                let what = format!("cuts with T{t}; the plan's tool is T{} ({})", plan.tool_number, plan.name);
                let compared = Compared::numbers(Quantity::ToolNumber, plan.tool_number, Some(t));
                out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
            }
            Some(_) => {}
        }
        match space.ops.get(op).and_then(|o| o.length_offset) {
            None => {
                out.unjudged.get_or_insert_with(|| format!("line {}: the plan states no tool length offset", r.line.max(1)));
            }
            Some(h) if s.length_offset != Some(h) => {
                let read = s.length_offset.map_or_else(|| "no tool length offset (G43 H)".to_string(), |x| format!("H{x}"));
                let what = format!("cuts with {read}; the plan's length offset is H{h} ({})", plan.name);
                let compared = Compared::numbers(Quantity::LengthOffset, h, s.length_offset);
                out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
            }
            Some(_) => {}
        }
        if let Some(w) = plan.work_offset {
            let read = s.work_offset.number();
            if read != w {
                let what = format!(
                    "cuts in G{}; the plan's work offset is G{} ({})",
                    u32::from(read).saturating_add(53),
                    u32::from(w).saturating_add(53),
                    plan.name
                );
                let compared = Compared::words(Quantity::WorkOffset, Some(format!("G{}", u32::from(w).saturating_add(53))), Some(format!("G{}", s.work_offset.g_code())));
                out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
            }
        }
    }
}

/// The canned-cycle words that write a planned cycle kind (RS-274/NGC and ISO 6983 canned cycles).
/// A planned tap is right-hand: the CL has no tap hand, and the shipped posts write right-hand
/// tapping only (G84, or LinuxCNC's G33.1, with the spindle clockwise); G74 and G84.3 tap left-hand.
/// A planned back-bore feeds in and out (`CycleKind::BackBore`), which the posts write as G85 or G89;
/// G87 (orient, shift, feed up from below) is a different motion.
fn cycle_words(kind: CycleKind) -> &'static [(u16, u16)] {
    match kind {
        CycleKind::Spot | CycleKind::Drill => &[(81, 0), (82, 0)],
        CycleKind::Peck => &[(73, 0)],
        CycleKind::Deep => &[(83, 0)],
        CycleKind::Tap | CycleKind::FloatingTap => &[(84, 0), (84, 2), (33, 1)],
        CycleKind::Bore => &[(86, 0)],
        CycleKind::BackBore => &[(85, 0), (89, 0)],
        CycleKind::Ream => &[(85, 0)],
        CycleKind::FineBore => &[(76, 0)],
    }
}

/// A hole written as a canned cycle must use a word of its planned kind; a planned (right-hand) tap
/// must turn the spindle clockwise, because G84 and G33.1 tap left-hand with the spindle reversed. A hole written as plain moves (G00-G03) is judged by its motion only.
fn compare_cycle(ctx: &Ctx<'_>, kind: CycleKind, op: &str, r: &ReadMove, spindle: Option<SpindleDir>, out: &mut MatchOut) {
    let word = r.motion;
    let plain = [(0, 0), (1, 0), (2, 0), (3, 0)].iter().any(|&(a, b)| motion_code(a, b) == word);
    if word == 0 || plain {
        return;
    }
    if let Some(n) = klartext_cycle_of(word) {
        return compare_klartext_cycle(ctx, kind, op, r, n, spindle, out);
    }
    let allowed = cycle_words(kind);
    let list = allowed.iter().map(|&(a, b)| motion_name(motion_code(a, b))).collect::<Vec<_>>().join(" or ");
    if !allowed.iter().any(|&(a, b)| motion_code(a, b) == word) {
        let what = format!("drills with {}; the plan's cycle is {kind:?} ({list}) ({op})", motion_name(word));
        let compared = Compared::words(Quantity::Cycle, Some(list), Some(motion_name(word)));
        out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
    } else if matches!(kind, CycleKind::Tap | CycleKind::FloatingTap) && spindle != Some(SpindleDir::Cw) {
        let what = format!("taps with {} and the spindle not clockwise (M3): a left-hand tap; the plan's tap is right-hand ({op})", motion_name(word));
        let compared = tap_direction(spindle);
        out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
    }
}

/// The compare of a planned right-hand tap (spindle clockwise, `M3`) with the direction read. A
/// spindle that the program does not turn has no direction word.
fn tap_direction(spindle: Option<SpindleDir>) -> Option<Compared> {
    let read = match spindle {
        Some(SpindleDir::Cw) => Some("M3"),
        Some(SpindleDir::Ccw) => Some("M4"),
        Some(SpindleDir::Off) | None => None,
    };
    Compared::words(Quantity::SpindleDirection, Some("M3".to_string()), read.map(str::to_string))
}

/// The Klartext cycles that write a planned cycle kind (iTNC 530 cycles 200 DRILLING, 203 UNIVERSAL
/// DRILLING, 205 UNIVERSAL PECKING, 206 TAPPING and 207 RIGID TAPPING). Cycle 200 with a plunging
/// depth Q202 below the whole depth retracts to the set-up clearance after each peck, as a deep
/// cycle does. A planned rigid tap may be written as 206 when the holder floats; a floating tap
/// is never 207. The reader reads no cycle that writes a bore, a back-bore or a ream.
fn klartext_cycles(kind: CycleKind) -> &'static [u16] {
    match kind {
        CycleKind::Spot | CycleKind::Drill => &[200, 203],
        CycleKind::Peck => &[203, 205],
        CycleKind::Deep => &[200, 203, 205],
        CycleKind::Tap => &[207, 206],
        CycleKind::FloatingTap => &[206],
        CycleKind::Bore | CycleKind::BackBore | CycleKind::Ream | CycleKind::FineBore => &[],
    }
}

/// A hole written as Klartext cycle `n` must use a cycle of its planned kind. Cycle 206 taps in the
/// spindle's direction, so a planned (right-hand) tap with 206 needs the spindle clockwise (M3);
/// cycle 207 turns the spindle itself, right-hand for a positive pitch Q239 (the reader refuses a
/// negative one).
fn compare_klartext_cycle(
    ctx: &Ctx<'_>,
    kind: CycleKind,
    op: &str,
    r: &ReadMove,
    n: u16,
    spindle: Option<SpindleDir>,
    out: &mut MatchOut,
) {
    let allowed = klartext_cycles(kind);
    if !allowed.contains(&n) {
        let list = if allowed.is_empty() {
            "no Klartext cycle".to_string()
        } else {
            allowed.iter().map(|c| format!("CYCL DEF {c}")).collect::<Vec<_>>().join(" or ")
        };
        let what = format!("drills with CYCL DEF {n}; the plan's cycle is {kind:?} ({list}) ({op})");
        let compared = Compared::words(Quantity::Cycle, (!allowed.is_empty()).then_some(list), Some(motion_name(r.motion)));
        out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
    } else if n == 206 && spindle != Some(SpindleDir::Cw) {
        let what = format!("taps with CYCL DEF 206 and the spindle not clockwise (M3): a left-hand tap; the plan's tap is right-hand ({op})");
        let compared = tap_direction(spindle);
        out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
    }
}
