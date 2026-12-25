//! The shared start / exit pick mechanism (#3324, design #1448): one
//! capability per kind in the registry, one accessor that reads the picks
//! of every kind, one refusal that names the kind and its reason, and the
//! MCP doors (`edit_operation`'s schema, `list_operation_types`) that say
//! which kinds take a pick.
//!
//! Gate map (#3324): covers app::operation (kinds pick capability,
//! path_picks accessor, sane), app::mcp (tools schema, job kind list).
//! Gate map (#3334): covers app::operation (plasma_op, the Plasma Profile
//! picks), camcraft_motion::plasma (picks, emit).
//! Gate map (#3983, `start_exit_shared/waterjet.rs`): covers
//! app::operation (waterjet_op, the Waterjet Profile picks),
//! camcraft_motion::waterjet (emit, seat, plan), camcraft_motion::sheet
//! (picks).
//! #3330: app::operation (generate, the 5-Axis Contour arm) and
//! motion::finishing3d (ring_seam) through the application.
//! #3330: app::operation (generate, the 5-Axis Parallel arm), app::mcp
//! (tools schema) and motion::finishing3d (raster_seam).
//! Gate map (#3331): covers app::operation (generate: the Facing, Profile
//! Rough and Profile Finish picks), app::commands (EditOperationParams).
//! Slice 2 (`start_exit_shared/turning_od.rs`): app::operation (generate:
//! the Chamfering, Taper Turning and Multi-Pass Turning arms; pick_kinds).
//! Gate map (#3329, `start_exit_shared/pocket3d.rs`): covers
//! app::operation (generate: the 3D Pocket arm, pick_kinds), app::mcp
//! (tools schema), motion::machining3d (level_seam, picked).
//! Gate map (#3333, `start_exit_shared/sinker.rs`): covers
//! motion::sinker_picks, app::operation (sinker_op, sinker_side_op).
//! #3329 (`start_exit_shared/finish3d.rs`): app::operation (generate,
//! the 3D Finish arm; pick_kinds) and motion::finishing3d (finish_seam).
//! Gate map (#3325, `start_exit_shared/trace.rs`, `engrave.rs`): covers
//! app::operation (generate: Trace, Engrave and Chamfer; pick_kinds),
//! app::commands (EditOperationParams), app::mcp (tools schema,
//! edit_operation), motion::machining2d (trace_picks).
//! Gate map (#3325, `start_exit_shared/offset2d.rs`): covers
//! app::operation (generate: the 2D Offset arm, pick_kinds), app::mcp
//! (edit_operation, undo), motion::machining2d (offset_picks).
//! Gate map (#3325, `start_exit_shared/circular.rs`): covers
//! app::operation (generate: the Circular arm, pick_kinds), app::mcp
//! (edit_operation, undo), motion::machining2d (circular_picks).
//! Gate map (#3327, `start_exit_shared/adaptive2d.rs`): covers
//! app::operation (generate: the 2D Adaptive arm, pick_kinds),
//! motion::machining2d (adaptive_pick, adaptive_predrilled, pocket).

// #3333: the sinker kinds' orbit picks and side-move picks.
#[path = "start_exit_shared/sinker.rs"]
mod sinker;

mod common;
// #3334: the Plasma Profile's picks (the pierce and the torch off).
#[path = "start_exit_shared/plasma.rs"]
mod plasma;
// #3983: the Waterjet Profile's picks (the pierce and the jet off).
#[path = "start_exit_shared/waterjet.rs"]
mod waterjet;
// #3328: the hole order of Drill, Bore and Thread under the picks.
#[path = "start_exit_shared/hole_order.rs"]
mod hole_order;

use camcraft_app::mcp::Server;
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Carried, Height, HeightReference, KindInfo, OpParams, OpType, PickCapability};
use camcraft_app::path_picks::PickRole;
use serde_json::{json, Value};

// #3331: the turning kinds' picks, in the lathe (Z, X) plane.
#[path = "start_exit_shared/turning.rs"]
mod turning;
// #3331 slice 2: Chamfering, Taper Turning and Multi-Pass Turning.
#[path = "start_exit_shared/turning_od.rs"]
mod turning_od;
// #3331 slice 3: Groove Rough and Groove Finish, under the blade law.
#[path = "start_exit_shared/turning_groove.rs"]
mod turning_groove;

fn call(s: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("an answer");
    let r = reply["result"].clone();
    (r["isError"] == json!(true), r)
}

fn job() -> Server {
    let mut s = Server::new();
    assert!(!call(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } })).0);
    assert!(!call(&mut s, "add_tool", json!({ "catalog": "EM-1000-4FL" })).0);
    s
}

#[test]
fn chamfer_edit_takes_picks_and_undo_restores_them() {
    let mut s = job();
    let (err, reply) = call(&mut s, "add_tool", json!({ "catalog": "CM-0600-90" }));
    assert!(!err, "{reply}");
    let (err, reply) = call(&mut s, "add_operation", json!({
        "kind": "2D Chamfer", "tool": "CM-0600-90", "name": "Bevel"
    }));
    assert!(!err, "{reply}");
    let (err, reply) = call(&mut s, "edit_operation", json!({
        "name": "Bevel", "params": { "minimum_cone_radius": 0.25, "picks": { "start": [[17.25, 3.0]] } }
    }));
    let message = reply.to_string();
    assert!(err && message.contains("start point") && message.contains("zero tip offset"), "{message}");

    let (err, reply) = call(&mut s, "edit_operation", json!({
        "name": "Bevel", "params": { "picks": { "start": [[17.25, 3.0]], "exit": [[17.25, 3.0]] } }
    }));
    assert!(!err, "{reply}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    assert!(held(&mut s).contains("17.25"));
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("17.25"));
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("17.25"));
}

/// A pick on a kind that does not take it yet is refused, and the refusal
/// names the kind and says why (#1448).
#[test]
fn a_pick_on_a_kind_that_does_not_take_it_names_the_kind_and_the_reason() {
    let mut s = job();
    // #3325: the Trace and the Circular take their picks now (`trace.rs`, `circular.rs`).
    for (kind, label) in [("2D Pocket", "2D Pocket")] {
        let (err, r) = call(&mut s, "add_operation", json!({ "kind": kind, "tool": "EM-1000-4FL", "name": "Op" }));
        assert!(!err, "{kind}: {r}");
        for (role, what) in [("start", "start point"), ("exit", "exit point")] {
            let patch = json!({ "name": "Op", "params": { "picks": { role: [[35.0, 0.0]] } } });
            let (err, r) = call(&mut s, "edit_operation", patch);
            let text = r.to_string();
            assert!(err, "{kind}: a {what} is refused: {text}");
            assert!(text.contains(label), "{kind}: the refusal names the kind: {text}");
            assert!(text.contains(what), "{kind}: the refusal names the pick: {text}");
            assert!(text.contains("#1448"), "{kind}: the refusal says where the work is tracked: {text}");
        }
        assert!(!call(&mut s, "delete_operation", json!({ "name": "Op" })).0);
    }
}

#[test]
fn every_kind_has_one_pick_capability_and_only_the_taken_ones_take_a_pick() {
    for k in KindInfo::ALL {
        let cap = k.pick();
        match k.ty {
            OpType::Contour => assert_eq!(cap, PickCapability::Ring, "the contour takes a ring pick"),
            // #3330: the 5-axis contour seats its waterline rings at the pick.
            OpType::Contour5D => assert_eq!(cap, PickCapability::Ring, "the 5-axis contour takes a ring pick"),
            // #3330: the 5-axis parallel starts at a raster corner.
            OpType::Parallel5D => assert_eq!(cap, PickCapability::Raster, "the 5-axis parallel takes a raster corner"),
            // #3329: the 3D Finish starts at a corner of its Parallel raster.
            OpType::Finish3D => assert_eq!(cap, PickCapability::Raster, "the 3D finish takes a raster corner"),
            // #3329: the Deburr's chain cut first and its chain cut last.
            OpType::Deburr => assert_eq!(cap, PickCapability::Chain, "the deburr takes an edge chain pick"),
            // #3325: these closed loops cut first and last.
            OpType::Trace | OpType::Engrave | OpType::Chamfer2D => {
                assert_eq!(cap, PickCapability::Chain, "{} takes a pick on one of its loops", k.label);
            }
            // #3329, #3325: the descent place and the end of the last pass.
            OpType::Pocket3D | OpType::Offset2D | OpType::Circular => assert_eq!(cap, PickCapability::Region, "{} takes a region pick", k.label),
            // #3327: the 2D Adaptive takes a start point; its exit is the next slice.
            OpType::Adaptive2D => assert_eq!(cap, PickCapability::RegionStart, "the 2D Adaptive takes a start point only"),
            OpType::WireContour => assert_eq!(cap, PickCapability::Threading, "the wire takes its threading point"),
            // #3334: the pierce and the torch-off place on a closed contour.
            OpType::PlasmaProfile => assert_eq!(cap, PickCapability::Ring, "the plasma profile takes a ring pick"),
            // #3983: the pierce and the jet-off place, by the plasma's rules.
            OpType::WaterjetProfile => assert_eq!(cap, PickCapability::Ring, "the waterjet profile takes a ring pick"),
            // #3326: the Face takes the corner of its first row and the side of its last.
            OpType::Face => assert_eq!(cap, PickCapability::Raster, "the face takes a raster pick"),
            // #3328: the first hole and the last hole of the list.
            OpType::Drill | OpType::Bore | OpType::Thread => assert_eq!(cap, PickCapability::HoleOrder, "{}: a hole order pick", k.label),
            // #3331 slices 1 to 3: a point in the lathe (Z, X) plane.
            OpType::Facing
            | OpType::ProfileRough
            | OpType::ProfileFinish
            | OpType::Chamfering
            | OpType::TaperTurning
            | OpType::MultiPassTurning
            | OpType::GrooveRough
            | OpType::GrooveFinish
            | OpType::Part
            | OpType::FormTurning
            | OpType::BoringTurning => {
                assert_eq!(cap, PickCapability::Meridian, "{} takes a lathe-plane pick", k.label)
            }
            // #3325: both slot kinds take endpoint picks.
            OpType::Slot | OpType::TrochoidalSlot => {
                assert_eq!(cap, PickCapability::Ends, "{} takes a pick at one of its ends", k.label)
            }
            // #3333: the orbit ring, and the two ends of the side move.
            OpType::SinkerBurn => assert_eq!(cap, PickCapability::Ring, "the sinker burn takes a pick on its orbit"),
            OpType::SinkerSideBurn => assert_eq!(cap, PickCapability::Ends, "the side burn takes an end of its side move"),
            _ => {
                // #4110: pin refusal text naming hole-order and sinker kinds.
                let PickCapability::NotTaken(why) = cap else {
                    panic!("{} unexpectedly takes a pick with {cap:?}", k.label)
                };
                assert!(!why.is_empty(), "{}: the reason is named", k.label);
            }
        }
    }
    assert!(PickCapability::Ring.takes(PickRole::Start) && PickCapability::Ring.takes(PickRole::Exit));
    // #3332: the wire takes its exit too.
    assert!(PickCapability::Threading.takes(PickRole::Start) && PickCapability::Threading.takes(PickRole::Exit));
    assert!(PickCapability::Meridian.takes(PickRole::Start) && PickCapability::Meridian.takes(PickRole::Exit));
    assert!(PickCapability::RegionStart.takes(PickRole::Start) && !PickCapability::RegionStart.takes(PickRole::Exit));
    let probe = KindInfo::ALL.iter().find(|k| k.ty == OpType::Probe).map(KindInfo::pick);
    assert!(matches!(probe, Some(PickCapability::NotTaken(w)) if w.contains("cuts no path")), "{probe:?}");
}

#[test]
fn path_picks_reads_the_contour_pick_and_the_wire_start() {
    let mut contour = seeded(OpType::Contour);
    assert!(contour.path_picks().is_empty(), "a new contour has no pick");
    if let Some(p) = contour.path_picks_mut() {
        p.start = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(35.0, 0.0))];
        p.exit = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(0.0, 25.0))];
    }
    let picks = contour.path_picks();
    let start = picks.first(PickRole::Start).expect("the start");
    let exit = picks.first(PickRole::Exit).expect("the exit");
    assert_eq!((start.xy.x, start.xy.y, start.z), (35.0, 0.0, None));
    assert_eq!((exit.xy.x, exit.xy.y, exit.z), (0.0, 25.0, None));
    assert!(picks.refusal().is_none());

    let mut wire = seeded(OpType::WireContour);
    if let OpParams::WireContour(w) = &mut wire {
        w.picks.start = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(4.0, -3.0))];
    }
    let picks = wire.path_picks();
    let start = picks.first(PickRole::Start).expect("the wire start");
    assert_eq!((start.xy.x, start.xy.y), (4.0, -3.0));
    assert!(picks.first(PickRole::Exit).is_none());

    // The list form refuses a second pick by name (one pick per operation so far).
    let mut two = picks.clone();
    two.start.push(start);
    assert!(two.refusal().is_some_and(|m| m.contains("one start point")), "{:?}", two.refusal());
}

/// The registry's own seed of `ty`, from neutral carried numbers.
fn seeded(ty: OpType) -> OpParams {
    let h = |r, v| Height::of(r, v);
    let carried = Carried {
        feed: 1000.0,
        plunge: 300.0,
        climb: true,
        clearance: h(HeightReference::TopOfStock, 10.0),
        stepover: 3.0,
        stepdown: 2.0,
        top: h(HeightReference::TopOfStock, 0.0),
        bottom: h(HeightReference::TopOfStock, -4.0),
        retract: h(HeightReference::TopOfStock, 5.0),
        tilt: None,
    };
    let k = KindInfo::ALL.iter().find(|k| k.ty == ty).expect("the kind");
    (k.seed)(&carried)
}

#[test]
fn the_mcp_doors_name_the_pick_fields_and_the_kinds_that_take_them() {
    let mut s = Server::new();
    let reply = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })).expect("an answer");
    let edit = reply["result"]["tools"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "edit_operation"))
        .expect("edit_operation")
        .clone();
    let doc = edit["inputSchema"]["properties"]["params"]["description"].as_str().unwrap_or_default().to_owned();
    for want in ["picks", "2D Contour", "list_operation_types"] {
        assert!(doc.contains(want), "the schema names {want}: {doc}");
    }
    let (err, kinds) = call(&mut s, "list_operation_types", json!({}));
    assert!(!err, "{kinds}");
    let text = kinds.to_string();
    assert!(text.contains("start_exit"), "each kind says if it takes a pick: {text:.400}");
}

#[test]
fn final_turning_kinds_take_start_and_exit_picks() {
    for ty in [OpType::Part, OpType::FormTurning, OpType::BoringTurning] {
        let kind = KindInfo::ALL.iter().find(|k| k.ty == ty).expect("turning kind");
        assert_eq!(kind.pick(), PickCapability::Meridian, "{}", kind.label);
    }
}

// #3330: the 5-Axis Contour takes a start and an exit pick.
#[path = "start_exit_shared/contour5d.rs"]
mod contour5d;

// #3330: the 5-Axis Parallel takes a start and an exit pick.
#[path = "start_exit_shared/parallel5d.rs"]
mod parallel5d;

// #3329: the 3D Finish takes a start and an exit pick on its Parallel raster.
#[path = "start_exit_shared/finish3d.rs"]
mod finish3d;

// #3329: the Deburr takes a start and an exit pick.
#[path = "start_exit_shared/deburr.rs"]
mod deburr;

// #3325: the Trace takes a start and an exit pick on its closed loops.
#[path = "start_exit_shared/trace.rs"]
mod trace;

// #3325: the Engrave takes a start and an exit pick on its closed loops.
#[path = "start_exit_shared/engrave.rs"]
mod engrave;

// #3329: the 3D Pocket takes a start and an exit pick.
#[path = "start_exit_shared/pocket3d.rs"]
mod pocket3d;

// #3325: the 2D Offset takes a start and an exit pick.
#[path = "start_exit_shared/offset2d.rs"]
mod offset2d;
#[path = "start_exit_shared/circular.rs"]
mod circular;

// #3327: the 2D Adaptive takes a start pick.
#[path = "start_exit_shared/adaptive2d.rs"]
mod adaptive2d;
