//! Implements the corner round, the convex corner places and the uncovered pieces of the boundary field (#4895 step a3, design 4.1, 2.4 and 5.3; `docs/decisions/4895-convex-corner-place.md`): the pieces that the corner round cuts off are found by the morphological opening (Serra, Image Analysis and Mathematical Morphology, 1982); each corner round is then the exact circle tangent to the two walls of its vertex; a place is a corner sliver grown by one tool radius.
//!
//! - A sliver is a piece of the clearing region outside the opening that
//!   lies deeper than the tolerance (`docs/decisions/4895-a3-boundary-field.md`).
//! - A sliver is a corner sliver only when it sits at one convex vertex: its
//!   wall part is one run of two straight pieces that meet at the vertex.
//!   A narrow passage or a spur that the opening cuts off is not a place:
//!   it stays uncovered, so that the guards name it.

use super::{FIELD_GEOMETRY, Ray};
use crate::verdict::{Gap, Refusal, Stage};
use crate::{Loop, Point2, Region, seg_dist, to_loops};
use camcraft_geometry::geo2d::GeoError;

/// A convex corner place (5.3): the corner sliver at a sharp convex vertex,
/// its exact corner round, and the sliver grown by one tool radius.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerPlace {
    vertex: Point2,
    centre: Point2,
    tangents: [Point2; 2],
    sliver: Region,
    place: Region,
}

impl CornerPlace {
    /// The sharp convex vertex of the clearing region.
    #[must_use]
    pub fn vertex(&self) -> Point2 {
        self.vertex
    }
    /// The centre of the corner round (radius: the corner round of the input).
    #[must_use]
    pub fn centre(&self) -> Point2 {
        self.centre
    }
    /// The two points where the corner round meets the walls of the vertex.
    #[must_use]
    pub fn tangents(&self) -> [Point2; 2] {
        self.tangents
    }
    /// The corner sliver: between the vertex and the corner-round arc.
    #[must_use]
    pub fn sliver(&self) -> &Region {
        &self.sliver
    }
    /// The place: the points within one tool radius of the sliver.
    #[must_use]
    pub fn place(&self) -> &Region {
        &self.place
    }
}

pub(super) fn geo(_: GeoError) -> Refusal {
    Refusal::new(Stage::Boundary, FIELD_GEOMETRY)
}

/// The region of one loop: a loop of a boolean result can touch itself at a
/// vertex, which `from_slices` keeps as a real boundary.
fn disc(l: &Loop) -> Result<Region, Refusal> {
    Region::from_slices(vec![l.clone()]).map_err(geo)
}

/// The piece of `r` that the outer loop `outer` bounds: its holes kept, an
/// island inside a hole taken away.
fn piece_from(r: &Region, outer: &Loop) -> Result<Region, Refusal> {
    let d = disc(outer)?;
    let mut piece = d.intersect(r).map_err(geo)?;
    for m in r.loops().iter().filter(|m| m.is_ccw() && m.area().abs() < outer.area().abs()) {
        if m.points().first().is_some_and(|q| d.contains(*q)) {
            piece = piece.difference(&disc(m)?).map_err(geo)?;
        }
    }
    Ok(piece)
}

/// The connected pieces of `r`, one for each outer loop.
pub(super) fn pieces(r: &Region) -> Result<Vec<Region>, Refusal> {
    r.loops().iter().filter(|l| l.is_ccw()).map(|l| piece_from(r, l)).collect()
}

/// The piece of `r` that holds `at`, if any.
pub(super) fn piece_of(r: &Region, at: Point2) -> Result<Option<Region>, Refusal> {
    let mut best: Option<&Loop> = None;
    for l in r.loops().iter().filter(|l| l.is_ccw()) {
        if disc(l)?.contains(at) && best.is_none_or(|b| l.area().abs() < b.area().abs()) {
            best = Some(l);
        }
    }
    match best {
        Some(l) => Ok(Some(piece_from(r, l)?).filter(|p| p.contains(at))),
        None => Ok(None),
    }
}

/// The opening of the piece by `rho` (shrink, grow back), the part that
/// holds `at`. No round: the piece.
pub(super) fn opened(piece: &Region, rho: f64, at: Point2) -> Result<Option<Region>, Refusal> {
    if rho == 0.0 {
        return Ok(Some(piece.clone()));
    }
    piece_of(&piece.offset(-rho).map_err(geo)?.offset(rho).map_err(geo)?, at)
}

/// The pieces that the opening cuts off, deeper than `tol`: the corner
/// places (each with its exact round `rho`, grown by `tool_r`) and the
/// other pieces (passages and spurs), which are no place.
pub(super) fn places(piece: &Region, open: &Region, rho: f64, tol: f64, tool_r: f64) -> Result<(Vec<CornerPlace>, Vec<Region>), Refusal> {
    let (mut out, mut cut) = (Vec::new(), Vec::new());
    for sliver in pieces(&piece.difference(open).map_err(geo)?)? {
        let deep = sliver.loops().iter().flat_map(|l| l.points()).any(|q| to_loops(*q, open.loops()) > tol);
        if !deep {
            continue;
        }
        let corner = sliver.loops().iter().find(|l| l.is_ccw()).and_then(|l| corner_walls(l, piece, open, tol));
        match corner.and_then(|(v, a, b)| round(v, a, b, rho).map(|r| (v, r))) {
            Some((vertex, (centre, tangents))) => {
                let place = sliver.offset(tool_r).map_err(geo)?;
                out.push(CornerPlace { vertex, centre, tangents, sliver, place });
            }
            None => cut.push(sliver),
        }
    }
    Ok((out, cut))
}

/// The vertex of a corner sliver bounded by `l`, with the farthest wall
/// point on each side of it; none when the sliver is not a corner sliver:
/// its points on the wall of `piece` must form one run, made of two straight
/// pieces (within `tol`) that meet at the point deepest from `open`, and the
/// chord of the run must lie in `open` (the vertex is convex).
fn corner_walls(l: &Loop, piece: &Region, open: &Region, tol: f64) -> Option<(Point2, Point2, Point2)> {
    let pts = l.points();
    let n = pts.len();
    let on: Vec<bool> = pts.iter().map(|q| to_loops(*q, piece.loops()) <= tol).collect();
    let starts: Vec<usize> = (0..n).filter(|&i| on[i] && !on[(i + n - 1) % n]).collect();
    let [start] = starts[..] else { return None };
    let run: Vec<Point2> = (0..n).map(|i| (start + i) % n).take_while(|&i| on[i]).map(|i| pts[i]).collect();
    let depth = |q: &Point2| to_loops(*q, open.loops());
    let (k, _) = run.iter().enumerate().max_by(|a, b| depth(a.1).total_cmp(&depth(b.1)))?;
    let v = run[k];
    let far = |side: &[Point2]| side.iter().copied().max_by(|a, b| dist(*a, v).total_cmp(&dist(*b, v)));
    let (a, b) = (far(&run[..k])?, far(&run[k + 1..])?);
    let straight = run[..k].iter().all(|q| seg_dist(*q, a, v) <= tol) && run[k + 1..].iter().all(|q| seg_dist(*q, v, b) <= tol);
    let chord_in = open.contains(Point2::new(0.5 * (run[0].x + run[run.len() - 1].x), 0.5 * (run[0].y + run[run.len() - 1].y)));
    (straight && chord_in).then_some((v, a, b))
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The circle of radius `rho` tangent to the walls `v`-`a` and `v`-`b`:
/// its centre and its two tangent points. None for walls with no angle.
fn round(v: Point2, a: Point2, b: Point2, rho: f64) -> Option<(Point2, [Point2; 2])> {
    let (la, lb) = (dist(a, v), dist(b, v));
    let (ea, eb) = (Point2::new((a.x - v.x) / la, (a.y - v.y) / la), Point2::new((b.x - v.x) / lb, (b.y - v.y) / lb));
    let half = 0.5 * (ea.x * eb.x + ea.y * eb.y).clamp(-1.0, 1.0).acos();
    let (bx, by) = (ea.x + eb.x, ea.y + eb.y);
    let bl = bx.hypot(by);
    if !(half > 0.0 && bl > 0.0 && la.is_finite() && lb.is_finite()) {
        return None;
    }
    let (d, t) = (rho / half.sin(), rho / half.tan());
    let centre = Point2::new(v.x + d * bx / bl, v.y + d * by / bl);
    Some((centre, [Point2::new(v.x + t * ea.x, v.y + t * ea.y), Point2::new(v.x + t * eb.x, v.y + t * eb.y)]))
}

/// The pieces of `piece` outside the spiral disc set (the star polygon of
/// the rays, grown by `tol`) and outside the places, as gaps.
pub(super) fn uncovered(piece: &Region, rays: &[Ray], at: Point2, places: &[CornerPlace], tol: f64) -> Result<Vec<Gap>, Refusal> {
    let star: Vec<Point2> = rays.iter().map(|r| Point2::new(at.x + r.r() * r.phi().cos(), at.y + r.r() * r.phi().sin())).collect();
    let star = Region::new(vec![Loop::new(star).map_err(geo)?]).map_err(geo)?.offset(tol).map_err(geo)?;
    let mut rest = piece.difference(&star).map_err(geo)?;
    for p in places {
        rest = rest.difference(p.place()).map_err(geo)?;
    }
    let mut gaps = Vec::new();
    for gap in pieces(&rest)? {
        let (area, at) = (gap.area(), gap.loops().first().and_then(|l| l.points().first().copied()));
        if let (true, Some(q)) = (area > 0.0, at) {
            gaps.push(Gap::new(area, q)?);
        }
    }
    Ok(gaps)
}
