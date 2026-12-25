//! Serializable app-owned domain command requests (#6898, WP20 of #6875).
//!
//! First slice: provides a `Serialize` + `Deserialize` [`Request`] enum for
//! core document/setup/tool/entity domain commands and dispatches them through
//! [`Session::apply`] / [`Session::replay`], giving deterministic replay,
//! JSON round-tripping, and logging parity without coupling callers to UI
//! `CommandKind` or `flecs_ecs`.
//!
//! Provenance: our own design over existing `camcraft_app::commands`.

use serde::{Deserialize, Serialize};

use crate::part_in_spindle::{Holding, TableStation};
use crate::sheet_job::SheetJob;
use crate::units::Unit;

#[path = "request_apply.rs"]
mod request_apply;
pub(crate) use request_apply::apply;

#[path = "request_wire.rs"]
mod request_wire;
use request_wire::{HoldingWire, SheetJobWire, TableStationWire, required_opt, required_opt_into};

/// Serializable length unit matching [`Unit`] without adding `serde` to `camcraft-geometry`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    Millimeters,
    Inches,
}

impl From<LengthUnit> for Unit {
    fn from(u: LengthUnit) -> Self {
        match u {
            LengthUnit::Millimeters => Unit::Millimeters,
            LengthUnit::Inches => Unit::Inches,
        }
    }
}

impl From<Unit> for LengthUnit {
    fn from(u: Unit) -> Self {
        match u {
            Unit::Millimeters => LengthUnit::Millimeters,
            Unit::Inches => LengthUnit::Inches,
        }
    }
}

/// Serializable domain mutation dispatched through [`Session::apply`].
///
/// # Wire units and format
/// - All lengths, coordinates, sizes, stepovers, stepdowns, and clearances are
///   always in **millimeters (`mm`)**, and all feed rates (`feed`,
///   `plunge_feed`) are always in **millimeters per minute (`mm/min`)**,
///   including after [`Request::SetUnits`] switches display/post output to
///   [`LengthUnit::Inches`].
/// - `rot` is a unit quaternion `[x, y, z, w]`; `max_rpm` is in `RPM`.
/// - Every request and nested record (`holding`, `station`, `job`) must be
///   encoded as a JSON object with named keys; arrays without key names,
///   duplicate keys, missing keys, and unknown keys are refused.
/// - Setup-scoped requests (`SetStockBox`, `SetStockCylinder`,
///   `SetStockFromModel`, `SetRawStockOnly`, `SetStockMaterial`, `SetWcs`,
///   `SetWcsFlip`, `SetSheetJob`, `FaceToSize`) require `setup` (`Some(name)`
///   for a named setup, `None` when the document has no setups) and refuse if
///   it does not match the active setup that the command would change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields, remote = "Self")]
pub enum Request {
    // `{}` and not a unit variant: serde ignores the extra fields of a unit variant.
    Undo {},
    Redo {},
    SetUnits { unit: LengthUnit },
    SetStockBox {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        dx: f64,
        dy: f64,
        dz: f64,
        pos: [f64; 3],
        rot: [f64; 4],
    },
    SetStockCylinder {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        diameter: f64,
        height: f64,
        pos: [f64; 3],
        rot: [f64; 4],
    },
    /// The stock sits on its model, where the active setup holds it: there
    /// is no pose to state (`mcp/stock_tools.rs` refuses one too).
    SetStockFromModel {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        source: String,
    },
    SetRawStockOnly {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        raw_only: bool,
    },
    SetStockMaterial {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        #[serde(deserialize_with = "required_opt")]
        material: Option<String>,
    },
    SetWcs {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        pos: [f64; 3],
        rot: [f64; 4],
    },
    SetWcsFlip {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        flip: [bool; 3],
    },
    ClearMachine {},
    LoadBuiltinMachine { name: String },
    SetToolNumber {
        name: String,
        #[serde(deserialize_with = "required_opt")]
        number: Option<u32>,
    },
    DeleteTool { name: String },
    DuplicateTool { name: String },
    RenameTool { from: String, to: String },
    DeleteEntity { name: String },
    DuplicateModel {
        source: String,
        #[serde(deserialize_with = "required_opt")]
        new_name: Option<String>,
    },
    SetSetupWorkholdingRpm {
        setup: String,
        #[serde(deserialize_with = "required_opt")]
        max_rpm: Option<f64>,
    },
    SetSetupWcsFromPivot {
        setup: String,
        #[serde(deserialize_with = "required_opt")]
        value: Option<[f64; 3]>,
    },
    SetSheetJob {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        #[serde(deserialize_with = "required_opt_into::<SheetJobWire, _, _>")]
        job: Option<SheetJob>,
    },
    SetPartInSpindle {
        setup: String,
        #[serde(deserialize_with = "required_opt_into::<HoldingWire, _, _>")]
        holding: Option<Holding>,
    },
    SetTableStation {
        setup: String,
        tool: String,
        #[serde(deserialize_with = "required_opt_into::<TableStationWire, _, _>")]
        station: Option<TableStation>,
    },
    FaceToSize {
        #[serde(deserialize_with = "required_opt")]
        setup: Option<String>,
        #[serde(deserialize_with = "required_opt")]
        name: Option<String>,
        tool: String,
        #[serde(deserialize_with = "required_opt")]
        stock: Option<[f64; 3]>,
        top_z: f64,
        final_z: f64,
        stepdown: f64,
        stepover: f64,
        climb: bool,
        feed: f64,
        plunge_feed: f64,
    },
}

impl Serialize for Request {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // JSON has no NaN or infinity: they become `null`, and a `null` clears a limit.
        if self.numbers().iter().any(|n| !n.is_finite()) {
            return Err(serde::ser::Error::custom(format!("{}: a number is not finite, so it cannot be recorded", self.name())));
        }
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Not through `serde_json::Value`: its map keeps the last of two equal keys,
        // and `deserialize_map` rejects JSON arrays without key names.
        struct RequestMapVisitor;
        impl<'de> serde::de::Visitor<'de> for RequestMapVisitor {
            type Value = Request;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object with named fields")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Request, A::Error> {
                Request::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        deserializer.deserialize_map(RequestMapVisitor)
    }
}

impl Request {
    /// Stable snake_case verb name for logging and replay records.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Request::Undo {} => "undo",
            Request::Redo {} => "redo",
            Request::SetUnits { .. } => "set_units",
            Request::SetStockBox { .. } => "set_stock_box",
            Request::SetStockCylinder { .. } => "set_stock_cylinder",
            Request::SetStockFromModel { .. } => "set_stock_from_model",
            Request::SetRawStockOnly { .. } => "set_raw_stock_only",
            Request::SetStockMaterial { .. } => "set_stock_material",
            Request::SetWcs { .. } => "set_wcs",
            Request::SetWcsFlip { .. } => "set_wcs_flip",
            Request::ClearMachine {} => "clear_machine",
            Request::LoadBuiltinMachine { .. } => "load_builtin_machine",
            Request::SetToolNumber { .. } => "set_tool_number",
            Request::DeleteTool { .. } => "delete_tool",
            Request::DuplicateTool { .. } => "duplicate_tool",
            Request::RenameTool { .. } => "rename_tool",
            Request::DeleteEntity { .. } => "delete_entity",
            Request::DuplicateModel { .. } => "duplicate_model",
            Request::SetSetupWorkholdingRpm { .. } => "set_setup_workholding_rpm",
            Request::SetSetupWcsFromPivot { .. } => "set_setup_wcs_from_pivot",
            Request::SetSheetJob { .. } => "set_sheet_job",
            Request::SetPartInSpindle { .. } => "set_part_in_spindle",
            Request::SetTableStation { .. } => "set_table_station",
            Request::FaceToSize { .. } => "face_to_size",
        }
    }

    /// Named setup that a setup-scoped request targets (`Some(Some(name))` or
    /// `Some(None)` for the implicit setup), or `None` for requests that do not
    /// depend on the active setup.
    pub(crate) fn target_setup(&self) -> Option<Option<&str>> {
        match self {
            Request::SetStockBox { setup, .. }
            | Request::SetStockCylinder { setup, .. }
            | Request::SetStockFromModel { setup, .. }
            | Request::SetRawStockOnly { setup, .. }
            | Request::SetStockMaterial { setup, .. }
            | Request::SetWcs { setup, .. }
            | Request::SetWcsFlip { setup, .. }
            | Request::SetSheetJob { setup, .. }
            | Request::FaceToSize { setup, .. } => Some(setup.as_deref()),
            Request::Undo {}
            | Request::Redo {}
            | Request::SetUnits { .. }
            | Request::ClearMachine {}
            | Request::LoadBuiltinMachine { .. }
            | Request::SetToolNumber { .. }
            | Request::DeleteTool { .. }
            | Request::DuplicateTool { .. }
            | Request::RenameTool { .. }
            | Request::DeleteEntity { .. }
            | Request::DuplicateModel { .. }
            | Request::SetSetupWorkholdingRpm { .. }
            | Request::SetSetupWcsFromPivot { .. }
            | Request::SetPartInSpindle { .. }
            | Request::SetTableStation { .. } => None,
        }
    }

    /// Every measure that this request states. No `..` over a number: a new
    /// field does not compile until it is named here.
    fn numbers(&self) -> Vec<f64> {
        match self {
            Request::SetStockBox { setup: _, dx, dy, dz, pos, rot } => [&[*dx, *dy, *dz][..], pos, rot].concat(),
            Request::SetStockCylinder { setup: _, diameter, height, pos, rot } => [&[*diameter, *height][..], pos, rot].concat(),
            Request::SetWcs { setup: _, pos, rot } => [&pos[..], rot].concat(),
            Request::SetSetupWorkholdingRpm { setup: _, max_rpm } => max_rpm.iter().copied().collect(),
            Request::SetSetupWcsFromPivot { setup: _, value } => value.iter().flatten().copied().collect(),
            Request::SetSheetJob { setup: _, job: Some(j) } => {
                let SheetJob { length, width, thickness, z_zero: _, xy_zero: _, allowance, clamp_clearance } = j;
                vec![*length, *width, *thickness, *allowance, *clamp_clearance]
            }
            Request::SetPartInSpindle { setup: _, holding: Some(h) } => {
                let Holding { h_register: _, stick_out, collet_od } = h;
                vec![*stick_out, *collet_od]
            }
            Request::FaceToSize { setup: _, name: _, tool: _, stock, top_z, final_z, stepdown, stepover, climb: _, feed, plunge_feed } => {
                let stated = [*top_z, *final_z, *stepdown, *stepover, *feed, *plunge_feed];
                stock.iter().flatten().copied().chain(stated).collect()
            }
            Request::SetSheetJob { setup: _, job: None }
            | Request::SetPartInSpindle { setup: _, holding: None }
            | Request::Undo {}
            | Request::Redo {}
            | Request::SetUnits { unit: _ }
            | Request::SetStockFromModel { setup: _, source: _ }
            | Request::SetRawStockOnly { setup: _, raw_only: _ }
            | Request::SetStockMaterial { setup: _, material: _ }
            | Request::SetWcsFlip { setup: _, flip: _ }
            | Request::ClearMachine {}
            | Request::LoadBuiltinMachine { name: _ }
            | Request::SetToolNumber { name: _, number: _ }
            | Request::DeleteTool { name: _ }
            | Request::DuplicateTool { name: _ }
            | Request::RenameTool { from: _, to: _ }
            | Request::DeleteEntity { name: _ }
            | Request::DuplicateModel { source: _, new_name: _ }
            | Request::SetTableStation { setup: _, tool: _, station: _ } => Vec::new(),
        }
    }

    /// Encode this request as JSON. Refuses a number that is not finite.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Decode a request from JSON.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

/// [`Session::replay`](crate::session::Session::replay) stopped at a request
/// that refused. The document holds the requests before it and is only a part
/// of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayRefusal {
    /// The 0-based place in the log of the request that refused; it is also
    /// the count of the requests that ran.
    pub index: usize,
    /// [`Request::name`] of the request that refused.
    pub request: &'static str,
    pub reason: String,
}

impl std::fmt::Display for ReplayRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the replay stopped at request {} ({}): {}. The document is incomplete: only the {} before it ran",
            self.index + 1,
            self.request,
            self.reason,
            self.index
        )
    }
}

impl std::error::Error for ReplayRefusal {}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "request_each_tests.rs"]
mod each_tests;

#[cfg(test)]
#[path = "request_8784_tests.rs"]
mod issue_8784_tests;
