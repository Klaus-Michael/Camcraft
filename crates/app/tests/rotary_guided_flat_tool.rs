//! #7523 slice 3: Rotary Guided takes a flat end mill, and (#8210) a bull
//! nose again now that the verifier reads its corner on a turning pass on
//! its core (#8190); a bull whose flute ends inside its corner stays
//! refused by name.
//! On the rotary suite's laid bar (a round wall, a shoulder cone, a neck,
//! steered by a straight seam) and on the twisted hexagonal bar (six
//! flats, steered by a helical crease), the program the app generates is
//! judged by the verifier on the REAL cutter (the posed sweep of #7520)
//! at a tolerance of 0.01 mm, which is also the deepest gouge that law
//! lets pass: no gouge, no "not judged", and the rest - not measured yet
//! for a flat tool - holds the post by name, at the post itself too. The
//! options the slice does not prove refuse by name through the app.
//!
//! Provenance: our own fixtures (`common::rotary_bar`, `common::twisted_bar`).
//! Gate map (#7523): covers app::operation, sim::verify, motion::multiaxis.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, LoadMachine, SetOperationDoNotTouch, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, OpParams};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

mod common;

use common::rotary_bar::{guide_picks, laid_at, BAR_R, HALF_L};
use common::twisted_bar::{self, hand_change};

const MICROARC: &str = "Tormach 770MX + microARC 4";

fn catalog_tool(name: &str) -> camcraft_app::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// The suite's Rotary Guided settings at a tolerance of 0.01 mm (the
/// deepest gouge the verifier lets pass), `f` applied to them.
fn guided(f: impl FnOnce(&mut OpParams)) -> OpParams {
    let mut p = common::rotary_bar::params(common::rotary_bar::Kind::Guided);
    let OpParams::RotaryGuided { tolerance, stepover, .. } = &mut p else { unreachable!("Rotary Guided") };
    // The stepover sets the passes only: the proof and the verdict read the tolerance.
    (*tolerance, *stepover) = (0.01, Some(2.0));
    f(&mut p);
    p
}

/// The laid bar (wall r6, shoulder cone, neck r5) in its d12.4 bar
/// stock on the microARC's A, with `tool` and the op "OP" over the
/// straight seam; nothing generated.
fn laid_bar(tool: &str, p: OpParams) -> World {
    laid_bar_with(tool, catalog_tool(tool), p)
}

/// [`laid_bar`] with the tool `t` under the name `tool`.
fn laid_bar_with(tool: &str, t: camcraft_app::tools::Tool, p: OpParams) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, MICROARC).expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * BAR_R, height: 2.0 * HALF_L }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    h.execute(&world, CreateOperation::new(&world, "OP", tool, guide_picks(&world), p).expect("create"));
    world
}

/// The twisted hexagonal bar on the microARC's A with `tool`, steered by
/// its helical crease; nothing generated.
fn twisted(tool: &str, p: OpParams) -> World {
    twisted_bar::world_with(tool, 0, hand_change, p, |w, h| h.execute(w, LoadMachine::builtin(w, MICROARC).expect("machine")))
}

fn generate(world: &World) -> Result<(Toolpath, Vec<Warning>), String> {
    let e = model::find_by_name(world, "OP").expect("op");
    let op: Operation = model::operation_of(world, &e).expect("operation");
    camcraft_app::operation::generate(world, &op, "OP").map_err(|e| e.to_string())
}

/// The verifier judged the real cutter: no gouge, nothing "not judged",
/// and the only blocking finding is the rest it does not measure yet.
fn judged_clean_and_held((path, warns): &(Toolpath, Vec<Warning>), tool: &str) {
    let gouge: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })).collect();
    assert!(gouge.is_empty(), "{tool}: the real cutter gouges: {gouge:?}");
    let unjudged: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::EnvelopeUnjudged { .. })).collect();
    assert!(unjudged.is_empty(), "{tool}: the program is read, not skipped: {unjudged:?}");
    assert!(warns.iter().any(|w| matches!(w, Warning::RestUnjudged { .. }) && w.blocks_post()), "{tool}: the rest holds the post: {warns:?}");
    let other: Vec<_> = warns.iter().filter(|w| w.blocks_post() && !matches!(w, Warning::RestUnjudged { .. })).collect();
    assert!(other.is_empty(), "{tool}: no other blocking finding: {other:?}");
    assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 100, "{tool}: the passes cut");
    assert!(path.notes.iter().any(|n| n.contains("Rotary Guided: cut with a")), "{tool}: {:?}", path.notes);
}

#[test]
fn a_flat_end_mill_finishes_the_laid_bar_judged_on_its_real_shape() {
    let tool = "EM-0600-4FL";
    let got = generate(&laid_bar(tool, guided(|_| {}))).unwrap_or_else(|e| panic!("{tool} generates: {e}"));
    judged_clean_and_held(&got, tool);
}

#[test]
fn a_flat_end_mill_finishes_the_twisted_hexagonal_bar_judged_on_its_real_shape() {
    // The passes turn through the A pole here: the cuts there are split
    // until the controller's letters hold the proved pose.
    let tool = "EM-0600-4FL";
    let got = generate(&twisted(tool, guided(|_| {}))).unwrap_or_else(|e| panic!("{tool} generates: {e}"));
    judged_clean_and_held(&got, tool);
}

/// The post of a flat-tool program is refused by name at the post itself.
#[test]
fn a_flat_end_mill_program_is_held_at_the_post() {
    let world = laid_bar("EM-0600-4FL", guided(|_| {}));
    History::default().execute(&world, camcraft_app::commands::GenerateOperation::new(&world, "OP").expect("generate"));
    twisted_bar::state_pivot(&world);
    let e = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("held");
    assert!(e.contains("flat or bull-nose rest unmeasured"), "{e}");
}

fn refused(world: &World) -> String {
    generate(world).map(|(p, _)| p.moves.len()).expect_err("a refusal by name")
}

#[test]
fn each_setting_not_proved_for_a_flat_tool_is_refused_by_name_through_the_app() {
    let set = |f: fn(&mut OpParams)| guided(f);
    for (what, p) in [
        ("a stock to leave", set(|p| if let OpParams::RotaryGuided { stock_to_leave, .. } = p { *stock_to_leave = 0.2 })),
        ("a stepdown", set(|p| if let OpParams::RotaryGuided { stepdown, .. } = p { *stepdown = Some(1.0) })),
        ("a lateral shift", set(|p| if let OpParams::RotaryGuided { lateral_shift, .. } = p { *lateral_shift = 1.0 })),
        ("a pass lead", set(|p| if let OpParams::RotaryGuided { pass_lead, .. } = p { *pass_lead = RotaryLead::Tangential { radius: 2.0 } })),
    ] {
        let msg = refused(&laid_bar("EM-0600-4FL", p));
        assert!(msg.contains(&format!("Rotary Guided with a flat end mill: {what}")), "{what}: {msg}");
    }
}

#[test]
fn a_do_not_touch_item_is_refused_by_name_through_the_app() {
    let world = laid_bar("EM-0600-4FL", guided(|_| {}));
    let bar = model::find_by_name(&world, "bar").expect("bar");
    let face = model::features_of(&world, &bar).expect("features").faces.first().expect("a face").id;
    let picks = vec![GeoSel { entity: "bar".into(), feature: FeatureSel::Face(face) }];
    let dnt = DoNotTouch { clearance: 0.5, picks };
    History::default().execute(&world, SetOperationDoNotTouch::new(&world, "OP", dnt).expect("the kind takes the items"));
    let msg = refused(&world);
    assert!(msg.contains("Rotary Guided with a flat end mill: \"Do not touch\" items"), "{msg}");
}

/// #8210: a bull nose whose flute ends inside its corner keeps the
/// verifier's radial reading there (#8190), so a proved turning pass can
/// still read a false gouge: refused by name through the app.
#[test]
fn a_bull_nose_whose_flute_ends_inside_its_corner_is_refused_by_name() {
    let mut t = catalog_tool("BB-0600-R1");
    t.flute_len = 0.5 * t.corner_r;
    let msg = refused(&laid_bar_with("SHORT-BULL", t, guided(|_| {})));
    assert!(msg.contains("Rotary Guided with a bull-nose tool ('SHORT-BULL') whose flute length 0.500 is shorter than its corner radius"), "{msg}");
}

#[path = "rotary_guided_flat_tool/bull_nose.rs"]
mod bull_nose;
