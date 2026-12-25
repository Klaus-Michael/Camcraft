//! #7262: Finish3D hidden-rest scoping safety-floor pins covering Inside
//! containment tool-edge reach, narrow picked faces between scan column centers,
//! enabled pattern copies in setup coordinates, empty target fail-closed
//! behavior, and Do-not-touch surface keep-out scoping.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{
    self, AreaControls, BoundaryMode, BoundaryShape, Containment, DoNotTouch, ExtraBoundary, FeatureSel, GeoSel, Height,
    OpParams, SrcRef,
};
use camcraft_app::posting;
use camcraft_app::schema::{Location, Operation, PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::model;

const TOOL: &str = "T3 BALL";

fn mesh_from_boxes(boxes: &[(Point3, Point3)]) -> Mesh {
    let mut tris: Vec<Triangle> = Vec::new();
    for &(lo, hi) in boxes {
        tris.extend(cube(lo, hi).facets.iter().copied());
    }
    Mesh::from_facets(tris)
}

/// Ball on a narrow shank (< diameter) with short flutes so 25 mm I-bar
/// overhangs stay within upright reach (#7588) while testing #7262 scoping.
fn ball_tool(diameter: f64) -> Tool {
    let base = catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    Tool {
        kind: ToolKind::BallNose,
        diameter,
        flutes: Some(2),
        flute_len: 9.0,
        shank_d: diameter * 0.8,
        shank_len: 36.0,
        holder_d: 44.0,
        holder_len: 35.0,
        corner_r: 0.0,
        nose_radius: 0.0,
        tip_angle: 0.0,
        rpm: 10000.0,
        ..base
    }
}

fn finish_op(src: SrcRef, top_z: f64, bottom_z: f64) -> Operation {
    Operation {
        tool: TOOL.into(),
        src,
        params: OpParams::Finish3D {
            pattern: FinishPattern::Parallel,
            direction_angle: 90.0,
            stepover: Some(1.2),
            tolerance: 0.01,
            chord_tolerance: None, stock_to_leave: 0.0,
            clearance_z: Height::fixed(65.0),
            retract_z: Some(Height::fixed(45.0)),
            top_z: Height::fixed(top_z),
            bottom_z: Height::fixed(bottom_z),
            feed: 2800.0,
            plunge_feed: 600.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            fill_openings: None,
            gap_link: GapLink::Jump,
            waterlines: true,
            stepdown: None,
            pass_start: Default::default(),
            picks: Default::default(),
            boundary_pass: false,
            boundary_feed: None,
            holder_tilt: None,
        },
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        spindle_rpm: None,
        after: Default::default(),
        suppressed: false,
    }
}

#[test]
fn finish3d_inside_containment_keeps_reachable_edge_hidden_rest() {
    // I-bar X in [-40, 40], D11.96 ball mill with Inside containment (boundary
    // at X = 40): tool center stops at X = 34.02, tool edge reaches X = 40.0.
    // A 2.0 mm stock rib at X = 33.0 under the overhang is reachable and must block.
    let part = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
    ]);
    let stock = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
        (Point3::new(32.5, -18.0, 4.9), Point3::new(33.5, 18.0, 7.0)),
    ]);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(&world, ImportModel::from_mesh("STK", stock));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "STK".into() }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, ball_tool(11.96)).expect("tool"));

    let mut op = finish_op(SrcRef::Entity("PART".into()), 41.3, 37.0);
    op.area = AreaControls { containment: Some(Containment::Inside), ..Default::default() };
    let (_path, warns) = operation::generate(&world, &op, "Inside finish").expect("generate");
    assert!(
        warns.iter().any(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 1.5) && w.blocks_post()),
        "Inside containment must still catch reachable 2.0 mm hidden rest at X = 33, got: {warns:?}"
    );
}

#[test]
fn finish3d_narrow_picked_face_between_column_centers_blocks_post() {
    // A 0.20 mm-wide raised strip (X in [25.0875, 25.2875]) on the top flange
    // above an overhang with a 0.20 mm stock rib directly underneath it must
    // block post even when the narrow picked face falls between scan column centers.
    let cx = 25.1875;
    let part = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(cx - 0.1, -18.0, 40.0), Point3::new(cx + 0.1, 18.0, 41.0)),
    ]);
    let stock = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 41.3)),
        (Point3::new(cx - 0.1, -18.0, 4.9), Point3::new(cx + 0.1, 18.0, 7.0)),
    ]);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(&world, ImportModel::from_mesh("STK", stock));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "STK".into() }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, ball_tool(11.96)).expect("tool"));

    let part_e = model::find_by_name(&world, "PART").expect("part");
    let feats = model::features_of(&world, &part_e).expect("features");
    let strip_top = feats
        .faces
        .iter()
        .find(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.9 && (f.offset - 41.0).abs() < 1e-3)
        .map(|f| f.id)
        .expect("narrow strip top face");

    let op = finish_op(SrcRef::Selection(vec![GeoSel { entity: "PART".into(), feature: FeatureSel::Face(strip_top) }]), 42.0, 39.5);
    let (_path, warns) = operation::generate(&world, &op, "Narrow pick").expect("generate");
    assert!(
        warns.iter().any(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 1.5) && w.blocks_post()),
        "narrow picked face between column centers must still catch 2.0 mm hidden rest, got: {warns:?}"
    );
}

#[test]
fn finish3d_pattern_copy_over_overhang_blocks_post() {
    // Pad 1 sits over the solid web (X in [-8, 8]); Pad 2 sits +24 mm away
    // (X in [16, 32]) directly above the overhang with 25.0 mm of block stock.
    // Copy 1 alone is clean, but the 2-copy linear pattern must block post.
    let part = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-8.0, -16.0, 40.0), Point3::new(8.0, 16.0, 42.0)),
        (Point3::new(16.0, -16.0, 40.0), Point3::new(32.0, 16.0, 42.0)),
    ]);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 80.0, dy: 40.0, dz: 42.3 },
            Location::default(),
        )
        .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, TOOL, ball_tool(6.0)).expect("tool"));

    let part_e = model::find_by_name(&world, "PART").expect("part");
    let part_facets = model::facets_of(&world, &part_e).expect("facets");
    let feats = model::features_of(&world, &part_e).expect("features");
    let face_x = |f: &camcraft_app::geometry::feature::Face| {
        let t = part_facets[f.facets[0] as usize];
        (t.a.x + t.b.x + t.c.x) / 3.0
    };
    let pad1_top = feats
        .faces
        .iter()
        .find(|f| {
            matches!(f.kind, FaceKind::Planar)
                && f.normal[2] > 0.9
                && (f.offset - 42.0).abs() < 1e-3
                && face_x(f) < 5.0
        })
        .map(|f| f.id)
        .expect("pad 1 top face");

    let op = finish_op(SrcRef::Selection(vec![GeoSel { entity: "PART".into(), feature: FeatureSel::Face(pad1_top) }]), 43.0, 41.0);
    h.execute(&world, CreateOperation::new(&world, "Pad finish", &op.tool, op.src, op.params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Pad finish").expect("generate"));
    let copy1_gate = posting::verification_gate(&world);
    assert!(copy1_gate.is_empty(), "copy 1 alone over solid web should be clean: {copy1_gate:?}");

    let pat = CreatePatternFolder::new(
        &world,
        &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 24.0 },
        PatternOrder::ByTool,
        &["Pad finish".into()],
    )
    .expect("pattern folder");
    h.execute(&world, pat);

    let pat_gate = posting::verification_gate(&world);
    assert!(
        pat_gate.iter().any(|p| p.contains("copy 2")),
        "enabled pattern copy 2 over overhang must block post, got: {pat_gate:?}"
    );
}

#[test]
fn finish3d_avoid_only_and_disjoint_area_pick_behave_safely() {
    // 1. Avoid-only: protecting the overhang flange faces (|X| > 10) scopes
    //    hidden-rest away from the protected flanges while keeping reachable
    //    surface up to `clearance` (not shrunk by tool radius).
    let part = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(12.0, -20.0, 40.0), Point3::new(40.0, 20.0, 42.0)),
        (Point3::new(-40.0, -20.0, 40.0), Point3::new(-12.0, 20.0, 42.0)),
    ]);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 80.0, dy: 40.0, dz: 42.3 },
            Location::default(),
        )
        .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, TOOL, ball_tool(6.0)).expect("tool"));

    let part_e = model::find_by_name(&world, "PART").expect("part");
    let part_facets = model::facets_of(&world, &part_e).expect("facets");
    let feats = model::features_of(&world, &part_e).expect("features");
    let face_x = |f: &camcraft_app::geometry::feature::Face| {
        let t = part_facets[f.facets[0] as usize];
        (t.a.x + t.b.x + t.c.x) / 3.0
    };
    let wing_tops: Vec<GeoSel> = feats
        .faces
        .iter()
        .filter(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.9 && (f.offset - 42.0).abs() < 1e-3)
        .map(|f| GeoSel { entity: "PART".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert_eq!(wing_tops.len(), 2, "expected 2 wing top faces");

    // A narrow rib at X = 11.0 is outside wing_tops (X >= 12.0, clearance 0.2 -> keepout X >= 11.8)
    // and inside the overhang (X > 10.0), so avoid-only must STILL catch it (unlike tool-center keepout
    // which shrank to X <= 8.8!).
    let mut op = finish_op(SrcRef::Entity("PART".into()), 43.0, 39.0);
    op.area.do_not_touch = DoNotTouch { picks: wing_tops.clone(), clearance: 0.2 };
    let (_path, warns) = operation::generate(&world, &op, "Avoid-only finish").expect("generate");
    assert!(
        warns.iter().any(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0) && w.blocks_post()),
        "avoid-only finish must still check reachable overhang band X in [10, 11.8], got: {warns:?}"
    );

    // 2. Disjoint exclude boundary + picked face whose tool-center offsets overlap:
    //    if cuts survive, the empty target surface must still block post (never silent clean).
    let right_wing = wing_tops
        .iter()
        .find(|g| matches!(g.feature, FeatureSel::Face(id) if feats.faces.iter().any(|f| f.id == id && face_x(f) > 0.0)))
        .cloned()
        .expect("right wing");
    let mut disjoint = finish_op(SrcRef::Selection(vec![right_wing.clone()]), 43.0, 41.0);
    disjoint.area.extra.push(ExtraBoundary { mode: BoundaryMode::Exclude, shape: BoundaryShape::Picks(vec![right_wing]) });
    match operation::generate(&world, &disjoint, "Disjoint finish") {
        Err(_) => {} // refused cleanly
        Ok((_p, ws)) => assert!(
            ws.iter().any(|w| w.blocks_post()),
            "empty target surface with surviving cuts must block post, got: {ws:?}"
        ),
    }
}

#[test]
fn finish3d_scoped_inside_web_ignores_overhang_outside_picked_face() {
    // I-bar with a raised center pad over the solid web (X -8..8, Z 40..42)
    // and full rectangular block stock enclosing outer overhangs (|X| > 10).
    let part = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-8.0, -18.0, 40.0), Point3::new(8.0, 18.0, 42.0)),
    ]);
    let stock = cube(Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 42.3));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(&world, ImportModel::from_mesh("STK", stock));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::FromModel { source: "STK".into() }, Location::default())
            .expect("stock from model"),
    );
    h.execute(&world, AddTool::new(&world, TOOL, ball_tool(6.0)).expect("ball"));
    let part_e = model::find_by_name(&world, "PART").expect("part");
    let feats = model::features_of(&world, &part_e).expect("features");
    let pad_top = feats
        .faces
        .iter()
        .find(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.9 && (f.offset - 42.0).abs() < 1e-3)
        .map(|f| f.id)
        .expect("center pad top face");
    let op = finish_op(SrcRef::Selection(vec![GeoSel { entity: "PART".into(), feature: FeatureSel::Face(pad_top) }]), 43.0, 41.0);
    let (_path, warns) = operation::generate(&world, &op, "Scoped web finish").expect("generate scoped 3D Finish");
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "overhangs outside the picked face must not block post, got: {blocking:?}");

    // Complementary pin: unscoped Finish3D on the same part still catches outer flange overhangs.
    let mut unscoped = op.clone();
    unscoped.src = SrcRef::Entity("PART".into());
    let (_u_path, u_warns) = operation::generate(&world, &unscoped, "Unscoped finish").expect("generate unscoped 3D Finish");
    assert!(
        u_warns.iter().any(|w| w.blocks_post()),
        "unscoped Finish3D over the outer overhangs must still block post, got: {u_warns:?}"
    );
}
