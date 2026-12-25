//! #8810: the second dive of a level (the link from the entry is not
//! clear at depth) goes over carried stock, not through it, in each 2D
//! kind that the application gives a carried top: 2D Pocket, 2D Offset and
//! Circular here (2D Adaptive runs the same descent). These kinds take
//! the #8810 stamp salt because of this change (`stamp_8810`).
//!
//! Gate map: covers camcraft_motion::machining2d (descent, descent_dive,
//! start_plane, circular).
//!
//! Provenance: our own fixtures; the shop rule never to rapid into uncut
//! stock. No vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, PocketParams, PocketStrategy, circular, pocket};

const TOP: f64 = 6.0;
const RETRACT: f64 = 8.0;
/// The stock that stands over the Top and over the retract plane.
const CARRIED: f64 = 10.0;
const CLEARANCE: f64 = 20.0;

fn area(loops: &[&[(f64, f64)]]) -> Region {
    let ring = |p: &&[(f64, f64)]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring");
    Region::new(loops.iter().map(ring).collect()).expect("area")
}

fn links(transition: Option<Entry3D>, material_top: Option<f64>) -> Links {
    let mut k = Links { level: Link::Clearance, pass: Link::Clearance, transition, ..Links::PLANAR };
    k.approach.center_cutting = true;
    k.approach.material_top = material_top;
    k
}

fn pocket_of(strategy: PocketStrategy, helix_radius: f64, links: Links) -> PocketParams {
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: 6.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: CLEARANCE,
        retract_z: Some(RETRACT),
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        entry: Entry3D::Ramp,
        helix_radius,
        optimal_load: 0.4,
        blend_turns: false,
    }
}

/// The lowest traverse (a rapid with a run in XY) of a path that takes the
/// second dive.
fn lowest_traverse(path: &Toolpath) -> f64 {
    assert!(path.notes.iter().any(|n| n.contains("a second dive at the pass start")), "the case takes the second dive: {:?}", path.notes);
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y))
        .map(|m| m.from.z.min(m.to.z))
        .fold(f64::INFINITY, f64::min)
}

/// Over carried stock no traverse is under its top; with none, the second
/// dive keeps the retract plane.
fn assert_clears_carried(kind: &str, path: impl Fn(Option<f64>) -> Toolpath) {
    let z = lowest_traverse(&path(Some(CARRIED)));
    assert!(z >= CARRIED, "{kind}: a traverse at Z {z:.3} is in the stock that stands to Z {CARRIED}");
    let z = lowest_traverse(&path(None));
    assert!((z - RETRACT).abs() < 1e-9, "{kind}: with no carried stock the plane is the retract plane, not Z {z:.3}");
}

#[test]
fn a_zigzag_pocket_crosses_over_carried_stock_to_its_second_dive() {
    // The first row starts in a narrow leg; the helix fits the wide room only.
    let u = area(&[&[(0.0, 0.0), (6.4, 0.0), (6.4, 24.0), (12.4, 24.0), (12.4, 0.0), (26.4, 0.0), (26.4, 31.0), (0.0, 31.0)]]);
    assert_clears_carried("2D Pocket", |mat| {
        pocket(&u, &pocket_of(PocketStrategy::Zigzag, 1.5, links(Some(Entry3D::Helix), mat))).expect("pocket")
    });
}

#[test]
fn offset_rings_cross_over_carried_stock_to_their_second_dive() {
    let holed = area(&[
        &[(31.0, 22.1), (0.0, 22.1), (0.0, 0.0), (31.0, 0.0)],
        &[(12.4, 11.8), (15.4, 11.8), (15.4, 8.8), (12.4, 8.8)],
    ]);
    assert_clears_carried("2D Offset", |mat| {
        pocket(&holed, &pocket_of(PocketStrategy::OffsetRings, 2.9, links(Some(Entry3D::Helix), mat))).expect("offset")
    });
}

#[test]
fn circular_crosses_over_carried_stock_to_its_second_dive() {
    let plate = area(&[&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]]);
    assert_clears_carried("Circular", |mat| {
        let p = CircularParams {
            pass_start: PassStart::Auto,
            links: links(Some(Entry3D::Helix), mat),
            center: Point2::new(0.0, 0.0),
            radius: 10.817_684_497_684_24,
            vault: false,
            bottom_z: 0.0,
            top_z: TOP,
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            stepover: 0.328_754_223_696_887_5,
            stepdown: 3.0,
            clearance_z: CLEARANCE,
            retract_z: Some(RETRACT),
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 0.916_584_880_743_175_8,
        };
        circular(&plate, &p).expect("circular")
    });
}
