//! The `tools.json` records of a sim job: the milling cutter or drill, its shank and
//! its holder as the collision laws judge them. A shape that the bundle cannot
//! describe is refused by name, never written as a plain cylinder.
//! Provenance: our own record over `camcraft_tools` (end, ball, bull mill and
//! twist drill handbook geometry).

use camcraft_sim::sim_bundle::BundleToolKind;
use camcraft_tools::neck;
use camcraft_tools::tools::{Tool, ToolKind};
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use super::scope::JobOp;
use crate::{model, tool_body, tool_body_lathe, tool_cutter, tool_numbers};

pub(super) struct JobTools {
    /// Name and number of each tool, in first-use order.
    used: Vec<(String, u32)>,
    pub entries: Vec<Value>,
}

impl JobTools {
    /// The number of a tool that [`collect`] saw.
    pub fn number_of(&self, name: &str) -> u32 {
        self.used.iter().find(|(n, _)| n == name).map_or(0, |(_, t)| *t)
    }

    pub fn numbers(&self) -> Vec<u32> {
        self.used.iter().map(|(_, n)| *n).collect()
    }
}

pub(super) fn collect(world: &World, ops: &[JobOp]) -> Result<JobTools, String> {
    let numbers = tool_numbers::numbers(world)?;
    let names: Vec<String> = ops.iter().map(|o| o.tool.clone()).collect();
    if let Some(why) = tool_numbers::clash(world, &names) {
        return Err(why);
    }
    let mut out = JobTools { used: Vec::new(), entries: Vec::new() };
    for name in names {
        if out.used.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let number = numbers
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
            .ok_or_else(|| format!("tool '{name}' has no number"))?;
        out.entries.push(entry(world, &name, number)?);
        out.used.push((name, number));
    }
    Ok(out)
}

fn entry(world: &World, name: &str, number: u32) -> Result<Value, String> {
    let entity = model::find_by_name(world, name).ok_or_else(|| format!("no tool named '{name}'"))?;
    let stored = model::tool_of(world, &entity).ok_or_else(|| format!("'{name}' is not a tool"))?;
    let refuse = |why: String| format!("tool '{name}': {why}");
    if let Some(why) = stored.why_not_sane() {
        return Err(refuse(why.to_string()));
    }
    let (kind, corner) = shape(&stored).map_err(refuse)?;
    if !(stored.diameter > 0.0 && stored.flute_len > 0.0) {
        return Err(refuse("it states no diameter or no flute length".to_owned()));
    }
    if tool_body_lathe::clearance_of(world, &entity).is_some() {
        return Err(refuse("it carries a lathe body - a sim job holds mill work only".to_owned()));
    }
    let drawn = tool_cutter::neck_of(world, &entity, &stored);
    let assumed = tool_body::body_of(world, &entity).is_some_and(|b| b.machine_default);
    let (judged, body) = tool_body::judged(world, &entity, stored.clone()).map_err(refuse)?;
    if !neck::shank_with_body(&stored.geom(), body.as_ref(), drawn).is_empty() {
        return Err(refuse(
            "its shank is not one cylinder (a drawn neck, or a holder beside the shank) - the job cannot state it".to_owned(),
        ));
    }
    let mut out = json!({
        "number": number,
        "name": name,
        "kind": kind.as_str(),
        "dia_mm": stored.diameter,
        "corner_radius_mm": corner,
        "loc_mm": stored.flute_len,
        "flute_length_mm": stored.flute_len,
        "stickout_mm": stored.flute_len + stored.shank_len,
    });
    if kind == BundleToolKind::Drill {
        out["tip_angle_deg"] = json!(stored.tip_angle);
    }
    if !(stored.shank_len.is_finite() && stored.shank_len >= 0.0) {
        return Err(refuse("its shank length is not a length".to_owned()));
    }
    if stored.shank_len > 0.0 {
        if !(judged.shank_d.is_finite() && judged.shank_d > 0.0) {
            return Err(refuse("its shank states no diameter".to_owned()));
        }
        out["shank_dia_mm"] = json!(judged.shank_d);
    }
    // The bands above the shank: the body's, or the holder cylinder.
    let top = stored.flute_len + stored.shank_len;
    let bands: Vec<(f64, f64)> = match &body {
        Some(profile) => tool_body::stack(&stored.geom(), Some(profile))
            .bands
            .iter()
            .filter_map(|b| {
                let len = b.above + b.len - b.above.max(top);
                (len > 1e-9).then_some((len, 2.0 * b.r))
            })
            .collect(),
        None if stored.holder_len == 0.0 && stored.holder_d == 0.0 => Vec::new(),
        None => vec![(stored.holder_len, stored.holder_d)],
    };
    if bands.iter().any(|(len, dia)| !(len.is_finite() && dia.is_finite() && *len > 0.0 && *dia > 0.0)) {
        return Err(refuse("its holder states no diameter or no length".to_owned()));
    }
    if !bands.is_empty() {
        let height: f64 = bands.iter().map(|(len, _)| len).sum();
        let widest = bands.iter().fold(0.0_f64, |a, (_, d)| a.max(*d));
        let segments: Vec<Value> = bands
            .iter()
            .map(|(len, dia)| json!({ "height_mm": len, "dia_lower_mm": dia, "dia_upper_mm": dia }))
            .collect();
        out["holder_length_mm"] = json!(height);
        out["holder_dia_mm"] = json!(widest);
        out["holder"] = json!({
            "name": if assumed { Some("assumed (machine default)") } else { None },
            "max_dia_mm": widest,
            "overall_height_mm": height,
            "segments": segments,
        });
    }
    Ok(out)
}

/// The kind and corner radius that state the whole tip: an end, ball or bull mill, or a
/// pointed drill (whose angle is stated beside them). A spot drill is not a `drill` of the
/// bundle: the job would state another tool than the one that is mounted.
fn shape(tool: &Tool) -> Result<(BundleToolKind, f64), String> {
    if tool.indexable.is_some() {
        return Err("an indexable cutter - the job cannot state its shape".to_owned());
    }
    let radius = tool.diameter * 0.5;
    match tool.kind {
        ToolKind::EndMill if tool.corner_r == 0.0 => Ok((BundleToolKind::EndMill, 0.0)),
        ToolKind::EndMill => Err("a flat end mill with a corner radius - make it a bull nose".to_owned()),
        ToolKind::BallNose => Ok((BundleToolKind::BallNose, radius)),
        ToolKind::BullNose if tool.corner_r >= 0.0 && tool.corner_r <= radius => Ok((BundleToolKind::BullNose, tool.corner_r)),
        ToolKind::BullNose => Err("its corner radius is not within half the diameter".to_owned()),
        ToolKind::Drill if tool.is_flat_drill() => Err("a flat-bottom drill - the job cannot state its point".to_owned()),
        ToolKind::Drill if !(tool.tip_angle > 0.0 && tool.tip_angle < 180.0) => {
            Err("its point angle is not over 0 and under 180 degrees".to_owned())
        }
        ToolKind::Drill if tool.corner_r != 0.0 => Err("a drill with a corner radius - the job cannot state its shape".to_owned()),
        ToolKind::Drill => Ok((BundleToolKind::Drill, 0.0)),
        kind => Err(format!("a {kind} - the job can state end, ball and bull mills and pointed drills only")),
    }
}
