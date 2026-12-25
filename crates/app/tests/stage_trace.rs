//! #7534: the read-only stage trace behind the hidden "DEBUG Operation
//! graph" pane. The node list of a 2D Pocket is pinned; with no provider
//! each node reads "not available" (never a pass); a provider's refusal
//! shows with its reason; another kind of operation has no graph yet; and
//! reading the trace changes nothing in the world. Each node holds one
//! `label: value` row for each port (the maintainer's order on #7534): the
//! inputs read the operation, a stage output reads its provider or "not
//! available", and a broken operation reads "invalid" or "none", never a
//! panic.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map: covers app::operation::stage_trace, app::prefs (debugOpGraph).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::operation::stage_ports::{NOT_AVAILABLE, PortDir, pocket_ports};
use camcraft_app::operation::stage_trace::{
    NoStages, POCKET_NODES, StageProvider, StageReading, StageResult, StageRole, StageTrace, stage_trace,
};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::prefs::ViewPrefs;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn pocket_params() -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: camcraft_app::machining2d::PocketStrategy::Zigzag,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Stock, one tool, a Pocket "P1" and a Face "F1".
fn fixture() -> World {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    history.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"));
    for (name, params) in [("P1", pocket_params()), ("F1", face_params())] {
        let cmd = CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, params);
        history.execute(&world, cmd.expect("create operation"));
    }
    world
}

/// A provider that refuses the "Linking" node with a reason and reads the rest as ran.
struct RefusesLinks;

impl StageProvider for RefusesLinks {
    fn read(&self, _w: &World, _op: &str, node: &str) -> Option<StageReading> {
        let result = if node == "Linking" { StageResult::Refused("no link fits between the cuts".into()) } else { StageResult::Ran };
        Some(StageReading { input: "in".into(), output: "out".into(), result })
    }
}

#[test]
fn pocket_graph_lists_its_nodes_and_every_node_is_not_available_without_a_provider() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &NoStages).expect("a pocket has a graph");
    let names: Vec<&str> = t.nodes.iter().map(|n| n.name).collect();
    assert_eq!(names, ["Boundary", "Heights", "Passes", "Cut order", "Tool load", "Depth cuts", "Linking", "Entry and exit"]);
    assert_eq!(t.nodes.iter().filter(|n| n.role == StageRole::Input).count(), 2);
    assert_eq!(t.nodes.len(), POCKET_NODES.len());
    for n in &t.nodes {
        assert_eq!(n.result, StageResult::NotAvailable, "{} must not read as a pass", n.name);
        assert_eq!(n.result.line(), "not available");
    }
    assert!(t.wires.iter().all(|&(a, b)| a < b && b < t.nodes.len()), "wires point forward inside the list");
}

#[test]
fn a_refused_stage_shows_its_reason_and_the_rest_keep_their_own_result() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &RefusesLinks).expect("graph");
    let links = t.nodes.iter().find(|n| n.name == "Linking").expect("Linking node");
    assert_eq!(links.result.line(), "refused: no link fits between the cuts");
    assert_eq!(t.nodes.iter().filter(|n| matches!(n.result, StageResult::Refused(_))).count(), 1);
    assert!(StageResult::Refused("  ".into()).line().contains("no reason given"), "an empty reason is still a refusal");
}

#[test]
fn other_kinds_and_unknown_names_have_no_graph_and_reading_changes_nothing() {
    let world = fixture();
    assert!(stage_trace(&world, "F1", &NoStages).is_none(), "the first version draws the 2D Pocket only");
    assert!(stage_trace(&world, "nobody", &NoStages).is_none());
    let before = camcraft_app::project::save_text(&world).expect("save");
    let _ = stage_trace(&world, "P1", &RefusesLinks);
    assert_eq!(before, camcraft_app::project::save_text(&world).expect("save"), "the trace only reads");
}

#[test]
fn the_setting_is_off_by_default_and_is_the_absent_key_when_off() {
    assert!(!ViewPrefs::default().debug_op_graph);
    assert!(!ViewPrefs::default().to_json().contains("debugOpGraph"));
    let on = ViewPrefs { debug_op_graph: true, ..ViewPrefs::default() };
    assert!(on.to_json().contains("\"debugOpGraph\": true"), "{}", on.to_json());
    let (back, notes) = ViewPrefs::from_json(&on.to_json()).expect("round trip");
    assert!(notes.is_empty() && back.debug_op_graph);
    let (old, _) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1"}"#).expect("old file");
    assert!(!old.debug_op_graph, "a file from before #7534 reads off");
}

/// The rows of the node `name` of `t`, as the pane shows them.
fn rows(t: &StageTrace, name: &str) -> Vec<String> {
    t.nodes.iter().find(|n| n.name == name).map(|n| n.ports.iter().map(|p| p.line()).collect()).unwrap_or_default()
}

#[test]
fn each_node_holds_a_label_and_value_row_for_each_port() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &NoStages).expect("graph");
    let tool = "Tool: EM-0400-2FL Ø4.0 mm, 2 flutes";
    let want: [(&str, &[&str]); 8] = [
        ("Boundary", &["Boundary: stock outline", "Outlines: not available"]),
        (
            "Heights",
            &[
                "Top Z: 20.0 mm",
                "Bottom Z: 10.0 mm",
                "Clearance Z: 25.0 mm",
                "Retract Z: off",
                "Depth range: 20.0 mm to 10.0 mm",
                "Safe heights: clearance 25.0 mm, retract off",
            ],
        ),
        (
            "Passes",
            &[
                "Boundary: stock outline",
                "Outlines: not available",
                tool,
                "Strategy: Zigzag",
                "Stepover: 3.0 mm",
                "Stock to leave: 0.0 mm",
                "Floor stock: 0.0 mm",
                "Pass starts at: Auto",
                "Passes: not available",
            ],
        ),
        ("Cut order", &["Passes: not available", "Climb milling: on", "Ordered passes: not available"]),
        ("Tool load", &["Ordered passes: not available", "Optimal load: 14.64 %", tool, "Checked passes: not available"]),
        (
            "Depth cuts",
            &[
                "Checked passes: not available",
                "Depth range: 20.0 mm to 10.0 mm",
                "Stepdown: 2.5 mm",
                "Feed: 800.0 mm/min",
                "Plunge feed: 200.0 mm/min",
                "Cuts: not available",
            ],
        ),
        (
            "Linking",
            &[
                "Cuts: not available",
                "Between levels: Clearance plane",
                "Between passes: Retract plane",
                "Max stay-down: no limit",
                "Linked cuts: not available",
            ],
        ),
        (
            "Entry and exit",
            &[
                "Linked cuts: not available",
                "Safe heights: clearance 25.0 mm, retract off",
                "Entry type: Plunge",
                "Helix radius: 1.0 mm",
                "Arc radius: off",
                "Arc sweep: off",
                "Toolpath: not available",
            ],
        ),
    ];
    for (name, lines) in want {
        assert_eq!(rows(&t, name), lines, "rows of {name}");
    }
    // Each wire runs from the Out row that names the target to the In row
    // that names the source: the graph reads as a data flow.
    for &(from, to) in &t.wires {
        let (a, b) = (&t.nodes[from], &t.nodes[to]);
        assert!(a.ports.iter().any(|p| p.dir == PortDir::Out && p.wired && p.peer == b.name), "{} has an Out row to {}", a.name, b.name);
        assert!(b.ports.iter().any(|p| p.dir == PortDir::In && p.wired && p.peer == a.name), "{} has an In row from {}", b.name, a.name);
    }
    for n in t.nodes.iter().filter(|n| n.role == StageRole::Stage) {
        let out = n.ports.iter().find(|p| p.dir == PortDir::Out).expect("an Out row");
        assert_eq!(out.value, NOT_AVAILABLE, "{}: no stage output is made up", n.name);
    }
}

/// A provider that reads the Passes output only.
struct GuidesRan;

impl StageProvider for GuidesRan {
    fn read(&self, _w: &World, _op: &str, node: &str) -> Option<StageReading> {
        (node == "Passes").then(|| StageReading { input: String::new(), output: "12 rings".into(), result: StageResult::Ran })
    }
}

#[test]
fn a_stage_output_that_a_provider_reads_flows_to_the_next_node() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &GuidesRan).expect("graph");
    assert!(rows(&t, "Passes").contains(&"Passes: 12 rings".to_owned()));
    assert_eq!(rows(&t, "Cut order").first().map(String::as_str), Some("Passes: 12 rings"));
    assert_eq!(rows(&t, "Tool load").first().map(String::as_str), Some("Ordered passes: not available"));
}

#[test]
fn an_operation_without_a_tool_boundary_or_sane_heights_reads_so_and_never_panics() {
    let world = fixture();
    let entity = camcraft_app::model::find_by_name(&world, "P1").expect("P1");
    let mut op = camcraft_app::model::operation_of(&world, &entity).expect("op");
    op.tool = String::new();
    op.src = SrcRef::Selection(Vec::new());
    if let OpParams::Pocket { top_z, bottom_z, stepover, .. } = &mut op.params {
        *top_z = Height::fixed(f64::NAN);
        *bottom_z = Height::fixed(f64::INFINITY);
        *stepover = f64::NEG_INFINITY;
    }
    let none = |_: &str| None;
    let all: Vec<String> = POCKET_NODES.iter().flat_map(|(n, _)| pocket_ports(&world, &op, n, &none)).map(|p| p.line()).collect();
    assert!(all.contains(&"Tool: none".to_owned()), "{all:#?}");
    assert!(all.contains(&"Boundary: 0 pick(s) on nothing (0 face(s), 0 chain(s))".to_owned()), "{all:#?}");
    assert!(all.contains(&"Depth range: invalid mm to invalid mm".to_owned()), "{all:#?}");
    assert!(all.contains(&"Top Z: invalid mm".to_owned()), "{all:#?}");
    assert!(all.contains(&"Stepover: invalid mm".to_owned()), "{all:#?}");
    assert!(all.iter().all(|l| !l.contains("NaN") && !l.contains("inf")), "no raw float: {all:#?}");
    op.tool = "gone".into();
    assert!(pocket_ports(&world, &op, "Passes", &none).iter().any(|p| p.value == "gone (not in the document)"));
    // Another kind or an unknown node has no rows.
    assert!(pocket_ports(&world, &op, "nobody", &none).is_empty());
    op.params = face_params();
    assert!(pocket_ports(&world, &op, "Passes", &none).is_empty());
}
