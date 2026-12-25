//! Implements the island-aware distance field stage (#4895 step b1, design `docs/design/path-kernel-k0-rev3.md` 4.2): the shortest path length g(p) from S inside the clearing region and its fronts g = rho, by the shortest path map among polygonal walls (Lee and Preparata, Euclidean shortest paths in the presence of rectilinear barriers, 1984; Mitchell, Shortest paths among obstacles in the plane, 1996).
//!
//! - The clearing region of the kernel is a set of loops of lines (the
//!   region stage flattens each arc), so a shortest path bends only at the
//!   reflex vertices of the walls; g is exact on that region
//!   (`docs/decisions/4895-b1-distance-field.md`).
//! - Each front g = rho is a list of exact arcs: about S, or about a reflex
//!   vertex (the last bend). Arcs about the vertices of a flattened island
//!   arc are the polygon form of its involute; they join with a tangent.
//! - A reflex vertex that no tangent path reaches is no bend of a shortest
//!   path and is dropped (S sees a whole flattened round); a point within
//!   1e-9 mm of a line touches it, so g has a value on a wall edge and on a
//!   shadow ray (`docs/decisions/7646-distance-gaps.md`).
//! - A refusal names its reason ([`FRONTS_NOT_REACHED`], [`DIST_TOO_MANY`],
//!   ...).

mod branches;
mod fronts;
mod walls;

use crate::entry::{SEED_OUTSIDE, Seed};
use crate::region::KernelRegion;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{Point2, finite, in_area};

/// Refusal reason: a piece of the clearing region has no path from S.
pub const FRONTS_NOT_REACHED: &str = "a piece of the clearing region has no path from the entry point inside the region: the fronts cannot reach it";
/// Refusal reason: the fronts need more work or more pieces than the stage takes.
pub const DIST_TOO_MANY: &str = "the distance field needs more fronts or front pieces than the stage takes";
/// Refusal reason: an input of the stage that is not valid.
pub const BAD_DIST_INPUT: &str =
    "the distance field needs a step, a first front and a tolerance that are positive finite numbers below 1e12 mm, with the tolerance below the step";
/// Refusal reason: a region that is not a planar area.
pub const DIST_NOT_PLANAR: &str = "the distance field needs a planar clearing region";
/// Refusal reason: the pieces of a front did not close into branches.
pub const DIST_GEOMETRY: &str = "a front of the distance field has an end that is not on a wall, not at the cut locus and not joined to the next piece";

/// The largest value (mm) of an input of the stage: the coordinate range of
/// the region geometry (`camcraft-geometry`, `COORD_LIMIT`).
pub const MAX_DIST_COORD: f64 = 1.0e12;
/// The work bound of the stage ([`DIST_TOO_MANY`]): an upper bound of the
/// front count times the roots times the roots and edges that each front
/// reads; the path search counts against it too. It bounds the pieces as
/// well (waits for the maintainer: `docs/decisions/4895-b1-distance-field.md`).
pub const MAX_DIST_WORK: f64 = 2.0e9;

/// The inputs of the stage besides the region and S (4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistInput {
    step: f64,
    first: f64,
    tol: f64,
}

impl DistInput {
    /// The step between two fronts, the first front rho0 and the tolerance.
    /// Refused ([`BAD_DIST_INPUT`]) for a value that is not a positive
    /// finite number below [`MAX_DIST_COORD`], or a tolerance that is not
    /// below the step (two fronts must be told apart).
    pub fn new(step: f64, first: f64, tol: f64) -> Result<Self, Refusal> {
        let ok = finite(&[step, first, tol]) && [step, first, tol].iter().all(|v| *v > 0.0 && *v < MAX_DIST_COORD) && tol < step;
        if !ok {
            return Err(Refusal::new(Stage::Distance, BAD_DIST_INPUT));
        }
        Ok(Self { step, first, tol })
    }
}

/// The centre of a front piece: the last bend of the shortest paths to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum About {
    /// S itself: S sees each point of the piece.
    Seed,
    /// A reflex vertex of a wall.
    Vertex,
}

/// One exact piece of a front: an arc about its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    centre: Point2,
    radius: f64,
    start: f64,
    sweep: f64,
    about: About,
}

impl Piece {
    #[must_use]
    pub fn centre(&self) -> Point2 {
        self.centre
    }
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }
    /// The start angle (rad, from +X).
    #[must_use]
    pub fn start(&self) -> f64 {
        self.start
    }
    /// The signed sweep (rad): positive is counter-clockwise.
    #[must_use]
    pub fn sweep(&self) -> f64 {
        self.sweep
    }
    #[must_use]
    pub fn about(&self) -> About {
        self.about
    }
    /// The point at the share `t` (0 at the start, 1 at the end).
    #[must_use]
    pub fn point(&self, t: f64) -> Point2 {
        let a = self.start + t * self.sweep;
        Point2::new(self.centre.x + self.radius * a.cos(), self.centre.y + self.radius * a.sin())
    }
    pub(crate) fn reversed(self) -> Self {
        Self { start: self.start + self.sweep, sweep: -self.sweep, ..self }
    }
}

/// How a branch ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// On a wall of the clearing region.
    Wall,
    /// At the cut locus: the end of another branch of the front, with a
    /// second shortest path.
    CutLocus,
}

/// One branch of a front: pieces joined with a tangent, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pieces: Vec<Piece>,
    ends: Option<[End; 2]>,
}

impl Branch {
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }
    /// The kinds of the start and the end; none for a closed front.
    #[must_use]
    pub fn ends(&self) -> Option<[End; 2]> {
        self.ends
    }
}

/// The front g = rho.
#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    rho: f64,
    branches: Vec<Branch>,
}

impl Front {
    #[must_use]
    pub fn rho(&self) -> f64 {
        self.rho
    }
    #[must_use]
    pub fn branches(&self) -> &[Branch] {
        &self.branches
    }
}

/// The output of the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct DistanceField {
    at: Point2,
    fronts: Vec<Front>,
    walls: walls::Walls,
}

impl DistanceField {
    /// S.
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    /// The fronts rho0, rho0 + step, ... up to the largest g.
    #[must_use]
    pub fn fronts(&self) -> &[Front] {
        &self.fronts
    }
    /// g(p): the length of the shortest path from S to `p` inside the
    /// clearing region; none for a point outside it.
    #[must_use]
    pub fn g(&self, p: Point2) -> Option<f64> {
        self.walls.g(p)
    }
    /// The points of the fronts on the cut locus: the ends of the branches
    /// of kind [`End::CutLocus`], each one time.
    #[must_use]
    pub fn cut_points(&self) -> Vec<Point2> {
        let mut out = Vec::new();
        for f in &self.fronts {
            for b in &f.branches {
                let (Some(ends), Some(first), Some(last)) = (b.ends, b.pieces.first(), b.pieces.last()) else { continue };
                for (end, p) in [(ends[0], first.point(0.0)), (ends[1], last.point(1.0))] {
                    if end == End::CutLocus && !out.iter().any(|q: &Point2| (q.x - p.x).hypot(q.y - p.y) <= branches::JOIN_TOL) {
                        out.push(p);
                    }
                }
            }
        }
        out
    }
}

/// The distance field stage (1b): pure in its inputs.
pub fn distance_field(r: &KernelRegion, seed: &Seed, input: &DistInput) -> Result<Verdict<DistanceField>, Refusal> {
    let p = r.planar().ok_or_else(|| Refusal::new(Stage::Distance, DIST_NOT_PLANAR))?;
    let (region, at) = (p.center(), seed.at());
    if !in_area(region, at) {
        return Err(Refusal::new(Stage::Distance, SEED_OUTSIDE).at(at).fix("pick the entry point inside the clearing region"));
    }
    let walls = walls::Walls::new(region, at)?;
    let fronts = fronts::all(&walls, input)?;
    Ok(Verdict::done(DistanceField { at, fronts, walls }))
}

#[cfg(test)]
impl Piece {
    pub(crate) fn new_for_test(centre: Point2, radius: f64, start: f64, sweep: f64, about: About) -> Self {
        Self { centre, radius, start, sweep, about }
    }
}

#[cfg(test)]
impl Branch {
    pub(crate) fn new_for_test(pieces: Vec<Piece>, ends: Option<[End; 2]>) -> Self {
        Self { pieces, ends }
    }
}

#[cfg(test)]
impl Front {
    pub(crate) fn new_for_test(rho: f64, branches: Vec<Branch>) -> Self {
        Self { rho, branches }
    }
}

#[cfg(test)]
impl DistanceField {
    pub(crate) fn from_fronts_for_test(at: Point2, fronts: Vec<Front>) -> Self {
        let sq = crate::Loop::new(vec![
            Point2::new(-10.0, -10.0),
            Point2::new(10.0, -10.0),
            Point2::new(10.0, 10.0),
            Point2::new(-10.0, 10.0),
        ])
        .unwrap();
        let walls = walls::Walls::new(&crate::Region::new(vec![sq]).unwrap(), at).unwrap();
        Self { at, fronts, walls }
    }
}
