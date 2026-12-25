//! Serde schema and unit normalization helpers for open `camcraft.sim-bundle.v1`
//! headless simulation bundles (JSON metadata beside binary mm STL meshes).
//! Provenance: public JSON/STL interchange schema designed for headless `camcraft-sim`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Exact bundle manifest schema identifier.
pub const BUNDLE_SCHEMA: &str = "camcraft.sim-bundle.v1";

/// Millimeters per international inch.
pub const MM_PER_INCH: f64 = 25.4;

/// Source length unit recorded alongside normalized millimeter values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LengthUnit {
    Mm,
    Inch,
}

impl LengthUnit {
    /// Parse a unit string accepted by the bundle format.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mm" | "millimeter" | "millimeters" | "metric" => Some(Self::Mm),
            "in" | "inch" | "inches" | "imperial" => Some(Self::Inch),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Inch => "inch",
        }
    }
}

/// Fixture completeness reported by the bundle manifest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixtureStatus {
    Complete,
    Partial,
    Unresolved,
    #[default]
    NoneDefined,
}

/// Stock representation selector in `sim_bundle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockSource {
    Mesh,
    Analytic,
    Missing,
}

/// Analytic stock shape selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnalyticStockShape {
    Rectangular,
    Cylindrical,
}

/// Axis-aligned bounding box serialized in millimeters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AabbMm {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// Raw `setup.json` fields consumed by the bundle loader.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawSetupDoc {
    pub units: Option<String>,
    pub source_units: Option<String>,
    #[serde(default)]
    pub wcs_frames: BTreeMap<String, RawWcsFrame>,
    pub analytic_stock: Option<RawAnalyticStock>,
    pub sim_bundle: Option<RawBundleManifest>,
}

/// Raw WCS frame entry in `setup.json`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawWcsFrame {
    pub origin: Option<[f64; 3]>,
    pub x_axis: Option<[f64; 3]>,
    pub y_axis: Option<[f64; 3]>,
    pub z_axis: Option<[f64; 3]>,
    pub units: Option<String>,
}

/// Raw `sim_bundle` manifest object inside `setup.json`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawBundleManifest {
    pub schema: Option<String>,
    pub units: Option<String>,
    pub source_units: Option<String>,
    pub frame: Option<String>,
    pub weld_mm: Option<f64>,
    pub part: Option<RawMeshEntry>,
    pub stock_source: Option<StockSource>,
    pub stock: Option<RawMeshEntry>,
    pub analytic_stock: Option<RawAnalyticStock>,
    #[serde(default)]
    pub workholding: Vec<RawWorkholdingEntry>,
    #[serde(default)]
    pub toolpath: RawToolpathManifest,
    pub plan: Option<super::PlanManifest>,
    pub fixture_status: Option<FixtureStatus>,
    #[serde(default)]
    pub fixtures_ready_for_mesh_collision: bool,
    #[serde(default)]
    pub collision_free_claim: bool,
    #[serde(default)]
    pub skips: Vec<Value>,
    #[serde(default)]
    pub unresolved_external_files: Vec<Value>,
    #[serde(default)]
    pub failures: Vec<Value>,
    #[serde(default)]
    pub gaps: Vec<String>,
}

/// Raw `part` or `stock` STL entry inside `sim_bundle`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawMeshEntry {
    pub file: Option<String>,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
    #[serde(default)]
    pub entity_ids: Vec<i64>,
}

/// Raw `workholding[]` entry inside `sim_bundle`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawWorkholdingEntry {
    pub file: Option<String>,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
    pub entity_id: Option<i64>,
    pub level: Option<Value>,
    pub provenance: Option<String>,
    #[serde(default)]
    pub provenances: Vec<String>,
    pub box_world_mm: Option<[f64; 6]>,
    pub closed: Option<bool>,
    pub fallback_reason: Option<String>,
    pub aabb_fallback_mm: Option<AabbMm>,
}

/// Raw `toolpath` entry inside `sim_bundle`.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct RawToolpathManifest {
    pub nc: Option<RawFileRef>,
    pub motion: Option<RawFileRef>,
}

/// Raw file reference for `program.nc` or `motion.json.gz`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawFileRef {
    pub file: Option<String>,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
}

/// Raw XYZ block used by analytic stock specs.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct RawVec3Map {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub z: Option<f64>,
}

/// Raw `analytic_stock` block inside `setup.json` or `sim_bundle`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawAnalyticStock {
    pub machine_group_id: Option<String>,
    pub shape: Option<AnalyticStockShape>,
    pub units: Option<String>,
    pub size_mm: Option<RawVec3Map>,
    pub extents_mm: Option<AabbMm>,
    pub centroid_mm: Option<RawVec3Map>,
    pub top_z_mm: Option<f64>,
    pub cyl_axis: Option<Value>,
    pub rect_anchor: Option<Value>,
    pub cyl_anchor: Option<Value>,
    pub stock_plane_id: Option<Value>,
    pub frame: Option<Value>,
}

/// The cutter shape that a tool record states, in the words of the project file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BundleToolKind {
    EndMill,
    BallNose,
    BullNose,
    /// A conical point of `tip_angle_deg` behind a flute of `dia_mm`.
    Drill,
}

impl BundleToolKind {
    pub const ALL: [Self; 4] = [Self::EndMill, Self::BallNose, Self::BullNose, Self::Drill];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EndMill => "end_mill",
            Self::BallNose => "ball_nose",
            Self::BullNose => "bull_nose",
            Self::Drill => "drill",
        }
    }
}

/// Raw `tools.json` document.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawToolsDoc {
    pub units: Option<String>,
    pub source_units: Option<String>,
    #[serde(default)]
    pub tools: Vec<RawToolEntry>,
}

/// Raw tool record in `tools.json`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawToolEntry {
    pub number: Option<i64>,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub tip_angle_deg: Option<f64>,
    pub dia_mm: Option<f64>,
    pub dia_in: Option<f64>,
    pub shank_dia_mm: Option<f64>,
    pub shank_dia_in: Option<f64>,
    pub corner_radius_mm: Option<f64>,
    pub corner_radius_in: Option<f64>,
    pub loc_mm: Option<f64>,
    pub loc_in: Option<f64>,
    pub flute_length_mm: Option<f64>,
    pub flute_length_in: Option<f64>,
    pub shoulder_length_mm: Option<f64>,
    pub shoulder_length_in: Option<f64>,
    pub overall_length_mm: Option<f64>,
    pub overall_length_in: Option<f64>,
    pub holder_length_mm: Option<f64>,
    pub holder_length_in: Option<f64>,
    pub holder_dia_mm: Option<f64>,
    pub holder_dia_in: Option<f64>,
    pub projection_mm: Option<f64>,
    pub projection_in: Option<f64>,
    pub stickout_mm: Option<f64>,
    pub stickout_in: Option<f64>,
    pub gauge_length_mm: Option<f64>,
    pub gauge_length_in: Option<f64>,
    pub holder: Option<RawHolder>,
}

/// Raw tool holder profile in `tools.json`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawHolder {
    pub name: Option<String>,
    pub lib: Option<String>,
    pub max_dia_mm: Option<f64>,
    pub max_dia_in: Option<f64>,
    pub overall_height_mm: Option<f64>,
    pub overall_height_in: Option<f64>,
    #[serde(default)]
    pub segments: Vec<RawHolderSegment>,
}

/// Raw conical or cylindrical holder segment in `tools.json`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawHolderSegment {
    pub height_mm: Option<f64>,
    pub height_in: Option<f64>,
    pub dia_lower_mm: Option<f64>,
    pub dia_lower_in: Option<f64>,
    pub dia_upper_mm: Option<f64>,
    pub dia_upper_in: Option<f64>,
}

/// Normalized WCS frame in millimeters (unit axis vectors left unscaled).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WcsFrame {
    pub origin_mm: Option<[f64; 3]>,
    pub x_axis: Option<[f64; 3]>,
    pub y_axis: Option<[f64; 3]>,
    pub z_axis: Option<[f64; 3]>,
    pub units: String,
}

/// Normalized analytic stock specification in millimeters.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AnalyticStock {
    pub machine_group_id: Option<String>,
    pub shape: AnalyticStockShape,
    pub size_mm: [f64; 3],
    pub extents_mm: Option<AabbMm>,
    pub centroid_mm: Option<[f64; 3]>,
    pub top_z_mm: Option<f64>,
    pub cyl_axis: Option<Value>,
    pub rect_anchor: Option<Value>,
    pub cyl_anchor: Option<Value>,
    pub stock_plane_id: Option<Value>,
    pub frame: Option<Value>,
}

/// Normalized holder segment in millimeters.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HolderSegment {
    pub height_mm: Option<f64>,
    pub dia_lower_mm: Option<f64>,
    pub dia_upper_mm: Option<f64>,
}

/// Normalized holder profile preserved from `tools.json`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BundleHolder {
    pub name: Option<String>,
    pub lib: Option<String>,
    pub max_dia_mm: Option<f64>,
    pub overall_height_mm: Option<f64>,
    pub segments: Vec<HolderSegment>,
}

/// Normalized tool record in millimeters.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BundleTool {
    pub number: Option<i64>,
    pub name: Option<String>,
    /// The stated cutter shape; absent in bundles that do not state it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<BundleToolKind>,
    /// A drill's INCLUDED point angle in degrees, over 0 and under 180; stated for a drill only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip_angle_deg: Option<f64>,
    pub dia_mm: Option<f64>,
    /// Shank diameter below the holder; absent in bundles that do not state it.
    pub shank_dia_mm: Option<f64>,
    pub corner_radius_mm: Option<f64>,
    pub loc_mm: Option<f64>,
    pub flute_length_mm: Option<f64>,
    pub shoulder_length_mm: Option<f64>,
    pub overall_length_mm: Option<f64>,
    pub holder_length_mm: Option<f64>,
    pub holder_dia_mm: Option<f64>,
    pub projection_mm: Option<f64>,
    pub stickout_mm: Option<f64>,
    pub gauge_length_mm: Option<f64>,
    pub holder: Option<BundleHolder>,
}

/// Prefer `val_mm`; fall back to `val_in * 25.4` when only inch value is present.
pub(crate) fn pick_mm(val_mm: Option<f64>, val_in: Option<f64>) -> Option<f64> {
    val_mm.or_else(|| val_in.map(|v| v * MM_PER_INCH))
}

/// Check that every component of `v` is finite.
pub(crate) fn finite_vec3(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Convert a 6-element `[x0, y0, z0, x1, y1, z1]` box to normalized min/max.
pub(crate) fn box6_to_aabb(raw: [f64; 6]) -> Option<AabbMm> {
    if !raw.iter().all(|x| x.is_finite()) {
        return None;
    }
    Some(AabbMm {
        min: [raw[0].min(raw[3]), raw[1].min(raw[4]), raw[2].min(raw[5])],
        max: [raw[0].max(raw[3]), raw[1].max(raw[4]), raw[2].max(raw[5])],
    })
}
