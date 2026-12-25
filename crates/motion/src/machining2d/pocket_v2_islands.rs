//! A V2 2D Pocket with islands (#7791): full circles along the centre line
//! of the pocket. A ring round an island would open its channel at full
//! width; here each circle touches the walls on its two sides and stands at
//! most one stepover further than the one before it, so that no move cuts
//! more than the stepover. Then one lap on the finish allowance and one
//! finish lap on each wall.
//!
//! Provenance: Blum, "A transformation for extracting new descriptors of
//! shape" (1967), as the union of the largest discs in a region; Elber, Cohen
//! and Drake, "MATHSM: medial axis transform toward high speed machining of
//! pockets" (2005); our own design record `docs/decisions/7791-v2-islands.md`.

use std::f64::consts::{FRAC_PI_2, PI};

use super::islands_check as check;
use super::islands_line::{Branch, branches, nearest, radius_at};
use super::{GenError, HELIX_AIR, PocketParams, V2_FINISH_ALLOWANCE, geometry, links, refuse};
use crate::cl::{MoveKind, PathBuilder, Toolpath, lattice};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::arcs::{ARC_FIT_TOL, Seg, fit_arcs};
use crate::machining2d::equal_steps::cut_levels_for;

/// The chord error (mm) of the offsets of the walls.
const OFFSET_TOL: f64 = 0.001;
/// The least radius of the helix, in tool radii.
const HELIX_LEAST: f64 = 0.25;
/// The factor and the count of the steps that are tried.
const STEP_SHRINK: f64 = 0.8;
const STEP_TRIES: usize = 6;
/// The most circles of one level.
const MAX_CIRCLES: usize = 4000;
/// A circle below this radius (mm) is a point.
const POINT: f64 = 1e-3;
/// What the reading of the contact angle may add (deg): the points on the rim
/// and the rounding of the path.
const READING_DEG: f64 = 2.0;

/// The areas of one level: where the tool centre may be on the finish lap,
/// and where it may be while the finish allowance stands.
pub(super) struct Areas {
    pub r: f64,
    pub finish: Region,
    pub room: Region,
}

impl Areas {
    pub fn new(walls: &Region, r: f64) -> Result<Self, GenError> {
        let finish = geometry(walls.offset_fine(-r, OFFSET_TOL))?;
        let room = geometry(walls.offset_fine(-r - V2_FINISH_ALLOWANCE, OFFSET_TOL))?;
        let split = |a: &Region| a.loops().iter().filter(|l| l.area() > 0.0).count() != 1;
        if split(&room) || split(&finish) {
            return Err(refuse("does not plan a pocket with a passage that is too narrow for the tool and the finish allowance"));
        }
        // Beside such an island the channel closes: the tool cuts at full width there.
        if room.loops().len() != walls.loops().len() || finish.loops().len() != walls.loops().len() {
            return Err(refuse("does not plan an island so near to a wall or to another island that the tool and the finish allowance do not pass between them"));
        }
        Ok(Self { r, finish, room })
    }
}

/// The contact angle (deg) of a tool of radius `r` that stands `s` further
/// out than a hole which a circle of radius `d` of its centre cleared.
fn contact(d: f64, s: f64, r: f64) -> f64 {
    let (hole, at) = (d + r, d + s);
    if at <= 0.0 {
        return 0.0;
    }
    ((hole * hole - at * at - r * r) / (2.0 * at * r)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The largest step, at most `step`, from a circle of radius `d` whose
/// contact angle is at most `limit`.
fn step_from(d: f64, step: f64, r: f64, limit: f64) -> f64 {
    if contact(d, step, r) <= limit {
        return step;
    }
    let (mut lo, mut hi) = (0.0, step);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if contact(d, mid, r) <= limit { lo = mid } else { hi = mid }
    }
    lo
}

/// The contact angle (deg) that no cut may pass: that of the stepover on a
/// straight wall, and never less than a quarter turn.
pub(super) fn limit_of(step: f64, r: f64) -> f64 {
    (1.0 - step / r).clamp(-1.0, 1.0).acos().to_degrees().max(90.0)
}

/// A circle of the tool centre that touches the walls.
#[derive(Clone, Copy)]
struct Disc {
    m: Point2,
    d: f64,
}

fn gap(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn on(c: Point2, d: f64, a: f64) -> Point2 {
    Point2::new(c.x + d * a.cos(), c.y + d * a.sin())
}

/// The helix in a disc of radius `d` of the tool centre: the user's, made
/// smaller where it does not fit.
fn helix_radius(p: &PocketParams, d: f64) -> f64 {
    p.helix_radius.min(0.9 * d)
}

/// The pen of one level.
struct Pen<'a> {
    b: PathBuilder,
    p: &'a PocketParams,
    areas: &'a Areas,
    z: f64,
    step: f64,
    limit: f64,
    circles: Vec<Disc>,
}

impl Pen<'_> {
    fn at(&self, q: Point2, z: f64) -> Point3 {
        Point3::new(lattice(q.x), lattice(q.y), lattice(z))
    }

    fn feed(&mut self, q: Point2) {
        let to = self.at(q, self.z);
        if self.b.at() != to {
            self.b.push(MoveKind::Feed, to, Some(self.p.feed));
        }
    }

    fn arc(&mut self, to: Point2, center: Point2) {
        let to = self.at(to, self.z);
        if self.b.at() != to {
            self.b.push_arc(MoveKind::Feed, to, Some(self.p.feed), center, true);
        }
    }

    /// Up to the clearance plane, over `to`, and down to the floor: in a rapid
    /// to the top of the stock, and in a feed under it.
    fn hop(&mut self, to: Point2) {
        let (from, high) = (self.b.at(), self.p.clearance_z);
        self.b.push(MoveKind::Rapid, Point3::new(from.x, from.y, lattice(high)), None);
        self.b.push(MoveKind::Rapid, self.at(to, high), None);
        let near = (self.p.top_z + HELIX_AIR).min(high);
        if near < high {
            self.b.push(MoveKind::Rapid, self.at(to, near), None);
        }
        self.b.push(MoveKind::Feed, self.at(to, self.z), Some(self.p.plunge_feed));
    }

    /// The helix at the widest place, its flat circle, and half circles that
    /// grow to the disc `to`: two centres, so that each turn stands one step
    /// further out than the one before it.
    fn open(&mut self, to: Disc) -> Result<(), GenError> {
        let r = self.areas.r;
        let rho = helix_radius(self.p, to.d);
        if rho < HELIX_LEAST * r {
            return Err(refuse("does not plan a pocket whose widest place has no room for a helix"));
        }
        let start = self.p.top_z + HELIX_AIR.min(self.p.clearance_z - self.p.top_z);
        self.b.push(MoveKind::Rapid, self.at(on(to.m, rho, 0.0), start), None);
        let depth = start - self.z;
        let pitch = 2.0 * PI * rho * self.p.links.ramp_angle.to_radians().tan();
        if !(pitch.is_finite() && pitch > 0.0 && depth / pitch < 1e4) {
            return Err(refuse("needs a ramp angle that brings the helix to the floor"));
        }
        let halves = 2 * (depth / pitch).ceil().max(1.0) as usize;
        for i in 1..=halves {
            let z = start - depth * i as f64 / halves as f64;
            let end = self.at(on(to.m, rho, PI * (i % 2) as f64), z);
            self.b.push_arc(MoveKind::Feed, end, Some(self.p.plunge_feed), to.m, true);
        }
        self.arc(on(to.m, rho, PI), to.m);
        self.arc(on(to.m, rho, 0.0), to.m);
        let s = step_from(rho, self.step, r, self.limit);
        let turns = ((to.d - rho) / s).ceil().max(0.0);
        let e = if turns > 0.0 { 0.5 * (to.d - rho) / turns } else { 0.0 };
        let mut now = rho;
        for _ in 0..turns as usize {
            let side = Point2::new(to.m.x - e, to.m.y);
            self.arc(on(side, now + e, PI), side);
            now += 2.0 * e;
            self.arc(on(to.m, now, 0.0), to.m);
        }
        self.arc(on(to.m, to.d, PI), to.m);
        self.arc(on(to.m, to.d, 0.0), to.m);
        self.circles.push(to);
        Ok(())
    }

    /// From the disc `was` along `line` to its end; each circle is cut where
    /// it stands outside the one before it, and the way back is a straight
    /// line inside that one, which is cleared.
    fn walk(&mut self, was: Disc, line: &[Point2]) -> Result<(), GenError> {
        let mut now = was;
        let mut i = 0;
        while i + 1 < line.len() {
            let most = step_from(now.d, self.step, self.areas.r, self.limit);
            let mut next = None;
            for (k, m) in line.iter().enumerate().skip(i + 1) {
                let d = radius_at(&self.areas.room, *m);
                let out = gap(now.m, *m) + d - now.d;
                if out > most && next.is_some() {
                    break;
                }
                next = Some((k, Disc { m: *m, d }, out));
                if out > most {
                    break;
                }
            }
            let Some((k, disc, out)) = next else { break };
            i = k;
            if out <= POINT {
                continue; // inside the disc that is cleared
            }
            self.circle(now, disc);
            now = disc;
            if self.circles.len() > MAX_CIRCLES {
                return Err(refuse(&format!("is refused: a {:.3} mm step needs more than {MAX_CIRCLES} circles a level; raise the stepover", self.step)));
            }
        }
        Ok(())
    }

    fn circle(&mut self, was: Disc, disc: Disc) {
        self.circles.push(disc);
        if disc.d < POINT {
            self.feed(disc.m);
            return;
        }
        let a = gap(was.m, disc.m);
        let ahead = (disc.m.y - was.m.y).atan2(disc.m.x - was.m.x);
        let half = ((was.d * was.d - a * a - disc.d * disc.d) / (2.0 * a * disc.d)).clamp(-1.0, 1.0).acos();
        self.feed(on(disc.m, disc.d, ahead - half));
        self.arc(on(disc.m, disc.d, ahead), disc.m);
        self.arc(on(disc.m, disc.d, ahead + half), disc.m);
    }

    /// One lap along each wall of the room. It starts where a circle touches
    /// that wall, so the tool goes down in cleared material.
    fn allowance_laps(&mut self) -> Result<(), GenError> {
        for l in self.areas.room.loops() {
            let mut start: Option<(f64, usize, Point2)> = None;
            for c in self.circles.iter().filter(|c| c.d > POINT) {
                let Some((off, k, q)) = nearest(l.points(), c.m) else { continue };
                if (off - c.d).abs() < 10.0 * OFFSET_TOL && start.is_none_or(|s| c.d > s.0) {
                    start = Some((c.d, k, q));
                }
            }
            let Some((_, k, q)) = start else {
                return Err(refuse("is refused: no circle reaches one of the walls"));
            };
            self.hop(q);
            self.lap(l.points(), k, q);
        }
        Ok(())
    }

    /// The closed loop `pts` from `q` on its edge `k` round to `q`.
    fn lap(&mut self, pts: &[Point2], k: usize, q: Point2) {
        let n = pts.len();
        let mut walk = vec![q];
        walk.extend((1..=n).map(|i| pts[(k + i) % n]).filter(|v| gap(*v, q) > 1e-6));
        walk.push(q);
        for s in fit_arcs(&walk, ARC_FIT_TOL * 0.2) {
            match s {
                Seg::Line(to) => to.into_iter().for_each(|v| self.feed(v)),
                Seg::Arc { center, ccw, to } => {
                    let to = self.at(to, self.z);
                    self.b.push_arc(MoveKind::Feed, to, Some(self.p.feed), center, ccw);
                }
            }
        }
    }

    /// One climb lap on each wall, with a quarter circle in and out that
    /// start and end in the cleared room.
    fn finish_laps(&mut self) -> Result<(), GenError> {
        let r = self.areas.r;
        for l in self.areas.finish.loops() {
            let pts = l.points();
            let mut edges: Vec<usize> = (0..pts.len()).collect();
            let edge = |k: usize| (pts[k], pts[(k + 1) % pts.len()]);
            edges.sort_by(|a, b| gap(edge(*b).0, edge(*b).1).total_cmp(&gap(edge(*a).0, edge(*a).1)));
            let lead = [1.0, 0.5, 0.25].iter().find_map(|f| edges.iter().find_map(|&k| self.lead(edge(k), f * r).map(|x| (k, x))));
            let Some((k, [from, foot, centre, to])) = lead else {
                return Err(refuse("is refused: no lead into a finish lap fits in the cleared pocket"));
            };
            self.hop(from);
            self.arc(foot, centre);
            self.lap(pts, k, foot);
            self.arc(to, centre);
        }
        Ok(())
    }

    /// The lead of radius `rho` at the middle of `edge`: its start, the point
    /// on the wall, its centre and its end; none where it leaves the room.
    fn lead(&self, edge: (Point2, Point2), rho: f64) -> Option<[Point2; 4]> {
        let (a, b) = edge;
        let len = gap(a, b);
        if len < 1e-6 {
            return None;
        }
        let u = (b.y - a.y).atan2(b.x - a.x);
        let foot = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        let centre = on(foot, rho, u + FRAC_PI_2);
        let fits = (0..=16).all(|i| {
            let q = on(centre, rho, u - PI + PI * f64::from(i) / 16.0);
            i == 8 || self.areas.finish.contains(q)
        });
        let (from, to) = (on(centre, rho, u + PI), on(centre, rho, u));
        (fits && self.areas.room.contains(from) && self.areas.room.contains(to)).then_some([from, foot, centre, to])
    }
}

/// The path of one level and the count of its circles.
fn level(p: &PocketParams, areas: &Areas, lines: &(Point2, Vec<Branch>), z: f64, step: f64) -> Result<(Toolpath, usize), GenError> {
    let (seed, branches) = lines;
    let first = Disc { m: *seed, d: radius_at(&areas.room, *seed) };
    let over = on(*seed, helix_radius(p, first.d), 0.0);
    let over = Point3::new(lattice(over.x), lattice(over.y), lattice(p.clearance_z));
    let mut pen = Pen { b: PathBuilder::new(over), p, areas, z, step, limit: limit_of(p.tiling_step(), areas.r), circles: Vec::new() };
    pen.open(first)?;
    for (i, b) in branches.iter().enumerate() {
        crate::cancel::check_inner()?;
        let Some(start) = b.line.first().copied() else { continue };
        if i > 0 && !b.goes_on {
            pen.hop(start);
        }
        pen.walk(Disc { m: start, d: radius_at(&areas.room, start) }, &b.line)?;
    }
    pen.allowance_laps()?;
    pen.finish_laps()?;
    let end = pen.b.at();
    pen.b.push(MoveKind::Rapid, Point3::new(end.x, end.y, lattice(p.clearance_z)), None);
    let circles = pen.circles.len();
    Ok((pen.b.finish(), circles))
}

/// The V2 path of one pocket outline with islands. The step is the user's,
/// made smaller until the contact angle that is read off the moves is at most
/// that of the stepover; a plan that no step brings there is refused.
pub(super) fn pocket(p: &PocketParams, walls: &Region) -> Result<Toolpath, GenError> {
    judged(p, walls, &|path| path)
}

/// [`pocket`] with `made` between the plan and its proofs: a law spoils the
/// path there and reads the refusal.
pub(super) fn judged(p: &PocketParams, walls: &Region, made: &dyn Fn(Toolpath) -> Toolpath) -> Result<Toolpath, GenError> {
    let r = p.tool_diameter * 0.5;
    let areas = Areas::new(walls, r)?;
    let lines = branches(&areas.room)?;
    let zs = cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)?;
    let limit = limit_of(p.tiling_step(), r) + READING_DEG;
    let whole = |step: f64| -> Result<(Toolpath, usize), GenError> {
        let (mut paths, mut circles) = (Vec::new(), 0);
        for &z in &zs {
            crate::cancel::check_inner()?;
            let (path, n) = level(p, &areas, &lines, z, step)?;
            circles = n;
            paths.push(path);
        }
        Ok((made(links::relink(super::pieces::joined(paths, p.clearance_z)?, p)?), circles))
    };
    // The refusal is that of the try with the least contact angle; a smaller
    // step cannot help where a try has no path at all.
    let (mut step, mut best): (f64, Option<(f64, GenError)>) = (p.tiling_step(), None);
    for _ in 0..STEP_TRIES {
        let (mut path, circles) = match whole(step) {
            Ok(done) => done,
            Err(GenError::Cancelled) => return Err(GenError::Cancelled),
            Err(e) => return Err(best.map_or(e, |b| b.1)),
        };
        let (deg, at) = check::load(&areas, walls, &path)?;
        if deg <= limit {
            check::proved(&areas, &path, &zs)?;
            path.notes.push(format!(
                "islands: {circles} circles a level along the centre line at a {step:.3} mm step, in place of offset rings; measured {deg:.1} deg engagement after the helix entry (limit {limit:.1} deg)"
            ));
            return Ok(path);
        }
        if best.as_ref().is_none_or(|b| deg < b.0) {
            let text = format!("is refused: the tool is engaged {deg:.1} deg near X{:.3} Y{:.3} at a {step:.3} mm step, above the limit {limit:.1} deg; that is the lowest of the steps that were tried", at.x, at.y);
            best = Some((deg, refuse(&text)));
        }
        step *= STEP_SHRINK;
    }
    Err(best.map_or_else(|| refuse("is refused: no step was tried"), |b| b.1))
}
