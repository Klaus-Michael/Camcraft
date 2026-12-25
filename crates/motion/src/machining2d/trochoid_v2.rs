//! Trochoidal Slot on the path kernel (#4897): for each level a helix and an
//! opening at one end of the slot, the edge-walking strokes of the kernel
//! along the slot, each return lifted as the user set it, and one finish lap
//! on the walls. The moves are the judge: the largest contact angle is read
//! off a stock, and the floor and the walls are read off the area that the
//! moves sweep. What does not hold is refused by name; the old planner is
//! never called. Provenance: our own design record
//! `docs/decisions/4897-v2-trochoidal-slot.md`; measured engagement after
//! Otkur & Lazoglu (2007), as in `trochoid_slot`.

use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::hairpin::MoveKind as StrokeMove;
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::recipe_trochoidal::{TrochoidalPlan, TrochoidalRecipe, trochoidal_recipe};
use camcraft_pathkernel::{Bounds, PlannerEngine, Selection, ToolShape, Verdict, WorkPlane};

use super::face::GenError;
use super::levels::cut_levels_under;
use super::trochoid_air::lifted_cut;
use super::trochoid_slot::{TrochoidParams, TrochoidReturn};
use super::trochoid_v2_check::{self as check, Slot};
use super::v2_shared::{exit_at, flat, named, refused};
use crate::cl::{MoveKind, PathBuilder, Toolpath, lattice};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};

/// The text that leads each refusal that names a feature.
pub const V2_TROCHOIDAL_SLOT: &str = "V2 trochoidal slot";
/// The tolerance (mm) of the kernel's plan and of the opening's chords.
const PLAN_TOLERANCE: f64 = 0.001;
/// The plans of one job at smaller steps, and the factor of each step.
const STEP_TRIES: usize = 8;
const STEP_SHRINK: f64 = 0.8;
/// The most strokes of one level: the work bound of one plan.
const MAX_STROKES: f64 = 400.0;
/// The chords of each half circle of the slot that the kernel reads.
const END_CHORDS: usize = 64;
/// The helix radius: this share of the half-band, at most [`HELIX_PER_R`]
/// of the tool radius, so that the helix leaves no post at its centre.
const HELIX_PER_BAND: f64 = 0.97;
const HELIX_PER_R: f64 = 0.98;
/// The opening ends this far past the half-band (a share of it).
const OPENING_PER_BAND: f64 = 1.05;
/// The radius of the arcs into and out of the finish lap, by the half-band.
const LEAD_PER_BAND: f64 = 0.8;
/// The height (mm) above the material where the helix starts.
const HELIX_AIR: f64 = 0.5;

pub(super) fn refuse(what: &str) -> GenError {
    refused(V2_TROCHOIDAL_SLOT, what)
}

pub(super) fn geometry<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    named(V2_TROCHOIDAL_SLOT, r)
}

/// Refuses each setting that V2 does not honour. Each field is named, so a
/// new field does not compile until its author decides.
fn supported(p: &TrochoidParams) -> Result<(), GenError> {
    let TrochoidParams {
        tool_diameter: _,
        width: _,
        loop_width,
        step: _,
        max_engagement: _,
        ret: _,
        // Not read: the strokes round each turn by their own rule. A note of
        // the path says so.
        smoothing: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        return_feed: _,
        plunge_feed: _,
        climb,
        stock_top: _,
    } = p;
    if !*climb {
        return Err(refuse("does not plan conventional milling yet"));
    }
    if loop_width.is_some() {
        return Err(refuse("cuts the slot to its walls: set Loop width to Auto"));
    }
    Ok(())
}

/// True when V2 refuses no setting of `p` by itself. The tool, the slot and
/// the heights do not count.
#[must_use]
pub fn trochoid_v2_settings(p: &TrochoidParams) -> bool {
    supported(p).is_ok()
}

/// The points of the open polyline `p` that keep it within `tol` (Douglas
/// and Peucker 1973), in blocks so that the work stays linear.
fn thinned(p: &[Point2], tol: f64) -> Vec<Point2> {
    const BLOCK: usize = 200;
    let last = p.len().saturating_sub(1);
    let mut keep: Vec<bool> = (0..p.len()).map(|i| i == last || i % BLOCK == 0).collect();
    let mut todo: Vec<(usize, usize)> = (0..last).step_by(BLOCK).map(|i| (i, (i + BLOCK).min(last))).collect();
    while let Some((a, b)) = todo.pop() {
        let far = (a + 1..b).map(|k| (k, check::seg_dist(p[k], p[a], p[b]))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, d)) = far
            && d > tol
        {
            keep[k] = true;
            todo.extend([(a, k), (k, b)]);
        }
    }
    p.iter().zip(keep).filter_map(|(q, k)| k.then_some(*q)).collect()
}

/// The kernel's plan of one level. The kernel calls it incomplete, because
/// it links no strokes and proves no floor: this module does the two.
fn strokes_of(slot: &Slot, p: &TrochoidParams, z: f64, top: f64, step: f64) -> Result<(TrochoidalPlan, Plan, WorkPlane), GenError> {
    let r = slot.r;
    if (slot.len + 2.0 * slot.h) / step > MAX_STROKES {
        return Err(refuse(&format!("is refused: a {step:.3} mm step needs more than {MAX_STROKES} strokes a level; raise the forward step")));
    }
    let outline = slot.wall(END_CHORDS)?.loops().first().map(|l| l.points().to_vec()).unwrap_or_default();
    let selection = geometry(Selection::face(outline, vec![]))?;
    let bounds = geometry(Bounds::new(None, Region::empty(), top, p.bottom_z))?;
    let tool = geometry(ToolShape::disc(r, 0.0, false, top - p.bottom_z + r))?;
    let helix = (HELIX_PER_BAND * slot.h).min(HELIX_PER_R * r);
    let material = geometry(MaterialChoice::new(crate::links::Links::PLANAR.ramp_angle, Some(helix)))?;
    let choice = geometry(geometry(EntryChoice::new(EntryKind::Helix, 0.0, vec![]))?.with_material(material).with_pick(slot.a))?;
    let heights = geometry(Heights::new(top - z, HELIX_AIR.min(p.clearance_z - top), p.clearance_z - z))?;
    let plane = geometry(WorkPlane::setup_xy(z))?;
    let recipe = TrochoidalRecipe {
        engine: PlannerEngine::New,
        selection: &selection,
        bounds: &bounds,
        plane,
        tool,
        leave: 0.0,
        step,
        cap: Some(OPENING_PER_BAND * slot.h),
        start: 0.0,
        corner_round: 0.0,
        tol: PLAN_TOLERANCE,
        entry: &choice,
        entry_stage: geometry(EntryStage::new(heights, geometry(ArcChoice::new(r, 90.0))?, FIT_TOL))?,
    };
    let plan = match trochoidal_recipe(&recipe) {
        Ok(Verdict::Done { out, .. } | Verdict::Incomplete { out, .. }) => out,
        Ok(Verdict::Refused(e)) => return Err(refuse(&format!("is refused: at Z{z:.3}, {e}"))),
        Err(e) => return Err(refuse(&format!("is refused: at Z{z:.3}, {}", e.text()))),
    };
    let opening = flat(V2_TROCHOIDAL_SLOT, &thinned(plan.opening.pts(), PLAN_TOLERANCE))?;
    let cut = geometry(Cut::new(geometry(Curve::new(opening, None, false, 0, Family::Ring))?, None))?;
    let steps = vec![Step::Entry(plan.entry.clone()), Step::Cut(cut), Step::Exit(exit_at(V2_TROCHOIDAL_SLOT, heights)?)];
    Ok((plan, geometry(Plan::new(steps))?, plane))
}

/// The pen of the strokes and the lap at one level.
struct Level<'a> {
    b: PathBuilder,
    p: &'a TrochoidParams,
    z: f64,
    /// The plane of each rapid between two places of this level.
    hop: f64,
}

impl Level<'_> {
    fn at(&self, q: Point2, z: f64) -> Point3 {
        Point3::new(lattice(q.x), lattice(q.y), lattice(z))
    }

    fn feed(&mut self, q: Point2) {
        self.b.push(MoveKind::Feed, self.at(q, self.z), Some(self.p.feed));
    }

    fn arc(&mut self, to: Point2, center: Point2, ccw: bool, z: f64, feed: f64) {
        self.b.push_arc(MoveKind::Feed, self.at(to, z), Some(feed), center, ccw);
    }

    /// Up, over `to` and down to the floor, in rapids but for the last part.
    fn over(&mut self, to: Point2) {
        let near = (self.z + crate::approach::DEFAULT_PLUNGE_HEIGHT).min(self.hop);
        let from = self.b.at();
        self.b.push(MoveKind::Rapid, Point3::new(from.x, from.y, self.hop), None);
        self.b.push(MoveKind::Rapid, self.at(to, self.hop), None);
        self.b.push(MoveKind::Rapid, self.at(to, near), None);
        self.b.push(MoveKind::Feed, self.at(to, self.z), Some(self.p.plunge_feed));
    }

    /// The strokes in cut order. Each one starts where the one before it
    /// ends; its return is lifted by the user's return setting.
    fn strokes(&mut self, plan: &TrochoidalPlan) -> Result<(), GenError> {
        for (k, s) in plan.strokes.strokes().iter().enumerate() {
            let Some(first) = s.moves().first().map(|m| m.arc().point(0.0)) else {
                return Err(refuse("is refused: a stroke has no move"));
            };
            let here = self.b.at();
            if k > 0 && (first.x - here.x).hypot(first.y - here.y) > 2.0 * PLAN_TOLERANCE {
                return Err(refuse("is refused: the strokes are not one chain along the slot; take a smaller forward step"));
            }
            self.feed(first);
            let mut lifted = false;
            for m in s.moves() {
                let (arc, back) = (m.arc(), m.kind() == StrokeMove::Return);
                let (to, ccw) = (arc.point(1.0), arc.sweep() > 0.0);
                match self.p.ret {
                    TrochoidReturn::Microlift { height } if back => {
                        let up = self.z + height;
                        if !lifted {
                            let e = self.b.at();
                            self.b.push(MoveKind::Feed, Point3::new(e.x, e.y, lattice(up)), Some(self.p.return_feed));
                            lifted = true;
                        }
                        self.arc(to, arc.centre(), ccw, up, self.p.return_feed);
                    }
                    // The hop goes to the end of the return in one move.
                    TrochoidReturn::Retract if back => lifted = true,
                    _ => {
                        if lifted {
                            self.down(arc.point(0.0));
                            lifted = false;
                        }
                        self.arc(to, arc.centre(), ccw, self.z, self.p.feed);
                    }
                }
            }
        }
        Ok(())
    }

    fn down(&mut self, to: Point2) {
        match self.p.ret {
            TrochoidReturn::Microlift { .. } => self.b.push(MoveKind::Feed, self.at(to, self.z), Some(self.p.plunge_feed)),
            TrochoidReturn::Retract => self.over(to),
        }
    }

    /// One climb lap on the walls, from a hop into the cleared slot, with a
    /// quarter circle into the lap and out of it.
    fn lap(&mut self, s: &Slot) {
        let rho = LEAD_PER_BAND * s.h;
        let foot = s.place(0.5 * s.len, -s.h);
        let c = s.place(0.5 * s.len, rho - s.h);
        let f = self.p.feed;
        self.over(s.place(0.5 * s.len - rho, rho - s.h));
        self.arc(foot, c, true, self.z, f);
        self.feed(s.place(s.len, -s.h));
        self.arc(s.place(s.len + s.h, 0.0), s.place(s.len, 0.0), true, self.z, f);
        self.arc(s.place(s.len, s.h), s.place(s.len, 0.0), true, self.z, f);
        self.feed(s.place(0.0, s.h));
        self.arc(s.place(-s.h, 0.0), s.a, true, self.z, f);
        self.arc(s.place(0.0, -s.h), s.a, true, self.z, f);
        self.feed(foot);
        self.arc(s.place(0.5 * s.len + rho, rho - s.h), c, true, self.z, f);
    }
}

/// The path of one level, from the clearance plane back to it, and the
/// count of its strokes. The kernel starts its opening on +X only, so the
/// level is planned along +X from the origin and then moved to its place.
fn level(slot: &Slot, p: &TrochoidParams, z: f64, top: f64, step: f64) -> Result<(Toolpath, usize), GenError> {
    let along_x = Slot { a: Point2::new(0.0, 0.0), u: Point2::new(1.0, 0.0), ..*slot };
    let (path, strokes) = level_along_x(&along_x, p, z, top, step)?;
    let Some(from) = path.start() else {
        return Err(refuse("is refused: a level has no move"));
    };
    let place = |q: Point3| {
        let at = slot.place(q.x, q.y);
        Point3::new(lattice(at.x), lattice(at.y), q.z)
    };
    let mut b = PathBuilder::new(place(from));
    for m in &path.moves {
        match m.arc {
            Some(arc) => b.push_arc(m.kind, place(m.to), m.feed, slot.place(arc.center.x, arc.center.y), arc.ccw),
            None => b.push(m.kind, place(m.to), m.feed),
        }
    }
    Ok((b.finish(), strokes))
}

fn level_along_x(slot: &Slot, p: &TrochoidParams, z: f64, top: f64, step: f64) -> Result<(Toolpath, usize), GenError> {
    let (plan, open, plane) = strokes_of(slot, p, z, top, step)?;
    let feeds = geometry(EmitFeeds::new(p.feed, p.plunge_feed, p.plunge_feed))?;
    let heights = geometry(EmitHeights::new(p.clearance_z, top))?;
    let mut path = geometry(emit_levels(&[LevelPlan { plan: &open, plane }], heights, feeds))?.path;
    // The exit of the opening: the strokes go on from the floor.
    while path.moves.last().is_some_and(|m| m.to.z > z + 1e-9) {
        path.moves.pop();
    }
    let Some(from) = path.end() else {
        return Err(refuse("is refused: the opening has no move"));
    };
    let hop = p.retract_z.filter(|h| *h >= top).unwrap_or(p.clearance_z);
    let mut pen = Level { b: PathBuilder::new(from), p, z, hop };
    pen.strokes(&plan)?;
    pen.lap(slot);
    let end = pen.b.at();
    pen.b.push(MoveKind::Rapid, Point3::new(end.x, end.y, p.clearance_z), None);
    path.moves.extend(pen.b.finish().moves);
    Ok((path, plan.strokes.strokes().len()))
}

/// The V2 path of a Trochoidal Slot along the straight line from `a` to
/// `b`; the cut starts at `a`. The forward step is the user's, made smaller
/// until the measured contact angle is at most the engagement limit.
pub fn trochoid_v2(a: Point2, b: Point2, p: &TrochoidParams) -> Result<Toolpath, GenError> {
    p.validate()?;
    supported(p)?;
    let slot = Slot::new(a, b, p.tool_diameter * 0.5, p.band()?)?;
    let wall = slot.wall(END_CHORDS)?;
    let top = p.stock_top.map_or(p.top_z, |s| s.max(p.top_z));
    if p.clearance_z < top {
        return Err(refuse("is refused: the clearance plane is below the top of the stock"));
    }
    let zs = cut_levels_under(p.top_z, p.stock_top, p.bottom_z, p.stepdown)?;
    let Some(&first) = zs.first() else {
        return Err(GenError::Empty("the slot has no level".into()));
    };
    let judged = |step: f64| -> Result<(f64, usize), GenError> {
        crate::cancel::check_inner()?;
        let (path, strokes) = level(&slot, p, first, top, step)?;
        let deg = check::load(&slot, &wall, &path, (top, first), p.max_engagement)?;
        Ok((deg, strokes))
    };
    let (mut step, mut last, mut found) = (p.step, None, None);
    for _ in 0..STEP_TRIES {
        match judged(step) {
            Ok(v) => {
                found = Some(v);
                break;
            }
            Err(e) => last = Some(e),
        }
        step *= STEP_SHRINK;
    }
    let Some((first_deg, strokes)) = found else {
        return Err(last.unwrap_or_else(|| refuse("is refused: no forward step was tried")));
    };
    let mut path = Toolpath::new(Vec::new());
    for &z in &zs {
        crate::cancel::check_inner()?;
        let (one, _) = level(&slot, p, z, top, step)?;
        check::covers(&slot, &one, z)?;
        // Each level starts and ends at the clearance plane.
        if let (Some(end), Some(start)) = (path.end(), one.start()) {
            let mut b = PathBuilder::new(end);
            b.push(MoveKind::Rapid, start, None);
            path.moves.extend(b.finish().moves);
        }
        path.moves.extend(one.moves);
    }
    // The limit is read once more on the whole path: each level on the stock
    // that the levels above it left. One level is the path that was read.
    let deg = if zs.len() == 1 {
        first_deg
    } else {
        check::load(&slot, &wall, &path, (top, p.bottom_z), p.max_engagement)?
    };
    let mut stock = check::stock(&slot, &wall, top, p.bottom_z)?;
    if let Some(at) = geometry(lifted_cut(&path, &mut stock, slot.r))? {
        return Err(refuse(&format!("is refused: a lifted return at X{:.3} Y{:.3} would cut stock", at.x, at.y)));
    }
    if !path.all_finite() || !path.is_chained() {
        return Err(refuse("is refused: the levels do not make one path"));
    }
    path.notes.push(format!(
        "{V2_TROCHOIDAL_SLOT}: {strokes} strokes a level at a {step:.3} mm step, measured {deg:.1} deg engagement after the helix entry (limit {:.1} deg)",
        p.max_engagement
    ));
    if step < p.step {
        path.notes.push(format!(
            "{V2_TROCHOIDAL_SLOT}: the forward step was cut from {:.3} to {step:.3} mm to hold the engagement limit",
            p.step
        ));
    }
    if p.smoothing > 0.0 {
        path.notes.push(format!(
            "{V2_TROCHOIDAL_SLOT}: the smoothing radius ({:.3} mm) is not used: the strokes round each turn by the forward step",
            p.smoothing
        ));
    }
    Ok(path)
}

#[cfg(test)]
#[path = "trochoid_v2_tests.rs"]
mod tests;
