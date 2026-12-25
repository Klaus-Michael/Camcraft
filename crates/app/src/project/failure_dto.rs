//! File mirror of the failure record of an operation (#4480).
//! Provenance: our own project format (design note of #4480).
//!
//! An optional key of `OperationDto`: an operation without a record writes
//! no key, so older files load and every file without a failure keeps its
//! bytes. An operation with a record has no success `stamp` key (the
//! record cleared it), so an older reader that ignores this key reads the
//! old cache as Stale, never as current: its post refuses it.

use serde::{Deserialize, Serialize};

use super::wire::corrupt;
use super::ProjectError;
use crate::operation::{GenFailure, GenStamp};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FailureDto {
    /// The stamp of the inputs that the failed run read (raw digest).
    pub stamp: u64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 3]>,
    /// The refusal was about the program ahead (see `GenFailure::ahead`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ahead: bool,
    /// The field of the operation page that the refusal names (#6442).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// The longest field label that a failure record keeps, in bytes (#6442).
pub const FIELD_MAX: usize = 64;

/// Whether `field` can name a row of the operation page (#6442): not empty
/// and at most [`FIELD_MAX`] bytes. The record command and the loader use
/// this one check, so a record that is written always loads again.
#[must_use]
pub fn field_ok(field: &str) -> bool {
    !field.is_empty() && field.len() <= FIELD_MAX
}

impl FailureDto {
    #[must_use]
    pub fn from_failure(f: &GenFailure) -> Self {
        Self { stamp: f.stamp.0, message: f.message.clone(), at: f.at, ahead: f.ahead, field: f.field.as_deref().map(str::to_owned) }
    }

    /// The record, or a refusal of a spot that is not a finite point.
    pub fn to_failure(&self, op: &str) -> Result<GenFailure, ProjectError> {
        if self.at.is_some_and(|p| p.iter().any(|c| !c.is_finite())) {
            return Err(corrupt(format!("operation '{op}': the failure spot is not a finite point")));
        }
        if self.field.as_deref().is_some_and(|f| !field_ok(f)) {
            return Err(corrupt(format!("operation '{op}': the failure field is empty or too long")));
        }
        Ok(GenFailure {
            stamp: GenStamp(self.stamp),
            message: self.message.clone(),
            at: self.at,
            ahead: self.ahead,
            field: self.field.as_deref().map(std::sync::Arc::from),
        })
    }
}
