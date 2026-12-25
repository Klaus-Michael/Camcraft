//! #8734: the keyless drill chuck holders: the collision envelope reads them, a shank outside the
//! jaws' range is refused, and a chuck on a tool that cuts sideways warns (a drill does not).
//! Gate map: covers app::tool_body (drill_chuck), app::posting (gate warnings), app::setup_sheet.
//! Provenance: our own tests over our own holder table.

use super::*;

/// A keyless drill chuck on a BT40 mount (nose 50, sleeve 52 over the
/// first 70 mm): a wall 25.9 mm off the axis, 22 to 32 mm above the closed
/// jaws' nose face, is missed by the catalog's Ø44 holder cylinder and struck by the
/// sleeve; a wall 26.1 mm off the axis clears it. The shipped table is read:
/// the chuck is the entry a user picks by name.
#[test]
fn a_drill_chuck_sleeve_strikes_a_wall_the_holder_cylinder_misses() {
    let chuck = "BT40 Keyless drill chuck 1-13 mm";
    let projection = 40.0;
    let wall_z = CUT_Z + projection + 22.0;

    let (world, mut history) = face_world();
    plant_wall(&world, &mut history, 25.9, wall_z, 10.0);
    assert_eq!(holder_hits(&world), 0, "the plain holder cylinder misses the wall");
    history.execute(&world, SetToolBody::library(&world, TOOL, chuck, None, Some(projection)).expect("pick"));
    regenerate(&world, &mut history);
    assert!(holder_hits(&world) > 0, "the sleeve strikes it");

    let (world, mut history) = face_world();
    plant_wall(&world, &mut history, 26.1, wall_z, 10.0);
    history.execute(&world, SetToolBody::library(&world, TOOL, chuck, None, Some(projection)).expect("pick"));
    regenerate(&world, &mut history);
    assert_eq!(holder_hits(&world), 0, "a wall outside the sleeve is clear");
}

/// The jaws take a round shank of their range only: a 6 mm tool picks the
/// 1-13 mm chuck, a 16 mm shank is refused by name, and a shank edit past the
/// range after the pick is refused too.
#[test]
fn a_drill_chuck_pick_is_refused_outside_its_range() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "BT40 Keyless drill chuck 1-13 mm", None, Some(40.0)).expect("6 mm fits"));
    let e = model::find_by_name(&world, TOOL).expect("tool");
    let body = tool_body::body_of(&world, &e).expect("body");
    let wide = Tool { shank_d: 16.0, ..catalog_tool(TOOL) };
    let why = tool_body::fits(&wide, &body).expect_err("a 16 mm shank is past 13 mm");
    assert!(why.contains("BT40 Keyless drill chuck 1-13 mm"), "{why}");
    assert!(tool_body::fits(&Tool { shank_d: 13.0, ..catalog_tool(TOOL) }, &body).is_ok());
}

/// A chuck holds a tool along its axis. Which kinds count as axial is a
/// table over every kind: a tool that cuts sideways in the jaws is warned.
#[test]
fn only_axial_tools_are_free_of_the_drill_chuck_side_load_warning() {
    use camcraft_app::tool_body::drill_chuck::axial;
    use camcraft_app::tools::ToolKind as K;
    for kind in [K::Drill, K::SpotDrill, K::CenterDrill, K::Reamer, K::Counterbore, K::Tap] {
        assert!(axial(kind), "{kind:?} loads the jaws along the axis");
    }
    // The end mill (and the face mill that is one), the chamfer mill and the rest cut sideways.
    for kind in [K::EndMill, K::BallNose, K::BullNose, K::Taper, K::ThreadMill, K::TSlot, K::Keyseat, K::Dovetail, K::Lollipop, K::FormMill, K::Bore] {
        assert!(!axial(kind), "{kind:?} loads the jaws sideways");
    }
}

/// The warning stands at each place: the operation's hold count and the Review
/// list, the setup sheet and the post check. It warns; it never blocks.
#[test]
fn a_milling_tool_in_a_drill_chuck_warns_in_review_on_the_sheet_and_on_post() {
    use camcraft_app::{operation, posting};
    let (w, mut h) = face_world();
    let review = |world: &World| {
        posting::verification_report(world).warnings.into_iter().filter(|r| r.kind == "drill_chuck").map(|r| r.message).collect::<Vec<_>>()
    };
    let op = model::find_by_name(&w, "Face1").expect("Face1");
    let held = operation::post_hold(&w, &op);
    assert!(review(&w).is_empty());
    let chuck = "BT40 Keyless drill chuck 1-13 mm";
    h.execute(&w, SetToolBody::library(&w, TOOL, chuck, None, Some(40.0)).expect("pick"));
    regenerate(&w, &mut h);
    assert_eq!(operation::post_hold(&w, &op).warnings, held.warnings + 1, "the operation counts it");
    assert_eq!(operation::post_hold(&w, &op).blocking, held.blocking, "a warning, not a block");
    let warnings = review(&w);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("a drill chuck does not hold side load"), "{warnings:?}");
    let sheet = camcraft_app::setup_sheet::render(&w, None).expect("setup sheet");
    assert!(sheet.contains(chuck) && sheet.contains("GAUGE 132 mm") && sheet.contains("STICK-OUT 40 mm"), "{sheet}");
    assert!(sheet.contains("REVIEW a drill chuck does not hold side load"), "{sheet}");
    let posted = posting::post_setup_unwritten(&w).expect("a warning permits posting");
    assert!(posted.warning_findings().iter().any(|r| r["kind"] == "drill_chuck" && r["blocks_post"] == false));
}

/// The other side of the warning: a drill in the same chuck, on a Drill
/// operation, gets none at any of the five places.
#[test]
fn a_drill_in_a_drill_chuck_gets_no_side_load_warning_anywhere() {
    use camcraft_app::commands::ImportModel;
    use camcraft_app::drilling::CycleChoice;
    use camcraft_app::geo2d::Point2;
    use camcraft_app::geometry::{cube, Point3 as P};
    use camcraft_app::operation::Height;
    use camcraft_app::{operation, posting};

    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, AddTool::new(&w, "DR-0600", catalog_tool("DR-0600")).expect("drill"));
    h.execute(&w, ImportModel::from_mesh("block", cube(P::new(-20.0, -20.0, -10.0), P::new(20.0, 20.0, 20.0))));
    let params = OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![camcraft_app::drilling::Hole {
            xy: Point2::new(0.0, 0.0),
            radius: 3.0,
            entry_z: 20.0,
            floor_z: 8.0,
            through: false,
            stepped: false,
        }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&w, CreateOperation::new(&w, "Drill1", "DR-0600", SrcRef::Entity("block".into()), params).expect("create"));
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("generate"));
    let op = model::find_by_name(&w, "Drill1").expect("Drill1");
    let before = operation::post_hold(&w, &op);

    let chuck = "BT40 Keyless drill chuck 1-13 mm";
    h.execute(&w, SetToolBody::library(&w, "DR-0600", chuck, None, Some(40.0)).expect("pick"));
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("regenerate"));
    assert!(camcraft_app::tool_body::drill_chuck::axial(camcraft_app::tools::ToolKind::Drill), "the picker note shares this test");
    assert!(!camcraft_app::tool_body::drill_chuck::side_load(&w, &op), "the drill is axial");
    assert_eq!(operation::post_hold(&w, &op).warnings, before.warnings, "the operation counts none");
    assert!(posting::verification_report(&w).warnings.iter().all(|r| r.kind != "drill_chuck"), "none in Review");
    let sheet = camcraft_app::setup_sheet::render(&w, None).expect("setup sheet");
    assert!(sheet.contains(chuck), "the holder is named: {sheet}");
    assert!(!sheet.contains("does not hold side load"), "none on the sheet: {sheet}");
    // The block has no hole, so a real post is blocked by the drill's own findings.
    // The post check reads the chuck texts of this function, for the whole program and for each file.
    assert!(camcraft_app::tool_body::drill_chuck::texts(&w, None).is_empty(), "none on post");
    assert!(camcraft_app::tool_body::drill_chuck::texts(&w, Some(&["Drill1".to_owned()])).is_empty());
}
