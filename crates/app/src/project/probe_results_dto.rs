//! File mirror of the probe measurement results of an operation (#7729).
//! Provenance: our own project format (design note of #7729).
//!
//! An optional key of `OperationDto`: an operation without results writes
//! no key, so older files load and every file without results keeps its
//! bytes (the `failure` precedent). The unit is a word (`"mm"` / `"inch"`)
//! so a reload reads the raw numbers back as they were logged.

use serde::{Deserialize, Serialize};

use super::wire::corrupt;
use super::ProjectError;
use crate::operation::{ProbeEntry, ProbeResults};
use crate::units::Unit;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ProbeResultsDto {
    /// The unit the log was read in: `"mm"` or `"inch"`.
    pub units: String,
    /// The file the entries were parsed from, as given.
    pub file: String,
    pub entries: Vec<ProbeEntryDto>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ProbeEntryDto {
    pub k: u32,
    pub op: u32,
    /// As logged, in the stated unit.
    pub raw: [f64; 3],
    /// Model coordinates, millimeters.
    pub model: [f64; 3],
    /// Normal deviation, millimeters.
    pub deviation: f64,
}

impl ProbeResultsDto {
    #[must_use]
    pub fn from_results(r: &ProbeResults) -> Self {
        Self {
            units: match r.units {
                Unit::Millimeters => "mm".to_string(),
                Unit::Inches => "inch".to_string(),
            },
            file: r.file.clone(),
            entries: r
                .entries
                .iter()
                .map(|e| ProbeEntryDto { k: e.k, op: e.op, raw: e.raw, model: e.model, deviation: e.deviation })
                .collect(),
        }
    }

    /// The results, or a refusal of a record the file cannot hold: an
    /// unknown unit word, or a number that is not finite (a corrupt
    /// file, never a guess).
    pub fn to_results(&self, op: &str) -> Result<ProbeResults, ProjectError> {
        let units = match self.units.as_str() {
            "mm" => Unit::Millimeters,
            "inch" => Unit::Inches,
            other => {
                return Err(corrupt(format!(
                    "operation '{op}': the probe results state unknown unit '{other}'"
                )));
            }
        };
        let mut entries = Vec::with_capacity(self.entries.len());
        for e in &self.entries {
            let finite = e.raw.iter().chain(e.model.iter()).all(|v| v.is_finite()) && e.deviation.is_finite();
            if !finite {
                return Err(corrupt(format!(
                    "operation '{op}': probe measurement K {} is not a finite number",
                    e.k
                )));
            }
            entries.push(ProbeEntry { k: e.k, op: e.op, raw: e.raw, model: e.model, deviation: e.deviation });
        }
        Ok(ProbeResults { units, file: self.file.clone(), entries })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_survives_the_file() {
        let r = ProbeResults {
            units: Unit::Inches,
            file: "trip.log".to_string(),
            entries: vec![ProbeEntry {
                k: 2,
                op: 1,
                raw: [1.0, -1.5, 0.25],
                model: [25.4, -38.1, 6.35],
                deviation: 0.012_5,
            }],
        };
        let json = serde_json::to_string(&ProbeResultsDto::from_results(&r)).expect("serialize");
        let back: ProbeResultsDto = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.to_results("Probe1").expect("valid record"), r);
    }

    #[test]
    fn a_corrupt_record_is_refused_by_name() {
        let mut dto = ProbeResultsDto {
            units: "furlong".to_string(),
            file: "trip.log".to_string(),
            entries: vec![],
        };
        assert!(dto.to_results("Probe1").is_err());
        dto.units = "mm".to_string();
        dto.entries.push(ProbeEntryDto { k: 0, op: 1, raw: [0.0; 3], model: [f64::NAN; 3], deviation: 0.0 });
        assert!(dto.to_results("Probe1").is_err());
    }
}