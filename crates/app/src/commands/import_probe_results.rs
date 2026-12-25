//! #7729: `ImportProbeResults` - the controller's probe log, imported
//! onto the probe operation it measured. One undo step: apply stores the
//! joined results on the operation; undo restores the results the
//! operation carried before the import (it removes the component when it
//! carried none); the operation's path and everything else stay
//! untouched.
//!
//! Provenance: our own command over the FN 16 parser
//! (`crate::post::probe_log`) and the mapping of `operation::probe_results`;
//! the design note of #7729.
//!
//! Parse + validate now; a corrupt log or a setup that cannot be mapped
//! is a construction error and never reaches the history (the
//! `ImportModel` law): the operation keeps its previous results, and the
//! refusal names the file, the line, the measurement or the setup.

use std::io::Read;
use std::path::Path;

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::{join_probe_results, probe_results_of, ProbeResults};
use crate::post::probe_log::parse_fn16_log;
use crate::posting::{offset_frame, OffsetFrame};
use crate::schema::Location;
use crate::units::Unit;
use crate::{machine, setup, setup_wcs_flip};
use crate::tools::ToolKind;

/// The largest probe log the import reads (review of #7744): a cycle
/// printout is a few hundred kilobytes, so this bound never touches a
/// real log and refuses a stray large file by name.
const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024;

/// The measurements of one probe operation, from one controller log.
#[derive(Debug)]
pub struct ImportProbeResults {
    op: String,
    results: ProbeResults,
    /// The results the operation carried when the command was made
    /// (the `set_wcs` precedent: capture at construction, undo restores
    /// the snapshot). `None`: it carried none, and undo removes the
    /// component then.
    previous: Option<ProbeResults>,
    /// What the import did, for the caller to report: the join count,
    /// the unit, and any sign undo the machine stated. Not part of the
    /// document (the `ImportModel` precedent: notes stay with the call).
    notes: Vec<String>,
}

impl ImportProbeResults {
    /// Read, parse, map and join - every refusal happens here, by name.
    pub fn new(world: &World, op: &str, file: &Path, units: Unit) -> Result<Self, CommandError> {
        // The size check is the quick early refusal of a stray large
        // file; the read itself is bounded by the reader (the #7744
        // review), so a file that grows while the read runs - a FIFO, a
        // controller log still printing - is refused by name too.
        if let Ok(m) = std::fs::metadata(file)
            && m.len() > MAX_LOG_BYTES
        {
            return Err(CommandError::Invalid(format!(
                "probe log '{}': {} bytes exceed the {} MiB read limit; a cycle printout is a few hundred kilobytes",
                file.display(),
                m.len(),
                MAX_LOG_BYTES / (1024 * 1024)
            )));
        }
        let mut text = String::new();
        let read = std::fs::File::open(file)
            .map_err(|e| CommandError::Invalid(format!("cannot read '{}': {e}", file.display())))?
            .take(MAX_LOG_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|e| CommandError::Invalid(format!("cannot read '{}': {e}", file.display())))?;
        if read > MAX_LOG_BYTES as usize {
            return Err(CommandError::Invalid(format!(
                "probe log '{}': the file grows past the {} MiB read limit; a cycle printout is a few hundred kilobytes",
                file.display(),
                MAX_LOG_BYTES / (1024 * 1024)
            )));
        }
        let samples = parse_fn16_log(&text)
            .map_err(|e| CommandError::Needs(format!("probe log '{}': {e}", file.display())))?;

        let entity = model::find_by_name(world, op).ok_or_else(|| CommandError::NotFound(op.to_string()))?;
        let operation = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{op}' is not an operation")))?;
        if !matches!(operation.params, crate::operation::OpParams::Probe { .. }) {
            return Err(CommandError::Needs(format!(
                "'{op}' is not a probe operation; only a probe operation takes measurement logs"
            )));
        }
        let toolpath = model::toolpath_of(world, &entity).ok_or_else(|| CommandError::Needs(format!(
            "'{op}' has no toolpath yet; generate it before importing its measurements (the nominal trips live in the path)"
        )))?;
        let tool = model::find_by_name(world, &operation.tool)
            .and_then(|e| model::tool_of(world, &e))
            .ok_or_else(|| CommandError::Needs(format!(
                "'{op}' names tool '{}' which the document does not have",
                operation.tool
            )))?;
        if tool.kind != ToolKind::Probe {
            return Err(CommandError::Needs(format!(
                "tool '{}' is not a touch probe; a probe log joins the ball radius of the operation's probe",
                operation.tool
            )));
        }
        let r_eff = tool.diameter * 0.5;
        if !r_eff.is_finite() || r_eff <= 0.0 {
            return Err(CommandError::Needs(format!(
                "probe tool '{}' states no usable ball radius (diameter {} mm)",
                operation.tool, tool.diameter
            )));
        }

        // The datum placement. No WCS entity: the origin, which is the
        // same identity the post's WCS context maps an absent WCS to.
        let loc = match setup::wcs_entity(world, operation.setup.as_deref()) {
            Some(wcs) => model::transform_of(world, &wcs).unwrap_or_default(),
            None => Location::default(),
        };
        match offset_frame(&loc) {
            OffsetFrame::Square | OffsetFrame::Yaw { .. } => {}
            OffsetFrame::Rotated { deg, .. } => {
                return Err(CommandError::Needs(format!(
                    "the setup's WCS is tilted ({deg:.2} deg off the axes); import measurements only with a square or yawed WCS"
                )));
            }
            OffsetFrame::NonFinite => {
                return Err(CommandError::Needs(
                    "the setup's WCS states no finite placement; fix it before importing measurements".to_string(),
                ));
            }
        }
        // Probing through a flipped WCS is refused at the verification
        // gate (#1720), so its log cannot be mapped here either.
        if setup_wcs_flip::of_setup(world, operation.setup.as_deref()).iter().any(|b| *b) {
            return Err(CommandError::Needs(
                "probing is refused through a flipped WCS (#1720); its measurements cannot be mapped".to_string(),
            ));
        }

        // #392: a machine that states an inverted linear axis writes
        // sign-flipped values; the import signs them back.
        let (_, machine) = machine::of_setup(world, operation.setup.as_deref());
        let mut flip = [false; 3];
        if let Some(m) = &machine {
            for letter in m.inverted_axes() {
                match letter {
                    "X" | "x" => flip[0] = true,
                    "Y" | "y" => flip[1] = true,
                    "Z" | "z" => flip[2] = true,
                    _ => {}
                }
            }
        }

        let entries = join_probe_results(&samples, &toolpath.path, r_eff, units, flip, &loc)
            .map_err(|e| CommandError::Needs(format!("probe log '{}': {e}", file.display())))?;

        let mut notes = vec![format!("{} measurements joined", entries.len())];
        if let Some(first) = samples.first() {
            notes.push(format!("the log states cycle OP {}", first.op));
        }
        if units == Unit::Inches {
            notes.push("the log was read in inch and every stored number is mm".to_string());
        }
        let flipped: Vec<&str> = ["X", "Y", "Z"].iter().zip(flip).filter(|(_, f)| *f).map(|(l, _)| *l).collect();
        if !flipped.is_empty() {
            notes.push(format!(
                "the machine inverts {}, so the log's {} values were sign-undone (#392)",
                flipped.join(" and "),
                flipped.join("/")
            ));
        }
        // A deviation beyond 10 ball radii is possible but suspicious -
        // most often a unit error short of the refusal bound (100 ball
        // radii, in the join). The note makes it visible.
        if let Some(e) = entries.iter().find(|e| e.deviation.abs() > 10.0 * r_eff) {
            notes.push(format!(
                "the deviation of K {} is {:.1} mm, far beyond the {:.1} mm ball radius of tool '{}'; check the unit the log was read in",
                e.k, e.deviation, r_eff, operation.tool
            ));
        }

        let previous = probe_results_of(world, &entity);

        Ok(ImportProbeResults {
            op: op.to_string(),
            results: ProbeResults { units, file: file.display().to_string(), entries },
            previous,
            notes,
        })
    }

    /// What the import did, for the caller to report.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The results the command stores.
    #[must_use]
    pub fn results(&self) -> &ProbeResults {
        &self.results
    }
}

impl Command for ImportProbeResults {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.op) {
            entity.entity_view(world).set(self.results.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.op) {
            match &self.previous {
                Some(previous) => {
                    entity.entity_view(world).set(previous.clone());
                }
                None => {
                    entity.entity_view(world).remove(world.component::<ProbeResults>());
                }
            }
        }
    }
}