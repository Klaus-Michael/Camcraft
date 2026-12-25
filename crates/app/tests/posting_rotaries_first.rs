//! #3100: the `rotariesBeforeTraverse` declaration is backed by the real
//! posted order. A post that declares it takes its 3+2 operations out of
//! the posed first-traverse law (the law then reads the operation's own
//! pose), so each shipped post that declares it must post, in each
//! section that turns a rotary, the safe-Z move and the rotary move
//! BEFORE the first X/Y traverse. A script change that breaks the order
//! fails here; a new shipped post that declares it fails the registry
//! check until it has its own order test.
//!
//! Provenance: our own tests over our own post scripts and commands; the
//! LinuxCNC G-code reference for G53 (machine coordinates). No vendor
//! material.
//!
//! Gate map (#3100): covers app::posting, post::dialect
//! (turns_rotaries_first), post::post (tormach.cps, haas.cps).

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SelectPost, SetSetupWcsFromPivot,
    SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef, Tilt};
use camcraft_app::post::dialect::turns_rotaries_first;
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const TOOL: &str = "EM 6";

fn slot(a_deg: f64) -> OpParams {
    let above = |mm: f64| Height::of(HeightReference::TopOfStock, mm);
    OpParams::Slot {
        a: Point2::new(10.0, 0.0),
        b: Point2::new(30.0, 0.0),
        width: 6.0,
        stock_to_leave: 0.0,
        clearance_z: above(10.0),
        retract_z: None,
        top_z: above(0.0),
        bottom_z: above(-0.5),
        stepdown: 0.5,
        stepover: 3.0,
        feed: 400.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: Some(Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] }),
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

#[test]
fn only_the_tormach_and_haas_posts_declare_that_they_turn_the_rotaries_first() {
    // Each shipped post that declares it needs an order test below.
    let declaring: Vec<&str> = posting::BUILTINS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| posting::builtin_post_text(name).is_ok_and(|t| turns_rotaries_first(t).unwrap_or(false)))
        .collect();
    assert_eq!(declaring, ["Haas", "Tormach PathPilot"]);
}

#[test]
fn the_tormach_post_turns_a_at_safe_z_before_each_first_xy_traverse() {
    turns_a_first("Tormach 770MX + microARC 4", "Tormach PathPilot");
}

/// #1984: the Haas post on a VF-2 with an HRT210, the same order.
#[test]
fn the_haas_post_turns_a_at_safe_z_before_each_first_xy_traverse() {
    turns_a_first("Haas VF-2 + HRT210", "Haas");
}

/// #8377: the two tests above once posted to one temp name. A folder now
/// holds that name, and the check still posts into a folder of its own.
#[test]
fn the_rotaries_first_check_posts_to_a_file_that_no_other_test_names() {
    let shared = std::env::temp_dir().join(format!("camcraft_3100_{}.nc", std::process::id()));
    std::fs::create_dir_all(&shared).expect("hold the old shared name");
    turns_a_first("Tormach 770MX + microARC 4", "Tormach PathPilot");
    let _ = std::fs::remove_dir(&shared);
}

fn turns_a_first(machine: &str, post: &str) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, machine).expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    let at = Location { pos: Point3::new(20.0, 0.0, -25.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 50.0, dz: 50.0 }, at).expect("stock"));
    // #5455: the block is centred on the A line, so the WCS origin is on the pivot.
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let (_, mut t) = catalog().into_iter().next().expect("catalog tool");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.flute_len = 20.0;
    t.rpm = 6000.0;
    t.feed = 400.0;
    h.execute(&world, AddTool::new(&world, TOOL, t).expect("tool"));
    for (name, a) in [("A90", 90.0), ("A-90", -90.0), ("A30", 30.0)] {
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, slot(a)).expect(name));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    // #8377: a folder of this call's own; two tests of one process call this.
    let dir = tempfile::tempdir().expect("temp dir");
    let posted = posting::post_setup(&world, &dir.path().join("post.nc"))
        .unwrap_or_else(|e| panic!("posts on the {machine}: {e}"));
    let sections: Vec<&str> = posted.program.split("(OPERATION: ").skip(1).collect();
    assert_eq!(sections.len(), 3, "{}", posted.program);
    for section in sections {
        // The motion blocks only: a comment can name an axis ("G54 Y0 Z0").
        let lines: Vec<&str> = section.lines().filter(|l| !l.starts_with('(')).collect();
        let turn = lines.iter().position(|l| l.starts_with("G0 A")).unwrap_or_else(|| panic!("each section turns A:\n{section}"));
        let xy = lines.iter().position(|l| l.split_whitespace().any(|w| w.starts_with('X') || w.starts_with('Y'))).unwrap_or_else(|| panic!("no X/Y move:\n{section}"));
        assert!(turn < xy, "A turns before the first X/Y traverse:\n{section}");
        assert!(turn > 0 && lines[turn - 1].starts_with("G53 G0 Z"), "A turns right after the safe-Z move:\n{section}");
    }
}

#[test]
fn grblhal_posts_a_generated_index_after_the_setup_states_its_swing_clearance() {
    posts_a_generated_index("grblHAL 4-axis", "grblHAL", "Z0");
}

/// #8076: the Grbl 1.1 post on its 4-axis machine, the same generated slot.
#[test]
fn grbl_posts_a_generated_index_after_the_setup_states_its_swing_clearance() {
    posts_a_generated_index("Grbl 4-axis", "Grbl 1.1", "Z0");
}

/// #8076 slice 4: the FluidNC post on its 4-axis machine, the same generated slot.
#[test]
fn fluidnc_posts_a_generated_index_after_the_setup_states_its_swing_clearance() {
    posts_a_generated_index("FluidNC 4-axis", "FluidNC", "Z-1");
}

fn posts_a_generated_index(machine: &str, post: &str, safe_z: &str) {
    use camcraft_app::commands::SetSetupNoseToAxis;

    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, machine).expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 20.0, dz: 20.0 }, at).expect("stock"));
    let (_, mut t) = catalog().into_iter().next().expect("catalog tool");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.flute_len = 20.0;
    t.rpm = 6000.0;
    t.feed = 400.0;
    h.execute(&world, AddTool::new(&world, TOOL, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "A30", TOOL, SrcRef::Stock, slot(30.0)).expect("slot"));
    h.execute(&world, GenerateOperation::new(&world, "A30").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    // #5455: the block is centred on the A line, so the WCS origin is on the pivot.
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));

    let out = std::env::temp_dir().join(format!("camcraft_{}_{}.nc", post.replace(' ', "_"), std::process::id()));
    let error = posting::post_setup(&world, &out).expect_err("missing sweep measurement");
    assert!(error.contains("nose_to_axis"), "{error}");
    h.execute(&world, SetSetupNoseToAxis::new(&world, "Setup1", Some(250.0)).expect("test setup measurement"));
    let posted = posting::post_setup(&world, &out).expect("verified setup posts");
    let _ = std::fs::remove_file(out);
    assert!(posted.program.contains(&format!("G53 G0 {safe_z}\nG0 A30\nG0 X")), "{}", posted.program);
    assert!(posted.program.contains("G1 X") && posted.program.contains("F400"), "{}", posted.program);
}
