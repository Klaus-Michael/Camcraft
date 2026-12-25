//! #7454: a counterbore pilot's bore check, and the tap check that
//! shares it, must give the same answer in every stock size. A D8
//! counterbore with a D3 pilot, part as the source, after a starter
//! drill at the same point: a D2.5 starter is refused in 40 mm stock
//! and in 400 mm stock, and a D3 starter posts in both. An M6 x 1 tap
//! posts after a D4.8 starter and is refused after a D4.4 starter, in
//! both sizes. The raw stock is a solid box, so the check reads the
//! program ahead, not a hole in the stock.
//!
//! Provenance: our own plate and box. The pilot guides in the drilled
//! hole and does not cut (public handbook practice). No vendor material.

use serde_json::json;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::common::solid_part::{cap, circle, rect, walls};

const PILOT_DIA: f64 = 3.0;
const FACE: f64 = 6.0;
const PILOT_LEN: f64 = 3.0;

fn tool(base: &str, patch: serde_json::Value) -> camcraft_app::tools::Tool {
    let t = catalog()
        .into_iter()
        .find(|(n, _)| *n == base)
        .map(|(_, t)| t)
        .expect("catalog");
    let mut d = camcraft_app::project::tool_to_json(&t);
    if let (serde_json::Value::Object(o), serde_json::Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    camcraft_app::project::tool_from_json(&d).expect("the tool reads from its file words")
}

/// A 40 mm plate, z 0..10, with a through hole the D8 counterbore's
/// face fits. The stock box stays solid, so this hole does not open
/// the pilot check.
fn plate() -> Vec<Triangle> {
    let (outer, hole) = (rect(-20.0, -20.0, 20.0, 20.0), circle((0.0, 0.0), 4.0, 48));
    let mut f = Vec::new();
    walls(&outer, 0.0, 10.0, true, &mut f);
    cap(&outer, Some(&hole), 10.0, true, &mut f);
    walls(&hole, 0.0, 10.0, false, &mut f);
    cap(&outer, Some(&hole), 0.0, false, &mut f);
    f
}

fn hole(radius: f64) -> Hole {
    Hole {
        xy: Point2::new(0.0, 0.0),
        radius,
        entry_z: 10.0,
        floor_z: 0.0,
        through: true,
        stepped: false,
    }
}

fn drill_params(radius: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(radius)],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

fn counterbore_params() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(FACE)),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(4.0)],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

/// Generate the starter, then the counterbore. Empty when the
/// counterbore posts; the refusal words otherwise. A starter that
/// itself refuses is returned too, so a fixture miss is not a pass.
fn try_counterbore(side: f64, starter_dia: f64) -> String {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("plate", Mesh::from_facets(plate())),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: side,
                dy: side,
                dz: 10.0,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    let starter = tool(
        "DR-0600",
        json!({ "diameter": starter_dia, "shank_d": starter_dia }),
    );
    let cbore = tool(
        "EM-1000-4FL",
        json!({ "kind": "counterbore", "diameter": 8.0, "tip_diameter": PILOT_DIA, "width": PILOT_LEN, "shank_d": 8.0 }),
    );
    h.execute(
        &world,
        AddTool::new(&world, "DRILL", starter).expect("starter"),
    );
    h.execute(
        &world,
        AddTool::new(&world, "CB", cbore).expect("counterbore"),
    );
    let make =
        |h: &mut History, name: &str, tool_name: &str, params: OpParams| -> Result<(), String> {
            h.execute(
                &world,
                CreateOperation::new(
                    &world,
                    name,
                    tool_name,
                    SrcRef::Entity("plate".into()),
                    params,
                )
                .map_err(|e| e.to_string())?,
            );
            h.execute(
                &world,
                GenerateOperation::new(&world, name).map_err(|e| e.to_string())?,
            );
            let e = model::find_by_name(&world, name).expect("op");
            match camcraft_app::operation::status_of(&world, &e) {
                OpStatus::Ok => Ok(()),
                other => Err(format!(
                    "{other:?}: {:?}",
                    camcraft_app::operation::failure_of(&world, &e)
                )),
            }
        };
    if let Err(e) = make(&mut h, "STARTER", "DRILL", drill_params(starter_dia * 0.5)) {
        return format!("starter: {e}");
    }
    make(&mut h, "CBORE", "CB", counterbore_params())
        .err()
        .unwrap_or_default()
}

#[test]
fn a_d3_pilot_over_a_starter_answers_the_same_in_40_mm_and_400_mm_stock() {
    // Done means (#7454): D2.5 refused in both sizes, D3 posted in both.
    let cases = [
        (40.0, 2.5, true),
        (400.0, 2.5, true),
        (40.0, 3.0, false),
        (400.0, 3.0, false),
    ];
    let mut lines = Vec::new();
    let mut bad = false;
    for (side, dia, want_refuse) in cases {
        let msg = try_counterbore(side, dia);
        let refused = msg.contains("no pilot bore");
        let posted = msg.is_empty();
        let got = if refused {
            "refused"
        } else if posted {
            "posted"
        } else {
            "other"
        };
        let want = if want_refuse { "refused" } else { "posted" };
        if got != want {
            bad = true;
        }
        lines.push(format!(
            "stock {side} mm, starter D{dia}: {got}, want {want}: {msg}"
        ));
    }
    assert!(
        !bad,
        "the pilot answer must not depend on the stock size:\n{}",
        lines.join("\n")
    );
}

/// M6 x 1 after a starter. The tap stops at z 4, above a through drill's
/// point. Empty when the tap posts; the refusal words otherwise.
fn tap_params() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(4.0)),
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(2.5)],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

fn try_tap(side: f64, starter_dia: f64) -> String {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("plate", Mesh::from_facets(plate())),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: side,
                dy: side,
                dz: 10.0,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    let starter = tool(
        "DR-0600",
        json!({ "diameter": starter_dia, "shank_d": starter_dia }),
    );
    let tap = tool("TAP-M6", json!({}));
    h.execute(
        &world,
        AddTool::new(&world, "DRILL", starter).expect("starter"),
    );
    h.execute(&world, AddTool::new(&world, "TAP", tap).expect("tap"));
    let make =
        |h: &mut History, name: &str, tool_name: &str, params: OpParams| -> Result<(), String> {
            h.execute(
                &world,
                CreateOperation::new(
                    &world,
                    name,
                    tool_name,
                    SrcRef::Entity("plate".into()),
                    params,
                )
                .map_err(|e| e.to_string())?,
            );
            h.execute(
                &world,
                GenerateOperation::new(&world, name).map_err(|e| e.to_string())?,
            );
            let e = model::find_by_name(&world, name).expect("op");
            match camcraft_app::operation::status_of(&world, &e) {
                OpStatus::Ok => Ok(()),
                other => Err(format!(
                    "{other:?}: {:?}",
                    camcraft_app::operation::failure_of(&world, &e)
                )),
            }
        };
    if let Err(e) = make(&mut h, "STARTER", "DRILL", drill_params(starter_dia * 0.5)) {
        return format!("starter: {e}");
    }
    make(&mut h, "THREAD", "TAP", tap_params())
        .err()
        .unwrap_or_default()
}

#[test]
fn an_m6_tap_over_a_starter_answers_the_same_in_40_mm_and_400_mm_stock() {
    // The issue's tap rows: D4.8 posts, D4.4 is refused, in both sizes.
    // The minor radius of M6 x 1 is 2.459 mm (ISO 724, 0.5413 x pitch).
    let cases = [
        (40.0, 4.8, false),
        (400.0, 4.8, false),
        (40.0, 4.4, true),
        (400.0, 4.4, true),
    ];
    let mut lines = Vec::new();
    let mut bad = false;
    for (side, dia, want_refuse) in cases {
        let msg = try_tap(side, dia);
        let refused = msg.contains("not drilled yet");
        let posted = msg.is_empty();
        let got = if refused {
            "refused"
        } else if posted {
            "posted"
        } else {
            "other"
        };
        let want = if want_refuse { "refused" } else { "posted" };
        if got != want {
            bad = true;
        }
        lines.push(format!(
            "stock {side} mm, starter D{dia}: {got}, want {want}: {msg}"
        ));
    }
    assert!(
        !bad,
        "the tap answer must not depend on the stock size:\n{}",
        lines.join("\n")
    );
}
