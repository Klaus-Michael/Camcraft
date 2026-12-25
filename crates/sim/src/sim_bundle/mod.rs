//! Loader for open `camcraft.sim-bundle.v1` headless simulation bundles:
//! reads normalized millimeter `setup.json`, `tools.json`, `part.stl`,
//! `stock.stl` (or `analytic_stock`), `workholding/*.stl`, and toolpath refs,
//! feeding workholding triangles into `FixtureMesh::build` with explicit AABB
//! fallback on `MeshError` and honest provenance reporting.
//! Provenance: public STL and JSON bundle schema; collision laws reuse
//! `crate::fixture` and `crate::fixture_mesh` (Botsch et al., 2010).

mod convert;
mod load;
mod plan;
mod schema;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::fixture::FixtureBox;
use crate::fixture_mesh::{FixtureMesh, MeshError};
use crate::geometry::Triangle;

pub use plan::{write_plan, PlanManifest, PlanManifestOp, PlanOpSource, PlannedOp, PLAN_DIR};
pub use schema::{
    AabbMm, AnalyticStock, AnalyticStockShape, BundleHolder, BundleTool, BundleToolKind, FixtureStatus,
    HolderSegment, LengthUnit, StockSource, WcsFrame, BUNDLE_SCHEMA, MM_PER_INCH,
};
use convert::{build_provenance, convert_tools, convert_wcs_frames};
use load::{
    load_mesh, load_stock, load_toolpath, load_workholding, parse_source_unit, read_json,
    require_mm, scan_unlisted_workholding,
};
use schema::{RawSetupDoc, RawToolsDoc};

/// Errors refused while loading a simulation bundle.
#[derive(Debug, thiserror::Error)]
pub enum SimBundleError {
    #[error("sim bundle directory does not exist: {0}")]
    MissingDir(PathBuf),
    #[error("sim bundle is missing required file: {0}")]
    MissingFile(String),
    #[error("sim bundle cannot read {file}: {source}")]
    Io { file: String, source: std::io::Error },
    #[error("sim bundle has invalid JSON in {file}: {source}")]
    Json { file: String, source: serde_json::Error },
    #[error("sim bundle setup.json is missing the sim_bundle manifest")]
    MissingManifest,
    #[error("sim bundle schema {got:?} is unsupported (expected {BUNDLE_SCHEMA:?})")]
    UnsupportedSchema { got: String },
    #[error("sim bundle {file} units must be \"mm\" (got {got:?})")]
    UnsupportedUnits { file: String, got: String },
    #[error("sim bundle has unsafe relative path for {label}: {path:?}")]
    UnsafePath { label: String, path: String },
    #[error("sim bundle {label} byte count mismatch for {file}: expected {expected}, got {actual}")]
    ByteCountMismatch { label: String, file: String, expected: u64, actual: u64 },
    #[error("sim bundle {label} mesh {file} is invalid: {reason}")]
    InvalidMesh { label: String, file: String, reason: String },
    #[error("sim bundle is missing part.stl")]
    MissingPart,
    #[error("sim bundle is missing stock.stl and analytic_stock")]
    MissingStock,
    #[error("sim bundle has invalid analytic_stock: {0}")]
    InvalidStock(String),
    #[error("sim bundle is missing toolpath (program.nc or motion.json.gz)")]
    MissingToolpath,
    #[error("sim bundle has invalid {label}: {reason}")]
    InvalidField { label: String, reason: String },
    #[error("sim bundle claims collision_free_claim=true while workholding is missing, incomplete, or non-closed: {0}")]
    UnsafeCollisionClaim(String),
}

/// Geometry loaded for a single mesh asset (`part.stl` or `stock.stl`).
#[derive(Clone, Debug)]
pub struct LoadedMesh {
    pub file: String,
    pub bytes: u64,
    pub sha256: Option<String>,
    pub entity_ids: Vec<i64>,
    pub triangles: Arc<[Triangle]>,
    pub aabb: FixtureBox,
    pub closed: bool,
    pub mesh_error: Option<MeshError>,
}

/// Stock geometry loaded from either `stock.stl` or `analytic_stock`.
#[derive(Clone, Debug)]
pub enum LoadedStock {
    Mesh(LoadedMesh),
    Analytic(AnalyticStock),
}

/// Collision geometry built for a single workholding fixture STL.
#[derive(Clone, Debug)]
pub enum FixtureGeometry {
    /// Watertight closed 2-manifold indexed for narrow-phase mesh checks.
    ClosedMesh(FixtureMesh),
    /// Explicit conservative AABB fallback when `FixtureMesh::build` refuses.
    AabbFallback { error: MeshError, manifest_reason: Option<String> },
}

/// One loaded workholding fixture with its provenance and collision geometry.
#[derive(Clone, Debug)]
pub struct LoadedFixture {
    pub file: String,
    pub bytes: u64,
    pub sha256: Option<String>,
    pub entity_id: Option<i64>,
    pub level: Option<Value>,
    pub provenance: String,
    pub provenances: Vec<String>,
    pub triangle_count: usize,
    /// The facets as the file states them.
    pub triangles: Arc<[Triangle]>,
    pub aabb: FixtureBox,
    pub geometry: FixtureGeometry,
}

impl LoadedFixture {
    #[must_use]
    pub fn is_closed_mesh(&self) -> bool {
        matches!(self.geometry, FixtureGeometry::ClosedMesh(_))
    }

    #[must_use]
    pub fn mesh(&self) -> Option<&FixtureMesh> {
        match &self.geometry {
            FixtureGeometry::ClosedMesh(m) => Some(m),
            FixtureGeometry::AabbFallback { .. } => None,
        }
    }
}

/// Validated file reference for an optional toolpath artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedFileRef {
    pub file: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: Option<String>,
}

/// Toolpath files present in the bundle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedToolpath {
    pub nc: Option<LoadedFileRef>,
    pub motion: Option<LoadedFileRef>,
}

/// Provenance and honest fixture-readiness report for the loaded bundle.
#[derive(Clone, Debug)]
pub struct BundleProvenance {
    pub schema: String,
    pub source_units: LengthUnit,
    pub tools_source_units: Option<LengthUnit>,
    pub frame: String,
    pub weld_mm: Option<f64>,
    pub fixture_status: FixtureStatus,
    pub fixtures_ready_for_mesh_collision: bool,
    /// Always `false`: loading a bundle alone never proves collision clearance.
    pub collision_free_claim: bool,
    pub fixture_warning: Option<String>,
    pub unlisted_workholding_files: Vec<String>,
    pub skips: Vec<Value>,
    pub unresolved_external_files: Vec<Value>,
    pub failures: Vec<Value>,
    pub gaps: Vec<String>,
    pub warnings: Vec<String>,
}

/// Complete loaded `camcraft.sim-bundle.v1` simulation bundle in millimeters.
#[derive(Clone, Debug)]
pub struct SimBundle {
    pub root: PathBuf,
    pub wcs_frames: BTreeMap<String, WcsFrame>,
    pub tools: Vec<BundleTool>,
    pub part: LoadedMesh,
    pub stock_source: StockSource,
    pub stock: LoadedStock,
    pub workholding: Vec<LoadedFixture>,
    pub toolpath: LoadedToolpath,
    /// The planned operations in program order ([`PlannedOp`], setup frame).
    pub plan: Option<Vec<PlannedOp>>,
    pub provenance: BundleProvenance,
}

impl SimBundle {
    /// Render a machine-readable JSON summary of the loaded bundle and provenance.
    #[must_use]
    pub fn summary_json(&self) -> String {
        let fixtures: Vec<Value> = self
            .workholding
            .iter()
            .map(|f| {
                let (mode, mesh_error, fallback_reason) = match &f.geometry {
                    FixtureGeometry::ClosedMesh(_) => ("triangle_mesh", None, None),
                    FixtureGeometry::AabbFallback { error, manifest_reason } => {
                        ("aabb_fallback", Some(error.to_string()), manifest_reason.clone())
                    }
                };
                json!({
                    "file": f.file,
                    "bytes": f.bytes,
                    "sha256": f.sha256,
                    "entity_id": f.entity_id,
                    "level": f.level,
                    "provenance": f.provenance,
                    "provenances": f.provenances,
                    "triangles": f.triangle_count,
                    "mesh_mode": mode,
                    "mesh_error": mesh_error,
                    "fallback_reason": fallback_reason,
                    "aabb_mm": aabb_json(&f.aabb),
                })
            })
            .collect();
        let stock = match &self.stock {
            LoadedStock::Mesh(m) => json!({
                "source": "mesh",
                "file": m.file,
                "bytes": m.bytes,
                "triangles": m.triangles.len(),
                "closed": m.closed,
                "aabb_mm": aabb_json(&m.aabb),
            }),
            LoadedStock::Analytic(a) => json!({
                "source": "analytic",
                "shape": a.shape,
                "size_mm": a.size_mm,
                "extents_mm": a.extents_mm,
                "top_z_mm": a.top_z_mm,
            }),
        };
        let mut summary = json!({
            "schema": self.provenance.schema,
            "units": "mm",
            "source_units": self.provenance.source_units.as_str(),
            "frame": self.provenance.frame,
            "wcs_frame_count": self.wcs_frames.len(),
            "tool_count": self.tools.len(),
            "part": {
                "file": self.part.file,
                "bytes": self.part.bytes,
                "triangles": self.part.triangles.len(),
                "closed": self.part.closed,
                "aabb_mm": aabb_json(&self.part.aabb),
            },
            "stock": stock,
            "workholding": fixtures,
            "toolpath": {
                "nc": self.toolpath.nc.as_ref().map(|r| json!({ "file": r.file, "bytes": r.bytes })),
                "motion": self.toolpath.motion.as_ref().map(|r| json!({ "file": r.file, "bytes": r.bytes })),
            },
            "fixture_status": self.provenance.fixture_status,
            "fixtures_ready_for_mesh_collision": self.provenance.fixtures_ready_for_mesh_collision,
            "collision_free_claim": false,
            "fixture_warning": self.provenance.fixture_warning,
            "unlisted_workholding_files": self.provenance.unlisted_workholding_files,
            "gaps": self.provenance.gaps,
            "warnings": self.provenance.warnings,
            "skips_count": self.provenance.skips.len(),
            "unresolved_external_files": self.provenance.unresolved_external_files,
            "failures": self.provenance.failures,
        });
        // A bundle without a plan keeps its summary as it was.
        if let Some(plan) = &self.plan {
            summary["plan"] = plan
                .iter()
                .map(|op| {
                    json!({
                        "name": op.name,
                        "tool_number": op.tool_number,
                        "work_offset": op.work_offset,
                        "clearance_z_mm": op.clearance_z_mm,
                        "retract_z_mm": op.retract_z_mm,
                        "file": op.file,
                        "bytes": op.bytes,
                        "moves": op.toolpath.len(),
                    })
                })
                .collect();
        }
        summary.to_string()
    }
}

/// Load and validate a `camcraft.sim-bundle.v1` directory in millimeters.
pub fn load_bundle(dir: &Path) -> Result<SimBundle, SimBundleError> {
    if !dir.is_dir() {
        return Err(SimBundleError::MissingDir(dir.to_path_buf()));
    }
    let setup: RawSetupDoc = read_json(dir, "setup.json")?;
    let tools_doc: RawToolsDoc = read_json(dir, "tools.json")?;
    require_mm("setup.json", setup.units.as_deref())?;
    require_mm("tools.json", tools_doc.units.as_deref())?;

    let manifest = setup.sim_bundle.ok_or(SimBundleError::MissingManifest)?;
    let schema_name = manifest.schema.clone().unwrap_or_else(|| BUNDLE_SCHEMA.to_owned());
    if schema_name != BUNDLE_SCHEMA {
        return Err(SimBundleError::UnsupportedSchema { got: schema_name });
    }
    if let Some(u) = manifest.units.as_deref() {
        require_mm("setup.json:sim_bundle", Some(u))?;
    }
    let source_units = parse_source_unit(
        "setup.json:source_units",
        manifest.source_units.as_deref().or(setup.source_units.as_deref()).unwrap_or("inch"),
    )?;
    let tools_source_units = match tools_doc.source_units.as_deref() {
        Some(raw) => Some(parse_source_unit("tools.json:source_units", raw)?),
        None => None,
    };

    let wcs_frames = convert_wcs_frames(&setup.wcs_frames)?;
    let tools = convert_tools(&tools_doc.tools)?;
    let mut warnings = Vec::new();

    let part_entry = manifest.part.as_ref().ok_or(SimBundleError::MissingPart)?;
    let part_rel = part_entry.file.as_deref().ok_or(SimBundleError::MissingPart)?;
    let part = load_mesh(
        dir,
        "part",
        part_rel,
        part_entry.bytes,
        part_entry.sha256.clone(),
        part_entry.entity_ids.clone(),
    )?;
    if !part.closed {
        warnings.push(format!("part ({}) is not a closed 2-manifold mesh", part.file));
    }

    let (stock_source, stock) = load_stock(dir, &manifest, setup.analytic_stock.as_ref(), &mut warnings)?;
    let (workholding, listed_wh) = load_workholding(dir, &manifest.workholding, &mut warnings)?;
    let unlisted_wh = scan_unlisted_workholding(dir, &listed_wh, &mut warnings)?;
    let toolpath = load_toolpath(dir, &manifest)?;
    // The plan's coordinates are stated in the setup frame and no other.
    if manifest.plan.is_some() && manifest.frame.as_deref() != Some("setup") {
        return Err(SimBundleError::InvalidField {
            label: "plan".to_owned(),
            reason: format!("needs the manifest frame \"setup\" (got {:?})", manifest.frame.as_deref().unwrap_or("<missing>")),
        });
    }
    let plan = manifest
        .plan
        .as_ref()
        .map(|p| plan::load_plan(dir, p, &tools, &wcs_frames))
        .transpose()?;

    let provenance = build_provenance(
        schema_name,
        source_units,
        tools_source_units,
        &manifest,
        &workholding,
        unlisted_wh,
        warnings,
    )?;

    Ok(SimBundle {
        root: dir.to_path_buf(),
        wcs_frames,
        tools,
        part,
        stock_source,
        stock,
        workholding,
        toolpath,
        plan,
        provenance,
    })
}

fn aabb_json(b: &FixtureBox) -> Value {
    json!({ "min": [b.min.x, b.min.y, b.min.z], "max": [b.max.x, b.max.y, b.max.z] })
}
