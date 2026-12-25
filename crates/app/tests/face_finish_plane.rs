//! #6367 slice 1: a picked planar face proposes its height as the Face
//! finish plane - as data, with both references, their setup-Z values and
//! the removal; and every pick that names no single plane up along the
//! tool axis is refused by name. Nothing here changes a height: the pins
//! below hold that a new Face still cuts at the stock top and that asking
//! changes no operation.
//! Provenance: our own design (issue #6367); behavior only.
//!
//! Gate map: covers app::operation (heights_sel, face_plane).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportModel, MoveModel, SetStock};
use camcraft_app::geometry::feature::{self, FaceKind};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::operation::face_plane::{self as fp, FinishPlane, finish_plane};
use camcraft_app::operation::{
    self, FeatureSel, GeoSel, Height, HeightReference as R, OpParams, SrcRef, Tilt,
};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

/// 60x60x20 box stock when `stock`, and a 2x2 block standing z 5..9.
fn world_with(stock: bool) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    if stock {
        let s = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
        history.execute(&world, s.expect("stock"));
    }
    block(&world, &mut history, "block", [0.0, 0.0, 5.0], [2.0, 2.0, 9.0]);
    (world, history)
}

fn block(world: &World, history: &mut History, name: &str, lo: [f64; 3], hi: [f64; 3]) {
    let mesh = cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    history.execute(world, ImportModel::from_mesh(name, mesh));
}

/// The planar face of `name` whose (model) normal is `n` along an axis.
fn face_along(world: &World, name: &str, axis: usize, sign: f64) -> GeoSel {
    let e = model::find_by_name(world, name).expect("entity");
    let f = model::features_of(world, &e).expect("features");
    let fa = f
        .faces
        .iter()
        .filter(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[axis].abs() > 0.999)
        .max_by(|a, b| {
            let c = |fa: &feature::Face| face_centre(&f, fa)[axis] * sign;
            c(a).total_cmp(&c(b))
        })
        .expect("face");
    GeoSel { entity: name.into(), feature: FeatureSel::Face(fa.id) }
}

fn face_centre(f: &feature::Features, fa: &feature::Face) -> [f64; 3] {
    let vs: Vec<[f64; 3]> = fa.loops.iter().flat_map(|l| l.verts.iter()).map(|&v| f.verts[v as usize]).collect();
    let n = vs.len() as f64;
    [0, 1, 2].map(|i| vs.iter().map(|v| v[i]).sum::<f64>() / n)
}

fn top(world: &World, name: &str) -> GeoSel {
    face_along(world, name, 2, 1.0)
}

fn face_params(tilt: Option<Tilt>) -> OpParams {
    let mut p = operation::seed_params(0);
    let OpParams::Face { tilt: t, .. } = &mut p else { panic!("seed 0 is a Face") };
    *t = tilt;
    p
}

fn ask(world: &World, picks: Vec<GeoSel>) -> Result<FinishPlane, String> {
    finish_plane(world, None, &SrcRef::Selection(picks), &face_params(None))
}

fn refused(r: Result<FinishPlane, String>) -> String {
    r.expect_err("a refusal")
}

#[test]
fn a_flat_top_face_proposes_its_height_with_the_stock_top_and_the_removal() {
    let (world, _h) = world_with(true);
    let got = ask(&world, vec![top(&world, "block")]).expect("a plane");
    assert_eq!(got, FinishPlane { face_z: 9.0, stock_top: Some(20.0), removal: Some(11.0) });
}

#[test]
fn two_faces_at_one_height_propose_that_height() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "twin", [10.0, 10.0, 5.0], [12.0, 12.0, 9.0]);
    let got = ask(&world, vec![top(&world, "block"), top(&world, "twin")]).expect("a plane");
    assert_eq!(got.face_z, 9.0);
}

#[test]
fn without_stock_the_plane_stands_with_no_stock_top_and_no_removal() {
    let (world, _h) = world_with(false);
    let got = ask(&world, vec![top(&world, "block")]).expect("a plane");
    assert_eq!(got, FinishPlane { face_z: 9.0, stock_top: None, removal: None });
}

#[test]
fn a_sloping_face_is_refused_by_name() {
    let (world, mut h) = world_with(true);
    let pick = top(&world, "block");
    // Asked once level, then again once tipped: the kept answer follows the pose.
    assert_eq!(ask(&world, vec![pick.clone()]).map(|p| p.face_z), Ok(9.0));
    let tipped = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(0, 10f64.to_radians()) };
    h.execute(&world, MoveModel::new(&world, "block", tipped).expect("move"));
    assert_eq!(refused(ask(&world, vec![pick])), fp::SLOPING);
}

#[test]
fn a_side_wall_is_not_square_to_the_tool_axis() {
    let (world, _h) = world_with(true);
    assert_eq!(refused(ask(&world, vec![face_along(&world, "block", 0, 1.0)])), fp::SLOPING);
}

#[test]
fn a_face_that_faces_down_is_refused_by_name() {
    let (world, _h) = world_with(true);
    assert_eq!(refused(ask(&world, vec![face_along(&world, "block", 2, -1.0)])), fp::FACES_DOWN);
}

#[test]
fn several_picked_levels_are_refused_and_listed() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "low", [10.0, 10.0, 5.0], [12.0, 12.0, 7.0]);
    let why = refused(ask(&world, vec![top(&world, "block"), top(&world, "low")]));
    assert!(why.starts_with(fp::SEVERAL_LEVELS), "{why}");
    assert!(why.contains("Z7.000, Z9.000"), "{why}");
}

/// Each pick that is not a flat face is refused by its own name, also
/// beside a good face.
#[test]
fn an_edge_pick_names_no_plane() {
    let (world, _h) = world_with(true);
    let e = model::find_by_name(&world, "block").expect("entity");
    let f = model::features_of(&world, &e).expect("features");
    let id = feature::chains(&f).first().map(|c| c.id).expect("an edge");
    let edge = GeoSel { entity: "block".into(), feature: FeatureSel::Chain(id) };
    assert_eq!(refused(ask(&world, vec![edge.clone()])), fp::EDGE_PICK);
    assert_eq!(refused(ask(&world, vec![top(&world, "block"), edge])), fp::EDGE_PICK);
}

#[test]
fn a_vertex_pick_names_no_plane() {
    let (world, _h) = world_with(true);
    let e = model::find_by_name(&world, "block").expect("entity");
    let f = model::features_of(&world, &e).expect("features");
    let id = feature::corner_verts(&f).into_iter().find_map(|vi| feature::vertex_id(&f, vi)).expect("a corner");
    let corner = GeoSel { entity: "block".into(), feature: FeatureSel::Vertex(id) };
    assert_eq!(refused(ask(&world, vec![top(&world, "block"), corner])), fp::VERTEX_PICK);
}

#[test]
fn a_curved_face_and_a_sketch_pick_name_no_plane() {
    let (world, mut h) = world_with(true);
    h.execute(&world, ImportModel::from_mesh("pin", cylinder(4.0, 9.0, 48)));
    let e = model::find_by_name(&world, "pin").expect("entity");
    let f = model::features_of(&world, &e).expect("features");
    let id = feature::patches(&f).first().map(|p| p.id).expect("the pin's wall");
    let wall = GeoSel { entity: "pin".into(), feature: FeatureSel::Patch(id) };
    assert_eq!(refused(ask(&world, vec![wall])), fp::CURVED_PICK);
    let layer = GeoSel { entity: "dxf".into(), feature: FeatureSel::SketchLayer("0".into()) };
    assert_eq!(refused(ask(&world, vec![layer])), fp::SKETCH_PICK);
}

/// A flat top face of a body whose winding tells no outside: the refusal
/// names the body's fault, and its advice is about a Face pick.
#[test]
fn a_faulty_body_names_its_fault() {
    let facets = || cube(Point3::new(10.0, 10.0, 5.0), Point3::new(12.0, 12.0, 9.0)).facets.to_vec();
    let turned = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
    let bottom = facets().iter().position(|t| [t.a, t.b, t.c].iter().all(|p| p.z == 5.0)).expect("a bottom facet");
    let mut open = facets();
    open.remove(bottom);
    let inside_out = facets().iter().map(turned).collect();
    let mut mixed = facets();
    mixed[bottom] = turned(&mixed[bottom]);
    let mut finned = facets();
    finned.push(Triangle::new(Point3::new(10.0, 10.0, 9.0), Point3::new(12.0, 10.0, 9.0), Point3::new(11.0, 8.0, 11.0)));
    for (name, tris, why) in [
        ("open", open, fp::OPEN_BODY),
        ("inside-out", inside_out, fp::INSIDE_OUT_BODY),
        ("mixed", mixed, fp::MIXED_BODY),
        ("finned", finned, fp::NON_MANIFOLD_BODY),
    ] {
        let (world, mut h) = world_with(true);
        h.execute(&world, ImportModel::from_mesh(name, Mesh::from_facets(tris)));
        assert_eq!(refused(ask(&world, vec![top(&world, name)])), why, "{name}");
    }
}

/// A pick that the model no longer holds says so.
#[test]
fn a_pick_that_is_gone_is_refused_by_name() {
    let (world, _h) = world_with(true);
    let mut pick = top(&world, "block");
    pick.entity = "removed".into();
    assert_eq!(refused(ask(&world, vec![pick])), fp::GONE);
}

#[test]
fn a_face_above_the_stock_top_is_refused() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "tall", [10.0, 10.0, 18.0], [12.0, 12.0, 25.0]);
    assert_eq!(refused(ask(&world, vec![top(&world, "tall")])), fp::ABOVE_STOCK);
}

#[test]
fn a_face_outside_the_stock_plan_is_refused_on_either_side() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "far", [500.0, 500.0, 5.0], [502.0, 502.0, 9.0]);
    block(&world, &mut h, "behind", [-502.0, -502.0, 5.0], [-500.0, -500.0, 9.0]);
    assert_eq!(refused(ask(&world, vec![top(&world, "far")])), fp::OUTSIDE_STOCK);
    assert_eq!(refused(ask(&world, vec![top(&world, "behind")])), fp::OUTSIDE_STOCK);
}

#[test]
fn a_face_below_the_stock_bottom_is_refused() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "sunk", [10.0, 10.0, -10.0], [12.0, 12.0, -5.0]);
    assert_eq!(refused(ask(&world, vec![top(&world, "sunk")])), fp::BELOW_STOCK);
}

/// A collinear sliver beside a block is a degenerate face: no plane.
#[test]
fn a_degenerate_face_is_not_planar() {
    let (world, mut h) = world_with(true);
    let mut tris = cube(Point3::new(10.0, 10.0, 5.0), Point3::new(12.0, 12.0, 9.0)).facets.to_vec();
    tris.push(Triangle::new(Point3::new(20.0, 0.0, 5.0), Point3::new(21.0, 1.0, 6.0), Point3::new(22.0, 2.0, 7.0)));
    h.execute(&world, ImportModel::from_mesh("sliver", Mesh::from_facets(tris)));
    let e = model::find_by_name(&world, "sliver").expect("entity");
    let f = model::features_of(&world, &e).expect("features");
    let id = f.faces.iter().find(|fa| fa.kind == FaceKind::Degenerate).map(|fa| fa.id).expect("the sliver");
    let pick = GeoSel { entity: "sliver".into(), feature: FeatureSel::Face(id) };
    assert_eq!(refused(ask(&world, vec![pick])), fp::NOT_PLANAR);
}

/// A face a hair (under [`fp::LEVEL_TOL`]) over the stock top is at the
/// top: its removal is zero, never negative.
#[test]
fn a_face_a_hair_over_the_stock_top_removes_nothing() {
    let (world, mut h) = world_with(true);
    block(&world, &mut h, "flush", [10.0, 10.0, 5.0], [12.0, 12.0, 20.00005]);
    let got = ask(&world, vec![top(&world, "flush")]).expect("a plane");
    assert_eq!(got.removal, Some(0.0));
}

/// The picks and the stock as Setup2 holds them, after the part (and the
/// stock with it) is placed there by `place`. Setup1, the first setup,
/// stays as modelled, so an ask that lost its setup would read Setup1.
fn in_setup(place: Location, picks: impl Fn(&World) -> GeoSel) -> Result<FinishPlane, String> {
    let (world, mut h) = world_with(true);
    let pick = picks(&world);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(place)).expect("align"));
    finish_plane(&world, Some("Setup2"), &SrcRef::Selection(vec![pick]), &face_params(None))
}

#[test]
fn a_part_raised_in_its_setup_reads_its_raised_top() {
    let up = Location { pos: Point3::new(0.0, 0.0, 3.0), rot: quat_from_axis_angle(2, 0.0) };
    let got = in_setup(up, |w| top(w, "block")).expect("a plane");
    assert_eq!(got, FinishPlane { face_z: 12.0, stock_top: Some(23.0), removal: Some(11.0) });
}

/// After this 30 degree turn about Z Setup2 starts from Setup1's stock
/// turned (#5435): its top stands 2 higher, as the part does, and the
/// removal is the same 11.
#[test]
fn a_part_turned_and_moved_in_its_setup_keeps_its_plane() {
    let turned = Location { pos: Point3::new(5.0, 5.0, 2.0), rot: quat_from_axis_angle(2, 30f64.to_radians()) };
    let got = in_setup(turned, |w| top(w, "block")).expect("a plane");
    assert!((got.face_z - 11.0).abs() < 1e-9, "{got:?}");
    assert_eq!((got.stock_top, got.removal), (Some(22.0), Some(11.0)), "{got:?}");
}

#[test]
fn a_part_flipped_in_its_setup_turns_its_old_bottom_up() {
    let flipped = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(0, std::f64::consts::PI) };
    assert_eq!(refused(in_setup(flipped, |w| top(w, "block"))), fp::FACES_DOWN);
    let got = in_setup(flipped, |w| face_along(w, "block", 2, -1.0)).expect("a plane");
    assert!((got.face_z + 5.0).abs() < 1e-9, "{got:?}");
    assert!(got.stock_top.is_some_and(|t| t.abs() < 1e-9), "{got:?}");
    assert!(got.removal.is_some_and(|r| (r - 5.0).abs() < 1e-9), "{got:?}");
}

#[test]
fn a_tilted_face_op_is_refused() {
    let (world, _h) = world_with(true);
    let tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
    let src = SrcRef::Selection(vec![top(&world, "block")]);
    assert_eq!(refused(finish_plane(&world, None, &src, &face_params(tilt))), fp::TILTED);
}

#[test]
fn whole_source_empty_picks_and_other_kinds_name_their_reason() {
    let (world, _h) = world_with(true);
    let face = face_params(None);
    assert_eq!(refused(finish_plane(&world, None, &SrcRef::Stock, &face)), fp::NOT_PICKED);
    assert_eq!(refused(finish_plane(&world, None, &SrcRef::Selection(vec![]), &face)), operation::SELECTION_EMPTY);
    let src = SrcRef::Selection(vec![top(&world, "block")]);
    assert_eq!(refused(finish_plane(&world, None, &src, &operation::seed_params(1))), fp::NOT_A_FACE_OP);
}

/// Pin: the proposal is data only. A new Face on a picked face still
/// seeds its Cut Z as a reference (the part top, #7910; not the picked
/// height as a number), and asking changes no operation.
#[test]
fn a_new_face_keeps_its_seeded_cut_and_asking_changes_nothing() {
    let (world, mut h) = world_with(true);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let src = SrcRef::Selection(vec![top(&world, "block")]);
    let op = CreateOperation::new(&world, "Face1", TOOL, src.clone(), operation::seed_params(0)).expect("create");
    h.execute(&world, op);
    let read = || {
        let e = model::find_by_name(&world, "Face1").expect("op");
        model::operation_of(&world, &e).expect("operation").params
    };
    let before = read();
    let OpParams::Face { cut_z, .. } = &before else { panic!("a Face") };
    assert_eq!(*cut_z, Height::of(R::TopOfModel, 0.0));
    let got = finish_plane(&world, None, &src, &before).expect("a plane");
    assert_eq!(got.face_z, 9.0);
    assert_eq!(read(), before);
}
