//! #4391: `edit_user_holder`, the MCP door to the holder form (#4338),
//! driven only through MCP over a shrink-fit holder that carries one
//! indexable cutter. Pinned: a shape edit lands as one undo step that
//! derives the tool again, and undo and redo restore it; the outline is
//! `HolderShape::geometry` of the stated shape; the refusals (a value that
//! cannot be steel, a broken fit, a holder that is not a shape outline,
//! an unknown clamp, an edit that changes nothing) name their reason and
//! change nothing. #4455: a shrink-fit body that the flange envelope
//! covers is refused by name, on the way in and on a held holder.
//! Provenance: our own tests over our own tools.

use camcraft_app::component::{ADAPTIVE_PORT, ToolComponent};
use camcraft_app::holder_library::{self, BT30, BT40, BT50, HolderShape, ShapeClamp};
use camcraft_app::mcp::Server;
use camcraft_app::project::{component_to_dto, tool_to_json};
use camcraft_app::schema::DocumentComponent;
use camcraft_app::tools::{Tool, ToolKind};
use serde_json::{Value, json};

use super::assembly_cmds::{A, INSERT, fly, holder, insert};
use super::{call, cat};

const ID: &str = "user:holder:Shrink 20";

struct Mcp {
    s: Server,
    id: i64,
}

impl Mcp {
    fn ok(&mut self, name: &str, args: Value) -> Value {
        self.id += 1;
        let (err, body) = call(&mut self.s, self.id, name, args);
        assert!(!err, "{name}: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        self.id += 1;
        let (err, body) = call(&mut self.s, self.id, name, args);
        assert!(err, "{name} must be refused: {body}");
        body.as_str().unwrap_or_default().to_owned()
    }
}

/// A shrink-fit holder whose Ø44 body shows in its outline: at gauge 80 the
/// flange envelope covers it (#4455).
fn shrink20() -> HolderShape {
    HolderShape { taper: BT40, clamp: ShapeClamp::Shrink, bore: 20.0, gauge_len: 120.0, nose_d: 32.0, largest_d: 44.0 }
}

/// The document row of `shape`, as `upsert_tool_component` takes it.
fn shaped(shape: &HolderShape) -> Value {
    shaped_as(ID, "Shrink 20", shape)
}

/// The document row `id` of `shape`.
fn shaped_as(id: &str, name: &str, shape: &HolderShape) -> Value {
    let kind = shape.kind().expect("kind");
    let c = ToolComponent::new(id, name, kind).expect("holder");
    let g = shape.geometry(ADAPTIVE_PORT).expect("geometry");
    serde_json::to_value(component_to_dto(&DocumentComponent::new(c, g))).expect("dto")
}

/// The shrink holder, a fly cutter on it and the plain holder of the
/// #3644 shop (its outline is not a shape outline).
fn shop() -> Mcp {
    let mut m = Mcp { s: Server::new(), id: 0 };
    m.s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    m.ok("upsert_tool_component", json!({ "component": shaped(&shrink20()) }));
    for c in [holder(), fly("fly-25", 12.5), insert("CCMT09T304")] {
        let dto = serde_json::to_value(component_to_dto(&DocumentComponent::new(c.0, c.1))).expect("dto");
        m.ok("upsert_tool_component", json!({ "component": dto }));
    }
    let cutter = Tool { kind: ToolKind::BullNose, diameter: 20.0, corner_r: 0.2, flute_len: 5.0, shank_d: 20.0, ..cat("EM-1200-2FL") };
    m.ok("add_tool", json!({ "name": A, "definition": tool_to_json(&cutter), "holder": "none" }));
    let links = json!([
        { "component": ID },
        { "component": "fly-25", "mount": { "parent": 0 } },
        { "component": INSERT, "mount": { "parent": 1, "port": "CSW1" } },
    ]);
    m.ok("set_tool_assembly", json!({ "tool": A, "links": links }));
    m
}

/// The document row `ID` as `list_tool_components` lists it.
fn row(m: &mut Mcp) -> Value {
    let rows = m.ok("list_tool_components", json!({ "scope": "document", "kind": "adaptive" }));
    rows["components"].as_array().expect("rows").iter().find(|r| r["component"]["id"] == json!(ID)).expect("the holder row")["component"].clone()
}

fn gauge(m: &mut Mcp) -> f64 {
    m.ok("get_tool_assembly", json!({ "tool": A }))["gauge_len"].as_f64().expect("gauge_len")
}

#[test]
fn mcp_edits_a_user_holder_by_its_shape_in_one_undo_step() {
    let mut m = shop();
    let before_row = row(&mut m);
    let before_gauge = gauge(&mut m);
    let r = m.ok("edit_user_holder", json!({ "id": ID, "gauge_len": 130.0, "largest_d": 46.0 }));
    assert_eq!(r["updated_tools"], json!([A]), "the tool on the holder is derived again: {r}");
    assert_eq!(r["shape"], json!({ "taper": "BT40", "clamp": "shrink", "bore": 20.0, "gauge_len": 130.0, "nose_d": 32.0, "largest_d": 46.0 }));
    let want = HolderShape { gauge_len: 130.0, largest_d: 46.0, ..shrink20() };
    assert_eq!(row(&mut m), shaped(&want), "the outline is HolderShape::geometry of the stated shape");
    assert!((gauge(&mut m) - before_gauge - 10.0).abs() < 1e-9, "the tool follows the holder's gauge length");

    m.ok("undo", json!({}));
    assert_eq!(row(&mut m), before_row, "one undo step restores the holder");
    assert!((gauge(&mut m) - before_gauge).abs() < 1e-9, "and the tool");
    m.ok("redo", json!({}));
    assert_eq!(row(&mut m), shaped(&want), "redo lands the edit again");

    let r = m.ok("edit_user_holder", json!({ "id": ID, "name": "Shrink 20 long" }));
    assert_eq!(r["name"], json!("Shrink 20 long"));
    assert_eq!(r["shape"]["gauge_len"], json!(130.0), "an unstated field keeps the holder's value");
}

#[test]
fn mcp_edit_user_holder_refuses_by_name_and_changes_nothing() {
    let mut m = shop();
    let before_row = row(&mut m);
    let before = m.ok("get_tool_assembly", json!({ "tool": A }));

    let e = m.refused("edit_user_holder", json!({ "id": ID, "nose_d": 10.0 }));
    assert!(e.contains("holder not changed") && e.contains("must be larger than the Ø20 mm it clamps"), "{e}");
    let e = m.refused("edit_user_holder", json!({ "id": ID, "largest_d": 30.0 }));
    assert!(e.contains("widens from its nose"), "{e}");
    let e = m.refused("edit_user_holder", json!({ "id": ID, "gauge_len": -1.0 }));
    assert!(e.contains("the gauge length must be a positive number"), "{e}");
    let e = m.refused("edit_user_holder", json!({ "id": ID, "bore": 25.0, "nose_d": 40.0, "largest_d": 50.0 }));
    assert!(e.contains(ID) && e.contains(A) && e.contains("does not fit"), "a broken fit names the tool: {e}");
    let e = m.refused("edit_user_holder", json!({ "id": "bt40-cyl20", "gauge_len": 60.0 }));
    assert!(e.contains("'bt40-cyl20'") && e.contains("upsert_tool_component"), "{e}");
    assert!(m.refused("edit_user_holder", json!({ "id": "nope" })).contains("no tool component 'nope'"));
    assert!(m.refused("edit_user_holder", json!({ "id": ID, "clamp": "ER99" })).contains("unknown clamp 'ER99'"));
    assert!(m.refused("edit_user_holder", json!({ "id": ID, "taper": "XYZ" })).contains("unknown taper 'XYZ'"));
    assert!(m.refused("edit_user_holder", json!({ "id": ID, "name": "  " })).contains("needs a name"));
    assert!(m.refused("edit_user_holder", json!({ "id": ID, "gauge_len": 120.0 })).contains("already so"));
    assert!(m.refused("edit_user_holder", json!({ "id": ID, "colour": "red" })).contains("unknown argument \"colour\""));

    assert_eq!(row(&mut m), before_row, "no refusal changes the holder");
    assert_eq!(m.ok("get_tool_assembly", json!({ "tool": A })), before, "or the tool");
}

/// #4455: a shrink-fit body that the flange envelope covers shows nowhere in
/// the outline. `edit_user_holder` does not write one (the form's
/// `NotKept` text), and does not edit a held one: its body would read back
/// smaller than the steel. Nothing changes.
#[test]
fn mcp_edit_user_holder_refuses_a_body_the_flange_envelope_covers() {
    let mut m = shop();
    let before_row = row(&mut m);
    let before = m.ok("get_tool_assembly", json!({ "tool": A }));
    let e = m.refused("edit_user_holder", json!({ "id": ID, "gauge_len": 80.0 }));
    assert!(e.contains("holder not changed") && e.contains("the flange envelope covers the body") && e.contains("give a longer gauge length"), "{e}");
    assert_eq!(row(&mut m), before_row, "the refusal changes nothing");
    assert_eq!(m.ok("get_tool_assembly", json!({ "tool": A })), before, "nor the tool");

    // A held holder with a covered body (written outside the form).
    const COVERED: &str = "user:holder:covered";
    let covered = HolderShape { gauge_len: 80.0, ..shrink20() };
    m.ok("upsert_tool_component", json!({ "component": shaped_as(COVERED, "Covered", &covered) }));
    let covered_row = |m: &mut Mcp| {
        let rows = m.ok("list_tool_components", json!({ "scope": "document", "kind": "adaptive" }));
        rows["components"].as_array().expect("rows").iter().find(|r| r["component"]["id"] == json!(COVERED)).expect("the covered row")["component"].clone()
    };
    let held = covered_row(&mut m);
    for edit in [json!({ "id": COVERED, "gauge_len": 120.0 }), json!({ "id": COVERED, "name": "Covered 2" })] {
        let e = m.refused("edit_user_holder", edit);
        assert!(e.contains(&format!("'{COVERED}'")) && e.contains("no holder shape outline"), "{e}");
    }
    assert_eq!(covered_row(&mut m), held, "the covered holder stays as it is");
}

#[test]
fn drill_chuck_shape_edits_keep_the_shop_name_and_unstated_dimensions() {
    let mut m = Mcp { s: Server::new(), id: 0 };
    m.s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    m.ok("upsert_tool_component", json!({ "component": shaped(&shrink20()) }));
    let old = row(&mut m);
    let r = m.ok("edit_user_holder", json!({
        "id": ID, "name": "Shop 7", "clamp": "drill_chuck", "min_shank": 0.7, "max_shank": 11.5,
        "gauge_len": 140.0, "nose_d": 46.0, "largest_d": 51.0
    }));
    assert_eq!(r["name"], "Shop 7");
    let shape = &r["shape"];
    assert_eq!(shape["clamp"], "drill_chuck");
    assert_eq!(shape["min_shank"], 0.7);
    assert_eq!(shape["max_shank"], 11.5);
    let edited = row(&mut m);
    assert_ne!(edited, old);
    m.refused("edit_user_holder", json!({ "id": ID, "max_shank": 0.5 }));
    assert_eq!(row(&mut m), edited, "reversed limits do not land");
    let r = m.ok("edit_user_holder", json!({ "id": ID, "min_shank": 1.25 }));
    assert_eq!(r["name"], "Shop 7");
    assert_eq!(r["shape"]["min_shank"], 1.25);
    for field in ["clamp", "max_shank", "nose_d", "largest_d", "gauge_len"] {
        assert_eq!(r["shape"][field], shape[field], "{field}");
    }
    m.ok("undo", json!({}));
    assert_eq!(row(&mut m), edited);
    m.ok("undo", json!({}));
    assert_eq!(row(&mut m), old);
}

#[test]
fn the_drill_chuck_shape_that_edit_user_holder_returns_goes_back_in() {
    let mut m = Mcp { s: Server::new(), id: 0 };
    m.s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    m.ok("upsert_tool_component", json!({ "component": shaped(&shrink20()) }));
    let r = m.ok("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck", "min_shank": 1.0, "max_shank": 13.0, "nose_d": 50.0, "largest_d": 52.0, "gauge_len": 132.0 }));
    let read = r["shape"].clone();
    let before = row(&mut m);
    // The agent changes one value of what it read and sends the whole shape back.
    let mut back = read.as_object().expect("shape").clone();
    back.insert("gauge_len".into(), json!(140.0));
    back.insert("id".into(), json!(ID));
    let r = m.ok("edit_user_holder", Value::Object(back));
    assert_eq!(r["shape"]["gauge_len"], 140.0);
    for field in ["taper", "clamp", "min_shank", "max_shank", "nose_d", "largest_d"] {
        assert_eq!(r["shape"][field], read[field], "{field} returns unchanged");
    }
    assert_ne!(row(&mut m), before);
}

fn bare() -> Mcp {
    let mut m = Mcp { s: Server::new(), id: 0 };
    m.s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    m
}

/// #8783: the holder form keeps the gauge length when the clamp changes; the call does too.
/// What the user would get wrong: a 120 mm holder that becomes a 132 mm one without a word.
#[test]
fn the_switch_to_drill_chuck_keeps_the_gauge_length_the_holder_has() {
    let mut m = bare();
    m.ok("upsert_tool_component", json!({ "component": shaped(&shrink20()) }));
    let r = m.ok("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck" }));
    assert_eq!(r["shape"]["clamp"], "drill_chuck");
    assert_eq!(r["shape"]["gauge_len"], 120.0, "the shrink holder's gauge length stays");
    let r = m.ok("edit_user_holder", json!({ "id": ID, "gauge_len": 140.0 }));
    assert_eq!(r["shape"]["gauge_len"], 140.0, "a stated gauge length still wins");
}

/// #8783: a holder too short for the chuck is refused with both numbers, and nothing changes.
#[test]
fn a_switch_to_drill_chuck_on_a_holder_too_short_for_it_is_refused_with_both_numbers() {
    let mut m = bare();
    let mut weldon = HolderShape { taper: BT30, clamp: ShapeClamp::Weldon, bore: 6.0, gauge_len: 60.0, nose_d: 16.0, largest_d: 16.0 };
    weldon.gauge_len = weldon.entry().expect("weldon").min_gauge() + 0.5;
    let chuck_min = holder_library::find("BT30 Keyless drill chuck 1-13 mm").expect("chuck").min_gauge();
    assert!(weldon.gauge_len < chuck_min, "the test holder is shorter than the chuck allows: {} vs {chuck_min}", weldon.gauge_len);
    m.ok("upsert_tool_component", json!({ "component": shaped(&weldon) }));
    let before = row(&mut m);
    let why = m.refused("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck" }));
    assert!(why.contains(&format!("{chuck_min}")) && why.contains(&format!("{}", weldon.gauge_len)), "{why}");
    assert_eq!(row(&mut m), before, "nothing changed");
    // The way out that the refusal names works in the same call; a stated length that is too short does not.
    m.refused("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck", "gauge_len": chuck_min - 1.0 }));
    let r = m.ok("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck", "gauge_len": chuck_min + 10.0 }));
    assert_eq!((r["shape"]["clamp"].as_str(), r["shape"]["gauge_len"].as_f64()), (Some("drill_chuck"), Some(chuck_min + 10.0)));
    // The limit itself is allowed, and a hair under it is not.
    let at = HolderShape { gauge_len: chuck_min, ..weldon };
    m.ok("upsert_tool_component", json!({ "component": shaped(&at) }));
    let r = m.ok("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck" }));
    assert_eq!(r["shape"]["gauge_len"], chuck_min);
    let under = HolderShape { gauge_len: chuck_min - 0.01, ..weldon };
    m.ok("upsert_tool_component", json!({ "component": shaped(&under) }));
    m.refused("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck" }));
}

/// #8783: a null is not stated, for every number field and for the clamp, taper and name.
#[test]
fn a_null_in_any_field_is_not_stated() {
    let mut m = bare();
    m.ok("upsert_tool_component", json!({ "component": shaped(&shrink20()) }));
    let r = m.ok("edit_user_holder", json!({
        "id": ID, "gauge_len": 130.0, "min_shank": null, "max_shank": null, "bore": null,
        "nose_d": null, "largest_d": null, "clamp": null, "taper": null, "name": null
    }));
    assert_eq!(r["shape"]["gauge_len"], 130.0);
    assert_eq!(r["shape"]["clamp"], "shrink");
    assert_eq!(r["shape"]["bore"], 20.0);
    assert_eq!(r["shape"]["nose_d"], 32.0);
    assert_eq!(r["shape"]["largest_d"], 44.0);
    assert_eq!(r["name"], "Shrink 20");
    // On a chuck the range stays.
    m.ok("edit_user_holder", json!({ "id": ID, "clamp": "drill_chuck", "min_shank": 2.0, "max_shank": 12.0 }));
    let r = m.ok("edit_user_holder", json!({ "id": ID, "gauge_len": 135.0, "min_shank": null, "max_shank": null }));
    assert_eq!((r["shape"]["min_shank"].as_f64(), r["shape"]["max_shank"].as_f64()), (Some(2.0), Some(12.0)));
}

/// #8815: the shortest gauge on a switch to drill_chuck is checked after
/// the call's stated diameters are applied, not with the default chuck diameters.
#[test]
fn a_switch_to_drill_chuck_checks_shortest_gauge_after_stated_diameters() {
    let mut m = bare();
    let weldon = HolderShape { taper: BT50, clamp: ShapeClamp::Weldon, bore: 6.0, gauge_len: 60.0, nose_d: 82.0, largest_d: 82.0 };
    m.ok("upsert_tool_component", json!({ "component": shaped(&weldon) }));
    let before = row(&mut m);
    // Below the real minimum (56 mm for nose 80, sleeve 82 on BT50) is still refused with both numbers.
    let why = m.refused("edit_user_holder", json!({
        "id": ID, "clamp": "drill_chuck", "nose_d": 80.0, "largest_d": 82.0, "gauge_len": 50.0
    }));
    assert!(why.contains("56") && why.contains("50"), "expected real minimum 56 and stated 50: {why}");
    assert_eq!(row(&mut m), before, "refusal changes nothing");
    // At gauge 60 (>= 56) the switch succeeds in one step instead of being refused at the default 71.
    let r = m.ok("edit_user_holder", json!({
        "id": ID, "clamp": "drill_chuck", "nose_d": 80.0, "largest_d": 82.0, "gauge_len": 60.0
    }));
    assert_eq!(r["shape"]["clamp"], "drill_chuck");
    assert_eq!(r["shape"]["nose_d"], 80.0);
    assert_eq!(r["shape"]["largest_d"], 82.0);
    assert_eq!(r["shape"]["gauge_len"], 60.0);
}
