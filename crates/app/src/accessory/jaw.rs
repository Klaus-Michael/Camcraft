//! Soft-jaw details and the stock soft-jaw presets (#1511, slice 1): the
//! bolt-hole centres, the screw and the material a `Accessory::SoftJaw`
//! records next to its three sizes, and the preset list read from the
//! bundled data file `assets/workholding/soft_jaws.json` (common
//! machinable-blank sizes by vise size). A preset becomes an ordinary
//! soft jaw, placed and resized by the same undoable commands
//! (`commands::InsertAccessory`, `commands::SetAccessory`), over MCP and
//! from a script (`cam.call("add_accessory", ...)`).
//!
//! The bolt centres, the screw and the material are recorded only: the
//! holes are a later slice, and no check or feed reads the material yet.
//! A jaw may also carry a nest (#1511 part 3, `nest`): its mesh then has
//! the pocket cut in.
//!
//! Units: the file names its unit (`in` or `mm`); every value is stored in
//! millimetres, on the micron lattice (`units::from_display`).
//!
//! Provenance: generic blank sizes from public catalog listings of
//! machinable vise jaws (sizes only; no vendor name, text or model
//! copied); our own file format.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::Accessory;
use super::nest::Nest;
use crate::units::{self, Unit};

/// The preset file's `format` word.
pub const FORMAT: &str = "camcraft-soft-jaws";
/// The preset file version this build reads.
pub const VERSION: u32 = 1;
/// The longest screw text kept (a size such as `1/2 in or M12`).
pub const MAX_SCREW_CHARS: usize = 40;

/// What a soft jaw is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JawMaterial {
    #[default]
    #[serde(alias = "aluminium")]
    Aluminum,
    Steel,
}

impl JawMaterial {
    /// The file/MCP words, in the order a picker lists them.
    pub const KEYS: [&'static str; 2] = ["aluminum", "steel"];

    /// This material's file/MCP word.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Aluminum => "aluminum",
            Self::Steel => "steel",
        }
    }

    /// The material of word `key`; refused by name.
    pub fn parse(key: &str) -> Result<Self, String> {
        match key {
            "aluminum" | "aluminium" => Ok(Self::Aluminum),
            "steel" => Ok(Self::Steel),
            other => Err(format!("no soft jaw material '{other}' (one of {})", Self::KEYS.join(", "))),
        }
    }

    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What a soft jaw records next to its sizes. Every field has a default,
/// so a project saved before #1511 reads back as a plain aluminum jaw.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JawSpec {
    /// The distance between the two bolt holes' centres, mm; `None` when
    /// it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bolt_centres: Option<f64>,
    /// The mounting screw's size as text (`1/2 in or M12`); `None` when it
    /// is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screw: Option<String>,
    #[serde(default, skip_serializing_if = "JawMaterial::is_default")]
    pub material: JawMaterial,
    /// The pocket cut down from the jaw's top (#1511 part 3); `None`: a
    /// plain block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nest: Option<Nest>,
}

impl JawSpec {
    /// The soft-jaw law beyond the three sizes: bolt centres a finite
    /// length over zero and less than the jaw's `width` (both holes are
    /// in the jaw); a screw text that is not blank, at most
    /// `MAX_SCREW_CHARS` long and without control characters; a nest
    /// that keeps `Nest::check` on the jaw's sizes.
    pub fn check(&self, what: &str, width: f64, height: f64, thickness: f64) -> Result<(), String> {
        if let Some(c) = self.bolt_centres {
            if !c.is_finite() {
                return Err(format!("{what} bolt centres must be a finite length (got {c})"));
            }
            if c <= 0.0 {
                return Err(format!("{what} bolt centres must be more than zero (got {c} mm)"));
            }
            if c >= width {
                return Err(format!("{what} bolt centres {c:.3} mm must be less than the width {width:.3} mm"));
            }
        }
        if let Some(s) = &self.screw {
            if s.trim().is_empty() {
                return Err(format!("{what} screw must not be blank (leave it out when it is not known)"));
            }
            if s.chars().count() > MAX_SCREW_CHARS || s.chars().any(char::is_control) {
                return Err(format!("{what} screw must be plain text of at most {MAX_SCREW_CHARS} characters"));
            }
        }
        self.nest.as_ref().map_or(Ok(()), |n| n.check(what, width, height, thickness))
    }
}

impl Accessory {
    /// A plain soft jaw of these sizes (mm): no bolt centres, no screw,
    /// the default material.
    #[must_use]
    pub fn soft_jaw(width: f64, height: f64, thickness: f64) -> Self {
        Self::SoftJaw { width, height, thickness, spec: JawSpec::default() }
    }

    /// A soft jaw's details; `None` for every other kind.
    #[must_use]
    pub fn jaw_spec(&self) -> Option<&JawSpec> {
        match self {
            Self::SoftJaw { spec, .. } => Some(spec),
            _ => None,
        }
    }

    /// A soft jaw's details, to change; `None` for every other kind.
    pub fn jaw_spec_mut(&mut self) -> Option<&mut JawSpec> {
        match self {
            Self::SoftJaw { spec, .. } => Some(spec),
            _ => None,
        }
    }
}

/// One stock soft-jaw size (millimetres).
#[derive(Clone, Debug, PartialEq)]
pub struct JawPreset {
    /// The stable id a command, an MCP call or a script names.
    pub id: String,
    /// The vise size it is listed under (`6 in`).
    pub vise: String,
    /// The jaw's length along the vise (the soft jaw's `width`).
    pub length: f64,
    pub height: f64,
    pub thickness: f64,
    pub bolt_centres: Option<f64>,
    pub screw: Option<String>,
}

impl JawPreset {
    /// This size as a soft jaw of `material`.
    #[must_use]
    pub fn jaw(&self, material: JawMaterial) -> Accessory {
        Accessory::SoftJaw {
            width: self.length,
            height: self.height,
            thickness: self.thickness,
            spec: JawSpec { bolt_centres: self.bolt_centres, screw: self.screw.clone(), material, nest: None },
        }
    }
}

#[derive(Deserialize)]
struct FileDto {
    format: String,
    version: u32,
    unit: String,
    presets: Vec<RowDto>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowDto {
    id: String,
    vise: String,
    length: f64,
    height: f64,
    thickness: f64,
    #[serde(default)]
    bolt_centres: Option<f64>,
    #[serde(default)]
    screw: Option<String>,
}

/// Read a preset file's text. Refused by name: a file that is not JSON of
/// this shape, another format or version, an unknown unit, an empty list,
/// a blank or repeated id, a blank vise size, or a row that breaks the
/// soft-jaw law (`Accessory::check`). Never a partial list.
pub fn parse(text: &str) -> Result<Vec<JawPreset>, String> {
    let file: FileDto = serde_json::from_str(text).map_err(|e| format!("soft-jaw preset file not read: {e}"))?;
    if file.format != FORMAT {
        return Err(format!("not a soft-jaw preset file: format is '{}', not '{FORMAT}'", file.format));
    }
    if file.version != VERSION {
        return Err(format!("soft-jaw preset file version {} is not read by this build (it reads version {VERSION})", file.version));
    }
    let unit = Unit::parse(&file.unit).ok_or_else(|| {
        format!(
            "soft-jaw preset file unit '{}' is not known (one of {}, {})",
            file.unit,
            Unit::Inches.as_str(),
            Unit::Millimeters.as_str()
        )
    })?;
    if file.presets.is_empty() {
        return Err("soft-jaw preset file has no presets".into());
    }
    let mm = |v: f64| units::from_display(v, unit);
    let mut out: Vec<JawPreset> = Vec::with_capacity(file.presets.len());
    for (n, row) in file.presets.into_iter().enumerate() {
        let id = row.id.trim().to_owned();
        if id.is_empty() {
            return Err(format!("soft-jaw preset {} has a blank id", n + 1));
        }
        if out.iter().any(|p| p.id == id) {
            return Err(format!("soft-jaw preset id '{id}' is in the file two times"));
        }
        let vise = row.vise.trim().to_owned();
        if vise.is_empty() {
            return Err(format!("soft-jaw preset '{id}' has a blank vise size"));
        }
        let preset = JawPreset {
            id,
            vise,
            length: mm(row.length),
            height: mm(row.height),
            thickness: mm(row.thickness),
            bolt_centres: row.bolt_centres.map(mm),
            screw: row.screw.map(|s| s.trim().to_owned()),
        };
        preset.jaw(JawMaterial::default()).check().map_err(|e| format!("soft-jaw preset '{}': {e}", preset.id))?;
        out.push(preset);
    }
    Ok(out)
}

/// The bundled presets, read one time. A broken bundled file is a named
/// refusal, not a panic and not an empty list.
pub fn presets() -> Result<&'static [JawPreset], String> {
    static PRESETS: OnceLock<Result<Vec<JawPreset>, String>> = OnceLock::new();
    PRESETS
        .get_or_init(|| parse(include_str!("../../../../assets/workholding/soft_jaws.json")))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

/// The bundled preset of id `id`; an unknown id is refused with the ids
/// that exist.
pub fn preset(id: &str) -> Result<&'static JawPreset, String> {
    let all = presets()?;
    all.iter().find(|p| p.id == id).ok_or_else(|| {
        let ids: Vec<&str> = all.iter().map(|p| p.id.as_str()).collect();
        format!("no soft jaw preset '{id}' (one of {})", ids.join(", "))
    })
}
