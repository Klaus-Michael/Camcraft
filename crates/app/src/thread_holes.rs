//! Which hole of Detect holes holds a modeled thread (#6374, slice S4): the
//! thread record of a model (`modeled_threads`) put in the frame that the
//! holes are read in, and matched to each hole by its axis. It only names:
//! no hole is dropped, no group changes, and the record is not written
//! here. A hole that holds a modeled thread stays in its group, so a tap or
//! a thread mill is still possible on it.
//!
//! Provenance: our own geometry glue over `modeled_threads` and
//! `setup_align::pose_in`; no HSMWorks material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::drilling::Hole;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::modeled_threads::{self, Read};
use crate::setup_align;

/// Largest distance (mm) between the axis of a thread and the centre of a
/// hole for the hole to hold the thread. The B-rep gives both to far less.
pub const AXIS_MATCH_MM: f64 = 0.1;
/// Extra reach (mm) along the axis when a hole and a thread are tested for
/// overlap.
const Z_SLACK_MM: f64 = 0.05;
/// A thread axis that leans more than this (sine of the angle) is not an
/// upright axis: no axial hole of Detect holes holds it.
const UPRIGHT_SIN: f64 = 1e-3;

/// One modeled thread, in the frame of the hole list.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadAt {
    pub id: u32,
    pub label: String,
    pub state: &'static str,
    pub cause: String,
    /// The axis position, when the axis is upright in this frame.
    pub xy: Option<[f64; 2]>,
    /// The extent of the thread along Z, low then high.
    pub z: Option<[f64; 2]>,
    pub major_mm: f64,
    pub minor_mm: f64,
    /// The thread was replaced with a bore at its tap-drill size.
    pub replaced: bool,
}

/// What the readout says of the threads of one model.
#[derive(Debug, Clone, PartialEq)]
pub enum Named {
    /// A model with no STEP text: nothing to scan.
    NotApplicable,
    /// A STEP model with no record, or a scan that did not finish: never "no threads".
    NotChecked(String),
    /// A current record of a complete scan.
    Checked { threads: Vec<ThreadAt> },
}

/// The threads of `entity` in the frame of `setup`.
#[must_use]
pub fn named(world: &World, entity: &Entity, setup: Option<&str>) -> Named {
    match modeled_threads::read(world, entity) {
        Read::NotStep => Named::NotApplicable,
        Read::Missing => Named::NotChecked("threads not checked: the model has STEP text and no scan record; run detect_threads".to_owned()),
        Read::Record { record, ranges_valid, replaced } => {
            if let Some(why) = record.not_checked() {
                return Named::NotChecked(format!("threads not checked: {why}"));
            }
            if !ranges_valid {
                // Other facets landed since the scan: the zones may be wrong too, so no hole is named.
                return Named::NotChecked("threads not checked: the model changed since the scan; import the file again".to_owned());
            }
            let pose = setup_align::pose_in(world, entity, setup).unwrap_or_default();
            let threads = record.threads.iter().map(|t| at(t, pose.pos, pose.rot, replaced.as_ref().is_some_and(|r| r.callout(t.id).is_some()))).collect();
            Named::Checked { threads }
        }
    }
}

fn at(t: &modeled_threads::ModeledThread, pos: Point3, rot: [f64; 4], replaced: bool) -> ThreadAt {
    let f = &t.found;
    let o = Point3::new(f.axis_origin[0], f.axis_origin[1], f.axis_origin[2]);
    let d = Point3::new(f.axis_dir[0], f.axis_dir[1], f.axis_dir[2]);
    let o = transform_point(o, pos, rot);
    let d = quat_rotate_point(rot, d);
    let len = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    let upright = len.is_finite() && len > 0.0 && d.x.hypot(d.y) / len < UPRIGHT_SIN && o.is_finite();
    let (xy, z) = if upright {
        let (a, b) = (o.z + f.bottom * d.z / len, o.z + f.top * d.z / len);
        (Some([o.x, o.y]), Some([a.min(b), a.max(b)]))
    } else {
        (None, None)
    };
    let (state, cause) = if replaced { ("replaced", String::new()) } else { t.state_cause(true, None) };
    ThreadAt {
        id: t.id,
        label: t.label.clone(),
        state,
        cause,
        xy,
        z,
        major_mm: f.major_mm,
        minor_mm: f.minor_mm,
        replaced,
    }
}

/// The ids of the threads that `hole` holds: same axis, and the extents
/// along Z overlap.
#[must_use]
pub fn held_by(threads: &[ThreadAt], hole: &Hole) -> Vec<u32> {
    let (lo, hi) = (hole.floor_z.min(hole.entry_z), hole.floor_z.max(hole.entry_z));
    threads
        .iter()
        .filter(|t| match (t.xy, t.z) {
            (Some(xy), Some(z)) => {
                (xy[0] - hole.xy.x).hypot(xy[1] - hole.xy.y) <= AXIS_MATCH_MM && z[0] <= hi + Z_SLACK_MM && z[1] >= lo - Z_SLACK_MM
            }
            _ => false,
        })
        .map(|t| t.id)
        .collect()
}

#[cfg(test)]
#[path = "thread_holes_tests.rs"]
mod tests;
