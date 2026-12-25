//! #3067: rings about Y on a machine whose only rotary turns about X.
//! The flat branch of the Rotary Contour fits rings about any
//! horizontal axis, so a bar laid along world Y gets rings about Y. The
//! Tormach 770MX + microARC 4 states one rotary, an A about X. What
//! "right" means here: that program is refused BY NAME, and no NC file
//! is written. At generation the stated-line judge refuses first ("disagree
//! with the stated rotary line (A)"); the letter door ("states no rotary
//! on that line") refuses when the op itself states Y. A path made before
//! the machine was mounted is refused by the machine check (the pose
//! judge: "cannot reach that pose") and does not post (the stale-inputs
//! gate stands in front of the pose judge there). Pins existing
//! behaviour; nothing here changes what is cut.
//! Provenance: our own test over our own bar, machine file and commands.
//!
//! Gate map (M4.4): covers camcraft_app::operation (rotary_gate), post::machine
//! (judge: the pose gate), app::posting (post_setup).
//! Lane shape (M4.4): both tests run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
    SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{check_document, parse_mch};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

const TAU: f64 = std::f64::consts::TAU;
const ARC4: &str = "Tormach 770MX + microARC 4";
/// The turned bar's meridian (rho, s): wall r6, shoulder, neck r5.
const MERIDIAN: [(f64, f64); 6] = [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];

/// The bar revolved about world Y (laid along Y), 16 facets around,
/// centred on the origin.
fn bar_along_y() -> Vec<Triangle> {
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(rho * th.cos(), s, rho * th.sin())
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..16 {
            let k = (j + 1) % 16;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

fn contour(stated_axis: Option<[f64; 3]>) -> OpParams {
    OpParams::RotaryContour {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(-14.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis,
        picks: Default::default(),
        pass_lead: Default::default(),
    }
}

/// The ball, a tight box about the Y bar, the bar and the op "OP"; the
/// microARC 4, its post and a setup on the pivot when `mounted`.
fn world(mounted: bool, stated_axis: Option<[f64; 3]>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if mounted {
        mount_machine(&world);
    }
    let stock = SetStock::new(&world, StockShape::Box { dx: 14.0, dy: 34.0, dz: 14.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar_along_y())));
    let op = CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("bar".into()), contour(stated_axis));
    h.execute(&world, op.expect("create"));
    world
}

/// The microARC 4 alone.
fn mount_machine(world: &World) {
    History::default().execute(world, LoadMachine::builtin(world, ARC4).expect("machine"));
}

/// The PathPilot post and a setup on the A pivot.
fn mount_setup(world: &World) {
    let mut h = History::default();
    h.execute(world, SelectPost::new(world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    h.execute(world, CreateSetup::new(world, None, None).expect("setup"));
    h.execute(world, SetSetupWcsFromPivot::new(world, "Setup1", Some([0.0; 3])).expect("pivot"));
}

#[test]
fn rings_about_y_are_refused_by_name_at_generation_on_an_a_about_x_table() {
    // The machine's stated A line is judged against the part first: the
    // bar turns about Y, the table's line is X.
    let world = world(true, None);
    let why = GenerateOperation::new(&world, "OP").err().expect("an A about X cannot hold rings about Y").to_string();
    assert!(why.contains("disagree with the stated rotary line (A)"), "{why}");
    assert!(why.contains("along (0.000, 1.000, 0.000)"), "{why}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "no path is cached for a refused op");
}

#[test]
fn rings_about_y_stated_on_the_op_meet_the_letter_door_on_an_a_about_x_table() {
    // The op states Y itself, so the part agrees with the line it names
    // and the machine's letter door is what refuses.
    let world = world(true, Some([0.0, 1.0, 0.0]));
    let why = GenerateOperation::new(&world, "OP").err().expect("no rotary about Y on this machine").to_string();
    assert!(why.contains("Rotary Contour turns the part about (0.000, 1.000, 0.000)"), "{why}");
    assert!(why.contains("states no rotary on that line"), "{why}");
    assert!(why.contains(ARC4), "{why}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "no path is cached for a refused op");
}

/// The rings about Y, generated with no machine mounted: nothing states
/// a rotary line then, so the letter door and the stated-line judge
/// check nothing.
fn path_made_with_no_machine() -> World {
    let world = world(false, None);
    mount_setup(&world);
    let cmd = GenerateOperation::new(&world, "OP").expect("with no machine the rings about Y generate");
    History::default().execute(&world, cmd);
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_some_and(|t| !t.path.moves.is_empty()), "a path exists");
    world
}

#[test]
fn a_path_made_before_the_machine_is_refused_by_the_check_by_name() {
    // The machine check, given the A about X table, refuses the path.
    let world = path_made_with_no_machine();
    let machine = parse_mch(camcraft_app::posting::builtin_machine_text(ARC4).expect("shipped")).expect("parses");
    let check = check_document(&world, &machine).expect("checks");
    assert!(!check.is_ok(), "rings about Y are out of an A about X table's reach");
    assert!(
        check.problems.iter().any(|p| p.contains("cannot reach that pose") || p.contains("states no B axis")),
        "{:?}",
        check.problems
    );
}

#[test]
fn a_path_made_before_the_machine_does_not_post_and_writes_no_file() {
    // Mounting the table after generation: the post is refused before
    // any file is written - by the stale-inputs gate, and behind it by
    // the pose judge ("cannot reach that pose"); either refuses.
    let world = path_made_with_no_machine();
    mount_machine(&world);
    let out = std::env::temp_dir().join(format!("camcraft_3067_{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(&world, &out).expect_err("the post must not run");
    let written = out.exists();
    let _ = std::fs::remove_file(&out);
    assert!(!written, "a refused post writes nothing");
    assert!(err.contains("inputs moved since generation") || err.contains("cannot reach that pose"), "{err}");
}
