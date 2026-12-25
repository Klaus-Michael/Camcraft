//! The optional planned toolpath of a `camcraft.sim-bundle.v1` directory:
//! `sim_bundle.plan` lists the operations in program order, each with the
//! facts a read-back needs and its cutter-centre path in the CL text format.
//! The writer and the loader share the types here.
//! Provenance: our own JSON entry over our own CL text (`camcraft_cl::cl::text`)
//! and RS-274 work offset numbering (1 = G54).
//!
//! ## Frame
//!
//! The CL coordinates, `clearance_z_mm` and `retract_z_mm` are millimeters in
//! the setup frame: the frame of `part.stl`, the stock, `workholding/*.stl`
//! and the `wcs_frames` origins. They are not relative to the work offset. A
//! program coordinate is the setup coordinate minus the origin of the
//! operation's work offset (`wcs_frames.G54` for offset 1).
//!
//! ## Tools of a bundle with a plan
//!
//! `shank_dia_mm` runs from `flute_length_mm` to `stickout_mm` above the tip.
//! `holder.segments` are stacked bottom-up from `stickout_mm`.

use std::fs;
use std::path::Path;

use camcraft_cl::cl::text::{from_text, to_text};
use camcraft_cl::cl::Toolpath;
use serde::{Deserialize, Serialize};

use super::load::check_file_ref;
use super::schema::{BundleTool, WcsFrame};
use super::SimBundleError;
use std::collections::BTreeMap;

/// The folder of the CL files inside a bundle.
pub const PLAN_DIR: &str = "plan";

/// The `sim_bundle.plan` manifest entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanManifest {
    #[serde(default)]
    pub operations: Vec<PlanManifestOp>,
}

/// One `sim_bundle.plan.operations[]` entry. Every field is required; they
/// are optional here so that the loader refuses a missing one by name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanManifestOp {
    pub name: Option<String>,
    pub tool_number: Option<u32>,
    /// 1 = G54 .. 6 = G59.
    pub work_offset: Option<u8>,
    pub clearance_z_mm: Option<f64>,
    pub retract_z_mm: Option<f64>,
    pub file: Option<String>,
    pub bytes: Option<u64>,
}

/// One operation to write.
#[derive(Clone, Copy, Debug)]
pub struct PlanOpSource<'a> {
    pub name: &'a str,
    pub tool_number: u32,
    pub work_offset: u8,
    pub clearance_z_mm: f64,
    pub retract_z_mm: f64,
    pub path: &'a Toolpath,
}

/// One loaded operation of the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedOp {
    pub name: String,
    pub tool_number: u32,
    pub work_offset: u8,
    pub clearance_z_mm: f64,
    pub retract_z_mm: f64,
    pub file: String,
    pub bytes: u64,
    pub toolpath: Toolpath,
}

fn invalid(label: impl Into<String>, reason: impl Into<String>) -> SimBundleError {
    SimBundleError::InvalidField { label: label.into(), reason: reason.into() }
}

/// The rules of one operation, shared by the writer and the loader.
fn check_facts(label: &str, tool: u32, offset: u8, clearance: f64, retract: f64) -> Result<(), SimBundleError> {
    if tool == 0 {
        return Err(invalid(format!("{label}.tool_number"), "must be 1 or more"));
    }
    if !(1..=6).contains(&offset) {
        return Err(invalid(format!("{label}.work_offset"), format!("{offset} is not 1 (G54) to 6 (G59)")));
    }
    for (name, v) in [("clearance_z_mm", clearance), ("retract_z_mm", retract)] {
        if !v.is_finite() {
            return Err(invalid(format!("{label}.{name}"), "non-finite number"));
        }
    }
    if retract > clearance + 1e-9 {
        return Err(invalid(format!("{label}.retract_z_mm"), "is above clearance_z_mm"));
    }
    Ok(())
}

/// Write `plan/NN.cl` for each operation under `dir` and return the manifest
/// entry. File names come from the position in the list only.
pub fn write_plan(dir: &Path, ops: &[PlanOpSource<'_>]) -> Result<PlanManifest, SimBundleError> {
    if ops.is_empty() {
        return Err(invalid("plan", "has no operations"));
    }
    let io = |file: &str| {
        let file = file.to_owned();
        move |source| SimBundleError::Io { file, source }
    };
    fs::create_dir_all(dir.join(PLAN_DIR)).map_err(io(PLAN_DIR))?;
    let mut manifest = PlanManifest::default();
    for (i, op) in ops.iter().enumerate() {
        let label = format!("plan.operations[{i}] ({})", op.name);
        check_facts(&label, op.tool_number, op.work_offset, op.clearance_z_mm, op.retract_z_mm)?;
        if op.path.is_empty() {
            return Err(invalid(label, "has an empty toolpath"));
        }
        if !op.path.is_chained() {
            return Err(invalid(label, "has a toolpath with a gap between two moves"));
        }
        let text = to_text(op.path).map_err(|why| invalid(label.clone(), why))?;
        from_text(&text).map_err(|why| invalid(label, format!("its CL text does not read back: {why}")))?;
        let file = format!("{PLAN_DIR}/{:02}.cl", i + 1);
        fs::write(dir.join(&file), &text).map_err(io(&file))?;
        manifest.operations.push(PlanManifestOp {
            name: Some(op.name.to_owned()),
            tool_number: Some(op.tool_number),
            work_offset: Some(op.work_offset),
            clearance_z_mm: Some(op.clearance_z_mm),
            retract_z_mm: Some(op.retract_z_mm),
            file: Some(file),
            bytes: Some(text.len() as u64),
        });
    }
    Ok(manifest)
}

pub(super) fn load_plan(
    dir: &Path,
    manifest: &PlanManifest,
    tools: &[BundleTool],
    wcs_frames: &BTreeMap<String, WcsFrame>,
) -> Result<Vec<PlannedOp>, SimBundleError> {
    if manifest.operations.is_empty() {
        return Err(invalid("plan", "has no operations"));
    }
    let mut out = Vec::with_capacity(manifest.operations.len());
    for (i, op) in manifest.operations.iter().enumerate() {
        let label = format!("plan.operations[{i}]");
        let missing = |field: &str| invalid(format!("{label}.{field}"), "is missing");
        let name = op.name.clone().filter(|n| !n.is_empty()).ok_or_else(|| missing("name"))?;
        let tool_number = op.tool_number.ok_or_else(|| missing("tool_number"))?;
        let work_offset = op.work_offset.ok_or_else(|| missing("work_offset"))?;
        let clearance_z_mm = op.clearance_z_mm.ok_or_else(|| missing("clearance_z_mm"))?;
        let retract_z_mm = op.retract_z_mm.ok_or_else(|| missing("retract_z_mm"))?;
        check_facts(&label, tool_number, work_offset, clearance_z_mm, retract_z_mm)?;
        if tools.iter().filter(|t| t.number == Some(i64::from(tool_number))).count() != 1 {
            return Err(invalid(
                format!("{label}.tool_number"),
                format!("tools.json does not list tool {tool_number} exactly once"),
            ));
        }
        let frame = format!("G{}", 53 + u32::from(work_offset));
        if wcs_frames.get(&frame).and_then(|f| f.origin_mm).is_none() {
            return Err(invalid(format!("{label}.work_offset"), format!("wcs_frames.{frame} has no origin")));
        }
        let file = op.file.clone().ok_or_else(|| missing("file"))?;
        let expected = op.bytes.ok_or_else(|| missing("bytes"))?;
        let (path, bytes) = check_file_ref(dir, &label, &file, Some(expected))?;
        let text = fs::read_to_string(&path)
            .map_err(|source| SimBundleError::Io { file: file.clone(), source })?;
        let toolpath = from_text(&text).map_err(|e| invalid(format!("{label} ({file})"), e.to_string()))?;
        if toolpath.is_empty() {
            return Err(invalid(format!("{label} ({file})"), "has no moves"));
        }
        out.push(PlannedOp {
            name,
            tool_number,
            work_offset,
            clearance_z_mm,
            retract_z_mm,
            file,
            bytes,
            toolpath,
        });
    }
    Ok(out)
}
