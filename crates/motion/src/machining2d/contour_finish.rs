//! Radial finish bands of a 2D contour (#4303): one rough band, the
//! finishing bands and the spring passes, each a whole contour at its
//! own radial allowance. Provenance: the schedule of issue #4204's
//! research and general multi-pass profiling practice; our own design.

use std::ops::Range;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Region;
use crate::geometry::{Point3, Triangle};

use super::contour_comp;
use super::contour_params::{stock_to_leave_refusal, ContourParams, Side, MAX_STOCK_TO_LEAVE_MM};
use super::contour_region::{emit_planned, plan_ring_band};
use super::contour_whole_fence::room;
use super::face::{GenError, MAX_PASSES};

/// The most finishing passes one contour takes.
pub const MAX_FINISH_PASSES: u32 = 64;
/// The most spring passes one contour takes.
pub const MAX_CONTOUR_SPRING_PASSES: u32 = 4;

/// The finish sequence of one contour. `allowance` is the material the
/// finishing passes remove on top of the operation's stock to leave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContourFinish {
    pub allowance: f64,
    pub passes: u32,
    pub spring_passes: u32,
}

impl ContourFinish {
    /// The values a newly enabled sequence starts from (#4204).
    pub const DEFAULT: ContourFinish = ContourFinish { allowance: 0.25, passes: 1, spring_passes: 0 };

    /// Why this sequence cannot be used beside `stock_to_leave`, by field
    /// and value; `None` when it can.
    #[must_use]
    pub fn refusal(&self, stock_to_leave: f64) -> Option<String> {
        let a = self.allowance;
        if !a.is_finite() || a < 0.0 {
            return Some(format!("finish allowance must be a finite value of 0 or more, not {a}"));
        }
        if !(stock_to_leave + a).is_finite() {
            return Some(format!("stock to leave {stock_to_leave} plus finish allowance {a} is not a finite offset"));
        }
        if let Some(why) = stock_to_leave_refusal(stock_to_leave) {
            return Some(why);
        }
        if stock_to_leave + a > MAX_STOCK_TO_LEAVE_MM {
            return Some(format!(
                "stock_to_leave plus finish allowance must be at most {MAX_STOCK_TO_LEAVE_MM} mm (got {})",
                stock_to_leave + a
            ));
        }
        if !(1..=MAX_FINISH_PASSES).contains(&self.passes) {
            return Some(format!("finishing passes must be 1 to {MAX_FINISH_PASSES}, not {}", self.passes));
        }
        if self.spring_passes > MAX_CONTOUR_SPRING_PASSES {
            return Some(format!(
                "spring passes must be 0 to {MAX_CONTOUR_SPRING_PASSES}, not {}",
                self.spring_passes
            ));
        }
        None
    }

    /// Why the depth ladder times all radial bands exceeds the shared
    /// pass budget. Commands and generation use the same work limit.
    #[must_use]
    pub fn work_refusal(&self, levels: usize) -> Option<String> {
        let bands = 1 + u64::from(self.passes) + u64::from(self.spring_passes);
        let work = u64::try_from(levels).ok().and_then(|n| n.checked_mul(bands));
        work.is_none_or(|n| n as f64 > MAX_PASSES).then(|| too_much(levels, bands))
    }
}

/// Why a finish feed override cannot be used; `None` when it can.
#[must_use]
pub fn finish_feed_refusal(feed: Option<f64>) -> Option<String> {
    match feed {
        Some(f) if !f.is_finite() || f <= 0.0 => Some(format!("finish feed must be a positive finite feed, not {f}")),
        _ => None,
    }
}

/// What one radial band is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    Rough,
    Finish,
    Spring,
}

/// One radial band: its purpose and its radial allowance from the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadialBand {
    pub kind: BandKind,
    pub leave: f64,
}

/// The radial bands in cut order: rough at `S + A`, finishing pass `i`
/// at `S + A * ((N - i) / N)` with the last one exactly at `S`, then the
/// spring passes at `S`.
pub fn finish_schedule(stock_to_leave: f64, f: &ContourFinish) -> Result<Vec<RadialBand>, GenError> {
    if let Some(why) = f.refusal(stock_to_leave) {
        return Err(GenError::Invalid(why));
    }
    let s = stock_to_leave;
    let n = f.passes;
    let mut out = vec![RadialBand { kind: BandKind::Rough, leave: s + f.allowance }];
    for i in 1..=n {
        // Divide before the multiplication: (N - i) / N is at most 1.
        let leave = if i == n { s } else { s + f.allowance * (f64::from(n - i) / f64::from(n)) };
        out.push(RadialBand { kind: BandKind::Finish, leave });
    }
    out.extend((0..f.spring_passes).map(|_| RadialBand { kind: BandKind::Spring, leave: s }));
    Ok(out)
}

/// The picked part a band reads, as `contour_on_picked` takes it.
pub type PickedPart<'a> = (&'a [Triangle], &'a [Range<usize>]);

/// Contour `region` once for each radial band of `finish` (#4303). Each
/// band is generated fresh: its own offset rings, leads and depth ladder,
/// with the floor allowance held at `p.stock_to_leave`. The rough band
/// cuts at `p.feed`; the finishing and spring bands at `finish_feed`, or
/// `p.feed` when it is `None`. Between bands the tool rises to the
/// clearance plane. A band that cannot be cut refuses the operation.
pub fn contour_finish_bands(
    region: &Region,
    part: Option<PickedPart<'_>>,
    p: &ContourParams,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
) -> Result<Toolpath, GenError> {
    rings_and_runs(region, part, p, finish, finish_feed, None)
}

/// Contour `region` and a set of open runs once for each radial band of
/// `finish` (#4308): band by band, the rings of the band as
/// [`contour_finish_bands`] cuts them, then every run of the band through
/// `cut_runs` at the same allowance and feed. So no band starts before the
/// rings and runs of the band before it are cut. Rings and runs of one
/// band, and two bands, are joined at the clearance plane. A band whose
/// rings or runs cannot be cut refuses the operation, by band, after the
/// moves before it.
pub fn contour_finish_rings_runs(
    region: &Region,
    part: Option<PickedPart<'_>>,
    p: &ContourParams,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
    mut cut_runs: impl FnMut(&ContourParams) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    rings_and_runs(region, part, p, finish, finish_feed, Some(&mut cut_runs))
}

/// The cutter of the open runs of one band, as the shared body takes it.
type RunCutter<'a> = &'a mut dyn FnMut(&ContourParams) -> Result<Toolpath, GenError>;

/// The shared body: `cut_runs` is `None` for rings alone.
fn rings_and_runs(
    region: &Region,
    part: Option<PickedPart<'_>>,
    p: &ContourParams,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
    mut cut_runs: Option<RunCutter<'_>>,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    if let Some(why) = finish_feed_refusal(finish_feed) {
        return Err(GenError::Invalid(why));
    }
    let bands = finish_schedule(p.stock_to_leave, finish)?;
    let levels = p.ring_levels()?.len();
    if let Some(why) = finish.work_refusal(levels) {
        return Err(GenError::Invalid(why));
    }
    if cut_runs.is_some()
        && let Some(why) = finish.work_refusal(p.levels()?.len())
    {
        return Err(GenError::Invalid(why));
    }
    contour_comp::door(p)?;
    let count = bands.len();
    let part_ref = part.map(|(f, b)| (f, b, true));
    // Plan every band first: each band's lead room then fences the rings
    // of the other bands on a shared level, so no lead crosses another
    // band's wall cut (the #2677 fence, across radial bands).
    let mut planned = Vec::with_capacity(count);
    let mut said = Vec::with_capacity(count);
    let mut params = Vec::with_capacity(count);
    for (k, band) in bands.iter().enumerate() {
        let mut bp = p.clone();
        bp.stock_to_leave = band.leave;
        if band.kind != BandKind::Rough {
            bp.feed = finish_feed.unwrap_or(p.feed);
        }
        let (pl, notes) =
            plan_ring_band(region, &bp, part_ref, p.stock_to_leave).map_err(|e| in_band(e, k + 1, count, band))?;
        planned.push(pl);
        said.push(notes);
        params.push(bp);
    }
    // #8495: a gap keeps stock only when the last band, at the operation's own leave, cannot enter it.
    if let Some(first) = said.first_mut() {
        super::contour_part_gap::say_part_gaps(first, std::slice::from_ref(region), p);
    }
    let inside = p.side == Side::Inside;
    let rooms = (0..count).map(|i| room(&planned, i, inside)).collect::<Result<Vec<_>, _>>()?;
    let mut path = Toolpath::new(Vec::new());
    for (k, ((mut pl, room), (notes, bp))) in planned.into_iter().zip(rooms).zip(said.into_iter().zip(&params)).enumerate() {
        pl.band.room = room;
        pl.band.prior.clone_from(&path.moves); // #7158: a later band's helix keeps off these
        let next = emit_planned(&pl, bp, notes).map_err(|e| in_band(e, k + 1, count, &bands[k]).after_moves(&path.moves))?;
        append_band(&mut path, next, p.clearance_z);
        if let Some(cut) = cut_runs.as_deref_mut() {
            let runs = cut(bp).map_err(|e| in_band(e, k + 1, count, &bands[k]).after_moves(&path.moves))?;
            if !runs.moves.iter().any(|m| m.kind == MoveKind::Feed) {
                let why = GenError::Invalid("the open runs of the band have no cutting move".into());
                return Err(in_band(why, k + 1, count, &bands[k]));
            }
            append_band(&mut path, runs, p.clearance_z);
        }
    }
    Ok(path)
}

/// Cut a set of open runs once for each radial band of `finish` (#4308).
/// `cut_band` cuts every run of the set at the allowance and feed of the
/// band that it gets, so all runs and levels of one band are cut before
/// the next band starts. The floor allowance stays at `p.stock_to_leave`:
/// a run reads `stock_to_leave` only as its radial offset. Between bands
/// the tool rises to the clearance plane. A band that cannot be cut
/// refuses the operation, by band, after the moves of the bands before it.
pub fn contour_finish_each(
    p: &ContourParams,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
    mut cut_band: impl FnMut(&ContourParams) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    if let Some(why) = finish_feed_refusal(finish_feed) {
        return Err(GenError::Invalid(why));
    }
    let bands = finish_schedule(p.stock_to_leave, finish)?;
    let levels = p.levels()?.len();
    if let Some(why) = finish.work_refusal(levels) {
        return Err(GenError::Invalid(why));
    }
    let count = bands.len();
    let mut path = Toolpath::new(Vec::new());
    for (k, band) in bands.iter().enumerate() {
        let mut bp = p.clone();
        bp.stock_to_leave = band.leave;
        if band.kind != BandKind::Rough {
            bp.feed = finish_feed.unwrap_or(p.feed);
        }
        let next = cut_band(&bp).map_err(|e| in_band(e, k + 1, count, band).after_moves(&path.moves))?;
        if !next.moves.iter().any(|m| m.kind == MoveKind::Feed) {
            let why = GenError::Invalid("the band has no cutting move".into());
            return Err(in_band(why, k + 1, count, band));
        }
        append_band(&mut path, next, p.clearance_z);
    }
    Ok(path)
}

fn too_much(levels: usize, bands: u64) -> String {
    format!("the finish sequence asks for {bands} radial bands of {levels} levels each, over the {MAX_PASSES} pass bound")
}

/// The refusal of band `k` of `count`, said with its place and allowance.
pub(super) fn in_band(e: GenError, k: usize, count: usize, band: &RadialBand) -> GenError {
    let what = match band.kind {
        BandKind::Rough => "rough band",
        BandKind::Finish => "finishing band",
        BandKind::Spring => "spring band",
    };
    let say = |msg: String| format!("{what} {k} of {count} at {:.4} mm from the wall: {msg}", band.leave);
    match e {
        GenError::Invalid(m) | GenError::Empty(m) => GenError::Invalid(say(m)),
        GenError::At { msg, at } => GenError::At { msg: say(msg), at },
        GenError::Ghosted { msg, at, ghost } => GenError::Ghosted { msg: say(msg), at, ghost },
        GenError::Geo(g) => GenError::Invalid(say(g.to_string())),
        other => other,
    }
}

/// Join bands at clearance before following the next band's entry moves.
/// Notes are said once; compensation spans are rebased onto the joined moves.
pub(super) fn append_band(path: &mut Toolpath, mut next: Toolpath, clearance_z: f64) {
    if let Some(last) = path.moves.last().map(|m| m.to)
        && last.z != clearance_z
    {
        let at_clearance = Point3::new(last.x, last.y, clearance_z);
        path.moves.push(Move::new(MoveKind::Rapid, last, at_clearance, None));
    }
    if let (Some(at), Some(first)) = (path.moves.last().map(|m| m.to), next.moves.first_mut()) {
        if first.kind == MoveKind::Rapid && first.from.z == clearance_z && first.to.z == clearance_z {
            first.from = at;
        } else if at != first.from {
            // A band starts at clearance. At the seed XY its first move can be the dive.
            path.moves.push(Move::new(MoveKind::Rapid, at, first.from, None));
        }
    }
    let base = path.moves.len();
    path.moves.append(&mut next.moves);
    path.cycles.append(&mut next.cycles);
    for mut c in next.comps {
        c.first = c.first.saturating_add(base);
        c.last = c.last.saturating_add(base);
        path.comps.push(c);
    }
    for n in next.notes {
        if !path.notes.contains(&n) {
            path.notes.push(n);
        }
    }
}
