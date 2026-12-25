//! The load reading of the V2 Circular (#4888): the load stage of the kernel
//! on the half circles of one level. A long spiral is read where its cut can
//! differ - its first turns, its last turn, the ring, the way onto the wall
//! and the wall circle. The turns between them have the same radial step.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! the scallop between two discs of a sweep is the sagitta of plane
//! geometry; the radial depth of cut as in Altintas, Manufacturing
//! Automation (2000), ch. 2.

use camcraft_pathkernel::load::{LimitInput, PLAN_TOL, StockRead, load_limit};
use camcraft_pathkernel::{KernelRegion, Loop, Verdict};

use super::path::{Half, Start, Track};
use super::{kernel, refuse};
use crate::geo2d::Point2;
use crate::machining2d::GenError;

/// The smallest stepover, as a share of the tool radius. From here up the first turns need under half of the stock
/// queries that the load stage makes at most, whatever the hole; the later reads need less.
pub(super) const MIN_STEP: f64 = 0.01;
/// The most half circles of one unbroken read. A longer spiral is read in its first turns and in parts after that.
const WHOLE: usize = 11;
const FIRST: usize = 6;
/// The length of a part (tool radii).
const PART: f64 = 4.0;
/// The tolerance (mm) of the corner places of the load stage; a round hole has none.
const LOAD_TOL: f64 = 0.001;

/// The widest cut that was read, and how far the reading can stand above the true width (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Read {
    pub widest: f64,
    pub within: f64,
}

/// The stock of a level before the half circle `k`: solid, less the disc that the entry opened, less all that the half
/// circles before `k` took. Each turn overlaps the one inside it, so that is all within the outer edge of the last two.
struct Opened {
    r: f64,
    entry: (Point2, f64),
    last: Vec<Half>,
    at: f64,
}

impl StockRead for Opened {
    fn material_at(&self, q: Point2) -> Option<bool> {
        let in_last = self.last.iter().any(|h| (q.y >= 0.0) == h.upper && (q.x - h.cx).hypot(q.y) <= h.rad + self.r);
        let gone = in_last || (q.x - self.entry.0.x).hypot(q.y - self.entry.0.y) <= self.entry.1 || (q.x - self.at).hypot(q.y) <= self.r;
        Some(!gone)
    }
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

/// The parts of the half circle `k` that are read: its start, its middle and its end, or all of it when it is short.
fn parts(t: &Track, k: usize, r: f64) -> Vec<Vec<Point2>> {
    let pts = t.points(k);
    let length = t.halves().nth(k).map_or(0.0, |h| std::f64::consts::PI * h.rad);
    let share = PART * r / length;
    if share.is_nan() || share >= 0.33 {
        return vec![pts];
    }
    let n = pts.len() - 1;
    let m = ((share * n as f64).ceil() as usize).max(2);
    [0, (n - m) / 2, n - m].iter().map(|&a| pts.iter().skip(a).take(m + 1).copied().collect()).collect()
}

/// The load stage on the final radii: no place of the level takes more than the stepover. The stage does not see
/// material that was cut less than one tool diameter of path earlier. The far side of a turn was cut half a turn earlier,
/// so the stage reads from the first turn whose half is one tool diameter long or more: before it the reading is higher
/// than the cut is. The turns before it are held by their radial step, which is at most the stepover; only the first half
/// turn after a plunge takes more, up to 1.17 times the stepover, because the plunge stands beside the centre.
///
/// The stage sweeps the cutter as discs an eighth of its radius apart. Between two of them a scallop of
/// `gap^2 / 8 (1 / r + 1 / rho)` stays that the cutter does take, so each width reads that much too high. The limit gets
/// that height and no more; the 5 percent of the stage itself covers the pieces that it reads the stock in.
/// None in a hole too small for one such turn.
pub(super) fn load(t: &Track, area: &KernelRegion, r: f64, step: f64, start: Start) -> Result<Option<Read>, GenError> {
    let long = |rad: f64| std::f64::consts::PI * rad >= 2.0 * r;
    let r0 = t.xs.first().copied().unwrap_or(0.0);
    let Some(turn) = (0..=t.turns).find(|k| long(r0 + *k as f64 * t.pitch)) else { return Ok(None) };
    let (from, end) = (2 * turn, t.onto + 2);
    let gap = r / 8.0;
    let scallop = gap * gap / 8.0 * (1.0 / r + 1.0 / (r0 + turn as f64 * t.pitch));
    let input = kernel(LimitInput::new(step + scallop, LOAD_TOL))?;
    let halves: Vec<Half> = t.halves().collect();
    let mut widest = 0.0f64;
    let mut read = |k: usize, line: Vec<Point2>| -> Result<(), GenError> {
        let entry = match start {
            Start::Plunge => (Point2::new(r0, 0.0), r),
            Start::Helix(h) => (Point2::new(0.0, 0.0), r + h),
        };
        let stock = Opened { r, entry, last: halves.get(k.saturating_sub(2)..k).unwrap_or(&[]).to_vec(), at: t.xs.get(k).copied().unwrap_or(r0) };
        match load_limit(area, &stock, &input, &[line]) {
            Ok(Verdict::Done { out, fallbacks, .. }) if fallbacks.is_empty() => {
                widest = widest.max(out.worst);
                Ok(())
            }
            Ok(_) => Err(refuse("could not read the load of the spiral as complete")),
            Err(e) => Err(refuse(&format!("is refused: {}", e.text()))),
        }
    };
    let whole = end.saturating_sub(from) <= WHOLE;
    let first = if whole { end } else { from + FIRST };
    let mut line: Vec<Point2> = Vec::new();
    for k in from..first {
        line.extend(t.points(k).into_iter().skip(usize::from(k > from)));
    }
    read(from, line)?;
    if !whole {
        for k in (2 * t.turns).saturating_sub(2).max(first)..end {
            for part in parts(t, k, r) {
                read(k, part)?;
            }
        }
    }
    Ok(Some(Read { widest, within: scallop + 0.5 * PLAN_TOL * (step + scallop) }))
}
