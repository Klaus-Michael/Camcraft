//! #5572: a Circular whose centre is off the micron grid by half a
//! micron lifted its ring links to the retract plane and came back down
//! with a plunge in place of the ramp it was asked for. The area that
//! certifies the links is a region on the micron grid; the rings are
//! exact. A ring start that the grid rounded to the outside of that
//! area failed the chord proof. These pin the same path for a centre on
//! and off the grid: the rings link in plane within a level, every entry
//! ramps, and a level return that crosses a ring lifts by the ring law
//! (#7576) - named, never a silent feed through the rings.
//!
//! Provenance: our own fixture (the issue's numbers: R15 hole, Ø10 flat
//! end mill, stepover 4, stepdown 3, Z0 to Z-9, ramp entry), specced from
//! the Prime Directive; no vendor material.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, levels cert).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CircularParams, circular};

/// The issue's hole: R15 about (-20, 0), a Ø10 cutter, rings R10, 6, 2.
fn params(center: Point2, radius: f64, stepover: f64, links: Links, retract: Option<f64>) -> CircularParams {
    CircularParams {
        pass_start: Default::default(),
        links,
        center,
        radius,
        vault: false,
        bottom_z: -9.0,
        top_z: 0.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover,
        stepdown: 3.0,
        clearance_z: 10.0,
        retract_z: retract,
        feed: 800.0,
        plunge_feed: 400.0,
        climb: true,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
    }
}

/// The generator ignores its region; any closed area serves.
fn any_region() -> Region {
    let sq = |x: f64, y: f64| Point2::new(x, y);
    Region::new(vec![Loop::new(vec![sq(-60.0, -50.0), sq(40.0, -50.0), sq(40.0, 50.0), sq(-60.0, 50.0)]).unwrap()])
        .unwrap()
}

fn cut(p: &CircularParams) -> Toolpath {
    circular(&any_region(), p).expect("a legal hole")
}

/// Every downward axial plunge of the path.
fn plunges(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z < m.from.z - 1e-9).count()
}

/// The notes a lifted ring link writes (the link and the entry stand-in).
fn lift_notes(t: &Toolpath) -> Vec<&String> {
    t.notes
        .iter()
        .filter(|n| n.contains("lifted Circular ring link") || n.contains("the tool lifted to the"))
        .collect()
}

/// The off-grid path is the on-grid path moved by the offset: the same
/// moves of the same kinds, each end within a few microns.
fn same_path(on: &Toolpath, off: &Toolpath, d: Point2, what: &str) {
    assert_eq!(on.moves.len(), off.moves.len(), "{what}: the same number of moves");
    for (i, (a, b)) in on.moves.iter().zip(&off.moves).enumerate() {
        assert_eq!(a.kind, b.kind, "{what}: move {i} has the same kind");
        let (dx, dy, dz) = (b.to.x - d.x - a.to.x, b.to.y - d.y - a.to.y, b.to.z - a.to.z);
        assert!(dx.abs() < 5e-6 && dy.abs() < 5e-6 && dz.abs() < 5e-6, "{what}: move {i} ends at the same place");
    }
}

fn assert_ramped(t: &Toolpath, what: &str) {
    assert_eq!(plunges(t), 0, "{what}: a requested ramp must not become a plunge; notes {:?}", t.notes);
    // #7576: the level return of this ramp-entry hole crosses the rings
    // between, so the ring law lifts it and names the lift; no other
    // lift may appear, and the rings still link in plane within a level.
    let lifts = lift_notes(t);
    assert!(!lifts.is_empty(), "{what}: a level return crosses the rings, so a ring-law lift is named: {:?}", t.notes);
    for n in lifts {
        assert!(n.contains("crossed the rings of the hole"), "{what}: only a ring-law lift may lift: {n}");
    }
}

/// The reported case: centre (-20.0000015, 0) gives the path of (-20, 0).
#[test]
fn an_off_grid_circular_centre_links_its_rings_in_plane_and_ramps() {
    for (links, retract) in [(Links::default(), None), (Links::default(), Some(5.0)), (Links::PLANAR, None)] {
        let on = cut(&params(Point2::new(-20.0, 0.0), 15.0, 4.0, links, retract));
        assert_ramped(&on, "on the grid");
        let c = Point2::new(-20.000_001_5, 0.0);
        let off = cut(&params(c, 15.0, 4.0, links, retract));
        assert_ramped(&off, "the reported centre");
        same_path(&on, &off, Point2::new(c.x + 20.0, 0.0), "the reported centre");
    }
}

/// The control: a centre on the grid ramps and links in plane.
#[test]
fn an_on_grid_circular_centre_links_its_rings_in_plane_and_ramps() {
    for center in [Point2::new(-20.0, 0.0), Point2::new(-20.000_001, 0.0), Point2::new(3.5, -7.25)] {
        for (radius, stepover) in [(15.0, 4.0), (21.0, 3.0)] {
            let t = cut(&params(center, radius, stepover, Links::default(), None));
            assert_ramped(&t, &format!("centre {center:?}, R{radius}, stepover {stepover}"));
        }
    }
}

/// Centres a fraction of a micron to five microns off the grid, in X,
/// in Y and on the diagonal, for several radii and ring counts: every
/// one links its rings in plane, ramps, and keeps the on-grid path.
#[test]
fn off_grid_circular_centres_keep_the_on_grid_path() {
    let um = 1e-6;
    let offsets = [0.1, 0.4, 0.5, 0.500_000_1, 0.6, 1.0, 1.5, 2.5, 3.5, 5.0];
    for base in [Point2::new(-20.0, 0.0), Point2::new(7.0, 12.0)] {
        for (radius, stepover) in [(15.0, 4.0), (12.5, 2.0), (30.0, 4.5)] {
            let on = cut(&params(base, radius, stepover, Links::default(), None));
            assert_ramped(&on, &format!("{base:?} R{radius}"));
            for s in offsets.iter().flat_map(|&o| [o, -o]) {
                for d in [Point2::new(s * um, 0.0), Point2::new(0.0, s * um), Point2::new(s * um, -s * um)] {
                    let c = Point2::new(base.x + d.x, base.y + d.y);
                    let what = format!("centre {:?} + ({:.7}, {:.7}) um, R{radius}, stepover {stepover}", base, d.x / um, d.y / um);
                    let off = cut(&params(c, radius, stepover, Links::default(), None));
                    assert_ramped(&off, &what);
                    same_path(&on, &off, d, &what);
                }
            }
        }
    }
}

/// A link that the ring law truly cannot prove still lifts, on and off
/// the grid: a step wider than the swath of the ring law (0.9 of the
/// cutter radius) leaves uncut stock, and the path names the lift.
#[test]
fn a_blocked_off_grid_circular_ring_link_still_lifts() {
    for center in [Point2::new(-20.0, 0.0), Point2::new(-20.000_001_5, 0.0)] {
        let t = cut(&params(center, 15.0, 4.8, Links::PLANAR, None));
        let named = t.notes.iter().any(|n| n.contains("lifted") && n.contains("uncut stock with the full tool width"));
        assert!(named, "{center:?}: the lift between the rings is named: {:?}", t.notes);
    }
}
