//! #7284: the stateless nest_sheet tool over the geometry nesting
//! solver - the layout of a small multi-part job (quantities, spacing,
//! rotation), the oversized parts the solver returns unplaced with its
//! reason, the handler's named refusals, and the read-only registration.

use super::Client;
use serde_json::{json, Value};

/// One rectangle part: an axis-aligned loop from (0, 0) to (w, h).
fn rect(id: &str, w: f64, h: f64, quantity: u64) -> Value {
    json!({
        "id": id,
        "quantity": quantity,
        "outer": [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
    })
}

/// A small multi-part job: two plates with a 90-degree rotation step
/// and one tab, with a part gap, on a 200 x 100 sheet.
fn job() -> Value {
    json!({
        "sheet": { "width": 200.0, "height": 100.0, "part_gap": 5.0 },
        "parts": [
            {
                "id": "plate",
                "quantity": 2,
                "outer": [[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]],
                "rotation": "fixed_step",
                "rotation_step": 90.0
            },
            rect("tab", 30.0, 30.0, 1)
        ]
    })
}

#[test]
fn nest_sheet_lays_out_a_small_multi_part_job() {
    let mut c = Client::new();
    let out = c.ok("nest_sheet", job());
    assert_eq!(out["sheet_count"], json!(1), "{out}");
    assert_eq!(out["total_requested"], json!(3), "{out}");
    assert_eq!(out["total_placed"], json!(3), "{out}");
    assert_eq!(out["unplaced"], json!([]), "{out}");
    assert_eq!(out["requested_counts"]["plate"], json!(2), "{out}");
    assert_eq!(out["requested_counts"]["tab"], json!(1), "{out}");
    assert_eq!(out["placed_counts"]["plate"], json!(2), "{out}");
    assert_eq!(out["placed_counts"]["tab"], json!(1), "{out}");

    let sheets = out["sheets"].as_array().expect("sheets is an array");
    assert_eq!(sheets.len(), 1, "{out}");
    let utilization = sheets[0]["utilization_pct"].as_f64().expect("per-sheet utilization");
    assert!(utilization > 0.0 && utilization <= 100.0, "{out}");
    let overall = out["overall_utilization_pct"].as_f64().expect("overall utilization");
    assert!(overall > 0.0 && overall <= 100.0, "{out}");

    let placements = sheets[0]["placements"].as_array().expect("placements is an array");
    assert_eq!(placements.len(), 3, "{out}");
    for p in placements {
        let tx = p["tx"].as_f64().expect("tx is a number");
        let ty = p["ty"].as_f64().expect("ty is a number");
        assert!(tx.is_finite() && ty.is_finite(), "{p}");
        // Both parts allow only multiples of 90 degrees here.
        let angle = p["angle_deg"].as_f64().expect("angle_deg is a number");
        assert!((angle % 90.0).abs() < 1e-9 || (angle % 90.0 - 90.0).abs() < 1e-9, "{p}");
        assert_eq!(p["mirrored"], json!(false), "{p}");
        assert!(p["container_part"].is_null(), "{p}");
        assert!(
            p["part_id"].as_str().is_some_and(|id| id == "plate" || id == "tab"),
            "{p}"
        );
        assert!(p["instance_index"].is_number(), "{p}");
    }

    // Deterministic: the same input gives the same layout.
    let again = c.ok("nest_sheet", job());
    assert_eq!(out, again, "the layout is deterministic");
}

#[test]
fn nest_sheet_returns_oversized_parts_unplaced_with_the_reason() {
    let mut c = Client::new();
    let out = c.ok(
        "nest_sheet",
        json!({
            "sheet": { "width": 100.0, "height": 100.0 },
            "parts": [
                { "id": "big", "outer": [[0.0, 0.0], [150.0, 0.0], [150.0, 50.0], [0.0, 50.0]] },
                rect("small", 10.0, 10.0, 2)
            ]
        }),
    );
    // The call answers: the small parts are placed, the big one comes
    // back unplaced with the solver's reason (a tool error would be
    // wrong here: the layout is a proposal).
    assert_eq!(out["total_placed"], json!(2), "{out}");
    let unplaced = out["unplaced"].as_array().expect("unplaced is an array");
    assert_eq!(unplaced.len(), 1, "{out}");
    assert_eq!(unplaced[0]["part_id"], json!("big"), "{out}");
    assert_eq!(unplaced[0]["quantity"], json!(1), "{out}");
    let reason = unplaced[0]["reason"].as_str().expect("the reason is text");
    assert!(!reason.is_empty(), "{out}");
}

#[test]
fn nest_sheet_refuses_bad_input_by_name() {
    let mut c = Client::new();
    let small = json!({
        "sheet": { "width": 100.0, "height": 100.0 },
        "parts": [rect("a", 10.0, 10.0, 1)]
    });
    let refused = |c: &mut Client, args: Value, word: &str| {
        let msg = c.refused("nest_sheet", args);
        assert!(msg.starts_with("nest_sheet:"), "{msg}");
        assert!(msg.contains(word), "want \"{word}\" in: {msg}");
    };

    // A missing or malformed sheet number.
    let mut no_width = small.clone();
    no_width["sheet"].as_object_mut().expect("sheet object").remove("width");
    refused(&mut c, no_width, "\"width\" is required");
    let mut text_width = small.clone();
    text_width["sheet"]["width"] = json!("wide");
    refused(&mut c, text_width, "finite number");
    // A negative sheet width: the solver refuses it by name.
    let mut negative = small.clone();
    negative["sheet"]["width"] = json!(-10.0);
    refused(&mut c, negative, "positive");
    // An empty part list and duplicate ids.
    let mut empty = small.clone();
    empty["parts"] = json!([]);
    refused(&mut c, empty, "at least one part");
    let mut duplicate = small.clone();
    let first = duplicate["parts"][0].clone();
    duplicate["parts"].as_array_mut().expect("parts array").push(first);
    refused(&mut c, duplicate, "duplicate part id");
    // The rotation step: required with fixed_step, stray without it.
    let mut no_step = small.clone();
    no_step["parts"][0]["rotation"] = json!("fixed_step");
    refused(&mut c, no_step, "\"rotation_step\" is required");
    let mut stray_step = small.clone();
    stray_step["parts"][0]["rotation_step"] = json!(30.0);
    refused(&mut c, stray_step, "needs \"rotation\": \"fixed_step\"");
    // A malformed profile.
    let mut few_points = small.clone();
    few_points["parts"][0]["outer"] = json!([[0.0, 0.0], [10.0, 0.0]]);
    refused(&mut c, few_points, "at least 3 points");
    let mut bad_point = small.clone();
    bad_point["parts"][0]["outer"][0][0] = json!("x");
    refused(&mut c, bad_point, "finite number");
    // Unknown keys: the dispatcher refuses them, nested and flat.
    let mut unknown_sheet = small.clone();
    unknown_sheet["sheet"]["tilt"] = json!(true);
    refused(&mut c, unknown_sheet, "unknown argument");
    let mut unknown_part = small.clone();
    unknown_part["parts"][0]["grain"] = json!("x");
    refused(&mut c, unknown_part, "unknown argument");
    // A missing part id and quantity of zero.
    let mut no_id = small.clone();
    no_id["parts"][0].as_object_mut().expect("part object").remove("id");
    refused(&mut c, no_id, "\"id\" is required");
    let mut zero_quantity = small.clone();
    zero_quantity["parts"][0]["quantity"] = json!(0);
    refused(&mut c, zero_quantity, "whole number over 0");
}

#[test]
fn nest_sheet_places_a_mirrored_part_at_90_in_the_stated_order() {
    // #8149: the tool description and the guide state one order for applying
    // a placement: mirror X (x to -x) when mirrored, then turn
    // counter-clockwise about the origin of the part coordinates by
    // angle_deg, then move by tx and ty. This test pins the position of a
    // mirrored part at 90 degrees: the solver's placement fields, and the
    // sheet corner each part point maps to under the stated order.
    let mut c = Client::new();
    let out = c.ok(
        "nest_sheet",
        json!({
            "sheet": { "width": 300.0, "height": 150.0, "edge_margin": 4.0, "cut_width": 1.0, "part_gap": 5.0 },
            "parts": [
                { "id": "tri", "quantity": 16, "outer": [[12.0, 8.0], [52.0, 8.0], [12.0, 38.0]], "allow_mirror": true },
                { "id": "frame", "quantity": 1,
                  "outer": [[0.0, 0.0], [90.0, 0.0], [90.0, 70.0], [0.0, 70.0]],
                  "holes": [[[10.0, 10.0], [80.0, 10.0], [80.0, 60.0], [10.0, 60.0]]] }
            ]
        }),
    );
    let sheets = out["sheets"].as_array().expect("sheets");
    assert_eq!(sheets.len(), 1);
    let placements = sheets[0]["placements"].as_array().expect("placements");
    let p = placements
        .iter()
        .find(|p| p["part_id"] == "tri" && p["instance_index"] == 8)
        .expect("the mirrored placement of tri#8");
    assert_eq!(p["mirrored"].as_bool(), Some(true));
    assert_eq!(p["angle_deg"].as_f64(), Some(90.0));
    let tx = p["tx"].as_f64().expect("tx");
    let ty = p["ty"].as_f64().expect("ty");
    assert!((tx - 303.0).abs() < 1e-6, "tx is {tx}, pinned at 303.0");
    assert!((ty - 68.25978).abs() < 1e-6, "ty is {ty}, pinned at 68.25978");
    // The stated order applied to the part points (12, 8), (52, 8), (12, 38):
    // mirror X: (x, y) -> (-x, y); turn 90 deg counter-clockwise about the
    // origin: (-x, y) -> (-y, -x); move by tx, ty: (-y + tx, -x + ty).
    let stated = |x: f64, y: f64| (-y + tx, -x + ty);
    let corners = [stated(12.0, 8.0), stated(52.0, 8.0), stated(12.0, 38.0)];
    let pinned = [(295.0, 56.25978), (295.0, 16.25978), (265.0, 56.25978)];
    for (got, want) in corners.iter().zip(pinned) {
        assert!(
            (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6,
            "corner {got:?}, pinned at {want:?}"
        );
    }
    // A different order gives a different position for this mirrored part at
    // 90 degrees: turn first, then mirror X:
    // (x, y) -> (-y, x) -> (y, x) -> (y + tx, x + ty).
    let turned_first = |x: f64, y: f64| (y + tx, x + ty);
    let other = turned_first(12.0, 8.0);
    let stated_first = stated(12.0, 8.0);
    assert!(
        (other.0 - stated_first.0).abs() > 1.0 || (other.1 - stated_first.1).abs() > 1.0,
        "the two orders must differ at this placement"
    );
}

#[test]
fn nest_sheet_is_registered_and_read_only() {
    let mut c = Client::new();
    c.request(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }),
    );
    // The tool is listed with its schema.
    let list = c.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    let t = tools
        .iter()
        .find(|t| t["name"] == json!("nest_sheet"))
        .expect("nest_sheet is listed");
    assert_eq!(t["inputSchema"]["required"], json!(["sheet", "parts"]), "{t}");
    assert_eq!(t["inputSchema"]["additionalProperties"], json!(false), "{t}");
    // Nothing to undo before the call.
    assert!(c.refused("undo", json!({})).contains("nothing to undo"));
    // The call runs with no document open, and adds no undo step and no
    // document change: it is a proposal, exactly like `measure`.
    let out = c.ok("nest_sheet", job());
    assert_eq!(out["total_placed"], json!(3), "{out}");
    assert!(
        c.refused("undo", json!({})).contains("nothing to undo"),
        "nest_sheet added an undo step"
    );
}