//! #7693 review: the Select-all filter answers what a command build answers,
//! pick for pick - on a part turned in its setup, and on a pick that lands on
//! a "Do not touch" item. The filter narrows a refused whole set with one
//! accept test per candidate instead of one command build per pick, so every
//! test here reads the filter's verdict beside a real build's for the same
//! candidate: the two must agree, and the pin fails the moment the mirror
//! drifts from the law it mirrors.
//!
//! Provenance: our own tests over our own commands and pick doors; no vendor
//! material consulted.
//!
//! Gate map (#7693): covers app::commands::operation::pick_filter (PickFilter,
//! pickable_of), app::operation::pick_door (PickDoor), app::operation::avoid
//! (overlap_issue), app::operation::avoid_overlap (ProtectedPicks),
//! app::operation::selection (route_picks' pose read).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportModel,
    SetOperationDoNotTouch, SetOperationGeometry, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{
    Carried, DoNotTouch, FeatureSel, GeoSel, Height, KindInfo, OpParams, OpType, SrcRef,
};
use camcraft_app::pick::{self, PickKinds};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

#[path = "select_all_filter/source_edges.rs"]
mod source_edges;

const TOOL: &str = "EM-0400-2FL";
const TOP: f64 = 10.0;

/// Two triangles over the quad `a b c d`.
fn quad(t: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    t.push(Triangle::new(a, b, c));
    t.push(Triangle::new(a, c, d));
}

/// A grid of `n` x `n` open pockets, each one floor and four walls: five
/// faces per pocket, all axis-aligned, so a face is level or plumb and no
/// candidate sits near a door's tolerance.
fn grid(n: usize) -> Vec<Triangle> {
    let (side, pitch) = (10.0, 20.0);
    let mut t = Vec::new();
    for iy in 0..n {
        for ix in 0..n {
            let (x0, y0) = (ix as f64 * pitch, iy as f64 * pitch);
            let (x1, y1) = (x0 + side, y0 + side);
            let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
            // The floor, facing up.
            quad(&mut t, p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y1, 0.0), p(x0, y1, 0.0));
            // Four walls, each facing into the pocket.
            quad(&mut t, p(x0, y0, 0.0), p(x0, y0, TOP), p(x1, y0, TOP), p(x1, y0, 0.0));
            quad(&mut t, p(x1, y0, 0.0), p(x1, y0, TOP), p(x1, y1, TOP), p(x1, y1, 0.0));
            quad(&mut t, p(x1, y1, 0.0), p(x1, y1, TOP), p(x0, y1, TOP), p(x0, y1, 0.0));
            quad(&mut t, p(x0, y1, 0.0), p(x0, y1, TOP), p(x0, y0, TOP), p(x0, y0, 0.0));
        }
    }
    t
}

/// One operation's parameters, seeded the way the ribbon seeds a new op, with
/// heights that read no selection: the first-offender refusals this file
/// compares are the pick door's and the "Do not touch" door's, not a height's.
fn params_of(kind: OpType) -> OpParams {
    let carried = Carried {
        feed: 1000.0,
        plunge: 300.0,
        climb: true,
        clearance: Height::fixed(40.0),
        stepover: 2.5,
        stepdown: 2.0,
        top: Height::fixed(TOP),
        bottom: Height::fixed(0.0),
        retract: Height::fixed(30.0),
        tilt: None,
    };
    let row = KindInfo::ALL.iter().find(|r| r.ty == kind).expect("a catalog row");
    (row.seed)(&carried)
}

/// The seeded document plus the pocket grid, with `kind`'s operation on the
/// grid's first floor and no "Do not touch" set.
fn grid_doc(n: usize, kind: OpType) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("grid", Mesh::from_facets(grid(n))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, at).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    let floor = floors(&world).into_iter().next().expect("a floor to open the operation on");
    let op = CreateOperation::new(&world, "Grid1", TOOL, SrcRef::Selection(vec![floor]), params_of(kind));
    h.execute(&world, op.expect("create the grid operation"));
    (world, h)
}

/// Every face a Faces-mode press is offered, in the press's own order.
fn candidates(world: &World) -> Vec<GeoSel> {
    pick::all_pickable(world, PickKinds::FACES, |_| false)
}

/// A picked face's unit normal as the model holds it, before the body's pose
/// turns it.
fn model_normal(world: &World, g: &GeoSel) -> [f64; 3] {
    let entity = model::find_by_name(world, &g.entity).expect("the pick's body");
    let features = model::features_of(world, &entity).expect("the body's features");
    let id = match &g.feature {
        FeatureSel::Face(id) => *id,
        _ => panic!("{} is not a face pick", g.feature),
    };
    features.faces.iter().find(|f| f.id == id).expect("the picked face").normal
}

/// The grid's floors: level in the model frame, facing up.
fn floors(world: &World) -> Vec<GeoSel> {
    candidates(world)
        .into_iter()
        .filter(|g| model_normal(world, g)[2] > 1.0 - 1e-6)
        .collect()
}

/// The filter's verdict for every candidate, each one checked against a real
/// `SetOperationGeometry` build of that single pick - the very build the
/// freeze fix replaced. Returns the pairs so a test can say more about them.
fn verdicts(world: &World, name: &str) -> Vec<(GeoSel, bool)> {
    let filter = SetOperationGeometry::pick_filter(world, name).expect("a filter for a pick operation");
    let all = candidates(world);
    assert!(all.len() >= 20, "the grid offers every face: {} candidates", all.len());
    let mut out = Vec::with_capacity(all.len());
    for g in all {
        let refused = match SetOperationGeometry::new(world, name, vec![g.clone()]) {
            Ok(_) => None,
            Err(e) => Some(e.to_string()),
        };
        let accepted = filter.accepts(world, &g);
        assert_eq!(
            accepted,
            refused.is_none(),
            "the filter and a build disagree about {} {}: filter says {accepted}, the build says {:?}",
            g.entity,
            g.feature,
            refused
        );
        out.push((g, accepted));
    }
    assert!(out.iter().any(|(_, kept)| *kept), "the pin keeps something of {} picks", out.len());
    assert!(out.iter().any(|(_, kept)| !*kept), "the pin drops something of {} picks", out.len());
    out
}

/// The commit that fixed the turned-part blocker: the door is asked in the
/// SETUP frame, so the filter and the build agree pick for pick - before the
/// fix the filter kept the faces level as modelled, the build kept the faces
/// level as set up, and the one queued command refused the whole list.
#[test]
fn a_turned_body_keeps_the_verdict_a_build_gives_each_pick() {
    for kind in [OpType::Pocket, OpType::Face] {
        let (world, mut h) = grid_doc(3, kind);
        // The plain part: a face level as modelled is level as set up, which
        // is the case the filter always got right.
        verdicts(&world, "Grid1");
        let turn = AlignPartToSetup::turn(&world, "Setup1", [-90.0, 0.0, 0.0], TurnPivot::PartCentre);
        h.execute(&world, turn.expect("turn the part a quarter turn about X"));
        let kept: Vec<GeoSel> = verdicts(&world, "Grid1")
            .into_iter()
            .filter(|(_, accepted)| *accepted)
            .map(|(g, _)| g)
            .collect();
        // A quarter turn about X stands the grid on its side: the faces the
        // door takes are the model's Y walls, and every floor the model holds
        // is plumb in the setup and refused. Read in the model frame the
        // answer would be exactly the other way round.
        assert!(
            kept.iter().all(|g| model_normal(&world, g)[2].abs() < 1e-6),
            "{kind}: no face level as modelled survives a quarter turn about X"
        );
        assert!(
            kept.iter().any(|g| model_normal(&world, g)[1].abs() > 1.0 - 1e-6),
            "{kind}: the faces level in the setup are the model's Y walls"
        );
    }
}

/// The second blocker: a pick that lands on a "Do not touch" item is dropped
/// by the filter through the build's own overlap check, so a select-all can
/// keep the rest of the part instead of queueing a set the command refuses.
#[test]
fn a_do_not_touch_pick_is_dropped_by_the_filter_as_a_build_drops_it() {
    let (world, mut h) = grid_doc(2, OpType::Pocket);
    let floors = floors(&world);
    assert!(floors.len() >= 4, "the grid is two by two: {} floors", floors.len());
    let protected = floors.get(1).cloned().expect("a second floor to protect");
    let dnt = DoNotTouch { clearance: 0.0, picks: vec![protected.clone()] };
    h.execute(&world, SetOperationDoNotTouch::new(&world, "Grid1", dnt).expect("protect a floor"));

    let pairs = verdicts(&world, "Grid1");
    let kept = pairs
        .iter()
        .find(|(g, _)| *g == protected)
        .map(|(_, accepted)| *accepted)
        .expect("the protected pick is one of the candidates");
    assert!(!kept, "a pick on a 'Do not touch' item is dropped by the filter");
    let why = match SetOperationGeometry::new(&world, "Grid1", vec![protected.clone()]) {
        Ok(_) => panic!("a protected pick must be refused by the build"),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("Do not touch"), "and the build says so by name: {why}");
    // The floors the operation does not protect are untouched by it.
    for floor in floors.iter().filter(|f| **f != protected) {
        assert!(
            pairs.iter().any(|(g, accepted)| g == floor && *accepted),
            "{} stays selectable: the protection is one face",
            floor.feature
        );
    }
}

/// A 20 x 40 x 20 block with one 10 mm through hole, along Y (`cross`) or
/// along Z: the hole wall is a smooth wall (a `Patch` pick) and its two rims
/// are closed edge chains.
fn drilled(cross: bool) -> Vec<Triangle> {
    let n = 32usize;
    let at = |k: usize, far: bool, rim: bool| -> Point3 {
        let a = (k % n) as f64 * std::f64::consts::TAU / n as f64;
        let (c, s) = (a.cos(), a.sin());
        let r = if rim { 5.0 } else { 10.0 / c.abs().max(s.abs()) };
        let w = if far { 20.0 } else { -20.0 };
        if cross { Point3::new(r * c, w, r * s) } else { Point3::new(r * s, r * c, w * 0.5) }
    };
    let mut t = Vec::new();
    for k in 0..n {
        let j = k + 1;
        quad(&mut t, at(k, false, false), at(j, false, false), at(j, true, false), at(k, true, false));
        quad(&mut t, at(k, false, true), at(k, true, true), at(j, true, true), at(j, false, true));
        quad(&mut t, at(k, false, false), at(k, false, true), at(j, false, true), at(j, false, false));
        quad(&mut t, at(k, true, false), at(j, true, false), at(j, true, true), at(k, true, true));
    }
    if cross {
        // The axes of the cross hole are left handed: turn each facet round.
        t = t.into_iter().map(|x| Triangle::new(x.a, x.c, x.b)).collect();
    }
    t
}

/// A catalog tool that `kind` can run.
fn tool_for(kind: OpType) -> &'static str {
    match kind {
        OpType::Drill => "DR-0500",
        OpType::Thread => "TM-0600-P125",
        _ => TOOL,
    }
}

/// A document with that block and `kind`'s operation on the whole stock.
fn drilled_doc(cross: bool, kind: OpType) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(drilled(cross))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let name = tool_for(kind);
    let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    let op = CreateOperation::new(&world, "Op1", name, SrcRef::Stock, params_of(kind));
    h.execute(&world, op.expect("create the operation"));
    (world, h)
}

/// The filter's verdict on each pick of `kinds`, beside a build of that pick
/// alone: the two must agree. Returns what both keep and what both drop.
fn agreed(world: &World, kinds: PickKinds, what: &str) -> (Vec<GeoSel>, Vec<GeoSel>) {
    let filter = SetOperationGeometry::pick_filter(world, "Op1").expect("a filter");
    let all = pick::all_pickable(world, kinds, |_| false);
    assert!(!all.is_empty(), "{what}: the block offers picks");
    all.into_iter().partition(|g| {
        let build = SetOperationGeometry::new(world, "Op1", vec![g.clone()]).map(|_| ()).map_err(|e| e.to_string());
        let accepted = filter.accepts(world, g);
        assert_eq!(accepted, build.is_ok(), "{what}: the filter and a build disagree about {}: {build:?}", g.feature);
        accepted
    })
}

/// The class of the third blocker: each kind of pick that bounds a ring goes
/// through the build's ring test. The rims of a horizontal bore stand
/// upright, so a pocket-family build refuses its wall and its rims; a filter
/// that kept them lost the whole set to the one queued command.
#[test]
fn a_bore_wall_and_its_rims_get_the_verdict_a_build_gives_them() {
    for kind in [OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Face, OpType::Contour] {
        let pocket_family = !matches!(kind, OpType::Face | OpType::Contour);
        for cross in [true, false] {
            let (world, _h) = drilled_doc(cross, kind);
            let what = format!("{kind}, cross hole: {cross}");
            let (kept, dropped) = agreed(&world, PickKinds::FACES, &what);
            let wall = |v: &[GeoSel]| v.iter().any(|g| matches!(g.feature, FeatureSel::Patch(_)));
            assert_eq!(wall(&dropped), pocket_family && cross, "{what}: only a horizontal bore wall bounds no area");
            assert!(wall(&kept) || wall(&dropped), "{what}: the hole wall is one of the picks");
            assert!(!kept.is_empty(), "{what}: the level faces stay");
            let set = SetOperationGeometry::new(&world, "Op1", kept).map(|_| ()).map_err(|e| e.to_string());
            assert_eq!(set, Ok(()), "{what}: the set that the filter keeps lands");

            let (_, dropped) = agreed(&world, PickKinds::EDGES, &what);
            assert_eq!(!dropped.is_empty(), pocket_family && cross, "{what}: only upright closed rims are refused");
        }
    }
}

/// The fourth blocker: a kind that cannot use a type of feature refuses it at
/// the pick (#7627), and a filter that kept it lost the whole set. The hole
/// kinds take the wall and the rims of a hole, and no flat face or point.
/// The door is asked once per type, so a refused face costs no lookup.
#[test]
fn a_hole_kind_keeps_the_walls_and_drops_the_flat_faces_and_points() {
    for kind in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let (world, _h) = drilled_doc(false, kind);
        let what = format!("{kind}");
        let (kept, dropped) = agreed(&world, PickKinds::FACES, &what);
        assert!(kept.iter().all(|g| matches!(g.feature, FeatureSel::Patch(_))), "{what}: only hole walls stay");
        assert!(dropped.iter().all(|g| matches!(g.feature, FeatureSel::Face(_))), "{what}: only flat faces go");
        assert!(!kept.is_empty() && !dropped.is_empty(), "{what}: the block has both");
        let set = SetOperationGeometry::new(&world, "Op1", kept).map(|_| ()).map_err(|e| e.to_string());
        assert_eq!(set, Ok(()), "{what}: the set that the filter keeps lands");

        let (kept, _) = agreed(&world, PickKinds::EDGES, &what);
        assert!(SetOperationGeometry::new(&world, "Op1", kept).is_ok(), "{what}: the edges that stay land");
        let (kept, _) = agreed(&world, PickKinds::POINTS, &what);
        assert!(kept.is_empty(), "{what}: a point is never a hole");

        let filter = SetOperationGeometry::pick_filter(&world, "Op1").expect("a filter");
        let (all, scans) = (candidates(&world), model::name_scans());
        for g in all.iter().cycle().take(50 * all.len()) {
            let _ = filter.accepts(&world, g);
        }
        let scans = model::name_scans() - scans;
        assert!(scans <= 4, "{what}: a lookup per body and refused type, never per pick: {scans}");
    }
}

/// The same question on a part that is turned in its setup: an upright hole
/// becomes a horizontal one.
#[test]
fn a_turned_upright_hole_is_judged_as_a_horizontal_one() {
    let (world, mut h) = drilled_doc(false, OpType::Pocket);
    let turn = AlignPartToSetup::turn(&world, "Setup1", [-90.0, 0.0, 0.0], TurnPivot::PartCentre);
    h.execute(&world, turn.expect("turn the part a quarter turn about X"));
    let (kept, dropped) = agreed(&world, PickKinds::FACES, "turned");
    assert!(dropped.iter().any(|g| matches!(g.feature, FeatureSel::Patch(_))), "the hole wall is dropped");
    assert!(SetOperationGeometry::new(&world, "Op1", kept).is_ok(), "the set that the filter keeps lands");
}

/// A protected bore wall: the filter drops the wall and each strip of it, as
/// the build does, and resolves the "Do not touch" list once per press. The
/// cost is a count of name lookups and patch groupings, never a clock time.
#[test]
fn a_protected_bore_wall_is_resolved_once_for_the_whole_press() {
    let (world, mut h) = drilled_doc(false, OpType::Pocket);
    let all = candidates(&world);
    let wall = all.iter().find(|g| matches!(g.feature, FeatureSel::Patch(_))).cloned().expect("the hole wall");
    let dnt = DoNotTouch { clearance: 0.0, picks: vec![wall.clone()] };
    h.execute(&world, SetOperationDoNotTouch::new(&world, "Op1", dnt).expect("protect the wall"));
    let (_, dropped) = agreed(&world, PickKinds::FACES, "protected wall");
    assert!(dropped.contains(&wall), "the protected wall is dropped");

    // A strip of the wall is not offered as a pick, but a stored pick can
    // name one: containment counts, not only the same pick.
    let entity = model::find_by_name(&world, "block").expect("the block");
    let features = model::features_of(&world, &entity).expect("its features");
    let strip = model::patches(&features)
        .iter()
        .find(|p| wall.feature == FeatureSel::Patch(p.id))
        .and_then(|p| p.faces.first().copied())
        .expect("a strip of the wall");
    let strip = GeoSel { entity: "block".into(), feature: FeatureSel::Face(strip) };
    // 2D Contour has no pick door, so only the protection can refuse it.
    let (contour, mut h) = drilled_doc(false, OpType::Contour);
    let dnt = DoNotTouch { clearance: 0.0, picks: vec![wall] };
    h.execute(&contour, SetOperationDoNotTouch::new(&contour, "Op1", dnt).expect("protect the wall"));
    let filter = SetOperationGeometry::pick_filter(&contour, "Op1").expect("a filter");
    assert!(!filter.accepts(&contour, &strip), "a strip of the protected wall is dropped");
    let refused = SetOperationGeometry::new(&contour, "Op1", vec![strip]).map(|_| ()).map_err(|e| e.to_string());
    assert!(refused.is_err_and(|why| why.contains("Do not touch")), "and a build refuses it for the same reason");

    let (scans, groupings) = (model::name_scans(), model::patch_builds());
    let filter = SetOperationGeometry::pick_filter(&world, "Op1").expect("a filter");
    for _ in 0..50 {
        for g in &all {
            let _ = filter.accepts(&world, g);
        }
    }
    let (scans, groupings) = (model::name_scans() - scans, model::patch_builds() - groupings);
    assert!(scans <= 4, "a lookup per body, never per pick: {scans} for {} asks", 50 * all.len());
    assert_eq!(groupings, 0, "the answers of the first press are read, not grouped again");
}
