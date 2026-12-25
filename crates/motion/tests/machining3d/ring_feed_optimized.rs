//! The Offset rings of an adaptive 3D
//! level run at the ring law's feed (the op feed without the raise for a
//! thin chip), and nothing after or beside the rings puts the raised feed
//! back - not "Feed optimization", not a link, an entry or a lead-out of
//! the level. Measured before: ring law F1308, runs up to F3000.
//!
//! Gate map: covers camcraft_motion::machining3d (feed, ring_feed3d, ladder).
//! Provenance: our own stepped pocket and our own laws.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, optimize_feed, pocket3d_offset_prev};

const FEED: f64 = 3000.0;
const LOAD: f64 = 0.05;

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

/// A floor at Z 4 between two walls that stand to the top.
fn part() -> (Vec<Triangle>, Region) {
    let mut tris = box_facets([-25.0, -20.0, 0.0], [25.0, 20.0, 4.0]);
    tris.extend(box_facets([19.0, -20.0, 4.0], [25.0, 20.0, 10.0]));
    tris.extend(box_facets([-25.0, -20.0, 4.0], [-19.0, 20.0, 10.0]));
    let corners = [(-25.0, -20.0), (25.0, -20.0), (25.0, 20.0), (-25.0, 20.0)].map(|(x, y)| Point2::new(x, y));
    (tris, Region::new(vec![Loop::new(corners.to_vec()).expect("loop")]).expect("region"))
}

fn params(entry: Entry3D) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 10.0,
        bottom_z: 4.0,
        stepdown: 3.0,
        feed: FEED,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: Some(14.0),
        entry,
        helix_radius: 1.2,
        optimal_load: LOAD,
        links: Links::ROUGH3D,
    }
}

fn ring_law() -> f64 {
    FEED * camcraft_tools::cutting::thinning_factor(LOAD)
}

/// The shell levels of the part: every level is Offset rings.
fn rings(entry: Entry3D) -> (Toolpath, Vec<Triangle>, Region, Pocket3DParams) {
    let ((facets, region), p) = (part(), params(entry));
    let path = pocket3d_offset_prev(&facets, &region, &p, None).expect("the shell levels cut");
    assert!(path.notes.iter().any(|n| n.contains("the offset shells cut Offset rings")), "the fixture cuts rings: {:?}", path.notes);
    (path, facets, region, p)
}

#[test]
fn every_feed_move_of_a_ring_level_runs_at_most_at_the_ring_law() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        let (path, ..) = rings(entry);
        let fast: Vec<(f64, f64)> = path
            .moves
            .iter()
            .filter(|m| m.feed.is_some_and(|f| f > ring_law() + 1e-6))
            .map(|m| ((m.to.x - m.from.x).hypot(m.to.y - m.from.y), m.feed.unwrap_or(0.0)))
            .collect();
        assert!(fast.is_empty(), "{entry:?}: {} feed moves over the ring law F{:.0} (length, feed): {:?}", fast.len(), ring_law(), &fast[..fast.len().min(6)]);
    }
}

#[test]
fn feed_optimization_never_runs_a_move_faster_than_its_own_feed() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        let (path, facets, region, p) = rings(entry);
        let out = optimize_feed(&path, &facets, &region, &p).expect("the feed pass runs");
        assert_eq!(out.moves.len(), path.moves.len());
        let mut raised = (0usize, 0.0f64);
        let mut slowed = 0usize;
        for (own, now) in path.moves.iter().zip(&out.moves) {
            assert_eq!((own.kind, own.from, own.to), (now.kind, now.from, now.to), "the geometry stays");
            match (own.feed, now.feed) {
                (Some(a), Some(b)) if b > a + 1e-9 => raised = (raised.0 + 1, raised.1 + (own.to.x - own.from.x).hypot(own.to.y - own.from.y)),
                (Some(a), Some(b)) if b < a - 1e-9 => slowed += 1,
                (a, b) => assert_eq!(a.is_some(), b.is_some()),
            }
            if own.kind == MoveKind::Feed {
                assert!(now.feed.is_some_and(|f| f <= ring_law() + 1e-6), "{entry:?}: F{:?} over the ring law F{:.0}", now.feed, ring_law());
            }
        }
        assert_eq!(raised.0, 0, "{entry:?}: {:.0} mm raised over the move's own feed", raised.1);
        assert!(slowed > 0, "{entry:?}: the option still slows the heavy bites");
    }
}
