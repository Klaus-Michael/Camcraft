//! Implements the turning-point blends of the finish lap (#8184, a stage after the finish stage 7; `docs/decisions/8184-v2-contour-blends.md`): each turn of a lap sharper than the blend radius rides an arc of that radius, the boundary of the morphological opening of the cutter-centre area (Serra, Image Analysis and Mathematical Morphology, 1982); corner rounding by a tangent arc as in machine-tool handbooks (Smid, CNC Programming Handbook, 2003).
//!
//! - The blended lap runs on a loop of the opening of the cutter-centre
//!   area at leave 0 by the radius: inside the area within the plan
//!   tolerance and the flattening of its rounds (`ARC_TOL`), so it cuts the
//!   wall by no more than that, as the sharp lap does ([`BLEND_CUTS_WALL`]
//!   is the check of that law; a defensive check, as the opening lies in
//!   the area by construction).
//! - No lap runs on the stock outline (#7775): the opening reads the part
//!   walls alone, each stock edge moved out of reach of any blend, and a
//!   piece that touches no wall is no turn.
//! - Each piece that the opening cuts off deeper than the tolerance is one
//!   turn: it meets the lap in one run that turns one way (toward the air)
//!   by less than a half turn. A narrow passage, a spur, a reversal or a
//!   lost loop is [`BLEND_NO_FIT`]. A shallower piece (a turn that the
//!   blend moves by less than the tolerance) is no turn.
//! - Each lap keeps its start and its end, where the proved leads of the
//!   finish stage meet it: both must lie on the blended loop
//!   ([`BLEND_AT_SEAM`]). The blended lap walks its loop the way the sharp
//!   lap runs (a conventional lap runs against it, #7775), round to the
//!   start, and on to the end of the overlap.
//! - Each point of a blended lap has its tool disc inside the material that
//!   the clearing (its cuts and its swept region) and the sharp lap clear
//!   ([`BLEND_UNCLEARED`]).

use super::{FINISH_GEOMETRY, FINISH_NOT_PLANAR, Finish, FinishLap, FinishRefusal, inside, refused};
use crate::region::{KernelRegion, PlanarRegion};
use crate::verdict::{Stage, Verdict};
use crate::{KERNEL_TOL, Loop, Point2, Region, finite, seg_dist, to_loops};
use camcraft_geometry::geo2d::ARC_TOL;

/// Refusal reason: the opening by the radius cuts off more than one turn (#8184).
pub const BLEND_NO_FIT: &str =
    "a turning-point blend of the radius asked does not fit on the finish lap: the opening by that radius cuts off a narrow passage, a spur, a reversal or a whole loop, not one turn";
/// Refusal reason: a blend moves the start or the end of a lap (#8184).
pub const BLEND_AT_SEAM: &str = "a turning-point blend reaches the start or the end of the finish lap, where its leads meet it";
/// Refusal reason: a blend leaves the cleared material (#8184).
pub const BLEND_UNCLEARED: &str = "a turning-point blend leaves the material that the clearing and the finish lap cleared";
/// Refusal reason: a blend leaves the cutter-centre area (#8184).
pub const BLEND_CUTS_WALL: &str = "a turning-point blend leaves the cutter-centre area: it would cut the wall";
/// Refusal reason: a blend radius that is not valid.
pub const BAD_BLEND_INPUT: &str = "the blend needs a finite radius of at least the tolerance and at most the tool radius, and a positive tolerance";

/// How far (mm) the start of a lap may stand from the blended loop (the end
/// of an overlap may stand `ARC_TOL` off it, on a round of the area).
const SNAP: f64 = 1e-4;
/// How near (mm) to the sharp lap a point of a blend is on it: the lattice
/// of the geometry, ten times.
const ON_SHARP: f64 = 10.0 * KERNEL_TOL;
/// How far (mm) a point of a cut-off piece may stand from the lap, or from
/// the blended loop, and be on it: the lattice of the geometry.
const ON_LAP: f64 = KERNEL_TOL;
/// The turn (rad) under which a joint is straight: the noise of the opening.
const TURN_NOISE: f64 = 1e-3;
/// How far (mm) a chord of a blend arc may sit from its circle: a tenth of
/// the fit tolerance, so that the fit takes each blend as arcs.
const FLAT: f64 = 0.0005;

/// The readings of the blends: the turns blended and the largest corner
/// rest that a blend leaves (how far it pulls off the corner), with its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendReading {
    pub turns: usize,
    pub rest: f64,
    pub rest_at: Option<Point2>,
}

fn geo<E>(_: E) -> FinishRefusal {
    refused(Stage::Finish, FINISH_GEOMETRY, None)
}

/// The blended laps, the reading, and the joints of each lap: the indices
/// of its points where a blend meets the sharp lap.
pub type Blended = (Finish, BlendReading, Vec<Vec<usize>>);

/// The blend stage: pure in its inputs. `lap` is the cutter-centre area at
/// leave 0 that the finish laps ran on, `fin` the finish, `swept` and
/// `cuts` the clearing as the finish read it, `rho` the blend radius and
/// `tol` the plan tolerance. With the blended finish and the readings come
/// the joints of each lap: the indices of its points where a blend leaves
/// the sharp lap and comes back to it.
pub fn blend(lap: &KernelRegion, fin: Finish, (swept, cuts): (&Region, &[Vec<Point2>]), rho: f64, tol: f64) -> Result<Verdict<Blended>, FinishRefusal> {
    let p = lap.planar().ok_or_else(|| refused(Stage::Finish, FINISH_NOT_PLANAR, None))?;
    let (area, r) = (p.center(), lap.tool().radius());
    if !(finite(&[rho, tol]) && tol > 0.0 && rho >= tol && rho <= r + KERNEL_TOL) {
        return Err(refused(Stage::Recipe, BAD_BLEND_INPUT, None));
    }
    let (walls, opened) = wall_area(p, r)?;
    let open = opened.offset(-rho).and_then(|e| e.offset_fine(rho, FLAT)).map_err(geo)?;
    let (reading, pieces) = turns(&opened, &open, &walls, tol)?;
    if open.loops().len() != opened.loops().len() {
        return Err(refused(Stage::Finish, BLEND_NO_FIT, reading.rest_at));
    }
    // The slack of each check: the tolerance and the flattening of a round
    // of the area (ARC_TOL), which the fine arcs of a blend may cross.
    let slack = tol + ARC_TOL;
    let room = area.offset(slack).map_err(geo)?;
    let mut paths: Vec<Vec<Point2>> = cuts.to_vec();
    paths.extend(fin.laps.iter().map(|l| l.lap.clone()));
    // The material that the clearing and the sharp laps clear, and the
    // tool centres whose disc it holds.
    let material = Region::sweep(&paths, r).and_then(|u| u.union(&swept.offset(r)?)).map_err(geo)?;
    let cleared = material.offset(-r).and_then(|c| c.offset(slack)).map_err(geo)?;
    let mut used = vec![false; open.loops().len()];
    let (mut laps, mut joints) = (Vec::with_capacity(fin.laps.len()), Vec::with_capacity(fin.laps.len()));
    for l in fin.laps {
        let (pts, at) = splice(&walk_on(open.loops(), &mut used, &l)?, l.lap(), &pieces, slack)?;
        if !inside(&room, &pts)? {
            return Err(refused(Stage::Finish, BLEND_CUTS_WALL, pts.iter().copied().find(|q| !room.contains(*q))));
        }
        if !inside(&cleared, &pts)? {
            return Err(refused(Stage::Finish, BLEND_UNCLEARED, pts.iter().copied().find(|q| !cleared.contains(*q))));
        }
        laps.push(FinishLap { lap: pts, ..l });
        joints.push(at);
    }
    Ok(Verdict::done((Finish { laps, reading: fin.reading }, reading, joints)))
}

/// The wall loops of the area, and the area that the opening reads: the
/// area itself, or with a stock edge (#7775) the wall loops in a box that
/// stands `4 r + 1` off the area, beyond the reach of a blend (at most `r`).
fn wall_area(p: &PlanarRegion, r: f64) -> Result<(Vec<Loop>, Region), FinishRefusal> {
    let area = p.center();
    let walls: Vec<Loop> = area.loops().iter().filter(|l| !p.stock_edge().contains(l)).cloned().collect();
    if p.stock_edge().is_empty() {
        return Ok((walls, area.clone()));
    }
    let ((lo, hi), far) = (area.bounds().ok_or_else(|| geo(()))?, 4.0 * r + 1.0);
    let corners = [(lo.x - far, lo.y - far), (hi.x + far, lo.y - far), (hi.x + far, hi.y + far), (lo.x - far, hi.y + far)];
    let mut loops = vec![Loop::new(corners.iter().map(|&(x, y)| Point2::new(x, y)).collect()).map_err(geo)?];
    loops.extend(walls.iter().cloned());
    Ok((walls, Region::new(loops).map_err(geo)?))
}

/// The readings of the pieces that the opening cuts off, and the pieces that
/// are turns: each piece deeper than `tol` that touches a wall must be one
/// turn, else [`BLEND_NO_FIT`] at its deepest point.
fn turns(area: &Region, open: &Region, walls: &[Loop], tol: f64) -> Result<(BlendReading, Vec<Loop>), FinishRefusal> {
    let cut = area.difference(open).map_err(geo)?;
    let mut rd = BlendReading { turns: 0, rest: 0.0, rest_at: None };
    let on_wall = |l: &&Loop| l.points().iter().any(|q| to_loops(*q, walls) <= ON_LAP);
    let mut pieces = Vec::new();
    for l in cut.loops().iter().filter(|l| l.is_ccw()).filter(on_wall) {
        let deepest = l.points().iter().map(|q| (*q, to_loops(*q, open.loops()))).max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((at, depth)) = deepest.filter(|d| d.1 > tol) else { continue };
        if !one_turn(l.points(), area, open) {
            return Err(refused(Stage::Finish, BLEND_NO_FIT, Some(at)));
        }
        rd.turns += 1;
        pieces.push(l.clone());
        if depth > rd.rest {
            (rd.rest, rd.rest_at) = (depth, Some(at));
        }
    }
    Ok((rd, pieces))
}

/// True when the points of the piece `pts` that lie on the lap and off the
/// blended loop form one run that turns left (toward the air) at each
/// joint, by less than a half turn, from the point before it to the point
/// after it (where the blend leaves the lap and comes back to it).
fn one_turn(pts: &[Point2], area: &Region, open: &Region) -> bool {
    let n = pts.len();
    let on: Vec<bool> = pts.iter().map(|q| to_loops(*q, area.loops()) <= ON_LAP && to_loops(*q, open.loops()) > ON_LAP).collect();
    let starts: Vec<usize> = (0..n).filter(|&i| on[i] && !on[(i + n - 1) % n]).collect();
    let [start] = starts[..] else { return false };
    let len = (0..n).take_while(|&k| on[(start + k) % n]).count();
    let mut run: Vec<Point2> = (0..len + 2).map(|k| pts[(start + n - 1 + k) % n]).collect();
    run.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y) <= 10.0 * KERNEL_TOL);
    let mut total = 0.0;
    for w in run.windows(3) {
        let (u, v) = ((w[1].x - w[0].x, w[1].y - w[0].y), (w[2].x - w[1].x, w[2].y - w[1].y));
        let turn = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1);
        if turn < -TURN_NOISE {
            return false;
        }
        total += turn;
    }
    total < std::f64::consts::PI - TURN_NOISE
}

/// The blended lap of `l`: from its start along the one loop of `open` that
/// holds it, the way the lap runs, around, back to the start and on along
/// the loop to the end of `l` (the end of its overlap). Each loop takes one
/// lap.
fn walk_on(open: &[Loop], used: &mut [bool], l: &FinishLap) -> Result<Vec<Point2>, FinishRefusal> {
    let sharp = l.lap();
    let (Some(&s), Some(&e)) = (sharp.first(), sharp.last()) else { return Err(refused(Stage::Finish, BLEND_AT_SEAM, None)) };
    let t0 = sharp.get(1).map_or((0.0, 0.0), |q| (q.x - s.x, q.y - s.y));
    // The loop and its edge that hold the start, the loop walked the way of
    // the lap: a conventional lap runs against its loop (#7775).
    let found = open.iter().enumerate().filter(|(_, m)| m.is_ccw() == !l.island()).find_map(|(k, m)| {
        let fwd = m.points().to_vec();
        let back: Vec<Point2> = fwd.iter().rev().copied().collect();
        [fwd, back].into_iter().find_map(|lp| {
            let n = lp.len();
            let i = (0..n).find(|&i| {
                let (a, b) = (lp[i], lp[(i + 1) % n]);
                (b.x - a.x) * t0.0 + (b.y - a.y) * t0.1 > 0.0 && seg_dist(s, a, b) <= SNAP
            })?;
            Some((k, i, lp))
        })
    });
    let Some((k, i, lp)) = found else { return Err(refused(Stage::Finish, BLEND_AT_SEAM, Some(s))) };
    if std::mem::replace(&mut used[k], true) {
        return Err(refused(Stage::Finish, BLEND_NO_FIT, Some(s)));
    }
    let n = lp.len();
    let mut pts = Vec::with_capacity(2 * n + 4);
    pts.push(s);
    pts.extend((1..=n).map(|j| lp[(i + j) % n]));
    pts.push(s);
    // The overlap of the sharp lap runs on past the start to its end: the
    // last point within the kernel tolerance of the start is that return.
    // The blended lap runs on along its loop to the same end, which must lie
    // on the loop, the first time the walk meets it (the finish refuses an
    // overlap as long as the loop): a blend never moves it. On a round of
    // the area (an outside corner of the part) the loop and the sharp lap
    // are two flattenings of one arc, each within `ARC_TOL` of it, so the
    // end may stand that far off the loop and still be on it there: the lap
    // still ends at `e` itself, and the checks of the area and of the
    // cleared material read it after.
    let back = (1..sharp.len()).rev().find(|&j| (sharp[j].x - s.x).hypot(sharp[j].y - s.y) <= KERNEL_TOL).unwrap_or(sharp.len() - 1);
    let over: f64 = sharp[back..].windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    let end = if over <= KERNEL_TOL {
        (e.x - s.x).hypot(e.y - s.y) <= SNAP
    } else {
        let mut at = s;
        (1..=n + 1).any(|j| {
            let next = if j > n { s } else { lp[(i + j) % n] };
            let hit = seg_dist(e, at, next) <= ARC_TOL;
            pts.push(if hit { e } else { next });
            at = next;
            hit
        })
    };
    if !end {
        return Err(refused(Stage::Finish, BLEND_AT_SEAM, Some(e)));
    }
    if let Some(q) = pts.last_mut() {
        *q = e;
    }
    pts.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y) <= KERNEL_TOL);
    Ok(pts)
}

/// The blended lap: the sharp lap `sharp`, each turn replaced by its blend.
/// A point of the `walk` on a turn of `pieces` is on a blend. Each other
/// point is within `near` of the sharp lap (the opening is the area there,
/// its rounds flattened afresh), and there the blended lap is the sharp lap
/// itself, vertex for vertex: off the turns it is never nearer to the wall.
/// With the lap come its joints, where a blend leaves the sharp lap or comes
/// back to it.
fn splice(walk: &[Point2], sharp: &[Point2], pieces: &[Loop], near: f64) -> Result<(Vec<Point2>, Vec<usize>), FinishRefusal> {
    let foot = |q: Point2, a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        Point2::new(a.x + t * dx, a.y + t * dy)
    };
    let (Some(&first), Some(&last)) = (sharp.first(), sharp.last()) else { return Err(refused(Stage::Finish, BLEND_AT_SEAM, None)) };
    // Each point with whether it is a joint.
    let mut out: Vec<(Point2, bool)> = Vec::with_capacity(sharp.len() + walk.len());
    out.push((first, false));
    // The segment of the sharp lap and the point on it where the walk last was.
    let (mut k, mut at, mut on_blend) = (0, first, false);
    for &q in walk {
        // A point of a turn that lies on the sharp lap (where its blend
        // meets the lap, within the lattice) is a point of the sharp lap: a
        // fit across it would take the lap there as an arc of a huge radius
        // that bows past the sharp lap.
        let off_sharp = || (k..sharp.len().saturating_sub(1)).all(|j| seg_dist(q, sharp[j], sharp[j + 1]) > ON_SHARP);
        if to_loops(q, pieces) <= SNAP && off_sharp() {
            if !on_blend {
                out.push((at, true));
            }
            out.push((q, false));
            on_blend = true;
            continue;
        }
        let j = (k..sharp.len().saturating_sub(1)).find(|&j| seg_dist(q, sharp[j], sharp[j + 1]) <= near).ok_or_else(|| refused(Stage::Finish, FINISH_GEOMETRY, Some(q)))?;
        let f = foot(q, sharp[j], sharp[j + 1]);
        if on_blend {
            out.push((f, true));
        } else {
            out.extend(sharp[k + 1..=j].iter().map(|v| (*v, false)));
        }
        (k, at, on_blend) = (j, f, false);
    }
    out.push((last, false));
    let (mut pts, mut joints): (Vec<Point2>, Vec<usize>) = (Vec::with_capacity(out.len()), Vec::new());
    for (q, joint) in out {
        if !pts.last().is_some_and(|p: &Point2| (p.x - q.x).hypot(p.y - q.y) <= KERNEL_TOL) {
            pts.push(q);
        }
        if joint && joints.last() != Some(&(pts.len() - 1)) {
            joints.push(pts.len() - 1);
        }
    }
    Ok((pts, joints))
}

#[cfg(test)]
mod tests {
    //! #8184: the one-turn law on cut-off pieces drawn by hand.
    use super::*;

    fn region(xy: &[(f64, f64)]) -> Region {
        Region::new(vec![Loop::new(xy.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
    }

    fn piece(xy: &[(f64, f64)]) -> Vec<Point2> {
        xy.iter().map(|&(x, y)| Point2::new(x, y)).collect()
    }

    #[test]
    fn a_corner_piece_is_one_turn_and_a_half_turn_end_is_none() {
        let square = region(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
        let cut = region(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (8.0, 10.0), (0.0, 10.0)]);
        assert!(one_turn(&piece(&[(10.0, 8.0), (10.0, 10.0), (8.0, 10.0)]), &square, &cut), "a corner turns a quarter");
        // The end of a bar that the opening cuts off: two quarter turns, a half turn.
        let bar = region(&[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)]);
        let short = region(&[(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)]);
        assert!(!one_turn(&piece(&[(6.0, 0.0), (10.0, 0.0), (10.0, 4.0), (6.0, 4.0)]), &bar, &short), "a half turn is no turn");
        // A run that turns right (toward the part) is no turn.
        let notch = region(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (6.0, 10.0), (5.0, 9.0), (4.0, 10.0), (0.0, 10.0)]);
        let flat = region(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)]);
        assert!(!one_turn(&piece(&[(10.0, 8.0), (10.0, 10.0), (6.0, 10.0), (5.0, 9.0), (4.0, 10.0), (0.0, 10.0), (0.0, 8.0)]), &notch, &flat), "a right turn");
    }
}
