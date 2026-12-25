//! The path of one level of the V2 Circular (#4888), about the origin and
//! counter-clockwise: a spiral of exact half circles, each tangent to the
//! next, a ring just inside the wall, a half circle onto the wall, one full
//! circle on the wall and a half circle away from it that rises. The path is a list of
//! places on the X axis; a half circle joins each two of them. The runs are
//! one finish step of the kernel, so that each half circle is one G2/G3.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! a spiral of half circles about two centres is elementary plane geometry
//! (Euclid: two circles are tangent where their centres and the point are on
//! one line); spiral clearing after Held, On the Computational Geometry of
//! Pocket Machining (1991).

use camcraft_pathkernel::fit::{FitArc, fit_round};
use camcraft_pathkernel::plan::{FinishRun, FinishStep};
use camcraft_pathkernel::{PlanePoint, Verdict};

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::machining2d::v2_shared::{named, refused};

/// The stock (mm) that the ring leaves on the wall for the wall circle.
pub(super) const WALL_ALLOWANCE: f64 = crate::machining2d::V2_FINISH_ALLOWANCE;
/// A tool centre with less room than this (mm) has no path: the hole is the tool.
pub(super) const MIN_ROOM: f64 = 0.05;
/// The room (mm) up to which the level has no spiral and no ring.
const SHORT_ROOM: f64 = 0.3;
/// The most a sampled half circle stands off its chords (mm): under the fit tolerance of the kernel.
const SAG: f64 = 0.001;
/// The most that the last half circle rises off the floor (mm). It goes over the tracks of the spiral: at their depth it
/// would cross them, which the shared crossing law of the verifier reports, and a cutter that leaves should not rub.
pub(super) const RISE: f64 = 0.5;
/// A radius nearer to the wall circle than this (mm) counts as on the wall: no way down and no lift there.
pub(super) fn wall_margin(rc: f64) -> f64 {
    0.05f64.min(0.25 * rc)
}
/// How far a fitted arc may be from the half circle that it was made from (mm).
const EXACT: f64 = 1e-6;

/// How the tool gets to the depth of a level: straight down, or by a helix of this radius about the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Start {
    Plunge,
    Helix(f64),
}

/// The places on the X axis of one level. `xs[0]` is the end of the entry. The first `turns * 2` half circles are the
/// spiral, the next ones up to `onto` close the ring and go onto the wall, two are the wall circle, one leaves it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Track {
    pub xs: Vec<f64>,
    pub turns: usize,
    /// The radial step (mm) of one turn: at most the stepover.
    pub pitch: f64,
    /// The count of half circles before the wall circle.
    pub onto: usize,
    /// The radius of the tool centre on the wall.
    pub rc: f64,
    /// How far the last half circle rises.
    pub rise: f64,
}

/// The numbers of a level before anything is allocated: the start radius, the ring radius and the turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sizes {
    pub r0: f64,
    /// The ring just inside the wall; none in the short form.
    pub ring: Option<f64>,
    /// A whole number, as a float: the caller bounds it before any allocation.
    pub turns: f64,
}

/// The start, the ring and the turns in the room `rc` of a tool of radius `r` at the stepover `step`.
pub(super) fn sizes(lead: &str, rc: f64, r: f64, step: f64, start: Start) -> Result<Sizes, GenError> {
    let ring = rc - WALL_ALLOWANCE.min(step);
    // The helix starts with a way straight down, and that is never on the wall.
    let clear = rc - wall_margin(rc);
    let short = Sizes { r0: 0.5 * rc, ring: None, turns: 0.0 };
    let spiral = |r0: f64| Sizes { r0, ring: Some(ring), turns: ((ring - r0) / step - 1e-9).ceil().max(0.0) };
    match start {
        Start::Plunge if rc <= SHORT_ROOM && 0.5 * rc <= step => Ok(short),
        Start::Plunge => Ok(spiral((step / 3.0).min(r / 3.0).min(0.5 * ring))),
        Start::Helix(h) if h <= ring.min(clear) + 1e-9 => Ok(spiral(h.min(ring))),
        Start::Helix(h) if rc <= SHORT_ROOM && h <= clear => Ok(Sizes { r0: h, ..short }),
        Start::Helix(h) => {
            let largest = if rc <= SHORT_ROOM { clear } else { ring.min(clear) }.min(r);
            Err(refused(lead, &format!("has no room for a helix of radius {h:.3} mm: the largest that fits this hole is {largest:.3} mm")))
        }
    }
}

/// The places of one level from its sizes. `over` is the height of the clearance plane over the first level: the way off
/// the wall stays under it.
pub(super) fn track(s: Sizes, rc: f64, r: f64, over: f64) -> Track {
    let turns = s.turns as usize;
    let mut xs = vec![s.r0];
    let mut pitch = 0.0;
    if let Some(ring) = s.ring {
        if turns > 0 {
            pitch = (ring - s.r0) / turns as f64;
        }
        for k in 1..=2 * turns {
            let at = if k == 2 * turns { ring } else { s.r0 + 0.5 * pitch * k as f64 };
            xs.push(if k % 2 == 0 { at } else { -at });
        }
        xs.extend([-ring, ring]);
    }
    let onto = xs.len();
    // Away from the wall by half the tool, or by half the room where that is less.
    let away = (0.25 * rc).min(0.5 * r);
    xs.extend([-rc, rc, -rc, 2.0 * away - rc]);
    Track { xs, turns, pitch, onto, rc, rise: RISE.min(away).min(0.5 * over) }
}

/// One half circle of a track: its centre and radius, and the side of the X axis that it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Half {
    pub cx: f64,
    pub rad: f64,
    pub upper: bool,
}

impl Track {
    pub(super) fn halves(&self) -> impl Iterator<Item = Half> + '_ {
        // Counter-clockwise: from +X to -X over the top, and back under it.
        self.xs.windows(2).map(|w| Half { cx: 0.5 * (w[0] + w[1]), rad: 0.5 * (w[1] - w[0]).abs(), upper: w[1] < w[0] })
    }

    /// The points of the half circle `k`, its two ends exact.
    pub(super) fn points(&self, k: usize) -> Vec<Point2> {
        let (Some(&a), Some(&b)) = (self.xs.get(k), self.xs.get(k + 1)) else { return Vec::new() };
        let (cx, rad) = (0.5 * (a + b), 0.5 * (b - a).abs());
        let n = (std::f64::consts::PI / (2.0 * (1.0 - (SAG / rad).min(0.5)).acos())).ceil().clamp(8.0, 65_536.0) as usize;
        let side = if b < a { 1.0 } else { -1.0 };
        let mut out = vec![Point2::new(a, 0.0)];
        out.extend((1..n).map(|i| {
            let (s, c) = (std::f64::consts::PI * i as f64 / n as f64).sin_cos();
            Point2::new(cx + side * rad * c, side * rad * s)
        }));
        out.push(Point2::new(b, 0.0));
        out
    }

    /// The half circles `from..to` as one run of the finish step: one exact arc for each.
    fn run(&self, lead: &str, from: usize, to: usize) -> Result<FinishRun, GenError> {
        let mut pts: Vec<PlanePoint> = Vec::new();
        let mut arcs: Vec<FitArc> = Vec::new();
        for (k, half) in self.halves().enumerate().take(to).skip(from) {
            let one = self.points(k);
            // Only the half circle after the wall circle leaves the depth of the level.
            let rise = if k == self.onto + 2 { self.rise / (one.len().max(2) - 1) as f64 } else { 0.0 };
            let run: Vec<(Point2, f64)> = one.iter().enumerate().map(|(i, q)| (*q, rise * i as f64)).collect();
            let arc = match named(lead, fit_round(&run))? {
                Verdict::Done { out, .. } if out.len() == 1 => out.first().copied(),
                _ => None,
            };
            let exact = |a: &FitArc| (a.centre().x - half.cx).hypot(a.centre().y) <= EXACT && (a.radius() - half.rad).abs() <= EXACT && a.ccw();
            let Some(arc) = arc.filter(exact) else {
                return Err(refused(lead, &format!("cannot write the half circle of radius {:.3} mm as one exact arc", half.rad)));
            };
            arcs.push(arc);
            for (q, z) in run.iter().skip(usize::from(k > from)) {
                pts.push(named(lead, PlanePoint::new(*q, *z))?);
            }
        }
        named(lead, FinishRun::new(pts, arcs))
    }

    /// The finish step of the level: the clearing up to the wall, the wall circle, the way off the wall.
    pub(super) fn step(&self, lead: &str) -> Result<FinishStep, GenError> {
        let (a, b) = (self.run(lead, 0, self.onto)?, self.run(lead, self.onto, self.onto + 2)?);
        named(lead, FinishStep::new(a, b, self.run(lead, self.onto + 2, self.onto + 3)?))
    }
}

/// `path`, planned about the origin and counter-clockwise, about `at`: mirrored in Y for conventional milling, so each
/// arc turns the other way.
pub(super) fn placed(path: &Toolpath, at: Point2, mirror: bool) -> Toolpath {
    let side = if mirror { -1.0 } else { 1.0 };
    let place = |q: Point3| Point3::new(at.x + q.x, at.y + side * q.y, q.z);
    let Some(from) = path.start() else { return Toolpath::new(Vec::new()) };
    let mut b = PathBuilder::new(place(from));
    for m in &path.moves {
        match m.arc {
            Some(arc) => b.push_arc(m.kind, place(m.to), m.feed, Point2::new(at.x + arc.center.x, at.y + side * arc.center.y), arc.ccw != mirror),
            None => b.push(m.kind, place(m.to), m.feed),
        }
    }
    b.finish()
}
