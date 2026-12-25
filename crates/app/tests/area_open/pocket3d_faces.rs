//! The 3D Pocket and a face selection (#5184): the picked floor limits
//! where the pocket clears - the tool keeps inside the footprint of the
//! picked face - and a pick that cannot limit the clearing (a wall seen
//! edge-on) is refused by name, never read as the whole model. A 3D
//! Pocket on the whole entity still clears every pocket. The fixture is
//! a 100 x 60 x 20 block centred on the origin in XY, with two blind
//! pockets 5 mm deep: the left at X -40..-20, the right at X 10..40,
//! both Y -10..10.
//! Gate map: covers app::operation (finish_picks, generate: the 3D
//! Pocket arm).
//! Provenance: this suite's original fixture; the law is the Prime
//! Directive's "correct, or visibly refused".

use super::*;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::links::Links;

const FLOOR: f64 = 15.0;
const TOP: f64 = 20.0;

/// Solid cells of the grid, meshed by their boundary faces (outward wound).
fn voxel_mesh(xs: &[f64], ys: &[f64], zs: &[f64], solid: impl Fn(usize, usize, usize) -> bool) -> Mesh {
    let (nx, ny, nz) = (xs.len() - 1, ys.len() - 1, zs.len() - 1);
    let at = |i: isize, j: isize, k: isize| {
        let inside = |v: isize, n: usize| v >= 0 && (v as usize) < n;
        inside(i, nx) && inside(j, ny) && inside(k, nz) && solid(i as usize, j as usize, k as usize)
    };
    let mut f = Vec::new();
    let mut quad = |c: [Point3; 4], n: [f64; 3]| {
        let (u, v) = ([c[1].x - c[0].x, c[1].y - c[0].y, c[1].z - c[0].z], [c[2].x - c[0].x, c[2].y - c[0].y, c[2].z - c[0].z]);
        let cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let c = if cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0 { c } else { [c[3], c[2], c[1], c[0]] };
        f.push(Triangle::new(c[0], c[1], c[2]));
        f.push(Triangle::new(c[0], c[2], c[3]));
    };
    let p = Point3::new;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                if !solid(i, j, k) {
                    continue;
                }
                let (x0, x1, y0, y1, z0, z1) = (xs[i], xs[i + 1], ys[j], ys[j + 1], zs[k], zs[k + 1]);
                let (ii, jj, kk) = (i as isize, j as isize, k as isize);
                if !at(ii - 1, jj, kk) {
                    quad([p(x0, y0, z0), p(x0, y1, z0), p(x0, y1, z1), p(x0, y0, z1)], [-1.0, 0.0, 0.0]);
                }
                if !at(ii + 1, jj, kk) {
                    quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)], [1.0, 0.0, 0.0]);
                }
                if !at(ii, jj - 1, kk) {
                    quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)], [0.0, -1.0, 0.0]);
                }
                if !at(ii, jj + 1, kk) {
                    quad([p(x0, y1, z0), p(x1, y1, z0), p(x1, y1, z1), p(x0, y1, z1)], [0.0, 1.0, 0.0]);
                }
                if !at(ii, jj, kk - 1) {
                    quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)], [0.0, 0.0, -1.0]);
                }
                if !at(ii, jj, kk + 1) {
                    quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)], [0.0, 0.0, 1.0]);
                }
            }
        }
    }
    Mesh::from_facets(f)
}

/// The block with its two blind pockets (cells 1 and 3 of the X grid, row 1 of Y).
fn two_pockets() -> World {
    let xs = [-50.0, -40.0, -20.0, 10.0, 40.0, 50.0];
    let ys = [-30.0, -10.0, 10.0, 30.0];
    let mesh = voxel_mesh(&xs, &ys, &[0.0, FLOOR, TOP], |i, j, k| !(k == 1 && j == 1 && (i == 1 || i == 3)));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

/// The face of the part whose facets all satisfy `on`.
fn face_where(world: &World, on: impl Fn(&Point3) -> bool) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("part");
    let fs = model::features_of(world, &e).expect("features");
    let tris = model::facets_of(world, &e).expect("facets");
    let face = fs
        .faces
        .iter()
        .find(|face| !face.facets.is_empty() && face.facets.iter().all(|&i| [tris[i as usize].a, tris[i as usize].b, tris[i as usize].c].iter().all(&on)))
        .expect("the face is in the model");
    GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }
}

fn pocket3d() -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: true,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The X span of the cutting moves' tool centres.
fn x_span(t: &Toolpath) -> (f64, f64) {
    let xs: Vec<f64> = feeds(t).iter().map(|p| p.x).collect();
    (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// The issue's reading: the left floor picked, the cut stays in the left
/// pocket (tool centres X -35..-25 for the 10 mm tool); it ran X -35..35.
#[test]
fn a_picked_pocket_floor_limits_the_clearing_to_that_pocket() {
    let world = two_pockets();
    let floor = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x < -19.0);
    let o = op(SrcRef::Selection(vec![floor]), pocket3d(), AreaControls::default());
    let (path, _) = run(&world, &o).unwrap_or_else(|e| panic!("the picked pocket generates: {e}"));
    let (lo, hi) = x_span(&path);
    assert!(hi <= -20.0 - R + 0.05, "the cut leaves the left pocket: max X {hi}");
    assert!((-40.0 + R - 0.05..-30.0).contains(&lo), "the left pocket is cleared: min X {lo}");
}

/// No pick: the whole model is cleared as before - both pockets.
#[test]
fn a_3d_pocket_with_no_picks_still_clears_every_pocket() {
    let world = two_pockets();
    let o = op(SrcRef::Entity("part".into()), pocket3d(), AreaControls::default());
    let (path, _) = run(&world, &o).unwrap_or_else(|e| panic!("the whole model generates: {e}"));
    let (lo, hi) = x_span(&path);
    assert!(lo < -30.0 && hi > 30.0, "both pockets are cleared: X {lo}..{hi}");
}

const LEDGE: f64 = 28.0;
const LEDGE_TOP: f64 = 30.0;
/// The wall of the ledge (Y) and its open edge, the block's own side.
const WALL_Y: f64 = 22.0;
const OPEN_Y: f64 = 30.0;

/// #5678: a 100 x 60 x 30 block with a ledge 8 wide and 2 deep along its
/// +Y side, open to the air at Y 30 and at both ends; narrower than the
/// 10 mm tool.
fn ledge() -> World {
    ledge_from(WALL_Y)
}

/// The same block with its ledge's wall at `wall_y`.
fn ledge_from(wall_y: f64) -> World {
    let mesh = voxel_mesh(&[-50.0, 50.0], &[-30.0, wall_y, OPEN_Y], &[0.0, LEDGE, LEDGE_TOP], |_, j, k| !(k == 1 && j == 1));
    block_world(mesh)
}

/// The world of a 100 x 60 x 30 block `mesh`, its stock and the tool.
fn block_world(mesh: Mesh) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: LEDGE_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

/// The ledge's floor picked, cleared in two levels, under `offset`.
fn ledge_op(world: &World, offset: f64) -> Operation {
    let floor = face_where(world, |p| (p.z - LEDGE).abs() < 1e-9);
    let mut params = pocket3d();
    if let OpParams::Pocket3D { top_z, bottom_z, stepdown, .. } = &mut params {
        *top_z = Height::fixed(LEDGE_TOP);
        *bottom_z = Height::fixed(LEDGE);
        *stepdown = 1.0;
    }
    op(SrcRef::Selection(vec![floor]), params, AreaControls { offset, ..Default::default() })
}

/// The Y span of the cutting moves' tool centres below the block's top.
fn y_span(t: &Toolpath) -> (f64, f64) {
    let ys: Vec<f64> = feeds(t).iter().filter(|p| p.z < LEDGE_TOP - 1e-6).map(|p| p.y).collect();
    (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// The least distance (mm) from a cutting centre below the block's top to
/// the solid that stands above the ledge (X -50..50, Y -30..`WALL_Y`): 0
/// for a centre inside it. Under the tool radius is a gouge.
fn wall_gap(t: &Toolpath) -> f64 {
    wall_gap_from(t, WALL_Y)
}

/// `wall_gap` with the ledge's wall at `wall_y`.
fn wall_gap_from(t: &Toolpath, wall_y: f64) -> f64 {
    let gap = |p: &Point3| ((p.x.abs() - 50.0).max(0.0)).hypot((p.y - wall_y).max(-30.0 - p.y).max(0.0));
    feeds(t).iter().filter(|p| p.z < LEDGE_TOP - 1e-6).map(gap).fold(f64::INFINITY, f64::min)
}

/// #5678, the issue's reading: the picked ledge with a positive Boundary
/// offset was refused "too narrow". The offset grows the selection's
/// footprint: the centre runs out to the grown edge less a radius, and
/// the block still holds the cutter a radius off - along the ledge's
/// wall, and round its ends where the grown footprint passes them.
#[test]
fn a_positive_offset_grows_a_picked_open_ledge() {
    let world = ledge();
    let off = 12.0;
    let (path, _) = run(&world, &ledge_op(&world, off)).unwrap_or_else(|e| panic!("the picked ledge generates under +{off}: {e}"));
    let (lo, hi) = y_span(&path);
    assert!((OPEN_Y + off - R - 0.3..=OPEN_Y + off - R + 0.05).contains(&hi), "the centre reaches the grown edge: max Y {hi}");
    assert!(lo >= WALL_Y - off + R - 0.05, "the offset bounds the wall side: min Y {lo}");
    assert!(wall_gap(&path) >= R - 0.05, "the cutter stays a radius off the block: {}", wall_gap(&path));
    let (x_lo, x_hi) = x_span(&path);
    assert!(x_lo >= -50.0 - off + R - 0.05 && x_hi <= 50.0 + off - R + 0.05, "the offset bounds the ends: X {x_lo}..{x_hi}");
}

/// #5678: a small positive offset never ends narrower than no offset.
/// With none, the open-edge law (#5181) carries the centre past the open
/// edge; +1 mm alone would leave 9 mm for the 10 mm tool.
#[test]
fn a_small_positive_offset_keeps_the_open_edge_growth() {
    let world = ledge();
    let (plain, _) = run(&world, &ledge_op(&world, 0.0)).unwrap_or_else(|e| panic!("the picked ledge generates with no offset: {e}"));
    let (path, _) = run(&world, &ledge_op(&world, 1.0)).unwrap_or_else(|e| panic!("the picked ledge generates under +1: {e}"));
    let ((_, plain_hi), (_, hi)) = (y_span(&plain), y_span(&path));
    assert!(plain_hi > OPEN_Y, "with no offset the centre passes the open edge: max Y {plain_hi}");
    assert!(hi >= plain_hi - 0.05, "+1 reaches as far as no offset: max Y {hi} against {plain_hi}");
    assert!(wall_gap(&path) >= R - 0.05 && wall_gap(&plain) >= R - 0.05, "the cutter stays a radius off the block: {}, {}", wall_gap(&path), wall_gap(&plain));
}

/// #5678 (PR #5997 quick pass): an open ledge 2 mm wide - under half
/// the radius of the 10 mm tool - was refused as a narrow notch before
/// the offset's growth was read. With no offset (and under a +1 that still
/// leaves no room) it stays refused by name; +12 gives the cutter room
/// past the open side, so the ledge is cleared and the block still holds
/// the cutter a radius off.
#[test]
fn a_positive_offset_clears_an_open_ledge_narrower_than_half_the_radius() {
    let wall_y = OPEN_Y - 2.0;
    let world = ledge_from(wall_y);
    for off in [0.0, 1.0] {
        let e = run(&world, &ledge_op(&world, off)).map(|_| ()).expect_err("no room for the cutter");
        assert!(e.contains("open notch") && e.contains("narrower than"), "+{off}: refused by name: {e}");
    }
    let off = 12.0;
    let (path, _) = run(&world, &ledge_op(&world, off)).unwrap_or_else(|e| panic!("the narrow ledge generates under +{off}: {e}"));
    let (lo, hi) = y_span(&path);
    assert!(lo <= wall_y + R + 0.05, "the cutter reaches the ledge's wall: min Y {lo}");
    assert!(hi <= OPEN_Y + off - R + 0.05, "the offset bounds the open side: max Y {hi}");
    assert!(wall_gap_from(&path, wall_y) >= R - 0.05, "the cutter stays a radius off the block: {}", wall_gap_from(&path, wall_y));
}

/// #5678 (PR #5997 quick pass): a notch 2 mm wide walled on three sides
/// (X -1..1, Y 20..30, open only at the block's +Y side) stays refused
/// under +12: the offset grows the footprint into the air past its mouth,
/// but the walls still stand, so the cutter never enters the notch.
#[test]
fn a_positive_offset_never_clears_a_walled_notch_narrower_than_the_tool() {
    let mesh = voxel_mesh(&[-50.0, -1.0, 1.0, 50.0], &[-30.0, 20.0, OPEN_Y], &[0.0, LEDGE, LEDGE_TOP], |i, j, k| !(k == 1 && j == 1 && i == 1));
    let world = block_world(mesh);
    let e = run(&world, &ledge_op(&world, 12.0)).map(|_| ()).expect_err("the cutter cannot enter the notch");
    assert!(e.contains("open notch") && e.contains("narrower than"), "refused by name: {e}");
}

/// #5678: the offset grows the footprint, never the cut into the part.
/// The left pocket's floor under +3: its walls stand at every level, so
/// the centres stay where they were, and the right pocket is not reached.
#[test]
fn a_positive_offset_on_a_walled_pocket_cuts_no_wall() {
    let world = two_pockets();
    let floor = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x < -19.0);
    let o = op(SrcRef::Selection(vec![floor]), pocket3d(), AreaControls { offset: 3.0, ..Default::default() });
    let (path, _) = run(&world, &o).unwrap_or_else(|e| panic!("the picked pocket generates under +3: {e}"));
    let below: Vec<Point3> = feeds(&path).into_iter().filter(|p| p.z < TOP - 1e-6).collect();
    assert!(!below.is_empty(), "the pocket is cut");
    for p in &below {
        assert!((-40.0 + R - 0.05..=-20.0 - R + 0.05).contains(&p.x) && p.y.abs() <= 10.0 - R + 0.05, "a cutting move leaves the left pocket: {p:?}");
    }
}

/// #5678: only a positive offset that is the one region control grows the
/// selection; a closed area ignores the outer offset.
#[test]
fn only_a_lone_positive_offset_grows_the_selection() {
    let round = AreaControls::default().corner;
    assert_eq!(AreaControls { offset: 3.0, outer_offset: 3.0, ..Default::default() }.grows_selection(), Some((3.0, round)));
    assert_eq!(AreaControls::default().grows_selection(), None);
    assert_eq!(AreaControls { offset: -3.0, ..Default::default() }.grows_selection(), None);
    assert_eq!(AreaControls { offset: 3.0, extension: 1.0, ..Default::default() }.grows_selection(), None);
    assert_eq!(AreaControls { offset: f64::NAN, ..Default::default() }.grows_selection(), None);
}

/// A wall stands along the tool axis: it cannot limit the clearing, so
/// the pick is refused by name - never the whole model.
#[test]
fn a_pick_that_cannot_limit_the_pocket_is_refused_by_name() {
    let world = two_pockets();
    let wall = face_where(&world, |p| (p.x + 20.0).abs() < 1e-9 && p.z >= FLOOR - 1e-9 && p.y.abs() <= 10.0 + 1e-9);
    let o = op(SrcRef::Selection(vec![wall]), pocket3d(), AreaControls::default());
    let e = run(&world, &o).expect_err("a wall cannot limit the pocket");
    assert!(e.contains("3D Pocket") && e.contains("selection"), "the refusal names the operation: {e}");
}

// #6124: a whole-model 3D Pocket of a round part in round stock with a
// thin margin (mounted here so `area_open.rs` does not grow).
#[path = "pocket3d_round_stock.rs"]
mod pocket3d_round_stock;

// #5998: a negative Boundary offset shrinks the picked footprint.
#[path = "pocket3d_negative_offset.rs"]
mod pocket3d_negative_offset;
