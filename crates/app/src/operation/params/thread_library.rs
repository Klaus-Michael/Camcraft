//! The standard thread selection of a Threading operation (#5564), split
//! from `types/params.rs` for the 400-line law.
//!
//! Provenance: our own parameter model over `camcraft_tools::thread_library`
//! (ISO 68-1, ISO 261, ISO 724, ISO 965-1 and ASME B1.1).

use crate::operation::OpParams;
use crate::thread_library::{compute_values, find_thread, ThreadSide, ThreadSpec, ThreadValues};

impl OpParams {
    /// Select a standard library thread (#5564) on a Threading operation,
    /// populating pitch, radial depth (using `insert_form_angle_deg` when
    /// provided, else the standard 60 deg), major diameter, and minor diameter.
    pub fn apply_thread_library(
        &mut self,
        designation: &str,
        side: ThreadSide,
        insert_form_angle_deg: Option<f64>,
    ) -> Result<ThreadValues, String> {
        let OpParams::Threading { pitch, depth, thread_spec, .. } = self else {
            return Err("thread library selection applies only to Threading operations".into());
        };
        let entry =
            find_thread(designation).ok_or_else(|| format!("unknown library thread '{designation}'"))?;
        let values = compute_values(entry, side, insert_form_angle_deg);
        *pitch = values.pitch_mm;
        *depth = values.depth_mm;
        *thread_spec = Some(ThreadSpec {
            designation: entry.designation.to_owned(),
            side,
            major_diameter: values.major_diameter_mm,
            minor_diameter: values.minor_diameter_mm,
        });
        Ok(values)
    }
}
