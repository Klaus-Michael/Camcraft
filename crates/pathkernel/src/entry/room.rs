//! The room of the entry and exit stage, read from the one region (K1):
//! the legal room of the tool centre at the depth of the cut, the air zone
//! where a descent stays clear of the stock by the approach distance, and
//! the context of one entry.
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`)
//! "Stage 6: Entry and exit" and `docs/decisions/4025-kernel-region.md`
//! (the air band, "Yes, to the edge", a clamp is a keep-out); the
//! cutter-centre offsets as in Held (1991).

use super::proof::Area;
use super::stage::{ENTRY_GEOMETRY, ENTRY_GEOMETRY_INVALID, EntryStage, NOT_PLANAR};
use super::EntryChoice;
use crate::frame::{PlanePoint, ToolShape};
use crate::plan::Cut;
use crate::region::{KernelRegion, PlanarRegion};
use crate::verdict::{Note, Refusal, Stage};
use crate::{KERNEL_TOL, Point2, Region};

/// The tolerance (mm) of the room tests: the arc tolerance of the polygon
/// offset of `camcraft-geometry` (5 um). A cut on the boundary of the
/// cutter-centre area is in the room within it.
pub const ROOM_TOL: f64 = 0.005;

pub(super) fn geo<T>(r: Result<T, camcraft_geometry::geo2d::GeoError>) -> Result<T, Refusal> {
    r.map_err(|e| crate::geo_refusal(Stage::Entry, &e, ENTRY_GEOMETRY, ENTRY_GEOMETRY_INVALID))
}

pub(super) fn planar(r: &KernelRegion) -> Result<&PlanarRegion, Refusal> {
    r.planar().ok_or_else(|| Refusal::new(Stage::Entry, NOT_PLANAR))
}

/// The unit vector of `d`, if it has a length.
pub(super) fn unit(d: Point2) -> Option<Point2> {
    let len = d.x.hypot(d.y);
    (len.is_finite() && len > KERNEL_TOL).then(|| Point2::new(d.x / len, d.y / len))
}

/// The points that the tool centre walks along `cut`: a closed curve comes
/// back to its first point.
pub(super) fn path_of(cut: &Cut) -> Vec<Point2> {
    let mut pts: Vec<Point2> = cut.curve().pts().iter().map(PlanePoint::at).collect();
    if cut.curve().closed()
        && let Some(&first) = pts.first()
    {
        pts.push(first);
    }
    pts
}

/// The disc of `radius` about `c` as a proved area.
pub(super) fn disc(c: Point2, radius: f64) -> Result<Area, Refusal> {
    Area::new(geo(Region::sweep(&[vec![c]], radius))?)
}

/// The band outside the stock within one tool radius of a stock edge loop:
/// there the disc overhangs the stock edge but touches no part. A loop that
/// is all on the stock outline has no part wall, so the band touches no
/// part (#4025 decision 4). It overlaps the centre and the air by
/// [`ROOM_TOL`], so the union has no seam.
fn strip(p: &PlanarRegion) -> Result<Region, Refusal> {
    let edges: Vec<Vec<Point2>> = p
        .stock_edge()
        .iter()
        .map(|l| {
            let mut v = l.points().to_vec();
            v.extend(l.points().first().copied());
            v
        })
        .collect();
    if edges.is_empty() || p.air().is_empty() {
        return Ok(Region::empty());
    }
    let reach = p.tool().radius() + ROOM_TOL;
    let band = geo(Region::sweep(&edges, reach))?;
    geo(band.intersect(&geo(p.air().offset(reach))?))
}

/// The legal room of the tool centre at the depth of the cut: the centre,
/// the air and the band at the stock edge, grown by [`ROOM_TOL`], less the
/// keep-out grown by the tool radius. The keep-out is removed after the
/// growth (#4554), so the room keeps the full tool radius from a fixture.
/// The link stage reads the same room for its links outside the stock
/// (#4241).
pub(crate) fn legal_room(p: &PlanarRegion) -> Result<Region, Refusal> {
    let mut legal = p.center().clone();
    if !p.air().is_empty() {
        legal = geo(legal.union(p.air()))?;
        let s = strip(p)?;
        if !s.is_empty() {
            legal = geo(legal.union(&s))?;
        }
    }
    let legal = geo(legal.offset(ROOM_TOL))?;
    if p.keep_out().is_empty() {
        return Ok(legal);
    }
    geo(legal.difference(&geo(p.keep_out().offset(p.tool().radius()))?))
}

/// The air zone of a descent: the air of the region less the places within
/// the approach distance of the stock band, and the distance used when the
/// asked one is larger. The air band of the region is one tool radius wide
/// (#4025), so the distance is limited to half the tool radius.
pub(super) fn air_zone(p: &PlanarRegion, approach: f64) -> Result<(Region, Option<f64>), Refusal> {
    let a = approach.min(0.5 * p.tool().radius()).max(0.0);
    let capped = (approach > a + KERNEL_TOL).then_some(a);
    if a <= KERNEL_TOL || p.air().is_empty() {
        return Ok((p.air().clone(), capped));
    }
    let near = geo(p.center().union(&strip(p)?))?;
    Ok((geo(p.air().difference(&geo(near.offset(a))?))?, capped))
}

/// The context of one entry: the stage, the region, the user's choice, the
/// cut start and direction, and the legal room.
pub(super) struct Ctx<'a> {
    pub stage: &'a EntryStage,
    pub region: &'a PlanarRegion,
    pub choice: &'a EntryChoice,
    pub cleared: &'a Region,
    pub cut: &'a Cut,
    pub start: PlanePoint,
    pub dir: Point2,
    pub legal: Region,
    pub legal_area: Area,
    pub notes: Vec<Note>,
    /// The moves of the level that a descent at depth must not cross (#4629).
    pub avoid: Vec<super::level::Move>,
    /// The tries that a checked constructor refused, with the kind and the
    /// named reason (#4407): never dropped, they go to the notes of the
    /// entry or to the final refusal.
    pub rejected: Vec<(super::EntryKind, &'static str)>,
}

/// Refusal reason: a first cut with no direction at its start.
pub const NO_DIRECTION: &str = "the first cut has no direction at its start";

impl<'a> Ctx<'a> {
    pub fn new(stage: &'a EntryStage, cut: &'a Cut, r: &'a KernelRegion, cleared: &'a Region, choice: &'a EntryChoice) -> Result<Self, Refusal> {
        let region = planar(r)?;
        let pts = cut.curve().pts();
        let start = *pts.first().ok_or_else(|| Refusal::new(Stage::Entry, NO_DIRECTION))?;
        let dir = path_of(cut)
            .iter()
            .skip(1)
            .find_map(|q| unit(Point2::new(q.x - start.at().x, q.y - start.at().y)))
            .ok_or_else(|| Refusal::new(Stage::Entry, NO_DIRECTION).at(start.at()))?;
        let legal = legal_room(region)?;
        let legal_area = Area::new(legal.clone())?;
        Ok(Self { stage, region, choice, cleared, cut, start, dir, legal, legal_area, notes: Vec::new(), avoid: Vec::new(), rejected: Vec::new() })
    }
    pub fn tool(&self) -> ToolShape {
        self.region.tool()
    }
    pub fn r(&self) -> f64 {
        self.region.tool().radius()
    }
    /// The depth of the cut start.
    pub fn depth(&self) -> f64 {
        self.start.depth()
    }
    /// The point above `at` where the descent starts: the material top plus
    /// the clearance (never below the cut).
    pub fn above(&self, at: Point2) -> Result<PlanePoint, Refusal> {
        PlanePoint::new(at, self.stage.heights().start().max(self.depth()))
    }
    pub fn at_depth(&self, at: Point2) -> Result<PlanePoint, Refusal> {
        PlanePoint::new(at, self.depth())
    }
    /// True when no stretch of `path` leaves the legal room. A geometry
    /// error is a refusal, not a "does not fit" (#4407).
    pub fn holds(&self, path: &[Point2]) -> Result<bool, Refusal> {
        geo(self.legal.holds_path(path))
    }
    /// The shared check of each entry path (#4895 a1 review): no stretch of
    /// `path` leaves the legal room, and the tool keeps its full radius from
    /// each keep-out face along the exact moves. `sag` is how far the exact
    /// move can stand off a stretch of `path` (the chord tolerance of a
    /// sampled arc; 0 for straight moves). A geometry error is a refusal.
    pub fn clears(&self, path: &[Point2], sag: f64) -> Result<bool, Refusal> {
        Ok(self.holds(path)? && self.keep_out_gap(path) >= self.r() + sag.max(0.0))
    }
    /// [`Ctx::clears`] for the exact circle of `radius` about `c`: the
    /// inscribed and the circumscribed polygons of the circle at chords
    /// within `tol` stay in the legal room (the circle is between them), and
    /// the tool on the circle keeps its full radius from each keep-out face
    /// (the exact distance from `c`).
    pub fn circle_clears(&self, c: Point2, radius: f64, tol: f64) -> Result<bool, Refusal> {
        let inner = geo(camcraft_geometry::geo2d::arc_points(c, Point2::new(c.x + radius, c.y), std::f64::consts::TAU, tol))?;
        let Some(segs) = inner.len().checked_sub(1).filter(|n| *n > 0) else { return Ok(false) };
        let half = std::f64::consts::PI / segs as f64;
        let out = radius / half.cos();
        let outer: Vec<Point2> = (0..=segs)
            .map(|j| (2 * j + 1) as f64 * half)
            .map(|a| Point2::new(c.x + out * a.cos(), c.y + out * a.sin()))
            .collect();
        if !(self.holds(&inner)? && self.holds(&outer)?) {
            return Ok(false);
        }
        Ok(self.keep_out_gap(&[c]) >= radius + self.r())
    }
    /// The shortest distance from `path` (its points and stretches) to the
    /// keep-out: 0 when a point is inside it; infinite with no keep-out.
    fn keep_out_gap(&self, path: &[Point2]) -> f64 {
        let k = self.region.keep_out();
        if k.is_empty() {
            return f64::INFINITY;
        }
        if path.iter().any(|q| k.contains(*q)) {
            return 0.0;
        }
        let mut gap = f64::INFINITY;
        for l in k.loops() {
            let pts = l.points();
            for (i, &b0) in pts.iter().enumerate() {
                let b1 = pts[(i + 1) % pts.len()];
                if let [q] = path {
                    gap = gap.min(camcraft_geometry::geo2d::point_segment_distance(*q, b0, b1));
                }
                for w in path.windows(2) {
                    gap = gap.min(camcraft_geometry::geo2d::segment_gap(w[0], w[1], b0, b1));
                }
            }
        }
        gap
    }
    /// The straight lead at depth from `from` to the cut start, or none
    /// when `from` is the cut start; `Err` when it leaves the legal room.
    pub fn straight_lead(&self, from: Point2) -> Result<Option<super::Lead>, Refusal> {
        let s = self.start.at();
        if crate::near(from, s) {
            return Ok(None);
        }
        super::Lead::new(vec![self.at_depth(from)?, self.at_depth(s)?], &self.legal_area).map(Some)
    }
    /// Holds each feed of `e` at the depth of the level (each descent
    /// stretch at depth and any entry lead) to the crossing law against
    /// `self.avoid` (#4629).
    pub fn feeds_in_level(&self, e: super::Entry) -> Result<super::Entry, Refusal> {
        super::level::check_entry(&e, &self.avoid)?;
        Ok(e)
    }
    /// Adds a note for the status line.
    pub fn note(&mut self, text: String) -> Result<(), Refusal> {
        self.notes.push(Note::new(Stage::Entry, text)?);
        Ok(())
    }
    /// The value of a checked constructor of a `kind` try, or `None` with
    /// its named reason kept in [`Ctx::rejected`] (#4407): the stage may
    /// try the next place or kind, but the reason is never dropped.
    pub fn checked<T>(&mut self, kind: super::EntryKind, made: Result<T, Refusal>) -> Option<T> {
        match made {
            Ok(v) => Some(v),
            Err(r) => {
                if !self.rejected.contains(&(kind, r.reason())) {
                    self.rejected.push((kind, r.reason()));
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, MaterialSide, Selection, WorkPlane, region};

    #[test]
    fn the_legal_room_keeps_the_full_radius_from_a_fixture_face() {
        // #4554: a 40 by 30 pocket, a fixture face on x = 30, r 1. The
        // centre ends on x = 29; the room growth must not take it nearer.
        let p = |x, y| Point2::new(x, y);
        let sel = Selection::face(vec![p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)], vec![]).unwrap();
        let fixture = Region::new(vec![crate::Loop::new(vec![p(30.0, -10.0), p(50.0, -10.0), p(50.0, 40.0), p(30.0, 40.0)]).unwrap()]).unwrap();
        let b = Bounds::new(None, fixture, 0.0, -5.0).unwrap();
        let tool = ToolShape::disc(1.0, 0.0, true, 30.0).unwrap();
        let r = region(&sel, MaterialSide::Inside, &b, WorkPlane::setup_xy(0.0).unwrap(), tool, 0.0).unwrap();
        let legal = legal_room(r.planar().unwrap()).unwrap();
        assert!(legal.contains(p(28.99, 15.0)), "the room holds the centre");
        assert!(!legal.contains(p(29.0 + 0.5 * ROOM_TOL, 15.0)), "the room reaches nearer than r to the fixture");
        // The growth stays on the sides with no fixture.
        assert!(legal.contains(p(1.0 - 0.5 * ROOM_TOL, 15.0)));
    }
}
