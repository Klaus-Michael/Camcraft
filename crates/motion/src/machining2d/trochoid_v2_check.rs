//! The proofs of the V2 Trochoidal Slot (#4897), read off its moves: the
//! contact angle on a stock (`crate::quality`), each move inside the walls,
//! and the floor and the walls inside the area that the moves sweep.
//! Provenance: our own; plain geometry of a straight slot with round ends,
//! and the swept area of a disc (`Region::sweep`).

use super::face::GenError;
use super::trochoid_v2::{geometry, refuse};
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::quality::{QualitySpec, measure, stock_for};
use crate::stock_sim::Stock;

/// How far (mm) a move may stand past the walls, and how thick the material
/// may be that the moves leave: the rounding of the arcs and of the chords.
const CUT_TOLERANCE: f64 = 0.005;
/// The chord error (mm) of an arc that is read as chords.
const CHORD: f64 = 0.001;
/// The area (mm2) under a plunge that is rounding and no material.
const PLUNGE_AREA: f64 = 1e-3;
/// How near (mm) a move keeps to the circle of the helix to count as its end.
const ON_CIRCLE: f64 = 0.01;
/// The chords of one piece of the path when its swept area is read.
const PIECE: usize = 40;

/// A straight slot with round ends: `h` is the half-width of the area that
/// the tool centre may use, `u` the direction from `a` to the other end.
pub(super) struct Slot {
    pub a: Point2,
    pub u: Point2,
    pub len: f64,
    pub r: f64,
    pub h: f64,
}

impl Slot {
    pub fn new(a: Point2, b: Point2, r: f64, h: f64) -> Result<Self, GenError> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if !(len.is_finite() && len > 1e-6 && a.x.is_finite() && a.y.is_finite()) {
            return Err(refuse("is refused: the centre line needs two distinct, finite points"));
        }
        Ok(Self { a, u: Point2::new(dx / len, dy / len), len, r, h })
    }

    /// The point `along` the slot from `a` and `side` to its left.
    pub fn place(&self, along: f64, side: f64) -> Point2 {
        Point2::new(self.a.x + along * self.u.x - side * self.u.y, self.a.y + along * self.u.y + side * self.u.x)
    }

    /// The walls, with `n` chords inside each round end.
    pub fn wall(&self, n: usize) -> Result<Region, GenError> {
        let w = self.h + self.r;
        let end = |at: f64, from: f64| {
            (0..=n).map(move |i| {
                let t = from + std::f64::consts::PI * i as f64 / n as f64;
                self.place(at + w * t.cos(), w * t.sin())
            })
        };
        let half = std::f64::consts::FRAC_PI_2;
        let pts = end(self.len, -half).chain(end(0.0, half)).collect();
        geometry(Region::new(vec![geometry(Loop::new(pts))?]))
    }

    /// The distance of `q` from the centre line.
    fn off(&self, q: Point2) -> f64 {
        seg_dist(q, self.a, self.place(self.len, 0.0))
    }
}

/// The distance of `q` from the segment `a` to `b`.
pub(super) fn seg_dist(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The solid slot from `top` to `floor`.
pub(super) fn stock(s: &Slot, wall: &Region, top: f64, floor: f64) -> Result<Stock, GenError> {
    geometry(stock_for(wall, top, floor, 2.0 * s.r, &QualitySpec::new(2.0 * s.r)))
}

/// The largest contact angle (deg) of the cutting moves of `path` between
/// the heights `span` (top, lowest floor), on one stock that each level cuts
/// in turn; above `limit` it is a refusal with its place. The angle is that
/// of the measured load, as in the V2 2D Adaptive.
///
/// The entry has its own rule: the helix, and the flat circle that closes it,
/// cut into solid material, so no limit of the side contact holds there.
/// Each other planar cut is read, also one that runs inside the circle of the
/// helix: `measure` counts that one as entry, so its `max_load` is not enough.
pub(super) fn load(s: &Slot, wall: &Region, path: &Toolpath, span: (f64, f64), limit: f64) -> Result<f64, GenError> {
    let mut solid = stock(s, wall, span.0, span.1)?;
    let q = geometry(measure(path, &mut solid, &QualitySpec::new(2.0 * s.r)))?;
    let mut bore: Option<(Point2, f64)> = None;
    let mut worst = (0.0_f64, s.a);
    for (m, peak) in path.moves.iter().zip(&q.move_max) {
        let planar = (m.to.z - m.from.z).abs() <= 1e-9;
        if let Some(a) = m.arc.filter(|a| a.plane.is_xy() && !planar) {
            bore = Some((a.center, (m.from.x - a.center.x).hypot(m.from.y - a.center.y)));
            continue;
        }
        if let Some((c, rad)) = bore {
            let on = |x: f64, y: f64| ((x - c.x).hypot(y - c.y) - rad).abs() <= ON_CIRCLE;
            // The middle too: a chord across the circle has its two ends on it.
            let round = |(a, b): &(Point3, Point3)| on(a.x, a.y) && on(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)) && on(b.x, b.y);
            if m.kind != MoveKind::Rapid && planar && m.segments3(CHORD).iter().all(round) {
                continue;
            }
            bore = None;
        }
        if planar && m.kind != MoveKind::Rapid && peak.total_cmp(&worst.0).is_gt() {
            worst = (*peak, Point2::new(m.to.x, m.to.y));
        }
    }
    let load = crate::load::load_at_rim(worst.0, q.diameter, q.rim);
    let deg = (1.0 - 2.0 * load).clamp(-1.0, 1.0).acos().to_degrees();
    if q.move_max.len() != path.moves.len() || !deg.is_finite() || deg > limit {
        return Err(refuse(&format!(
            "is refused: the tool is engaged {deg:.1} deg near X{:.3} Y{:.3}, above the limit {limit:.1} deg, at each forward step that was tried",
            worst.1.x, worst.1.y
        )));
    }
    Ok(deg)
}

/// Refuses a level at `z` with a move that cuts past the walls, with a
/// plunge into material that still stands, or that leaves material on the
/// floor or on the walls. Only a feed on the floor cuts: a rapid clears
/// nothing here.
pub(super) fn covers(s: &Slot, path: &Toolpath, z: f64) -> Result<(), GenError> {
    // The walls less the tolerance: what stands there after each move.
    let mut rest = geometry(s.wall(256)?.offset(-CUT_TOLERANCE))?;
    let mut walk: Vec<Point2> = Vec::new();
    let on = |q: f64| (q - z).abs() < 1e-6;
    for m in &path.moves {
        let feed = m.kind != MoveKind::Rapid;
        if feed && on(m.to.z) && !on(m.from.z) && m.arc.is_none() {
            cut(&mut rest, &mut walk, s.r)?;
            let at = Point2::new(m.to.x, m.to.y);
            let disc = geometry(Region::sweep(&[vec![at]], s.r - 2.0 * CUT_TOLERANCE))?;
            if rest.area() - geometry(rest.difference(&disc))?.area() > PLUNGE_AREA {
                return Err(refuse(&format!("is refused: a plunge at X{:.3} Y{:.3} would go into material", at.x, at.y)));
            }
        }
        for (a, b) in m.segments3(CHORD) {
            let (pa, pb) = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
            if s.off(pa).max(s.off(pb)) > s.h + CUT_TOLERANCE {
                return Err(refuse(&format!("is refused: a move at X{:.3} Y{:.3} would cut into a wall", pb.x, pb.y)));
            }
            if !(feed && on(a.z) && on(b.z)) {
                cut(&mut rest, &mut walk, s.r)?;
                continue;
            }
            if walk.is_empty() {
                walk.push(pa);
            }
            walk.push(pb);
            if walk.len() > PIECE {
                cut(&mut rest, &mut walk, s.r)?;
                walk.push(pb);
            }
        }
    }
    cut(&mut rest, &mut walk, s.r)?;
    if let Some(q) = rest.loops().iter().find(|l| l.area() > 0.0).and_then(|l| l.points().first()) {
        return Err(refuse(&format!(
            "is refused: the moves leave {:.4} mm2 of material at Z{z:.3}, near X{:.3} Y{:.3}",
            rest.area(),
            q.x,
            q.y
        )));
    }
    Ok(())
}

/// Takes the area that the tool sweeps along `walk` off `rest`, and empties
/// the walk.
fn cut(rest: &mut Region, walk: &mut Vec<Point2>, r: f64) -> Result<(), GenError> {
    let walk = std::mem::take(walk);
    if walk.len() > 1 && !rest.loops().is_empty() {
        *rest = geometry(rest.difference(&geometry(Region::sweep(&[walk], r))?))?;
    }
    Ok(())
}
