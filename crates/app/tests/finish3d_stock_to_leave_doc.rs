//! #8072: the 3D Finish stock to leave at the document's own doors. A flat
//! or bull-nose cutter refuses it by name where the operation is made,
//! edited, re-tooled and generated. A project file without the field
//! opens as 0, with the stamp and the moves of an operation that never
//! stated it. A pattern copy answers to the allowance at its own place.
//!
//! Provenance: our own boxes; no vendor material, no user file.
//!
//! Gate map: covers app::operation (finish3d_tool, tool_gate, finish_scope),
//! app::commands (operation create, edit, tool), app::project (params),
//! app::posting (posting_pattern).

use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, EditOperationLinks, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Mesh, Point3, cube, feature::FaceKind};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::{model, posting, project, world};
use flecs_ecs::prelude::World;

const BALL: &str = "T1 BALL";

fn tool(kind: ToolKind, corner_r: f64) -> Tool {
    let base = catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    Tool { kind, diameter: 6.0, flutes: Some(2), flute_len: 12.0, shank_d: 6.0, shank_len: 36.0, holder_d: 44.0, holder_len: 35.0, corner_r, nose_radius: 0.0, tip_angle: 0.0, rpm: 10000.0, ..base }
}

/// A 60 x 30 slab, 40 high, with a pad (to `z1` and `z2`) at each end.
fn document(z1: f64, z2: f64) -> (World, History) {
    let world = world::new_world();
    let mut h = History::default();
    let mut t = cube(Point3::new(-30.0, -15.0, 0.0), Point3::new(30.0, 15.0, 40.0)).facets.to_vec();
    t.extend(cube(Point3::new(-22.0, -10.0, 40.0), Point3::new(-6.0, 10.0, z1)).facets.iter().copied());
    t.extend(cube(Point3::new(6.0, -10.0, 40.0), Point3::new(22.0, 10.0, z2)).facets.iter().copied());
    h.execute(&world, ImportModel::from_mesh("PART", Mesh::from_facets(t)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 30.0, dz: 43.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, BALL, tool(ToolKind::BallNose, 0.0)).expect("ball"));
    h.execute(&world, AddTool::new(&world, "T2 FLAT", tool(ToolKind::EndMill, 0.0)).expect("flat"));
    h.execute(&world, AddTool::new(&world, "T3 BULL", tool(ToolKind::BullNose, 1.0)).expect("bull"));
    (world, h)
}

fn finish(pat: FinishPattern, down: Option<f64>, leave: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { pattern, stepdown, tolerance, stepover, clearance_z, top_z, bottom_z, stock_to_leave, .. } = &mut p else {
        panic!("3D Finish seed");
    };
    (*pattern, *stepdown, *stock_to_leave) = (pat, down, leave);
    (*tolerance, *stepover) = (0.02, (pat == FinishPattern::Parallel).then_some(1.0));
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(60.0), Height::fixed(43.0), Height::fixed(41.0));
    p
}

fn part() -> SrcRef {
    SrcRef::Entity("PART".into())
}

fn pad_top(world: &World, z: f64) -> SrcRef {
    let e = model::find_by_name(world, "PART").expect("part");
    let facets = model::facets_of(world, &e).expect("facets");
    let feats = model::features_of(world, &e).expect("features");
    let id = feats.faces.iter()
        .find(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.9 && (f.offset - z).abs() < 1e-3 && facets[f.facets[0] as usize].a.x < 0.0)
        .map(|f| f.id)
        .expect("the first pad's top");
    SrcRef::Selection(vec![GeoSel { entity: "PART".into(), feature: FeatureSel::Face(id) }])
}

#[test]
fn a_flat_and_a_bull_nose_refuse_an_allowance_at_every_door() {
    let (world, mut h) = document(42.0, 42.0);
    let named = |what: &str, r: Result<(), String>| {
        let why = r.expect_err(what);
        assert!(why.contains("leaves stock with a ball-nose only"), "{what}: {why}");
    };
    for t in ["T2 FLAT", "T3 BULL"] {
        let make = |leave| CreateOperation::new(&world, "probe", t, part(), finish(FinishPattern::Waterline, Some(0.5), leave)).map_err(|e| e.to_string());
        assert!(make(0.0).is_ok(), "{t}: 0 is what it always cut");
        named(t, make(0.3).map(|_| ()));
        let name = format!("op {t}");
        h.execute(&world, CreateOperation::new(&world, &name, t, part(), finish(FinishPattern::Waterline, Some(0.5), 0.0)).expect("op"));
        named(t, EditOperationParams::new(&world, &name, finish(FinishPattern::Waterline, Some(0.5), 0.3)).map(|_| ()).map_err(|e| e.to_string()));
        // Generation asks again: a file edited by hand meets no command.
        let e = model::find_by_name(&world, &name).expect("op");
        let mut op = model::operation_of(&world, &e).expect("operation");
        op.params = finish(FinishPattern::Waterline, Some(0.5), 0.3);
        named(t, operation::generate(&world, &op, &name).map(|_| ()).map_err(|e| e.to_string()));
    }
    // A ball finish that leaves stock does not change to a flat end mill.
    h.execute(&world, CreateOperation::new(&world, "semi", BALL, part(), finish(FinishPattern::Waterline, None, 0.3)).expect("ball"));
    named("re-tool", EditOperationLinks::new(&world, "semi", Some("T2 FLAT"), None).map(|_| ()).map_err(|e| e.to_string()));
}

#[test]
fn a_file_without_the_field_opens_as_zero_with_the_same_stamp_and_moves() {
    let (world, mut h) = document(42.0, 42.0);
    h.execute(&world, CreateOperation::new(&world, "Finish", BALL, part(), finish(FinishPattern::Parallel, None, 0.0)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
    let file = std::env::temp_dir().join(format!("camcraft-8072-old-{}.camproj", std::process::id()));
    project::save(&world, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(!text.contains("stock_to_leave"), "0 writes no key: the file is an older file's");
    let back = world::new_world();
    project::load(&back, &file).expect("load");
    let _ = std::fs::remove_file(&file);
    let op = |w: &World| model::operation_of(w, &model::find_by_name(w, "Finish").expect("op")).expect("operation");
    let (a, b) = (op(&world), op(&back));
    assert!(matches!(b.params, OpParams::Finish3D { stock_to_leave, .. } if stock_to_leave == 0.0));
    assert!(a.stamp.is_some() && a.stamp == b.stamp);
    assert_eq!(operation::current_stamp(&back, BALL, &b.src, &b.params, "Finish", b.setup.as_deref()), b.stamp, "the saved path is current");
    let moves = |w: &World| operation::generate(w, &op(w), "Finish").expect("generate").0.moves;
    assert_eq!(moves(&world), moves(&back));
}

#[test]
fn a_pattern_copy_that_cuts_into_the_allowance_holds_the_post() {
    // The copy's pad stands 0.2 mm higher. At 0.3 mm left the copied ball
    // still clears that pad by 0.1 mm, so only the allowance convicts it.
    for (z2, held) in [(42.0, false), (42.2, true)] {
        let (world, mut h) = document(42.0, z2);
        let src = pad_top(&world, 42.0);
        h.execute(&world, CreateOperation::new(&world, "Pad", BALL, src, finish(FinishPattern::Parallel, None, 0.3)).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, "Pad").expect("generate"));
        let alone = posting::verification_gate(&world);
        assert!(alone.is_empty(), "the operation alone is clean: {alone:?}");
        let linear = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 28.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &linear, PatternOrder::ByTool, &["Pad".into()]).expect("folder"));
        let gate = posting::verification_gate(&world);
        assert_eq!(gate.iter().any(|p| p.contains("copy 2")), held, "pad 2 at {z2}: {gate:?}");
    }
}
