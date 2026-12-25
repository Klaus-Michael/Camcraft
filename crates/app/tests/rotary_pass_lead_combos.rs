//! #7479 slice A with main's other Rotary Parallel options, through the
//! document, on the rotary suite's laid bar (`common::rotary_bar`: wall
//! r6 over x -16..-2, a shoulder cone to x 2, the neck r5 to x 16):
//! - "Do not touch" (#7407): a lead that would come within the clearance
//!   of a protected face is not written, by name; its pass keeps its
//!   plunge, and the program generates and passes the post gate. Before
//!   the leads read the items, the generation's full-tool proof refused
//!   the whole operation instead.
//! - With a stock to leave (#7477) the same, at the clearance plus the
//!   allowance.
//! - A tool that is not centre-cutting is refused by the centre-cutting
//!   guard with the lead on exactly as with it off.
//! - With a stepdown (#7470, #7471), read from the project file: a kind
//!   that has both refuses the pair by name; a kind that has one of the
//!   two keeps only that one.
//!
//! Gate map (#7479): covers app::operation (generate, rotary_pass_lead),
//! motion::multiaxis::rotary_lead_posed, sim::verify (avoid).
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

mod common;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, EditOperationParams, GenerateOperation, History, SetOperationDoNotTouch};
use camcraft_app::geometry::Triangle;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{self, DoNotTouch, FeatureSel, GeoSel, OpParams};
use camcraft_app::project;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use common::rotary_bar::{world_for, Kind};

fn set(world: &World, lead: RotaryLead, leave: f64) {
    let e = model::find_by_name(world, "OP").expect("op");
    let mut params = model::operation_of(world, &e).expect("operation").params.clone();
    let OpParams::RotaryParallel { pass_lead, stock_to_leave, .. } = &mut params else { panic!("a Rotary Parallel op") };
    (*pass_lead, *stock_to_leave) = (lead, leave);
    let mut h = History::default();
    h.execute(world, EditOperationParams::new(world, "OP", params).expect("edit"));
}

fn run_with(world: &World, tool: &str) -> Result<Toolpath, String> {
    let e = model::find_by_name(world, "OP").expect("op");
    let mut op = model::operation_of(world, &e).expect("operation");
    op.tool = tool.into();
    operation::generate(world, &op, "OP").map(|(p, _)| p).map_err(|e| e.to_string())
}

/// The shoulder cone's faces (x -2..2) on the +y side.
fn shoulder(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    let near = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| p.x >= -2.0 - 1e-6 && p.x <= 2.0 + 1e-6 && p.y > 1.0);
    let picks: Vec<GeoSel> = model::features_of(world, &e)
        .expect("features")
        .faces
        .iter()
        .filter(|f| !f.facets.is_empty() && f.facets.iter().all(|&i| near(&tris[i as usize])))
        .map(|f| GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert!(!picks.is_empty(), "the shoulder has faces on +y");
    picks
}

#[test]
fn a_lead_by_a_protected_shoulder_keeps_its_plunge_and_the_program_keeps_the_clearance() {
    for (leave, clear) in [(0.0, "0.500"), (0.4, "0.900")] {
        let world = world_for(Kind::Parallel);
        let mut h = History::default();
        let dnt = DoNotTouch { clearance: 0.5, picks: shoulder(&world) };
        h.execute(&world, SetOperationDoNotTouch::new(&world, "OP", dnt).expect("the kind takes 'Do not touch'"));
        // A 2 mm lead swings into the clearance by the shoulder; 1 mm does not.
        set(&world, RotaryLead::Tangential { radius: 2.0 }, leave);
        let path = run_with(&world, "BN-0600").unwrap_or_else(|e| panic!("s = {leave}: generates: {e}"));
        let kept: Vec<_> = path.notes.iter().filter(|n| n.contains("keeps its")).collect();
        assert!(!kept.is_empty(), "s = {leave}: a lead by the shoulder is refused: {:?}", path.notes);
        let words = format!("inside the {clear} mm clearance of 'Do not touch' bar face");
        assert!(kept.iter().all(|n| n.contains("tangential lead-in is not written") && n.contains(&words)), "{kept:?}");
        let summary = path.notes.iter().find(|n| n.contains("tangential leads of 2.000 mm")).expect("the lead summary");
        assert!(!summary.contains(" 0 lead-ins"), "the other leads are written: {summary}");
        // The post gate reads the cached program against the same items.
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        let problems = operation::avoid::live_avoid_problems(&world);
        assert!(problems.is_empty(), "s = {leave}: the post gate finds nothing: {problems:?}");
        set(&world, RotaryLead::Tangential { radius: 1.0 }, leave);
        let small = run_with(&world, "BN-0600").expect("the 1 mm lead generates");
        assert!(!small.notes.iter().any(|n| n.contains("keeps its")), "s = {leave}: {:?}", small.notes);
    }
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_refused_with_the_lead_as_without_it() {
    let world = world_for(Kind::Parallel);
    let t = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "NC", Tool { center_cutting: false, ..t }).expect("tool"));
    let off = run_with(&world, "NC").expect_err("the guard refuses the bare program");
    set(&world, RotaryLead::Tangential { radius: 1.0 }, 0.0);
    assert!(run_with(&world, "BN-0600").is_ok(), "the centre-cutting ball takes the lead");
    let on = run_with(&world, "NC").expect_err("the guard refuses the led program");
    assert!(on.contains("the tool is not centre-cutting"), "{on}");
    assert_eq!(on, off, "the lead changes nothing the guard reads");
}

/// The review of 015c1c653b (SHOULD-FIX 3): Rotary Guided, Rotary
/// Parallel and Rotary Contour write their lead through one
/// `RotaryLeadDto`, with the same bytes Guided wrote before, and each
/// resave is byte-identical.
#[test]
fn one_lead_key_is_written_alike_by_guided_parallel_and_contour() {
    for (kind, key) in [(Kind::Guided, "rotary_guided"), (Kind::Parallel, "rotary_parallel"), (Kind::Contour, "rotary_contour")] {
        let world = world_for(kind);
        let e = model::find_by_name(&world, "OP").expect("op");
        let mut params = model::operation_of(&world, &e).expect("operation").params.clone();
        match &mut params {
            OpParams::RotaryGuided { pass_lead, .. } | OpParams::RotaryParallel { pass_lead, .. } | OpParams::RotaryContour { pass_lead, .. } => {
                *pass_lead = RotaryLead::Tangential { radius: 2.25 };
            }
            other => panic!("{key}: {other:?}"),
        }
        History::default().execute(&world, EditOperationParams::new(&world, "OP", params).expect("edit"));
        let saved = project::save_text(&world).expect("save");
        let doc: serde_json::Value = serde_json::from_str(&saved).expect("json");
        let op = doc["entities"].as_array().expect("entities").iter().find(|x| x["name"] == "OP").expect("the op");
        assert_eq!(op["operation"]["params"][key]["pass_lead"].to_string(), r#"{"tangential":{"radius":2.25}}"#, "{key}");
        let again = new_world();
        project::open(&again, &saved).expect("reopen");
        assert_eq!(project::save_text(&again).expect("resave"), saved, "{key}: the resave is byte-identical");
    }
}

/// The lead beside a stepdown, both keys read from the project file, on
/// every rotary kind of the bar. A lead's arc is proven against the part,
/// not against the stock the levels above left, so a kind that keeps both
/// keys must refuse the pair by name (Rotary Guided, #7953; Rotary Parallel
/// since its stepdown, #7470; Rotary Flow since its lead, #7538). A kind that
/// keeps one of them generates that one alone: Rotary Contour has no stepdown,
/// Rotary Offset has no pass lead (its level-end arc is its own link flag). The day a kind
/// gains its second key without the refusal, this goes red.
#[test]
fn a_lead_and_a_stepdown_in_the_file_are_never_both_cut() {
    let kinds = [
        (Kind::Guided, "rotary_guided", (true, true)),
        (Kind::Parallel, "rotary_parallel", (true, true)),
        (Kind::Contour, "rotary_contour", (true, false)),
        (Kind::Flow, "rotary_flow", (true, true)),
        (Kind::Offset, "rotary_offset", (false, true)),
    ];
    for (kind, key, keeps) in kinds {
        let saved = project::save_text(&world_for(kind)).expect("save");
        let mut doc: serde_json::Value = serde_json::from_str(&saved).expect("json");
        let ops = doc["entities"].as_array_mut().expect("entities");
        let op = ops.iter_mut().find(|x| x["name"] == "OP").expect("the op");
        let params = &mut op["operation"]["params"][key];
        assert!(params.is_object(), "{key}: the op's params");
        params["pass_lead"] = serde_json::json!({"tangential": {"radius": 1.0}});
        params["stepdown"] = serde_json::json!(0.5);
        let world = new_world();
        project::open(&world, &doc.to_string()).expect("the file reads");

        let again: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("resave")).expect("json");
        let op = again["entities"].as_array().expect("entities").iter().find(|x| x["name"] == "OP").expect("the op");
        let params = &op["operation"]["params"][key];
        let kept = (params["pass_lead"].is_object(), params["stepdown"].is_number());
        let ran = run_with(&world, "BN-0600");
        if kept == (true, true) {
            let why = ran.expect_err("a lead with a stepdown is refused");
            assert!(why.contains("stepdown") && why.contains("tangential lead"), "{key}: refused by name: {why}");
        } else {
            let path = ran.unwrap_or_else(|e| panic!("{key}: the one option generates: {e}"));
            assert_eq!(path.notes.iter().any(|n| n.contains("tangential leads of 1.000 mm")), kept.0, "{key}: {:?}", path.notes);
        }
        assert_eq!(kept, keeps, "{key}: (lead, stepdown) kept by the file");
    }
}
