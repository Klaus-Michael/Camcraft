//! #8368 pins: a 2D Contour pass link Keep down feeds ring to ring only where
//! the level above cut that way, or where the drop is at most one stepdown.
//! The pins measure the axial engagement of the issue's input on a height
//! grid of the stock (a flat end mill's disc lowers the grid): of every
//! feed, and of every non-rapid move (plunges and dives included).
//! Provenance: our own height-grid reading of the path; no vendor material
//! consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Link, Links};
use crate::machining2d::{ContourParams, Lead, Side, contour};
use crate::machining3d::Entry3D;

/// Grid pitch (mm) and the reading's margin inside the tool radius.
const PITCH: f64 = 0.15;
const INSET: f64 = 0.05;

/// A height grid over `[lo, hi]^2`, every cell at `top`.
struct Grid {
    lo: f64,
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new(lo: f64, hi: f64, top: f64) -> Self {
        let n = ((hi - lo) / PITCH).ceil() as usize + 1;
        Self { lo, n, h: vec![top; n * n] }
    }

    /// The cells under a disc of radius `r` at `c`.
    fn disc(&self, c: Point2, r: f64) -> Vec<usize> {
        let idx = |v: f64| ((v - self.lo) / PITCH).round().clamp(0.0, (self.n - 1) as f64) as usize;
        let (i0, i1, j0, j1) = (idx(c.x - r), idx(c.x + r), idx(c.y - r), idx(c.y + r));
        let mut out = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x, y) = (self.lo + i as f64 * PITCH, self.lo + j as f64 * PITCH);
                if (x - c.x).hypot(y - c.y) <= r {
                    out.push(j * self.n + i);
                }
            }
        }
        out
    }

    /// The axial engagement of a tool tip at `z` over `c`, then cut there.
    fn cut(&mut self, c: Point2, z: f64, r: f64) -> f64 {
        let cells = self.disc(c, r);
        let deep = cells.iter().map(|&k| self.h[k] - z).fold(0.0_f64, f64::max);
        for k in cells {
            self.h[k] = self.h[k].min(z);
        }
        deep
    }
}

/// The deepest axial engagement of a move of `tp` that `read` takes (move
/// index, depth, allowed depth). The stock starts at `top`; a move that
/// stays at or above `first` (the first level's plane) may cut `carried`
/// more than one stepdown, as the first level's rings do. A rapid may cut
/// nothing.
fn deepest(tp: &Toolpath, p: &ContourParams, read: impl Fn(MoveKind) -> bool) -> (usize, f64, f64) {
    let top = p.entry_top();
    let carried = (top - p.top_z).max(0.0);
    let first = p.top_z - p.stepdown;
    let mut g = Grid::new(-10.0, 70.0, top);
    let r = p.tool_diameter * 0.5 - INSET;
    let mut worst = (usize::MAX, 0.0_f64, p.stepdown);
    for (i, m) in tp.moves.iter().enumerate() {
        let allowed = if m.kind == MoveKind::Rapid {
            0.0
        } else if m.from.z.min(m.to.z) >= first - 1e-6 {
            p.stepdown + carried
        } else {
            p.stepdown
        };
        for (a, b) in m.segments3(0.01) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let d = g.cut(c, a.z + (b.z - a.z) * t, r);
                if read(m.kind) && d - allowed > worst.1 - worst.2 {
                    worst = (i, d, allowed);
                }
            }
        }
    }
    worst
}

/// The deepest axial engagement of any feed of `tp` (move index, depth).
fn deepest_feed(tp: &Toolpath, p: &ContourParams) -> (usize, f64) {
    let (i, d, _) = deepest(tp, p, |k| k == MoveKind::Feed);
    (i, d)
}

fn square(x0: f64, s: f64) -> Loop {
    let p = |x: f64, y: f64| Point2::new(x0 + x, x0 + y);
    Loop::new(vec![p(0.0, 0.0), p(s, 0.0), p(s, s), p(0.0, s)]).expect("square")
}

/// The issue's input: a 60 mm square with a 30 mm hole, Side Inside,
/// conventional, D6, a 5 mm linear lead, entry Plunge, level link
/// Clearance, pass link Keep down, transition `transition`.
fn params(transition: Option<Entry3D>, stepdown: f64, bottom_z: f64) -> ContourParams {
    tool_params(transition, stepdown, bottom_z, 6.0)
}

/// [`params`] with the tool diameter `d`.
fn tool_params(transition: Option<Entry3D>, stepdown: f64, bottom_z: f64, d: f64) -> ContourParams {
    let mut links = Links { level: Link::Clearance, pass: Link::KeepDown, transition, ..Links::PLANAR };
    links.approach.center_cutting = true;
    ContourParams {
        tool_diameter: d,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: 36.5,
        bottom_z,
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: false,
        side: Side::Inside,
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn region() -> Region {
    Region::new(vec![square(0.0, 60.0), square(15.0, 30.0)]).expect("region")
}

fn worst(transition: Option<Entry3D>, stepdown: f64, bottom_z: f64) -> (usize, f64) {
    let p = params(transition, stepdown, bottom_z);
    let tp = contour(&region(), &p).expect("contour");
    deepest_feed(&tp, &p)
}

/// [`params`] with `carried` mm of stock over Top Z (the material top).
fn carried(transition: Option<Entry3D>, stepdown: f64, bottom_z: f64, carried: f64) -> ContourParams {
    let mut p = params(transition, stepdown, bottom_z);
    p.links.approach.material_top = Some(p.top_z + carried);
    p.clearance_z += carried;
    p.retract_z += carried;
    p
}

/// Every move of `p`'s path - feeds, plunges and dives - cuts at most one
/// stepdown of the stock it meets (the first level: the carried stock
/// too), and no rapid cuts any.
fn assert_every_move_within_one_stepdown(p: &ContourParams) {
    let tp = contour(&region(), p).expect("contour");
    let (at, d, allowed) = deepest(&tp, p, |_| true);
    assert!(
        d <= allowed + 0.05,
        "move {at} ({:?}) cuts {d:.3} mm deep, more than {allowed:.3} mm",
        tp.moves.get(at).map(|m| m.kind)
    );
}

#[test]
fn keep_down_ring_link_under_an_arc_transition_never_feeds_deeper_than_one_stepdown() {
    // On main the ring-to-ring feed of the second level ran 8 mm deep: the
    // first level lifted on that way, the second stayed down on it.
    let (at, d) = worst(Some(Entry3D::Arc), 4.0, 21.5);
    assert!(d <= 4.0 + 0.05, "feed {at} cuts {d:.3} mm deep, more than the 4 mm stepdown");
}

#[test]
fn keep_down_ring_link_with_a_five_mm_stepdown_never_feeds_deeper_than_one_stepdown() {
    // The issue's second reading: 10 mm deep with stepdown 5 and Bottom Z 16.
    let (at, d) = worst(Some(Entry3D::Arc), 5.0, 16.0);
    assert!(d <= 5.0 + 0.05, "feed {at} cuts {d:.3} mm deep, more than the 5 mm stepdown");
}

#[test]
fn keep_down_ring_link_without_a_transition_stays_within_one_stepdown() {
    // The control of the issue's table: no transition read 4.0 mm already.
    let (at, d) = worst(None, 4.0, 21.5);
    assert!(d <= 4.0 + 0.05, "feed {at} cuts {d:.3} mm deep, more than the 4 mm stepdown");
}

#[test]
fn the_lift_names_the_uncut_stock_and_a_cut_way_still_stays_down() {
    use super::UNCUT_ABOVE;
    let said = |t: Option<Entry3D>| {
        let tp = contour(&region(), &params(t, 4.0, 21.5)).expect("contour");
        tp.notes.iter().any(|n| n.contains(UNCUT_ABOVE))
    };
    // Arc: the first level lifted on the ring-to-ring way, so every level
    // below lifts too, and the path says why.
    assert!(said(Some(Entry3D::Arc)), "the lift for uncut stock is not named");
    // No transition: each level fed the same way, one stepdown apart.
    assert!(!said(None), "a way the level above cut must still stay down");
}

#[test]
fn cut_above_reads_the_first_level_and_a_way_fed_one_stepdown_up() {
    use super::cut_above;
    use crate::cl::Move;
    let p = params(None, 4.0, 21.5);
    let (a, e) = (Point2::new(3.0, 35.0), Point2::new(10.0, 12.0));
    let fed = |z: f64| Move::new(MoveKind::Feed, Point3::new(a.x, a.y, z), Point3::new(e.x, e.y, z), Some(1000.0));
    // The first level: 4 mm under the top.
    assert!(cut_above(&p, &[], a, e, 32.5));
    // Nothing above, 8 mm under the top.
    assert!(!cut_above(&p, &[], a, e, 28.5));
    // Fed one stepdown up: the drop is one stepdown.
    assert!(cut_above(&p, &[fed(32.5)], a, e, 28.5));
    // Fed two stepdowns up, or at the same plane, or the other way round.
    assert!(!cut_above(&p, &[fed(36.5)], a, e, 28.5));
    assert!(!cut_above(&p, &[fed(28.5)], a, e, 28.5));
    let back = Move::new(MoveKind::Feed, Point3::new(e.x, e.y, 32.5), Point3::new(a.x, a.y, 32.5), Some(1000.0));
    assert!(!cut_above(&p, &[back], a, e, 28.5));
    // A feed with only one end on the way is another way.
    let other = Point2::new(20.0, 12.0);
    let from_a = Move::new(MoveKind::Feed, Point3::new(a.x, a.y, 32.5), Point3::new(other.x, other.y, 32.5), Some(1000.0));
    let to_e = Move::new(MoveKind::Feed, Point3::new(other.x, other.y, 32.5), Point3::new(e.x, e.y, 32.5), Some(1000.0));
    assert!(!cut_above(&p, &[from_a, to_e], a, e, 28.5));
    // A sloped feed over the way left a wedge of stock, not a floor.
    let sloped = Move::new(MoveKind::Feed, Point3::new(a.x, a.y, 32.5), Point3::new(e.x, e.y, 36.5), Some(1000.0));
    assert!(!cut_above(&p, &[sloped], a, e, 28.5));
    // A rapid over the way cuts nothing.
    let rapid = Move::new(MoveKind::Rapid, Point3::new(a.x, a.y, 32.5), Point3::new(e.x, e.y, 32.5), None);
    assert!(!cut_above(&p, &[rapid], a, e, 28.5));
    // A near miss: a feed 0.01 mm or 0.4 mm off either end is another way.
    for off in [0.01, 0.4] {
        let near_a = Move::new(MoveKind::Feed, Point3::new(a.x + off, a.y, 32.5), Point3::new(e.x, e.y, 32.5), Some(1000.0));
        let near_e = Move::new(MoveKind::Feed, Point3::new(a.x, a.y, 32.5), Point3::new(e.x, e.y - off, 32.5), Some(1000.0));
        assert!(!cut_above(&p, &[near_a], a, e, 28.5), "{off} mm off the start");
        assert!(!cut_above(&p, &[near_e], a, e, 28.5), "{off} mm off the end");
    }
    // An arc feed between the same ends swept another way.
    let mid = Point2::new((a.x + e.x) * 0.5, (a.y + e.y) * 0.5);
    for ccw in [true, false] {
        let arc = fed(32.5).with_arc(mid, ccw);
        assert!(!cut_above(&p, &[arc], a, e, 28.5), "an arc feed (ccw {ccw}) is not the way");
    }
}

#[test]
fn cut_above_reads_the_first_level_under_carried_stock() {
    use super::cut_above;
    // 4 mm carried over Top Z 36.5: the first level (32.5) is 8 mm under
    // the material top, and its ring passes cut that deep too.
    let p = carried(None, 4.0, 21.5, 4.0);
    let (a, e) = (Point2::new(3.0, 35.0), Point2::new(10.0, 12.0));
    assert!(cut_above(&p, &[], a, e, 32.5), "the first level under carried stock");
    // The second level (28.5) is not the first.
    assert!(!cut_above(&p, &[], a, e, 28.5), "the second level with nothing fed above");
}

#[test]
fn keep_down_under_carried_stock_stays_down_where_the_level_above_fed() {
    // No transition and 4 mm carried: the first level feeds ring to ring
    // (as deep as its own rings), each level below feeds the same way one
    // stepdown lower - nothing lifts for uncut stock, and no move cuts
    // more than one stepdown below the first level.
    for c in [1.5, 4.0, 9.0] {
        let p = carried(None, 4.0, 21.5, c);
        let tp = contour(&region(), &p).expect("contour");
        assert!(!tp.notes.iter().any(|n| n.contains(super::UNCUT_ABOVE)), "carried {c}: a way the level above cut lifted");
        assert_every_move_within_one_stepdown(&p);
    }
}

#[test]
fn every_move_of_a_lifted_ring_link_cuts_at_most_one_stepdown() {
    // Every non-rapid move, plunges and dives included, against the stock
    // the path has left. The D4 input (Bottom Z 31.3) took the arc on a
    // lifted ring through 5.2 mm of uncut web.
    for (t, step, bottom) in [(Some(Entry3D::Arc), 4.0, 21.5), (None, 4.0, 21.5), (Some(Entry3D::Helix), 4.0, 21.5)] {
        assert_every_move_within_one_stepdown(&params(t, step, bottom));
    }
    assert_every_move_within_one_stepdown(&tool_params(Some(Entry3D::Arc), 4.0, 31.3, 4.0));
    assert_every_move_within_one_stepdown(&tool_params(Some(Entry3D::Arc), 1.5, 33.0, 4.0));
    // Carried stock under the Helix transition.
    assert_every_move_within_one_stepdown(&carried(Some(Entry3D::Helix), 4.0, 21.5, 1.5));
}

#[test]
fn a_lifted_ring_link_dives_only_into_a_column_the_level_above_opened() {
    use super::lifted_dive;
    use crate::approach::KEEP_DOWN_DIVE_REFUSAL;
    use crate::cl::PathBuilder;
    let p = params(Some(Entry3D::Arc), 4.0, 21.5);
    let e2 = Point2::new(10.0, 12.0);
    let refused = |fed_z: Option<f64>| {
        let mut b = PathBuilder::new(Point3::new(e2.x - 10.0, e2.y, fed_z.unwrap_or(p.clearance_z)));
        if let Some(z) = fed_z {
            b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, z), Some(p.feed));
        }
        assert!(lifted_dive(&mut b, &p, e2, 28.5, p.retract_z, Some(Entry3D::Arc), None));
        assert_eq!((b.at().x, b.at().y, b.at().z), (e2.x, e2.y, 28.5), "the dive stands on e2");
        b.notes().iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL))
    };
    // The level above (32.5) fed through e2: the column is open, one stepdown of stock.
    assert!(!refused(Some(32.5)), "a column the level above opened");
    // Nothing cut there, or cut only two stepdowns up: refused by name.
    assert!(refused(None), "no cut at e2");
    assert!(refused(Some(36.5)), "a cut two stepdowns up");
}

#[test]
fn a_lifted_ring_link_with_stock_solid_refuses_uncut_stock_above_one_stepdown() {
    use super::super::contour_stock_start::StockSolid;
    use super::lifted_dive;
    use crate::approach::KEEP_DOWN_DIVE_REFUSAL;
    use crate::cl::PathBuilder;
    use crate::geometry::cube;
    let e2 = Point2::new(10.0, 12.0);
    let refused_with = |min: Point3, max: Point3| {
        let mut p = params(Some(Entry3D::Arc), 4.0, 21.5);
        p.stock_solid = StockSolid::new(cube(min, max).facets.to_vec(), 0.0);
        assert!(p.stock_solid.is_some(), "valid stock solid");
        let mut b = PathBuilder::new(Point3::new(e2.x - 10.0, e2.y, p.clearance_z));
        assert!(lifted_dive(&mut b, &p, e2, 28.5, p.retract_z, Some(Entry3D::Arc), None));
        assert_eq!((b.at().x, b.at().y, b.at().z), (e2.x, e2.y, 28.5), "the dive stands on e2");
        b.notes().iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL))
    };
    let block = |top: f64| refused_with(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, top));
    // Dive onto Z 28.5 with stepdown 4: stock up to 32.5 is at most one stepdown.
    assert!(!block(32.5), "block top 32.5 is posted");
    assert!(block(32.6), "block top 32.6 is refused");
    assert!(block(36.5), "block top 36.5 is refused");
    // Tool radius 3: edge 0.05 mm inside the rim at e2.x + 3.
    let rim_edge = refused_with(Point3::new(e2.x + 2.95, 0.0, 0.0), Point3::new(20.0, 20.0, 36.5));
    assert!(rim_edge, "block to Z 36.5 with edge 0.05 mm inside the rim is refused");
}

#[test]
fn a_lifted_ring_link_refuses_stock_between_dive_open_grid_points() {
    use super::super::contour_stock_start::StockSolid;
    use super::lifted_dive;
    use crate::approach::KEEP_DOWN_DIVE_REFUSAL;
    use crate::cl::PathBuilder;
    use crate::geometry::cube;
    // Grid pitch is 0.1 * r = 0.3 mm and StockSolid pad is 0.01 mm: a lug on
    // [0.10, 0.20]^2 from e2 misses every grid point (stock.contains(p) is
    // false for all p), yet sits inside the tool disc within delta (0.212 mm)
    // of the grid point at e2.
    let e2 = Point2::new(10.0, 12.0);
    let mut p = params(Some(Entry3D::Arc), 4.0, 21.5);
    let lug = cube(Point3::new(e2.x + 0.10, e2.y + 0.10, 0.0), Point3::new(e2.x + 0.20, e2.y + 0.20, 36.5));
    p.stock_solid = StockSolid::new(lug.facets.to_vec(), 0.0);
    let mut b = PathBuilder::new(Point3::new(e2.x - 10.0, e2.y, p.clearance_z));
    assert!(lifted_dive(&mut b, &p, e2, 28.5, p.retract_z, Some(Entry3D::Arc), None));
    assert!(
        b.notes().iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL)),
        "stock strictly between grid points must still be refused via margin delta"
    );
}

#[test]
fn the_thin_last_level_dive_meets_at_most_one_stepdown() {
    // Stepdown 5, Bottom Z 16: the last level is 0.5 mm. The arc's lead
    // room is blocked there, and the room's dive point (3.45, 25.5) stands
    // 0.45 mm into the web beside the ring, which no level above cut on
    // this path: 20.5 mm of stock (24 mm under 9 mm carried, Bottom Z 14).
    // The stand-in dive lands at the lead-in's start instead, whose column
    // the level above opened (`opened_dive`).
    assert_every_move_within_one_stepdown(&params(Some(Entry3D::Arc), 5.0, 16.0));
    assert_every_move_within_one_stepdown(&carried(Some(Entry3D::Arc), 5.0, 14.0, 9.0));
}

#[path = "contour_dive_depth_tests.rs"]
mod dive;
