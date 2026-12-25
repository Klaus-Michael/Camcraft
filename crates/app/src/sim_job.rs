//! The sim job of one setup (#2588): a `camcraft.sim-bundle.v1` directory
//! with the part, the stock, the workholding, the tools and the planned
//! toolpaths, all in that setup's frame in millimeters. A job that is silently
//! wrong makes a later check pass falsely, so whatever the bundle cannot state
//! is refused by name and nothing is written.
//! Provenance: our own export of the document over the open bundle layout of
//! `camcraft_sim::sim_bundle`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use camcraft_sim::sim_bundle::{load_bundle, write_plan, LengthUnit, PlanOpSource, BUNDLE_SCHEMA};
use flecs_ecs::prelude::World;
use serde::Serialize;
use serde_json::{json, Value};

use crate::geometry::units::Unit;

mod geometry;
mod scope;
mod tools;

/// The frame word of the manifest.
const FRAME: &str = "setup";

/// What an export wrote.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SimJob {
    pub directory: String,
    pub setup: Option<String>,
    pub operations: Vec<String>,
    pub tools: Vec<u32>,
    pub work_offset: u8,
    pub stock: &'static str,
    pub workholding: usize,
    /// Workholding files whose mesh is not closed: a reader falls back to
    /// their bounding box.
    pub open_workholding: Vec<String>,
}

/// Write the sim job of `setup` (the only one when `None`) to `directory`,
/// which must not exist or be empty.
///
/// # Errors
/// Every fact that the job cannot state truthfully, by name; nothing is
/// written then.
pub fn export_sim_job(world: &World, setup: Option<&str>, directory: &Path) -> Result<SimJob, String> {
    let target = scope::target(world, setup)?;
    check_destination(directory)?;
    let frame = scope::frame(world, target.as_deref())?;
    scope::own_stock(world, target.as_deref())?;
    let ops = scope::operations(world, target.as_deref(), &frame)?;
    let tools = tools::collect(world, &ops)?;
    let part = geometry::part(world, target.as_deref())?;
    let stock = geometry::stock(world, target.as_deref())?;
    let fixtures = geometry::workholding(world, target.as_deref())?;

    let staging = Staging::new(directory)?;
    let mut job = write_job(world, &staging.path, &frame, &ops, &tools, &part, &stock, &fixtures)?;
    // The reader of the job judges it before it gets its name.
    load_bundle(&staging.path).map_err(|e| format!("the job does not load, nothing was written: {e}"))?;
    staging.publish(directory)?;
    job.directory = directory.display().to_string();
    job.setup = target;
    Ok(job)
}

fn check_destination(directory: &Path) -> Result<(), String> {
    let shown = directory.display();
    match fs::symlink_metadata(directory) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("could not read {shown}: {e}")),
        Ok(m) if !m.is_dir() => Err(format!("{shown} exists and is not a directory")),
        Ok(_) => {
            let mut entries = fs::read_dir(directory).map_err(|e| format!("could not read {shown}: {e}"))?;
            match entries.next() {
                None => Ok(()),
                Some(_) => Err(format!("{shown} is not empty - give a new or empty directory")),
            }
        }
    }
}

/// A sibling folder that becomes the destination in one rename, or goes away.
struct Staging {
    path: PathBuf,
}

impl Staging {
    fn new(destination: &Path) -> Result<Self, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = destination
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{} does not name a new directory", destination.display()))?;
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = destination.with_file_name(format!(".{name}.tmp-{}-{n}", std::process::id()));
        fs::create_dir(&path).map_err(|e| format!("could not write {}: {e}", destination.display()))?;
        Ok(Self { path })
    }

    fn publish(self, destination: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("could not write {}: {e}", destination.display());
        // `remove_dir` removes an empty directory only, so no file is lost.
        let existed = destination.is_dir();
        if existed {
            fs::remove_dir(destination).map_err(fail)?;
        }
        if let Err(e) = fs::rename(&self.path, destination) {
            if existed {
                let _ = fs::create_dir(destination);
            }
            return Err(fail(e));
        }
        Ok(())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // After `publish` the path is gone and there is nothing to remove.
        if self.path.is_dir()
            && let Err(e) = fs::remove_dir_all(&self.path)
        {
            tracing::warn!("sim job: the temporary folder {} stays: {e}", self.path.display());
        }
    }
}

fn put(dir: &Path, file: &str, bytes: &[u8]) -> Result<(), String> {
    fs::write(dir.join(file), bytes).map_err(|e| format!("could not write {file}: {e}"))
}

fn put_json(dir: &Path, file: &str, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("could not write {file}: {e}"))?;
    put(dir, file, text.as_bytes())
}

#[allow(clippy::too_many_arguments)]
fn write_job(
    world: &World,
    dir: &Path,
    frame: &scope::Frame,
    ops: &[scope::JobOp],
    tools: &tools::JobTools,
    part: &[u8],
    stock: &geometry::Stock,
    fixtures: &[geometry::Fixture],
) -> Result<SimJob, String> {
    // The bundle's own words, not the document's short form.
    let source_units = match crate::units::of(world) {
        Unit::Millimeters => LengthUnit::Mm,
        Unit::Inches => LengthUnit::Inch,
    }
    .as_str();
    put(dir, "part.stl", part)?;
    put_json(dir, "tools.json", &json!({ "units": "mm", "source_units": source_units, "tools": tools.entries }))?;

    let sources: Vec<PlanOpSource<'_>> = ops
        .iter()
        .map(|op| PlanOpSource {
            name: &op.name,
            tool_number: tools.number_of(&op.tool),
            work_offset: frame.work_offset,
            clearance_z_mm: op.clearance_z,
            retract_z_mm: op.retract_z,
            path: &op.path,
        })
        .collect();
    let plan = write_plan(dir, &sources).map_err(|e| e.to_string())?;

    let mut manifest = json!({
        "schema": BUNDLE_SCHEMA,
        "units": "mm",
        "source_units": source_units,
        "frame": FRAME,
        "part": { "file": "part.stl", "bytes": part.len() },
        "plan": plan,
    });
    match stock {
        geometry::Stock::Analytic(value) => {
            manifest["stock_source"] = json!("analytic");
            manifest["analytic_stock"] = value.clone();
        }
        geometry::Stock::Mesh(bytes) => {
            put(dir, "stock.stl", bytes)?;
            manifest["stock_source"] = json!("mesh");
            manifest["stock"] = json!({ "file": "stock.stl", "bytes": bytes.len() });
        }
    }

    let mut open_workholding = Vec::new();
    let mut listed = Vec::new();
    if !fixtures.is_empty() {
        fs::create_dir(dir.join("workholding")).map_err(|e| format!("could not write workholding: {e}"))?;
    }
    for (i, fixture) in fixtures.iter().enumerate() {
        let file = format!("workholding/{:02}.stl", i + 1);
        put(dir, &file, &fixture.stl)?;
        let mut entry = json!({
            "file": file,
            "bytes": fixture.stl.len(),
            "closed": fixture.open_reason.is_none(),
            "provenance": fixture.provenance,
        });
        if let Some(why) = &fixture.open_reason {
            entry["fallback_reason"] = json!(why);
            open_workholding.push(file);
        }
        listed.push(entry);
    }
    let modelled = fixtures.iter().any(|f| f.provenance == geometry::MODEL);
    manifest["workholding"] = Value::Array(listed);
    manifest["fixtures_ready_for_mesh_collision"] = json!(modelled && open_workholding.is_empty());
    manifest["fixture_status"] = json!(match (fixtures.is_empty(), modelled) {
        (true, _) => "none_defined",
        (false, true) => "complete",
        (false, false) => "partial",
    });
    if !fixtures.is_empty() && !modelled {
        manifest["gaps"] = json!(["the setup has no fixture model; only the machine table is listed"]);
    }

    let mut wcs_frames = serde_json::Map::new();
    wcs_frames.insert(
        format!("G{}", 53 + u32::from(frame.work_offset)),
        json!({
            "origin": frame.origin,
            "x_axis": [1.0, 0.0, 0.0],
            "y_axis": [0.0, 1.0, 0.0],
            "z_axis": [0.0, 0.0, 1.0],
            "units": "mm",
        }),
    );
    put_json(
        dir,
        "setup.json",
        &json!({ "units": "mm", "source_units": source_units, "wcs_frames": wcs_frames, "sim_bundle": manifest }),
    )?;

    Ok(SimJob {
        directory: String::new(),
        setup: None,
        operations: ops.iter().map(|o| o.name.clone()).collect(),
        tools: tools.numbers(),
        work_offset: frame.work_offset,
        stock: match stock {
            geometry::Stock::Analytic(_) => "analytic",
            geometry::Stock::Mesh(_) => "mesh",
        },
        workholding: fixtures.len(),
        open_workholding,
    })
}
