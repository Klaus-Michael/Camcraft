//! Implements the finish stage (stage 7, #4895 step a6, design `docs/design/path-kernel-k0-rev3.md` 4.5 and 5.3; `docs/decisions/4895-leave-bound.md`, `docs/decisions/4895-convex-corner-place.md`, `docs/decisions/4895-finish-leads.md`, `docs/decisions/4895-a6-leave-finish.md`): for each wall loop one closed lap at the tool radius from the finished wall (leave 0) with a tangent lead in and a tangent lead out that rises by the lift, after the leave bounds of the clearing are shown (the contour-parallel finish pass of Held, On the Computational Geometry of Pocket Machining, 1991; tangent arc leads as in Smid, CNC Programming Handbook, 2003).
//!
//! - The laps are the wall loops of the cutter-centre area at leave 0, in the
//!   direction of the loop (its interior on the left): the outer wall
//!   counter-clockwise, an island clockwise (climb with M3); a conventional
//!   finish runs each loop the other way, its leads on the right (#7775). The outer laps
//!   come first, then the islands; each lap starts at the edge middle
//!   nearest to where the tool comes from (the end of the clearing, then the
//!   end of the lap before) where both leads fit.
//! - Before the laps: the region that the clearing swept must have its
//!   edge on the clearing cuts ([`FINISH_SWEPT_NOT_CUT`]); each clearing cut
//!   keeps at least the leave minus [`LEAVE_LOW_MARGIN`] from the lap, and the
//!   rest on each lap is at most the leave plus [`FINISH_FIT_TOL`] outside
//!   the convex corner places and the corner rest bound plus
//!   [`FINISH_FIT_TOL`] inside them ([`FINISH_UNCLEARED`]).
//! - A lead that leaves the cutter-centre area or meets more than the lap
//!   may meet is no lead; with no lead on any edge the lap is
//!   [`FINISH_NO_LEAD`].

mod blend;
mod grid;
mod lap;
mod lead;
mod leave;

use crate::boundary::CornerPlace;
use crate::region::KernelRegion;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Loop, Point2, Region, finite, region_finite};
use grid::Grid;
use leave::{Bounds, Fail, Worst};

pub use blend::{BAD_BLEND_INPUT, BLEND_AT_SEAM, BLEND_CUTS_WALL, BLEND_NO_FIT, BLEND_UNCLEARED, BlendReading, Blended, blend};
pub use lead::{LEAD_OUT_SWEEP, LeadKind, straight};
pub use leave::LEAVE_LOW_MARGIN;

/// Refusal reason: no tangent lead fits in cleared material (4.5).
pub const FINISH_NO_LEAD: &str = "no tangent lead into or out of the finish lap fits in cleared material";
/// Refusal reason: no straight lead of the length asked fits in cleared material (#7779).
pub const FINISH_NO_LINE_LEAD: &str = "no straight lead of the length asked into or out of the finish lap fits in cleared material";
/// Refusal reason: the clearing left more than the leave, or cut into it (4.5, Q13).
pub const FINISH_UNCLEARED: &str =
    "the clearing did not leave the leave on the wall: the finish lap would cut more than its bound, or a clearing cut came nearer than the leave";
/// Refusal reason: an input of the finish that is not valid.
pub const BAD_FINISH_INPUT: &str = "the finish needs a finite leave of 0 or more, a positive tolerance, lead radii above 0, lead sweeps above 0 and at most 180 deg, and a lift and an overlap of 0 or more, each at most 1e12";
/// Refusal reason: a clearing cut point or a swept region point that is not finite or out of range.
pub const BAD_FINISH_CUT: &str = "the finish reads clearing cuts and a swept region with finite coordinates of at most 1e12 in size only";
/// Refusal reason: the finish needs a planar region.
pub const FINISH_NOT_PLANAR: &str = "the finish needs a planar cutter-centre area";
/// Refusal reason: a named place that is not at a corner of the lap.
pub const FINISH_PLACE_NOT_A_CORNER: &str = "a convex corner place given to the finish does not stand at a sharp corner of the finish lap";
/// Refusal reason: the swept region has an edge that no clearing cut traced.
pub const FINISH_SWEPT_NOT_CUT: &str = "the region that the clearing swept has an edge away from the clearing cuts";
/// Refusal reason: the overlap is as long as the lap or longer.
pub const FINISH_OVERLAP_LONG: &str = "the overlap of the finish lap is as long as its loop or longer";
/// Refusal reason: the geometry of the finish failed (an offset or a clip).
pub const FINISH_GEOMETRY: &str = "the geometry of the finish failed";
/// Refusal reason: more reads or points than the planner makes.
pub const FINISH_TOO_LONG: &str = "the finish needs more reads or points than the planner makes (4000000)";

/// The fit tolerance (mm) that the rest bounds add (4.5; the fit of 4.6).
pub const FINISH_FIT_TOL: f64 = 0.005;
/// How much less than the leave (mm) a clearing cut may keep from the wall (4.5, Q13: 0.2 - 0.0005).
pub const LEAVE_LOW_TOL: f64 = 0.0005;
/// The most reads and the most cut points of one finish (the work bound, the bound of the spiral points).
pub const MAX_FINISH_READS: usize = 4_000_000;
/// The largest coordinate and the largest length of an input.
pub const MAX_FINISH_COORD: f64 = 1e12;

/// The lead into the lap: its kind, radius and sweep (rad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeadIn {
    kind: LeadKind,
    radius: f64,
    sweep: f64,
}

/// The lead out of the lap: its radius (a straight one: its length), sweep (rad) and lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeadOut {
    kind: LeadKind,
    radius: f64,
    sweep: f64,
    lift: f64,
}

fn bad() -> Refusal {
    Refusal::new(Stage::Recipe, BAD_FINISH_INPUT)
}

fn length_ok(v: f64, zero: bool) -> bool {
    v.is_finite() && v <= MAX_FINISH_COORD && (v > 0.0 || (zero && v == 0.0))
}

fn sweep_ok(s: f64) -> bool {
    s.is_finite() && s > 0.0 && s <= std::f64::consts::PI
}

impl LeadIn {
    /// Refused ([`BAD_FINISH_INPUT`]) for a radius that is not above 0 or
    /// above 1e12, or a sweep that is not above 0 and at most pi.
    pub fn new(kind: LeadKind, radius: f64, sweep: f64) -> Result<Self, Refusal> {
        (length_ok(radius, false) && sweep_ok(sweep)).then_some(Self { kind, radius, sweep }).ok_or_else(bad)
    }

    /// The straight lead in of `length` ([`LeadKind::Line`]); refused as [`LeadIn::new`].
    pub fn line(length: f64) -> Result<Self, Refusal> {
        Self::new(LeadKind::Line, length, std::f64::consts::FRAC_PI_2)
    }

    pub fn kind(&self) -> LeadKind {
        self.kind
    }
}

impl LeadOut {
    /// Refused ([`BAD_FINISH_INPUT`]) as [`LeadIn::new`], and for a lift
    /// below 0, not finite or above 1e12.
    pub fn new(radius: f64, sweep: f64, lift: f64) -> Result<Self, Refusal> {
        (length_ok(radius, false) && sweep_ok(sweep) && length_ok(lift, true)).then_some(Self { kind: LeadKind::Arc, radius, sweep, lift }).ok_or_else(bad)
    }

    /// The straight lead out of `length` that rises by `lift`; refused as [`LeadOut::new`].
    pub fn line(length: f64, lift: f64) -> Result<Self, Refusal> {
        Self::new(length, std::f64::consts::FRAC_PI_2, lift).map(|o| Self { kind: LeadKind::Line, ..o })
    }
}

/// The inputs of the stage besides the regions, the cuts and the places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishInput {
    leave: f64,
    tol: f64,
    lead_in: LeadIn,
    lead_out: LeadOut,
    overlap: f64,
    conventional: bool, // #7775: the laps run against the loop, the leads on its right
}

impl FinishInput {
    /// `leave`: the stock that the clearing leaves on the walls; `tol`: the
    /// plan tolerance (a swept edge off the cuts, a place off its corner,
    /// the finest read); `overlap`: how far the lap runs on past its start.
    /// Refused ([`BAD_FINISH_INPUT`]) for a value that is not finite, below
    /// 0 (the tolerance: not above 0) or above 1e12.
    pub fn new(leave: f64, tol: f64, lead_in: LeadIn, lead_out: LeadOut, overlap: f64) -> Result<Self, Refusal> {
        (length_ok(leave, true) && length_ok(tol, false) && length_ok(overlap, true)).then_some(Self { leave, tol, lead_in, lead_out, overlap, conventional: false }).ok_or_else(bad)
    }
}

/// One finish lap with its leads, in the order of the cut.
#[derive(Clone, Debug, PartialEq)]
pub struct FinishLap {
    island: bool,
    lead_in: Vec<Point2>,
    lap: Vec<Point2>,
    lead_out: Vec<(Point2, f64)>,
    plunge: Option<Point2>,
}

impl FinishLap {
    /// True for the lap of an island (clockwise for climb; the other way for conventional, #7775).
    #[must_use]
    pub fn island(&self) -> bool {
        self.island
    }
    /// The lead in, from its start to the lap.
    #[must_use]
    pub fn lead_in(&self) -> &[Point2] {
        &self.lead_in
    }
    /// The lap: from its start around the loop, back to the start and on by the overlap.
    #[must_use]
    pub fn lap(&self) -> &[Point2] {
        &self.lap
    }
    /// The lead out, each point with its rise above the floor (0 at the lap, the lift at the end).
    #[must_use]
    pub fn lead_out(&self) -> &[(Point2, f64)] {
        &self.lead_out
    }
    /// The start of the lead in when it is in the swept region and at most one tool radius from a clearing cut: a plunge
    /// point in cleared material for a lap that the tool cannot reach at depth.
    #[must_use]
    pub fn plunge(&self) -> Option<Point2> {
        self.plunge
    }
}

/// The readings of the leave: the largest rest read on the laps and leads
/// outside the places (with its place) and inside them, the least distance
/// from a clearing cut to a lap (with its place on the cut), and the reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishReading {
    pub rest: f64,
    pub rest_at: Option<Point2>,
    pub rest_in_places: f64,
    pub kept: f64,
    pub kept_at: Option<Point2>,
    pub reads: usize,
}

/// The output of the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Finish {
    pub laps: Vec<FinishLap>,
    pub reading: FinishReading,
}

/// A refused finish: the named refusal with its place, and for a reading
/// the reading and its bound.
#[derive(Clone, Debug, PartialEq)]
pub struct FinishRefusal {
    refusal: Refusal,
    reading: Option<(Option<f64>, f64)>,
}

impl FinishRefusal {
    #[must_use]
    pub fn refusal(&self) -> &Refusal {
        &self.refusal
    }
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.refusal.reason()
    }
    /// The reading (mm) at the place; none when the stage could not read a finite one.
    #[must_use]
    pub fn reading(&self) -> Option<f64> {
        self.reading.and_then(|r| r.0)
    }
    /// The bound (mm) that the reading broke.
    #[must_use]
    pub fn bound(&self) -> Option<f64> {
        self.reading.map(|r| r.1)
    }
    /// The refusal with its numbers, for the status line.
    #[must_use]
    pub fn text(&self) -> String {
        let place = self.refusal.place().map_or(String::new(), |p| format!(" at X{:.4} Y{:.4}", p.x, p.y));
        match self.reading {
            Some((Some(w), b)) => format!("{}{place}: reading {w:.4} mm, bound {b:.4} mm", self.reason()),
            Some((None, b)) => format!("{}{place}: no clearing cut near, bound {b:.4} mm", self.reason()),
            None => format!("{}{place}", self.reason()),
        }
    }
}

impl From<FinishRefusal> for Refusal {
    fn from(s: FinishRefusal) -> Self {
        s.refusal
    }
}

fn refused(stage: Stage, why: &'static str, at: Option<Point2>) -> FinishRefusal {
    let r = Refusal::new(stage, why);
    let refusal = match at.filter(|p| finite(&[p.x, p.y])) {
        Some(p) => r.at(p),
        None => r,
    };
    FinishRefusal { refusal, reading: None }
}

fn breach(why: &'static str, (at, reading, bound): leave::Breach) -> FinishRefusal {
    FinishRefusal { reading: Some((reading, bound)), ..refused(Stage::Finish, why, Some(at)) }
}

fn fail(why: &'static str) -> impl Fn(Fail) -> FinishRefusal {
    move |f| match f {
        Fail::Breach(b) => breach(why, b),
        Fail::TooLong => refused(Stage::Finish, FINISH_TOO_LONG, None),
    }
}

fn in_range(q: &Point2) -> bool {
    finite(&[q.x, q.y]) && q.x.abs() <= MAX_FINISH_COORD && q.y.abs() <= MAX_FINISH_COORD
}

/// The finish stage (7): pure in its inputs. `lap` is the cutter-centre
/// area at leave 0 (its loops are the laps), `swept` the region that the
/// clearing tool centre swept, `cuts` the clearing cuts (tool-centre
/// polylines at depth, in cut order) and `places` the convex corner places
/// of the clearing (5.3).
pub fn finish(lap: &KernelRegion, swept: &Region, cuts: &[Vec<Point2>], places: &[CornerPlace], input: &FinishInput) -> Result<Verdict<Finish>, FinishRefusal> {
    let p = lap.planar().ok_or_else(|| refused(Stage::Finish, FINISH_NOT_PLANAR, None))?;
    let (center, tol, leave) = (p.center(), input.tol, input.leave);
    if let Some(q) = cuts.iter().flatten().find(|q| !in_range(q)) {
        return Err(refused(Stage::Finish, BAD_FINISH_CUT, Some(*q)));
    }
    if !region_finite(swept) || !swept.loops().iter().flat_map(|l| l.points()).all(in_range) {
        return Err(refused(Stage::Finish, BAD_FINISH_CUT, None));
    }
    if cuts.iter().map(Vec::len).sum::<usize>() > MAX_FINISH_READS {
        return Err(refused(Stage::Finish, FINISH_TOO_LONG, None));
    }
    // #7775: the laps are the part walls; a loop on the stock outline is no wall.
    let walls: Vec<&Loop> = center.loops().iter().filter(|l| !p.stock_edge().contains(l)).collect();
    let loops = leave::closed(walls.iter().copied());
    let mut bounds = Bounds { base: leave + FINISH_FIT_TOL, places: Vec::with_capacity(places.len()) };
    for pl in places {
        let corner = leave::lap_corner(pl, leave).filter(|c| loops.iter().flatten().any(|v| (v.x - c.x).hypot(v.y - c.y) <= tol));
        match (leave::corner_bound(pl, leave), corner) {
            (Some(b), Some(_)) => bounds.places.push((pl.place(), b + FINISH_FIT_TOL)),
            _ => return Err(refused(Stage::Finish, FINISH_PLACE_NOT_A_CORNER, Some(pl.vertex()))),
        }
    }
    let cell = 0.25 * lap.tool().radius();
    let too_long = || refused(Stage::Finish, FINISH_TOO_LONG, None);
    let grid = Grid::new(cuts.iter().map(Vec::as_slice), cell).ok_or_else(too_long)?;
    let (fine, mut w) = (tol / 8.0, Worst::default());
    // The swept region: its edge lies on the clearing cuts.
    let near_cut = Bounds { base: tol, places: Vec::new() };
    for l in leave::closed(swept.loops()) {
        leave::scan(&l, &|q| grid.dist(q), &near_cut, fine, MAX_FINISH_READS, &mut w).map_err(fail(FINISH_SWEPT_NOT_CUT))?;
    }
    // The lower bound: each clearing cut keeps the leave from the laps.
    let lap_grid = Grid::new(loops.iter().map(Vec::as_slice), cell).ok_or_else(too_long)?;
    let limit = leave - LEAVE_LOW_MARGIN;
    let room = center.offset(tol).map_err(|_| refused(Stage::Finish, FINISH_GEOMETRY, None))?;
    // No clearing cut leaves the lap area: each point and each piece of a cut, whatever the leave and the margin are.
    for c in cuts {
        if let Some(q) = c.iter().find(|q| !room.contains(**q)) {
            return Err(breach(FINISH_UNCLEARED, (*q, Some(0.0), limit.max(0.0))));
        }
        if c.len() > 1 && !inside(&room, c)? {
            return Err(breach(FINISH_UNCLEARED, (c[0], Some(0.0), limit.max(0.0))));
        }
    }
    let (kept, kept_at) = leave::lower(cuts, &lap_grid, limit).map_err(|(at, d)| breach(FINISH_UNCLEARED, (at, Some(d), limit.max(0.0))))?;
    // The upper bound on each whole loop.
    let mut w = Worst { reads: w.reads, ..Worst::default() };
    let rest = |q: Point2| leave::rest(&grid, swept, bounds.base, q);
    for l in &loops {
        leave::scan(l, &rest, &bounds, fine, MAX_FINISH_READS, &mut w).map_err(fail(FINISH_UNCLEARED))?;
    }
    let mut from =
        cuts.iter().rev().find_map(|c| c.last().copied()).or_else(|| loops.first().and_then(|l| l.first().copied())).unwrap_or(Point2::new(0.0, 0.0));
    let order = walls.iter().filter(|l| l.is_ccw()).chain(walls.iter().filter(|l| !l.is_ccw()));
    let (mut laps, reach) = (Vec::new(), lap.tool().radius());
    for l in order {
        let lp: &[Point2] = &if input.conventional { l.points().iter().rev().copied().collect() } else { l.points().to_vec() };
        let perimeter: f64 = (0..lp.len()).map(|i| (lp[(i + 1) % lp.len()].x - lp[i].x).hypot(lp[(i + 1) % lp.len()].y - lp[i].y)).sum();
        if input.overlap >= perimeter {
            return Err(refused(Stage::Finish, FINISH_OVERLAP_LONG, lp.first().copied()));
        }
        let fit = one_lap(lp, from, input, &room, &rest, &bounds, fine, &mut w)?;
        let no_lead = if matches!(input.lead_in.kind, LeadKind::Line | LeadKind::Along) { FINISH_NO_LINE_LEAD } else { FINISH_NO_LEAD };
        let lap = fit.ok_or_else(|| refused(Stage::Finish, no_lead, lap::starts(lp, from, 2.0 * tol).first().map(|&i| lp[i])))?;
        from = lap.lead_out.last().map_or(from, |q| q.0);
        laps.push(FinishLap { island: !l.is_ccw(), plunge: lap.lead_in.first().copied().filter(|q| swept.contains(*q) && grid.dist(*q) <= reach), ..lap });
    }
    let reading = FinishReading { rest: w.out, rest_at: w.out_at, rest_in_places: w.place, kept, kept_at, reads: w.reads };
    Ok(Verdict::done(Finish { laps, reading }))
}

/// The first start on the loop `lp`, nearest to `from`, where both leads
/// stay in `room` and meet at most the bound; none when no start fits.
#[allow(clippy::too_many_arguments)]
fn one_lap(
    lp: &[Point2],
    from: Point2,
    input: &FinishInput,
    room: &Region,
    rest: &dyn Fn(Point2) -> f64,
    bounds: &Bounds<'_>,
    fine: f64,
    w: &mut Worst,
) -> Result<Option<FinishLap>, FinishRefusal> {
    let (li, lo) = (input.lead_in, input.lead_out);
    for i in lap::starts(lp, from, 2.0 * input.tol) {
        let Some(walk) = lap::walk(lp, i, input.overlap) else { continue };
        let lead_in = lead::lead_in(li.kind, li.radius, li.sweep * input.hand(), walk.start, walk.t_start);
        let end = walk.pts.last().copied().unwrap_or(walk.start);
        let lead_out = lead::lead_out(lo.kind, lo.radius, lo.sweep * input.hand(), lo.lift, end, walk.t_end);
        let out_xy: Vec<Point2> = lead_out.iter().map(|q| q.0).collect();
        if !inside(room, &lead_in)? || !inside(room, &out_xy)? {
            continue;
        }
        let mut try_w = *w;
        let ok = |pts: &[Point2], tw: &mut Worst| leave::scan(pts, rest, bounds, fine, MAX_FINISH_READS, tw);
        match ok(&lead_in, &mut try_w).and_then(|()| ok(&out_xy, &mut try_w)) {
            Ok(()) => {
                *w = try_w;
                return Ok(Some(FinishLap { island: false, lead_in, lap: walk.pts, lead_out, plunge: None }));
            }
            Err(Fail::TooLong) => return Err(refused(Stage::Finish, FINISH_TOO_LONG, None)),
            Err(Fail::Breach(_)) => w.reads = try_w.reads,
        }
    }
    Ok(None)
}

/// True when the polyline stays in `room` (no piece outside longer than the kernel tolerance).
fn inside(room: &Region, pts: &[Point2]) -> Result<bool, FinishRefusal> {
    if let [q] = pts {
        return Ok(room.contains(*q));
    }
    let out = room.clip_polyline(pts, false).map_err(|_| refused(Stage::Finish, FINISH_GEOMETRY, None))?;
    Ok(out.iter().all(|s| s.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum::<f64>() <= KERNEL_TOL))
}
