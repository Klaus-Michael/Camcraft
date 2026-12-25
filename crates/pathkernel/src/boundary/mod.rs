//! Implements the boundary field stage (#4895 step a3, design `docs/design/path-kernel-k0-rev3.md` 4.1, 2.4, 3.1 and 5.3): the ray distance R(phi) from S to the clearing boundary with its convex corners rounded (morphological opening, Serra, Image Analysis and Mathematical Morphology, 1982), capped, with the hit kind, the convex corner places and the uncovered pieces.
//!
//! - The rays: `n` rays from S at the angles `k * 360 / n` deg from +X,
//!   counter-clockwise (`docs/decisions/4895-a3-boundary-field.md`).
//! - R(phi) is the distance to the first hit on the clearing boundary of
//!   the piece of S, on the exact corner round where the hit falls in a
//!   corner place, at the cut of the opening where it falls in a passage or
//!   a spur that the round cuts off; or the cap when it is nearer.
//! - A refusal names its reason ([`FIELD_TOO_SMALL`], [`SEED_OUTSIDE`], ...).
//!   [`FIELD_JUMP`] and [`SPIRAL_NOT_STAR`] are results for the strategy
//!   choice (2.4), not refusals: [`BoundaryField::strategy_result`].

mod corners;
mod rays;

use crate::entry::{SEED_OUTSIDE, Seed};
use crate::region::KernelRegion;
use crate::verdict::{Gap, Refusal, Stage, Verdict};
use crate::{Point2, Region, finite};

pub use corners::CornerPlace;

/// Refusal reason: R(phi) is at most r0 on a ray.
pub const FIELD_TOO_SMALL: &str = "the boundary field is not larger than the flat circle on a ray: the flat circle about the entry point touches a wall";
/// Strategy result: R(phi) jumps by more than the step between two neighbour rays.
pub const FIELD_JUMP: &str = "the boundary field jumps by more than the step between two neighbour rays: a spiral cannot follow it";
/// Strategy result: the area outside the spiral disc set and outside the convex corner places is above the limit.
pub const SPIRAL_NOT_STAR: &str = "the clearing region seen from the entry point leaves an area that the spiral does not cover";
/// Refusal reason: an input of the stage that is not valid.
pub const BAD_FIELD_INPUT: &str = "the boundary field needs a positive step and tolerance, a corner round of 0 or more, a positive cap if any and a ray count in range";
/// Refusal reason: a region that is not a planar area.
pub const FIELD_NOT_PLANAR: &str = "the boundary field needs a planar clearing region";
/// Refusal reason: the geometry of the field failed (an offset or a boolean).
pub const FIELD_GEOMETRY: &str = "the geometry of the boundary field failed";
/// Refusal reason: the clearing region has more edges than the stage takes.
pub const FIELD_TOO_LARGE: &str = "the clearing region has more edges than the boundary field takes";

/// The area limit (mm2) of [`SPIRAL_NOT_STAR`] (design 2.4, the K0 completeness guard).
pub const STAR_AREA_LIMIT: f64 = 0.1;
/// The fewest rays of a field (a polygon needs three).
pub const MIN_RAYS: usize = 3;
/// The most rays of a field (ten times the 3600 of the controls).
pub const MAX_RAYS: usize = 36_000;
/// The most edges of the clearing region and its opening that the ray cast takes.
pub const MAX_FIELD_EDGES: usize = crate::entry::MAX_SEED_EDGES;

/// The inputs of the stage besides the region and S (4.1, and the step of 2.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldInput {
    cap: Option<f64>,
    corner_round: f64,
    rays: usize,
    step: f64,
    tol: f64,
}

impl FieldInput {
    /// Refused ([`BAD_FIELD_INPUT`]) for a step or tolerance that is not a
    /// positive finite number, a corner round below 0 or not finite, a cap
    /// that is not positive and finite, or a ray count outside
    /// [`MIN_RAYS`]..=[`MAX_RAYS`].
    pub fn new(cap: Option<f64>, corner_round: f64, rays: usize, step: f64, tol: f64) -> Result<Self, Refusal> {
        let cap_ok = cap.is_none_or(|c| c.is_finite() && c > 0.0);
        let ok = finite(&[corner_round, step, tol]) && corner_round >= 0.0 && step > 0.0 && tol > 0.0;
        if !cap_ok || !ok || !(MIN_RAYS..=MAX_RAYS).contains(&rays) {
            return Err(Refusal::new(Stage::Boundary, BAD_FIELD_INPUT));
        }
        Ok(Self { cap, corner_round, rays, step, tol })
    }
}

/// What a ray hits first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    /// An outer loop of the clearing region.
    Wall,
    /// A hole of the clearing region (an island).
    Island,
    /// No wall within the cap.
    Cap,
}

/// One ray of the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    phi: f64,
    r: f64,
    hit: Hit,
}

impl Ray {
    /// The angle (rad) from +X, counter-clockwise.
    #[must_use]
    pub fn phi(&self) -> f64 {
        self.phi
    }
    /// R(phi): the capped ray distance.
    #[must_use]
    pub fn r(&self) -> f64 {
        self.r
    }
    #[must_use]
    pub fn hit(&self) -> Hit {
        self.hit
    }
}

/// A jump of R by `by` between the rays `ray` and `ray + 1` (the last ray
/// and ray 0 are neighbours).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub ray: usize,
    pub by: f64,
}

/// The output of the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundaryField {
    at: Point2,
    r0: f64,
    rays: Vec<Ray>,
    open: Region,
    places: Vec<CornerPlace>,
    gaps: Vec<Gap>,
    jump: Option<Jump>,
}

impl BoundaryField {
    /// S.
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    /// r0, the radius of the flat circle.
    #[must_use]
    pub fn r0(&self) -> f64 {
        self.r0
    }
    #[must_use]
    pub fn rays(&self) -> &[Ray] {
        &self.rays
    }
    /// The piece of S with its convex corners rounded: the opening by the
    /// corner round, its arcs flattened by the geometry (the rays use the
    /// exact rounds of [`places`](Self::places)).
    #[must_use]
    pub fn rounded(&self) -> &Region {
        &self.open
    }
    /// The convex corner places (5.3).
    #[must_use]
    pub fn places(&self) -> &[CornerPlace] {
        &self.places
    }
    /// The pieces of the clearing region of S outside the spiral disc set
    /// and outside the places.
    #[must_use]
    pub fn gaps(&self) -> &[Gap] {
        &self.gaps
    }
    /// The sum of the areas of [`gaps`](Self::gaps).
    #[must_use]
    pub fn uncovered_area(&self) -> f64 {
        self.gaps.iter().map(Gap::area_mm2).sum()
    }
    /// The first jump of R above the step, if any.
    #[must_use]
    pub fn jump(&self) -> Option<Jump> {
        self.jump
    }
    /// The result for the strategy choice (2.4): [`FIELD_JUMP`],
    /// [`SPIRAL_NOT_STAR`] (area above [`STAR_AREA_LIMIT`]), or none when
    /// a morphing spiral can cover the piece.
    #[must_use]
    pub fn strategy_result(&self) -> Option<&'static str> {
        if self.jump.is_some() {
            Some(FIELD_JUMP)
        } else if self.uncovered_area() > STAR_AREA_LIMIT {
            Some(SPIRAL_NOT_STAR)
        } else {
            None
        }
    }
}

/// The boundary field stage (1a): pure in its inputs.
pub fn boundary_field(r: &KernelRegion, seed: &Seed, input: &FieldInput) -> Result<Verdict<BoundaryField>, Refusal> {
    let p = r.planar().ok_or_else(|| Refusal::new(Stage::Boundary, FIELD_NOT_PLANAR))?;
    let (at, r0) = (seed.at(), seed.helix_radius());
    let piece = corners::piece_of(p.center(), at)?.ok_or_else(|| outside(at))?;
    let open = corners::opened(&piece, input.corner_round, at)?.ok_or_else(|| outside(at))?;
    let (places, cut) = corners::places(&piece, &open, input.corner_round, input.tol, p.tool().radius())?;
    let walls = rays::Walls { piece: &piece, open: &open, places: &places, cut: &cut };
    let rays = rays::cast(&walls, at, input)?;
    if let Some(ray) = rays.iter().find(|ray| ray.r <= r0) {
        let hit = Point2::new(at.x + ray.r * ray.phi.cos(), at.y + ray.r * ray.phi.sin());
        return Err(Refusal::new(Stage::Boundary, FIELD_TOO_SMALL).at(hit).fix("pick an entry point farther from the walls, or type a smaller helix diameter"));
    }
    let jump = first_jump(&rays, input.step);
    let gaps = corners::uncovered(&piece, &rays, at, &places, input.tol)?;
    Ok(Verdict::done(BoundaryField { at, r0, rays, open, places, gaps, jump }))
}

fn outside(at: Point2) -> Refusal {
    Refusal::new(Stage::Boundary, SEED_OUTSIDE).at(at).fix("pick the entry point inside the clearing region, away from a corner that the corner round cuts off")
}

/// The convex corner places of a clearing region (#7776): every sharp
/// convex vertex of every piece of `r` (each outer wall and each island),
/// each with its exact round circle of radius `corner_round`, grown by the
/// tool radius. No seed and no rays: a place belongs to the region and its
/// rounding alone. A `corner_round` of 0 gives no places, as a sharp vertex
/// is no place ([`corners::places`], design 5.3).
pub fn corner_places(r: &KernelRegion, corner_round: f64, tol: f64) -> Result<Vec<CornerPlace>, Refusal> {
    if !(finite(&[corner_round, tol]) && corner_round >= 0.0 && tol > 0.0) {
        return Err(Refusal::new(Stage::Boundary, BAD_FIELD_INPUT));
    }
    let p = r.planar().ok_or_else(|| Refusal::new(Stage::Boundary, FIELD_NOT_PLANAR))?;
    let mut out = Vec::new();
    for piece in corners::pieces(p.center())? {
        let open = if corner_round == 0.0 {
            piece.clone()
        } else {
            piece.offset(-corner_round).map_err(corners::geo)?.offset(corner_round).map_err(corners::geo)?
        };
        let (places, _) = corners::places(&piece, &open, corner_round, tol, p.tool().radius())?;
        out.extend(places);
    }
    Ok(out)
}

/// The first pair of neighbour rays whose R differs by more than `step`.
fn first_jump(rays: &[Ray], step: f64) -> Option<Jump> {
    let n = rays.len();
    (0..n).find_map(|k| {
        let by = (rays[(k + 1) % n].r - rays[k].r).abs();
        (by > step).then_some(Jump { ray: k, by })
    })
}
