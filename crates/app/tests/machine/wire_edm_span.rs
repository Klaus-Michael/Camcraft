//! #5817: a stated X/Y `stroke` judges the span of the lower guide over one
//! set-up on a wire EDM. Two die cuts that each fit a 45 mm X slide, and
//! that together span about 50 mm, are refused by name at the document
//! check and never post: with no setup on either op, and with one op of
//! the implicit setup beside one of the materialized `Setup1` (one
//! clamping). Y fits its slide and names the preset check that remains.
//!
//! Gate map: covers app::machine::wire_edm (check_wire_ops), post::machine
//! (span), app::setup (effective).
//! Provenance: our own tests over our own fixtures. The conditions and the
//! strokes are SYNTHETIC - invented numbers of a plausible size.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{self, MachineCheck, check_document, parse_mch};
use camcraft_app::operation::{self, Height, OpParams, SrcRef, WireContourOp, WireSide};
use camcraft_app::posting;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const WIRE: &str = include_str!("../edm/wire-edm.mch");

/// Synthetic: one complete rough condition (wire radius 0.125 + gap 0.04).
const TABLE: &str = r#"[{ "id": "C110", "name": "rough", "gap": 0.04, "wire_diameter": 0.25, "role": "rough" }]"#;

/// The template wire EDM with the synthetic table and, when `strokes` is
/// given, an X and a Y slide stroke.
fn machine_text(strokes: Option<(f64, f64)>) -> String {
    let mut v: serde_json::Value = serde_json::from_str(WIRE).expect("template json");
    v["edm"]["conditions"] = serde_json::from_str(TABLE).expect("conditions json");
    if let Some((x, y)) = strokes {
        v["kinematics"]["default"]["parts"][0]["parts"][0]["stroke"] = serde_json::json!(x);
        v["kinematics"]["default"]["parts"][0]["parts"][0]["parts"][0]["stroke"] = serde_json::json!(y);
    }
    v.to_string()
}

fn mount(world: &World, h: &mut History, text: &str) {
    let m = parse_mch(text).expect("parses");
    h.execute(world, LoadMachine::new(world, "wire.mch".into(), Some(m)).expect("mount"));
}

/// A 20 x 10 slug with 2 mm corners centred on (`cx`, 0), extruded from
/// z = 0 to z = 12.
fn slug_at(cx: f64) -> Mesh {
    let (hx, hy, r) = (8.0, 3.0, 2.0);
    let mut pts = Vec::new();
    for (x, y, a0) in [(hx, hy, 0.0_f64), (-hx, hy, 90.0), (-hx, -hy, 180.0), (hx, -hy, 270.0)] {
        for s in 0..=30 {
            let t = (a0 + 3.0 * f64::from(s)).to_radians();
            pts.push((cx + x + r * t.cos(), y + r * t.sin()));
        }
    }
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(cx, 0.0, 12.0), p(a, 12.0), p(b, 12.0)));
        f.push(Triangle::new(Point3::new(cx, 0.0, 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

/// A die cut with its start hole at (`cx`, 0).
fn die(cx: f64) -> OpParams {
    OpParams::WireContour(WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Die,
        picks: camcraft_app::path_picks::PathPicks {
            start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(cx, 0.0))],
            exit: Vec::new(), tabs: Vec::new(),
        },
        tabs: None,
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: false,
    })
}

fn add_die(world: &World, h: &mut History, name: &str, model: &str) {
    let cx = if model == "left" { -15.0 } else { 15.0 };
    h.execute(world, CreateOperation::new(world, name, "EDM-W025", SrcRef::Entity(model.into()), die(cx)).expect("die"));
    h.execute(world, GenerateOperation::new(world, name).expect("generates"));
}

/// A wire EDM with the 45 mm X and 100 mm Y slides mounted, and two
/// slugs centred at X -15 and X 15. When `setup_between`, `Setup1` is
/// created after the first die, so the second die joins it by name.
fn two_dies(setup_between: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    mount(&world, &mut h, &machine_text(Some((45.0, 100.0))));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire tool"));
    h.execute(&world, ImportModel::from_mesh("left", slug_at(-15.0)));
    h.execute(&world, ImportModel::from_mesh("right", slug_at(15.0)));
    add_die(&world, &mut h, "Die1", "left");
    if setup_between {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    }
    add_die(&world, &mut h, "Die2", "right");
    world
}

fn checked(world: &World) -> MachineCheck {
    let (_, m) = machine::of(world);
    check_document(world, &m.expect("the wire EDM is mounted")).expect("checks")
}

fn declared_setup(world: &World, name: &str) -> Option<String> {
    let e = camcraft_app::model::find_by_name(world, name).expect("op");
    camcraft_app::model::operation_of(world, &e).expect("an operation").setup
}

/// The span is refused by name, Y is in its slide, and the post is blocked.
fn assert_refused_and_never_posts(world: &World, tag: &str) {
    let c = checked(world);
    assert!(c.problems.iter().any(|p| p.contains(" in X") && p.contains("the slide is 45.000 mm long")), "{:?}", c.problems);
    assert!(!c.problems.iter().any(|p| p.contains(" in Y")), "{:?}", c.problems);
    assert!(!c.problems.iter().any(|p| p.contains("the stroke is")), "no position is outside a band: {:?}", c.problems);
    assert!(c.notes.iter().any(|n| n.contains("Y spans") && n.contains("of the 100.000 mm slide")), "{:?}", c.notes);
    let report = posting::verification_report(world);
    assert!(report.problems.iter().any(|p| p.contains("the slide is 45.000 mm long")), "the span blocks the post: {:?}", report.problems);
    let path = std::env::temp_dir().join(format!("camcraft_wire_span_{tag}_{}.nc", std::process::id()));
    let posted = posting::post_setup(world, &path);
    let _ = std::fs::remove_file(&path);
    assert!(posted.is_err(), "a span past the slide never posts");
}

#[test]
fn each_die_alone_fits_the_x_slide() {
    for model in ["left", "right"] {
        let world = new_world();
        let mut h = History::default();
        mount(&world, &mut h, &machine_text(Some((45.0, 100.0))));
        h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire tool"));
        h.execute(&world, ImportModel::from_mesh(model, slug_at(if model == "left" { -15.0 } else { 15.0 })));
        add_die(&world, &mut h, "Die1", model);
        let c = checked(&world);
        assert!(c.problems.is_empty(), "{model}: {:?}", c.problems);
        assert!(c.notes.iter().any(|n| n.contains("X spans") && n.contains("of the 45.000 mm slide")), "{model}: {:?}", c.notes);
    }
}

#[test]
fn two_dies_of_one_program_past_the_x_slide_are_refused_and_never_post() {
    let world = two_dies(false);
    assert_eq!((declared_setup(&world, "Die1"), declared_setup(&world, "Die2")), (None, None));
    assert_refused_and_never_posts(&world, "program");
}

#[test]
fn an_implicit_setup_op_and_a_setup1_op_are_one_clamping_for_the_span() {
    let world = two_dies(true);
    assert_eq!(
        (declared_setup(&world, "Die1"), declared_setup(&world, "Die2")),
        (None, Some("Setup1".to_owned())),
        "Die1 keeps no setup, Die2 joins the materialized Setup1"
    );
    assert_refused_and_never_posts(&world, "setup1");
}

#[test]
fn a_wire_edm_that_states_no_stroke_judges_no_span() {
    let world = two_dies(false);
    let mut h = History::default();
    mount(&world, &mut h, &machine_text(None));
    let c = checked(&world);
    assert!(c.problems.is_empty() && !c.notes.iter().any(|n| n.contains(" spans ")), "{:?} {:?}", c.problems, c.notes);
}
