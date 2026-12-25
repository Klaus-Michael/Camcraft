//! The MCP Measure tool (#5176): the viewport Measure tool's readings,
//! headless - one pick's feature (a flat face's height, area and normal, a
//! cylinder wall's diameter, axis and depth, an edge's length or circle,
//! a point) or two picks' dX, dY, dZ, distance and parallel-face gap, in
//! the active setup's WCS or in world. Numbers are mm; the `lines` are the
//! same words the panel shows, in the document's unit. Read only: no
//! command, no undo step.
//!
//! Provenance: our own tool surface over `pick::measure`; no vendor
//! material.

use super::pick::parse_feature_id;
use super::setup_tools::obj;
use super::tools::{Tool, req_str};
use crate::model;
use crate::operation::GeoSel;
use crate::pick::measure::{self, Frame, Measured, Reading, Tolerance};
use crate::script::{Env, fnum};
use crate::setup;

use serde_json::{Map, Value, json};

pub(super) const MEASURE: Tool = Tool {
    name: "measure",
    description: "Measure picked features, as the viewport's Measure tool does: one pick reads its feature (a flat face: height Z in the active setup's WCS and in world, Z range, area, outward normal; a cylinder wall patch: diameter, axis, depth; a circular edge: diameter, centre, axis; another edge: length; a vertex: X, Y, Z), two picks also give dX, dY, dZ, the straight distance between them and, for two parallel flat faces, the gap between their planes. Picks are list_features ids on a part, a fixture or the stock, as {model, id}. frame \"wcs\" (default) or \"world\" (the setup's table frame; with no work offset placed WCS equals world, and the answer says so). Numbers are mm; lines are the panel's words in the document unit, each reading with the mesh tolerance its body states, or \"tolerance not stated\". Read only: changes nothing, no undo step.",
    schema: s_measure,
    run: run_measure,
};

fn pick_of(env: &Env, v: &Value) -> Result<GeoSel, String> {
    let Value::Object(m) = v else {
        return Err(format!("a pick is an object {{\"model\", \"id\"}}, got {v}"));
    };
    if let Some(k) = m.keys().find(|k| *k != "model" && *k != "id") {
        return Err(format!("a pick has \"model\" and \"id\" only, not \"{k}\""));
    }
    let name = req_str(m, "model")?;
    let w = env.session.world();
    // list_features' bodies: a part, a fixture (#561) or a stock (#2173).
    match model::find_by_name(w, name) {
        Some(e) if model::is_model(w, &e) || model::is_fixture(w, &e) || model::is_stock(w, &e) => {}
        Some(_) => return Err(format!("'{name}' is not a model, a fixture or a stock")),
        None => return Err(format!("no model, fixture or stock named '{name}'")),
    }
    let pick = GeoSel { entity: name.to_owned(), feature: parse_feature_id(req_str(m, "id")?)? };
    crate::pick::check_pickable(w, &pick)?;
    Ok(pick)
}

fn p3(p: [f64; 3]) -> Value {
    json!([fnum(p[0]), fnum(p[1]), fnum(p[2])])
}

fn tolerance(row: &mut Value, t: Tolerance) {
    match t {
        Tolerance::Mm(mm) => row["tolerance_mm"] = json!(fnum(mm)),
        Tolerance::AsGiven => row["tolerance"] = json!("as_given"),
        Tolerance::Unknown => row["tolerance"] = json!("unknown"),
    }
}

/// One reading's row: the values in `frame`, plus a face's heights in both.
fn row(env: &Env, frame: Frame, m: &Measured) -> Value {
    let w = env.session.world();
    let f = measure::in_frame(w, frame, m);
    let mut r = json!({
        "model": m.pick.entity,
        "id": super::pick::feature_id(&m.pick.feature),
        "name": m.label,
    });
    match &f.reading {
        Reading::Plane { centroid, normal, outward, area, .. } => {
            r["kind"] = json!("plane");
            r["centroid"] = p3(*centroid);
            r["normal"] = p3(*normal);
            r["outward_known"] = json!(outward);
            r["area"] = json!(fnum(*area));
        }
        Reading::Wall { centre, axis, diameter, depth, area } => {
            r["kind"] = json!("wall");
            r["centre"] = p3(*centre);
            r["axis"] = p3(*axis);
            r["diameter"] = json!(fnum(*diameter));
            r["depth"] = json!(fnum(*depth));
            r["area"] = json!(fnum(*area));
        }
        Reading::Surface { centroid, area, .. } => {
            r["kind"] = json!("surface");
            r["centroid"] = p3(*centroid);
            r["area"] = json!(fnum(*area));
        }
        Reading::Circle { centre, axis, diameter, closed } => {
            r["kind"] = json!(if *closed { "circle" } else { "arc" });
            r["centre"] = p3(*centre);
            r["axis"] = p3(*axis);
            r["diameter"] = json!(fnum(*diameter));
        }
        Reading::Edge { start, end, length, closed } => {
            r["kind"] = json!("edge");
            r["start"] = p3(*start);
            r["end"] = p3(*end);
            r["length"] = json!(fnum(*length));
            r["closed"] = json!(closed);
        }
        Reading::Point { at } => {
            r["kind"] = json!("point");
            r["at"] = p3(*at);
        }
    }
    if let Some((lo, hi)) = f.z_range() {
        r["z_range"] = json!([fnum(lo), fnum(hi)]);
        let z = |fr: Frame| fnum(measure::in_frame(w, fr, m).anchor()[2]);
        r["height_wcs"] = json!(z(Frame::Wcs));
        r["height_world"] = json!(z(Frame::World));
    }
    tolerance(&mut r, f.tolerance);
    r["lines"] = json!(measure::lines(w, frame, m));
    r
}

fn run_measure(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let frame = match a.get("frame") {
        None | Some(Value::Null) => Frame::Wcs,
        Some(Value::String(s)) if s == "wcs" => Frame::Wcs,
        Some(Value::String(s)) if s == "world" => Frame::World,
        Some(other) => return Err(format!("\"frame\" is \"wcs\" or \"world\", got {other}")),
    };
    let picks = match a.get("picks") {
        Some(Value::Array(items)) if (1..=2).contains(&items.len()) => {
            items.iter().map(|p| pick_of(env, p)).collect::<Result<Vec<_>, _>>()?
        }
        Some(Value::Array(items)) => {
            return Err(format!("\"picks\" takes one or two picks, got {}", items.len()));
        }
        None | Some(Value::Null) => return Err("\"picks\" is required: one or two {model, id}".into()),
        Some(other) => return Err(format!("\"picks\" must be an array of picks, got {other}")),
    };
    let w = env.session.world();
    let read: Vec<Measured> = picks.iter().map(|g| measure::read(w, g)).collect::<Result<_, _>>()?;
    let active = setup::active(w);
    let wcs = measure::wcs_of(w).map(|_| setup::wcs_entity_name(w, active.as_deref()));
    let mut out = json!({
        "setup": active,
        "frame": if frame == Frame::Wcs { "wcs" } else { "world" },
        "wcs": wcs,
        "unit": "mm",
        "part_aligned": measure::part_aligned(w),
        "notes": measure::frame_notes(w, frame),
        "picks": read.iter().map(|m| row(env, frame, m)).collect::<Vec<_>>(),
    });
    if let [x, y] = read.as_slice() {
        let p = measure::pair(&measure::in_frame(w, frame, x), &measure::in_frame(w, frame, y));
        let mut pr = json!({
            "dx": fnum(p.delta[0]),
            "dy": fnum(p.delta[1]),
            "dz": fnum(p.delta[2]),
            "distance": fnum(p.distance),
            "gap": p.gap.map(fnum),
            "lines": measure::pair_lines(w, frame, x, y),
        });
        tolerance(&mut pr, p.tolerance);
        out["pair"] = pr;
    }
    Ok(out)
}

fn s_measure() -> Value {
    obj(
        json!({
            "picks": {
                "type": "array",
                "minItems": 1,
                "maxItems": 2,
                "description": "One or two picks: {\"model\", \"id\"} with a list_features id on a part, a fixture or the stock.",
                "items": {
                    "type": "object",
                    "properties": {
                        "model": { "type": "string", "description": "The part, fixture or stock the feature is on." },
                        "id": { "type": "string", "description": "A list_features id (face:0x…, patch:0x…, chain:0x…, vertex:0x…)." }
                    },
                    "required": ["model", "id"],
                    "additionalProperties": false
                }
            },
            "frame": { "type": "string", "enum": ["wcs", "world"], "description": "The frame of the numbers: the active setup's WCS (default) or world." }
        }),
        &["picks"],
    )
}
