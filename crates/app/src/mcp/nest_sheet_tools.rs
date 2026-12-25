//! The MCP nest_sheet tool (#7284): a stateless sheet layout over the
//! geometry nesting solver. The tool reads a sheet and its parts, calls
//! `camcraft_geometry::nesting::nest` (exact NFP/IFP profiles and
//! bottom-left fill, #2158) and answers with the layout as a proposal:
//! the per-sheet placements, the utilization and counts, and the
//! unplaced parts with the solver's reason. Read only: no command, no
//! undo step, no `.camproj` change - the same shape as `measure`.
//!
//! Provenance: our own tool surface over `camcraft_geometry::nesting`;
//! no vendor material.

use super::tools::{obj, Tool};
use crate::script::{fnum, Env};
use camcraft_geometry::geo2d::{Loop, Point2};
use camcraft_geometry::nesting::{
    nest, ClearanceMode, CutSide, NestReport, PartInput, PlacedPart, RotationMode, SheetInput,
    SheetPlacement, UnplacedPart,
};

use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

pub(super) const NEST_SHEET: Tool = Tool {
    name: "nest_sheet",
    description: "Nest 2D parts onto rectangular sheets with the geometry nesting solver (exact NFP/IFP profiles, bottom-left fill) and answer with the layout as a stateless proposal. Each sheet gives its placements (part_id, instance_index, tx, ty, angle_deg, mirrored, and container_part when the part sits in a closed hole of another part), its placed counts and its utilization_pct; the answer also gives sheet_count, total_placed of total_requested, the requested and placed counts per part, overall_utilization_pct, and unplaced parts with the solver's reason. Each placement applies in one order: mirror X (x to -x) when mirrored, then turn counter-clockwise about the origin of the part coordinates by angle_deg, then move by tx and ty. For a mirrored part at 90 or 270 degrees, a different order gives a different position. The sheet states width and height in mm with optional edge_margin, cut_width and part_gap (mm, from 0), allow_parts_in_holes (default true) and clearance_mode: \"separate_cuts\" (default) or \"router_single_slot\" (needs part_gap >= cut_width). Each part states a unique id, its outer loop as [x, y] points in mm, optional holes loops, quantity (default 1), cut_side (\"outside\" default, \"on_line\", \"inside\"), rotation (\"locked\", \"orthogonal\" default, or \"fixed_step\", which needs rotation_step: the step in degrees, in (0, 360]) and allow_mirror (default false). The layout is deterministic: the same input gives the same layout. A request over 10000 instances is refused. Read only: changes nothing, no undo step.",
    schema: s_nest_sheet,
    run: run_nest_sheet,
};

pub(super) const TOOLS: &[Tool] = &[NEST_SHEET];

fn run_nest_sheet(_env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let sheet = sheet_of(a)?;
    let parts = parts_of(a)?;
    let report = nest(&sheet, &parts).map_err(|e| e.to_string())?;
    Ok(report_json(&report))
}

// ---- argument reading: every number and profile, refused by name ------

fn sheet_of(a: &Map<String, Value>) -> Result<SheetInput, String> {
    let s = match a.get("sheet") {
        Some(Value::Object(m)) => m,
        None | Some(Value::Null) => {
            return Err("\"sheet\" is required: {width, height, edge_margin?, cut_width?, part_gap?, allow_parts_in_holes?, clearance_mode?}".into())
        }
        Some(other) => return Err(format!("\"sheet\" must be an object, got {other}")),
    };
    let width = req_num(s, "width", "sheet")?;
    let height = req_num(s, "height", "sheet")?;
    let edge_margin = opt_num(s, "edge_margin", "sheet")?.unwrap_or(0.0);
    let cut_width = opt_num(s, "cut_width", "sheet")?.unwrap_or(0.0);
    let part_gap = opt_num(s, "part_gap", "sheet")?.unwrap_or(0.0);
    let allow_parts_in_holes = opt_bool(s, "allow_parts_in_holes", "sheet", true)?;
    let clearance_mode = match opt_str(s, "clearance_mode", "sheet")?.as_deref() {
        None | Some("separate_cuts") => ClearanceMode::SeparateCuts,
        Some("router_single_slot") => ClearanceMode::RouterSingleSlot,
        Some(other) => {
            return Err(format!(
                "sheet \"clearance_mode\" is \"separate_cuts\" or \"router_single_slot\", got \"{other}\""
            ))
        }
    };
    Ok(SheetInput {
        width,
        height,
        edge_margin,
        cut_width,
        part_gap,
        allow_parts_in_holes,
        clearance_mode,
    })
}

fn parts_of(a: &Map<String, Value>) -> Result<Vec<PartInput>, String> {
    let items = match a.get("parts") {
        Some(Value::Array(items)) => items,
        None | Some(Value::Null) => {
            return Err("\"parts\" is required: a non-empty array of parts".into())
        }
        Some(other) => return Err(format!("\"parts\" must be an array of parts, got {other}")),
    };
    if items.is_empty() {
        return Err("\"parts\" takes at least one part".into());
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let at = format!("parts[{i}]");
        let m = match item {
            Value::Object(m) => m,
            other => return Err(format!("{at} must be an object, got {other}")),
        };
        let id = req_str(m, "id", &at)?;
        if !seen.insert(id.clone()) {
            return Err(format!("{at} duplicate part id \"{id}\""));
        }
        let at = format!("{at} \"{id}\"");
        let quantity = match m.get("quantity") {
            None | Some(Value::Null) => 1,
            Some(v) => {
                let n = v
                    .as_u64()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| format!("{at} \"quantity\" must be a whole number over 0, got {v}"))?;
                usize::try_from(n).map_err(|_| format!("{at} \"quantity\" is too large: {v}"))?
            }
        };
        let outer_at = format!("{at} \"outer\"");
        let outer = match m.get("outer") {
            None | Some(Value::Null) => {
                return Err(format!("{outer_at} is required: an array of [x, y] points"))
            }
            Some(v) => loop_of(v, &outer_at)?,
        };
        let holes = match m.get("holes") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(list)) => list
                .iter()
                .enumerate()
                .map(|(h, l)| loop_of(l, &format!("{at} \"holes\"[{h}]")))
                .collect::<Result<Vec<_>, _>>()?,
            Some(other) => {
                return Err(format!("{at} \"holes\" must be an array of loops, got {other}"))
            }
        };
        let cut_side = match opt_str(m, "cut_side", &at)?.as_deref() {
            None | Some("outside") => CutSide::Outside,
            Some("on_line") => CutSide::OnLine,
            Some("inside") => CutSide::Inside,
            Some(other) => {
                return Err(format!(
                    "{at} \"cut_side\" is \"outside\", \"on_line\" or \"inside\", got \"{other}\""
                ))
            }
        };
        let rotation = match opt_str(m, "rotation", &at)?.as_deref() {
            None | Some("orthogonal") => RotationMode::Orthogonal,
            Some("locked") => RotationMode::Locked,
            Some("fixed_step") => RotationMode::FixedStep(req_num(m, "rotation_step", &at)?),
            Some(other) => {
                return Err(format!(
                    "{at} \"rotation\" is \"locked\", \"orthogonal\" or \"fixed_step\", got \"{other}\""
                ))
            }
        };
        if m.contains_key("rotation_step") && !matches!(rotation, RotationMode::FixedStep(_)) {
            return Err(format!("{at} \"rotation_step\" needs \"rotation\": \"fixed_step\""));
        }
        let allow_mirror = opt_bool(m, "allow_mirror", &at, false)?;
        out.push(
            PartInput::closed(id, quantity, outer, holes)
                .with_cut_side(cut_side)
                .with_rotation(rotation)
                .with_mirror(allow_mirror),
        );
    }
    Ok(out)
}

fn loop_of(v: &Value, at: &str) -> Result<Loop, String> {
    let Value::Array(items) = v else {
        return Err(format!("{at} must be an array of [x, y] points, got {v}"));
    };
    if items.len() < 3 {
        return Err(format!("{at} takes at least 3 points, got {}", items.len()));
    }
    let pts = items
        .iter()
        .enumerate()
        .map(|(j, pt)| {
            let Value::Array(xy) = pt else {
                return Err(format!("{at}[{j}] must be [x, y], got {pt}"));
            };
            if xy.len() != 2 {
                return Err(format!("{at}[{j}] must be [x, y], got {pt}"));
            }
            let x = finite(&xy[0], &format!("{at}[{j}][0]"))?;
            let y = finite(&xy[1], &format!("{at}[{j}][1]"))?;
            Ok(Point2::new(x, y))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Loop::new(pts).map_err(|e| format!("{at}: {e}"))
}

// ---- the argument readers, in the house style (tools.rs, hole_pattern_tools.rs) ----

fn req_str(o: &Map<String, Value>, key: &str, at: &str) -> Result<String, String> {
    match o.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
        None | Some(Value::Null) => Err(format!("{at} \"{key}\" is required")),
        Some(other) => Err(format!("{at} \"{key}\" must be a non-empty string, got {other}")),
    }
}

fn opt_str(o: &Map<String, Value>, key: &str, at: &str) -> Result<Option<String>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(other) => Err(format!("{at} \"{key}\" must be a string, got {other}")),
    }
}

fn req_num(o: &Map<String, Value>, key: &str, at: &str) -> Result<f64, String> {
    match o.get(key) {
        None | Some(Value::Null) => Err(format!("{at} \"{key}\" is required")),
        Some(v) => finite(v, &format!("{at} \"{key}\"")),
    }
}

fn opt_num(o: &Map<String, Value>, key: &str, at: &str) -> Result<Option<f64>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => finite(v, &format!("{at} \"{key}\"")).map(Some),
    }
}

fn opt_bool(o: &Map<String, Value>, key: &str, at: &str, default: bool) -> Result<bool, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(format!("{at} \"{key}\" must be a boolean, got {other}")),
    }
}

fn finite(v: &Value, at: &str) -> Result<f64, String> {
    v.as_f64()
        .filter(|f| f.is_finite())
        .ok_or_else(|| format!("{at} must be a finite number, got {v}"))
}

// ---- the answer ----------------------------------------------------------

fn report_json(r: &NestReport) -> Value {
    json!({
        "sheet_count": r.sheet_count,
        "total_requested": r.total_requested,
        "total_placed": r.total_placed,
        "requested_counts": r.requested_counts,
        "placed_counts": r.placed_counts,
        "overall_utilization_pct": fnum(r.overall_utilization_pct),
        "sheets": r.sheets.iter().map(sheet_json).collect::<Vec<_>>(),
        "unplaced": r.unplaced.iter().map(unplaced_json).collect::<Vec<_>>(),
    })
}

fn sheet_json(s: &SheetPlacement) -> Value {
    json!({
        "sheet_index": s.sheet_index,
        "utilization_pct": fnum(s.utilization_pct),
        "placed_counts": s.placed_counts,
        "placements": s.placements.iter().map(placement_json).collect::<Vec<_>>(),
    })
}

fn placement_json(p: &PlacedPart) -> Value {
    json!({
        "part_id": p.part_id,
        "instance_index": p.instance_index,
        "tx": fnum(p.tx),
        "ty": fnum(p.ty),
        "angle_deg": fnum(p.angle_deg),
        "mirrored": p.mirrored,
        "container_part": p
            .container_part
            .as_ref()
            .map(|(id, instance)| json!({ "part_id": id, "instance_index": instance })),
    })
}

fn unplaced_json(u: &UnplacedPart) -> Value {
    json!({
        "part_id": u.part_id,
        "quantity": u.quantity,
        "reason": u.reason,
    })
}

// ---- the schema ----------------------------------------------------------

fn s_nest_sheet() -> Value {
    let point = json!({
        "type": "array",
        "items": { "type": "number" },
        "minItems": 2,
        "maxItems": 2,
        "description": "One [x, y] point in mm."
    });
    let ring = json!({
        "type": "array",
        "minItems": 3,
        "items": point,
        "description": "A closed loop: at least 3 [x, y] points in mm."
    });
    // The nested schemas below state no "additionalProperties": the
    // dispatcher's nested-key check (nested_keys::unlisted, #4783) takes a
    // nested schema that does not declare the keyword as closed and refuses
    // an unknown key by name; declaring it would switch that refusal off.
    obj(
        json!({
            "sheet": {
                "type": "object",
                "description": "The rectangular sheet in mm, with its cut-clearance parameters.",
                "properties": {
                    "width": { "type": "number", "description": "The sheet width in mm; positive." },
                    "height": { "type": "number", "description": "The sheet height in mm; positive." },
                    "edge_margin": { "type": "number", "default": 0, "description": "The keep-out band at the sheet edge, in mm; 0 or more (default 0)." },
                    "cut_width": { "type": "number", "default": 0, "description": "The kerf width (waterjet, plasma, laser) or the cutter diameter (router), in mm; 0 or more (default 0)." },
                    "part_gap": { "type": "number", "default": 0, "description": "The minimum uncut material between adjacent cut edges, in mm; 0 or more (default 0)." },
                    "allow_parts_in_holes": { "type": "boolean", "default": true, "description": "Place a part inside a closed hole of another part (default true)." },
                    "clearance_mode": { "type": "string", "enum": ["separate_cuts", "router_single_slot"], "default": "separate_cuts", "description": "\"separate_cuts\" (default): one kerf per part. \"router_single_slot\": adjacent Outside profiles share one cutter-width channel; needs part_gap >= cut_width." }
                },
                "required": ["width", "height"]
            },
            "parts": {
                "type": "array",
                "minItems": 1,
                "description": "The parts to nest, each with a unique id. The solver lays the parts out largest first; the same input gives the same layout.",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "A unique part name; the answer's placements and counts key on it." },
                        "quantity": { "type": "integer", "minimum": 1, "default": 1, "description": "How many copies to nest (default 1)." },
                        "outer": ring.clone(),
                        "holes": { "type": "array", "items": ring, "description": "Closed hole loops inside the outer profile; each takes at least 3 [x, y] points in mm." },
                        "cut_side": { "type": "string", "enum": ["outside", "on_line", "inside"], "default": "outside", "description": "Which side of the profile the cutter runs on (default \"outside\")." },
                        "rotation": { "type": "string", "enum": ["locked", "orthogonal", "fixed_step"], "default": "orthogonal", "description": "\"locked\": 0 degrees only. \"orthogonal\" (default): 0, 90, 180, 270. \"fixed_step\": increments of rotation_step degrees." },
                        "rotation_step": { "type": "number", "description": "Required when \"rotation\" is \"fixed_step\": the step in degrees, in (0, 360]." },
                        "allow_mirror": { "type": "boolean", "default": false, "description": "Allow a mirrored copy of the part (default false)." }
                    },
                    "required": ["id", "outer"]
                }
            }
        }),
        &["sheet", "parts"],
    )
}