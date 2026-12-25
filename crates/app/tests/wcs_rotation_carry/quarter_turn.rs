//! #5603: a work frame turned a quarter turn about Z gives the same verify
//! findings as no turn - on a Bore with rings (fixed by #5651) and on a 2D
//! Contour that finishes the walls of seven pockets. #6233: the Bore also
//! verifies the same under turns with no exact sine (30, 45, -17.3 degrees).
//!
//! Provenance: our own made-up parts after the issue's steps; no vendor
//! material consulted.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetWcsOrigin};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{IDENTITY_Q, Mesh, Point3, Triangle, quat_from_euler};
use camcraft_app::links::{Approach, Link, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use crate::common::solid_part::{plate_cell, rect, walls};

/// The issue's D10 flat end mill.
const D10: &str = "EM-1000-4FL";

/// The issue's placement, the other quarter turns, and a G54 off the world
/// origin (the turn then carries the origin's shift too).
fn quarter_turns() -> Vec<([f64; 3], [f64; 4])> {
    #[allow(clippy::approx_constant)] // the issue's own rounded quaternion, as typed
    let issue = [0.0, 0.0, -0.7071068, 0.7071068];
    vec![
        ([0.0; 3], issue),
        ([0.0; 3], quat_from_euler(0.0, 0.0, 90f64.to_radians())),
        ([0.0; 3], quat_from_euler(0.0, 0.0, 180f64.to_radians())),
        ([12.3, -4.56, 7.0], quat_from_euler(0.0, 0.0, -90f64.to_radians())),
    ]
}

fn crossing(w: &Warning) -> bool {
    matches!(w, Warning::Crossing { .. })
}

/// A world with the issue's 120 x 80 x 40 box stock, the D10, and the G54
/// at `origin` turned by `rot`.
fn d10_world(origin: [f64; 3], rot: [f64; 4]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == D10).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, D10, tool).expect("add tool"));
    let pos = Point3::new(origin[0], origin[1], origin[2]);
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos, rot }).expect("place G54"));
    (world, h)
}

/// Generate `params` as op `name` from `src`: its verify warnings.
fn generate(world: &World, h: &mut History, name: &str, src: SrcRef, params: OpParams) -> Vec<Warning> {
    h.execute(world, CreateOperation::new(world, name, D10, src, params).expect("create op"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    assert_eq!(operation::status_of(world, &e), OpStatus::Ok, "{name}");
    let tp = model::toolpath_of(world, &e).expect("toolpath");
    assert!(!tp.path.moves.is_empty(), "{name} cuts");
    tp.warnings
}

/// A Bore whose D10 rings link at depth, on a bore 20 deep in the middle
/// of the block: the rough takes 2 a level leaving 0.3, the finish 14 a
/// level. Its rings start on the keep-down link back to the centre, so the
/// path touches itself exactly there; the ring law of #7576 refuses that
/// return where it crosses a ring, and the tool lifts instead. At the
/// issue's radius 29 the wall ring stands 23.7 out (rough) and 24 (finish):
/// six rings, even; at 30.3 the wall stands 25 and 25.3 out: seven rings,
/// odd.
fn ring_bore(hole_radius: f64, climb: bool, stepdown: f64, stock_to_leave: f64) -> OpParams {
    OpParams::Bore {
        entry: Entry3D::Helix,
        pass_start: Default::default(),
        break_through: None,
        strategy: Default::default(),
        links: Links {
            level: Link::KeepDown,
            pass: Link::KeepDown,
            approach: Approach { helix_angle: 4.5, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        clearance_z: Height::fixed(50.0),
        retract_z: Some(Height::fixed(43.0)),
        top_z: Height::fixed(40.0),
        bottom_z: Some(Height::fixed(20.0)),
        stock_to_leave,
        stepdown,
        feed: 2400.0,
        plunge_feed: 800.0,
        climb,
        tolerance: 0.01,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: hole_radius, entry_z: 40.0, floor_z: 20.0, through: false, stepped: false }],
        picks: Default::default(),
    }
}

/// The rough and the finish Bore under the G54 at `origin` turned by `rot`:
/// each op's verify warnings.
fn ring_bores_under(origin: [f64; 3], rot: [f64; 4], hole_radius: f64, climb: bool) -> Vec<Vec<Warning>> {
    let (world, mut h) = d10_world(origin, rot);
    [("Rough", 2.0, 0.3), ("Finish", 14.0, 0.0)]
        .into_iter()
        .map(|(name, stepdown, leave)| generate(&world, &mut h, name, SrcRef::Stock, ring_bore(hole_radius, climb, stepdown, leave)))
        .collect()
}

/// Verify gives a Bore's rings the same findings under a work frame turned
/// a quarter turn about Z as with no turn. The turn must carry the path
/// exactly: in f64 a quarter turn's cosine reads 6e-17, and that rounding
/// moved each ring's end a hair across the link it touches, which the
/// crossing law read as "feed moves cross in XY at shared depth".
#[test]
fn ring_bores_verify_the_same_under_a_quarter_turned_wcs() {
    let unturned = ring_bores_under([0.0; 3], IDENTITY_Q, 29.0, true);
    assert!(unturned.iter().all(|w| !w.iter().any(crossing)), "unturned: {unturned:?}");
    let turns = quarter_turns();
    let turned: Vec<_> = turns.iter().map(|&(origin, rot)| ring_bores_under(origin, rot, 29.0, true)).collect();
    assert_eq!(turned, vec![unturned; turns.len()], "G54s {turns:?}");
}

/// #6233: turns about Z with no exact sine or cosine (30, 45 and -17.3
/// degrees, one with a G54 off the world origin). No snap can carry these
/// exactly, so each ring's end lands a rounding off the link back to the
/// centre; verify must still read that as the touch it is.
#[test]
fn ring_bores_verify_the_same_under_an_off_quarter_turned_wcs() {
    let unturned = ring_bores_under([0.0; 3], IDENTITY_Q, 29.0, true);
    assert!(unturned.iter().all(|w| !w.iter().any(crossing)), "unturned: {unturned:?}");
    for (origin, deg) in [([0.0; 3], 30.0), ([0.0; 3], 45.0), ([12.3, -4.56, 7.0], -17.3f64)] {
        let turned = ring_bores_under(origin, quat_from_euler(0.0, 0.0, deg.to_radians()), 29.0, true);
        assert_eq!(turned, unturned, "G54 at {origin:?} turned {deg} degrees");
    }
}

/// #7576 (review): the ring law's pin at an even and an odd ring count,
/// in climb and conventional. The unturned bores verify with no crossing;
/// a turn of 30 degrees - no exact sine - gives the same warnings as no
/// turn, at each combination. The even count is the issue's fixture (six
/// rings), the odd one a radius whose wall stands seven rings out.
#[test]
fn ring_bores_verify_the_same_at_an_even_and_an_odd_ring_count() {
    for (radius, climb) in [(29.0, true), (29.0, false), (30.3, true), (30.3, false)] {
        let unturned = ring_bores_under([0.0; 3], IDENTITY_Q, radius, climb);
        assert!(
            unturned.iter().all(|w| !w.iter().any(crossing)),
            "radius {radius} climb {climb} unturned: {unturned:?}"
        );
        let turned = ring_bores_under([0.0; 3], quat_from_euler(0.0, 0.0, 30.0f64.to_radians()), radius, climb);
        assert_eq!(turned, unturned, "radius {radius} climb {climb}");
    }
}

/// The block's top, and the pockets' floor 10 below it.
const TOP: f64 = 40.0;
const FLOOR: f64 = 30.0;

/// The 120 x 80 x [0, 40] block, centred on the origin, as eight 30 x 40
/// cells; seven of them hold a 22.5 x 30 pocket to `FLOOR`. A pocket has its
/// cell's shape, so each cell's faces meet the cells beside it vertex to
/// vertex and the shell stays closed.
fn seven_pockets() -> Mesh {
    let xs = [-60.0, -30.0, 0.0, 30.0, 60.0];
    let ys = [-40.0, 0.0, 40.0];
    // The outline ccw with every cell corner on it.
    let mut outline: Vec<(f64, f64)> = xs.iter().map(|&x| (x, -40.0)).collect();
    outline.push((60.0, 0.0));
    outline.extend(xs.iter().rev().map(|&x| (x, 40.0)));
    outline.push((-60.0, 0.0));
    let mut f: Vec<Triangle> = Vec::new();
    walls(&outline, 0.0, TOP, true, &mut f);
    for (k, (x, y)) in ys.windows(2).flat_map(|r| xs.windows(2).map(move |c| (c[0], r[0]))).enumerate() {
        let cell = rect(x, y, x + 30.0, y + 40.0);
        let pocket = rect(x + 3.75, y + 5.0, x + 26.25, y + 35.0);
        plate_cell(&cell, (k < 7).then_some((pocket.as_slice(), FLOOR)), 0.0, TOP, &mut f);
    }
    Mesh::from_facets(f)
}

/// The floors of the seven pockets: every planar face at `FLOOR` facing
/// up. A Contour on a floor follows the walls around it.
fn pocket_floors(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let floors: Vec<GeoSel> = f
        .faces
        .iter()
        .filter(|fa| {
            fa.normal[2] > 0.99
                && fa.loops.iter().flat_map(|l| l.verts.iter()).all(|&v| f.verts.get(v as usize).is_some_and(|p| (p[2] - FLOOR).abs() < 1e-9))
        })
        .map(|fa| GeoSel { entity: "part".into(), feature: FeatureSel::Face(fa.id) })
        .collect();
    assert_eq!(floors.len(), 7, "the seven pocket floors");
    floors
}

/// A 2D Contour that finishes the pocket walls from the top to the floor,
/// 2.5 a level, with `lead`, its levels and passes linked by `links`.
fn wall_contour(lead: Lead, links: Links) -> OpParams {
    OpParams::Contour {
        tilt: None,
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Height::fixed(43.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 2.5,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// The wall Contour with each kind of lead, each once with planar links and
/// once kept down at depth, under the G54 at `origin` turned by `rot`: each
/// op's verify warnings.
fn wall_contours_under(origin: [f64; 3], rot: [f64; 4]) -> Vec<Vec<Warning>> {
    let (world, mut h) = d10_world(origin, rot);
    h.execute(&world, ImportModel::from_mesh("part", seven_pockets()));
    let kept_down = Links { level: Link::KeepDown, pass: Link::KeepDown, ..Links::PLANAR };
    let leads = [Lead::None, Lead::Arc { radius: 3.0 }, Lead::Tangential { radius: 2.0 }, Lead::Linear { length: 3.0 }, Lead::Perpendicular { length: 3.0 }];
    let mut out = Vec::new();
    for (k, lead) in leads.into_iter().enumerate() {
        for (j, links) in [Links::PLANAR, kept_down].into_iter().enumerate() {
            let name = format!("Walls {k}.{j}");
            out.push(generate(&world, &mut h, &name, SrcRef::Selection(pocket_floors(&world)), wall_contour(lead, links)));
        }
    }
    out
}

/// Verify gives a 2D Contour on the walls of seven pockets the same
/// findings under a work frame turned a quarter turn about Z as with no
/// turn. The issue reported 2 crossings on such a Contour at a -90 turn.
/// Without the exact quarter turn of #5651 this pin fails too: the
/// perpendicular lead kept down at depth then reads 1 crossing at +90 and
/// at 180. It does not reproduce the issue's -90 findings (#6234).
#[test]
fn pocket_wall_contour_verifies_the_same_under_a_quarter_turned_wcs() {
    let unturned = wall_contours_under([0.0; 3], IDENTITY_Q);
    assert!(unturned.iter().all(|w| !w.iter().any(crossing)), "unturned: {unturned:?}");
    let turns = quarter_turns();
    let turned: Vec<_> = turns.iter().map(|&(origin, rot)| wall_contours_under(origin, rot)).collect();
    assert_eq!(turned, vec![unturned; turns.len()], "G54s {turns:?}");
}
