//! A generated ("loose") machine model (#2584): one closed block or
//! cylinder for each machine part that states a number to size it, and
//! the pose of each body for a set of axis values.
//!
//! Provenance: our own construction. The structure of a mill (bed,
//! slides, column, head, spindle) is from the machine-tool handbooks;
//! ISO 841 gives the axis nomenclature (Z is parallel to the spindle);
//! the pose is the forward kinematics of a serial chain (J. J. Craig,
//! "Introduction to Robotics"). No vendor machine model and no HSMWorks
//! material consulted.
//!
//! ## The input
//!
//! Plain data of this module ([`MachineSpec`]). This crate has no edge
//! to the machine-file reader: the caller copies its part tree into
//! plain rows, and [`spec_of_tree`] maps them (one rule for each caller).
//! Parts are listed parent first. A part frame is its parent's frame,
//! then the part's `offset`, then its fixed-axis X-Y-Z `rpy` turn (zero
//! by default, #3640), then its own joint. A joint `axis` is the
//! direction in which THE PART moves (linear) or turns right-handed
//! (rotary) for a positive axis value. A part that moves the table runs
//! against the program axis: its caller states the reversed direction.
//!
//! ## The bodies (all sizes are loose, all come from stated numbers)
//!
//! With each joint at zero, each part frame is the machine frame plus
//! the offsets: the spindle nose is at the origin and the spindle runs
//! up +z.
//! - A head (a part that states `spindle` or `tool_station`): a cylinder
//!   of the spindle diameter from the nose up by the spindle length, and
//!   the TOOL ENVELOPE, a cylinder of the largest tool below the nose.
//!   The envelope is not steel: it is the room the largest tool takes.
//! - A linear part: a block as long as its travel span along its axis,
//!   with a square section of [`SECTION_RATIO`] of the span. A part that
//!   carries the head stands over the bodies it carries; each other part
//!   hangs under the parts it carries, below z = 0.
//! - A fixed part with no head below it, or the root: a table block. Its
//!   X and Y sizes are the linear travel of the machine along X and Y,
//!   its thickness is [`BED_RATIO`] of the larger one, and it hangs
//!   under the slides that it carries.
//! - A part with no number to size it (a rotary part, a linear part with
//!   no travel, a head with no spindle size) gets NO body and a named
//!   note in [`MachineModel::notes`]. No size is guessed.
//!
//! ## The laws
//!
//! - Each body is marked [`BodySource::Generated`]. A check that uses it
//!   reports [`BodySource::judged_on`]: "judged on a generated model".
//! - Degenerate input (non-finite numbers, zero or reversed travel, a
//!   zero axis, a broken parent chain) refuses by the part id and key.
//! - [`MachineModel::pose`] does not judge travel limits. That is the
//!   limit check's work; the pose shows where the stated values put the
//!   bodies.
//!
//! ## A URDF model (#3640)
//!
//! [`urdf::load`] makes the model from a URDF file instead: one part for
//! each link, the bodies that the file states (marked
//! [`BodySource::Urdf`]), a pose by axis letter, and the URDF mechanical
//! limits ([`MachineModel::limit_findings`]). The laws are in [`urdf`].

use crate::geometry::{Point3, Triangle};

mod check;
mod generate;
mod limits;
mod pose;
pub mod shape;
mod tree_map;
pub mod urdf;
mod vec;

pub use generate::generate;
pub use limits::{LimitFinding, MechanicalLimit};
pub use shape::SIDES;
pub use tree_map::{spec_of_tree, TreeKind, TreeRow, TreeSide, TreeSpec};

use check::Link;

/// No length past this (mm): a typo, never a real machine.
pub const MAX_DIM: f64 = 100_000.0;
/// No machine has more parts than this.
pub const MAX_PARTS: usize = 256;
/// The side of a slide block's square section, as a part of its span.
pub const SECTION_RATIO: f64 = 0.25;
/// The thickness of a table block, as a part of its larger side.
pub const BED_RATIO: f64 = 0.1;

/// How a part joins its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointKind {
    /// No motion: a table, a bed or a head.
    Fixed,
    /// A slide along `axis`, in mm.
    Linear,
    /// A turn about `axis` through `pivot`, in degrees.
    Rotary,
}

/// The spindle body that a head states (mm). `None` is "not stated".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpindleSpec {
    pub diameter: Option<f64>,
    pub length: Option<f64>,
}

/// The largest tool that a head's tool station states (mm).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToolStationSpec {
    pub max_tool_length: Option<f64>,
    pub max_tool_diameter: Option<f64>,
}

/// One part of the machine, with the numbers that the caller knows.
#[derive(Clone, Debug, PartialEq)]
pub struct PartSpec {
    pub id: String,
    /// The index of the parent in [`MachineSpec::parts`]; it is lower
    /// than the index of the part. `None` on a root.
    pub parent: Option<usize>,
    pub joint: JointKind,
    /// The direction in which the part moves or turns for a positive
    /// axis value. Required on a linear and a rotary part.
    pub axis: Option<[f64; 3]>,
    /// A point on the line of a rotary axis, in the frame of the parent
    /// after `offset`. Not stated: the origin.
    pub pivot: Option<[f64; 3]>,
    /// Where the part frame is in the frame of its parent (mm).
    pub offset: [f64; 3],
    /// The turn of the part frame at its `offset`, in degrees: fixed-axis
    /// X-Y-Z roll, pitch and yaw (`R = Rz(yaw) * Ry(pitch) * Rx(roll)`).
    /// Zero (the default) is no turn.
    pub rpy: [f64; 3],
    /// `(min, max)`: mm on a linear part, degrees on a rotary part.
    pub travel: Option<(f64, f64)>,
    /// `Some` on a head, with what the machine file states.
    pub spindle: Option<SpindleSpec>,
    /// `Some` on a head that states a tool station.
    pub tool_station: Option<ToolStationSpec>,
}

impl PartSpec {
    /// A part with no number stated.
    #[must_use]
    pub fn new(id: &str, parent: Option<usize>, joint: JointKind) -> Self {
        Self {
            id: id.to_owned(),
            parent,
            joint,
            axis: None,
            pivot: None,
            offset: [0.0; 3],
            rpy: [0.0; 3],
            travel: None,
            spindle: None,
            tool_station: None,
        }
    }

    fn is_head(&self) -> bool {
        self.spindle.is_some() || self.tool_station.is_some()
    }
}

/// The input of [`generate`]: the parts, each parent ahead of its children.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MachineSpec {
    pub parts: Vec<PartSpec>,
}

/// What a body stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    /// A table, bed, slide or column.
    Block,
    /// The spindle body.
    Spindle,
    /// The room of the largest tool below the spindle nose. Not steel.
    ToolEnvelope,
    /// One `<collision>` (or `<visual>`) shape of a URDF link (#3640).
    Link,
}

/// Where the shape of a body comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodySource {
    /// Made here from travel and spindle numbers: not the real steel.
    Generated,
    /// The shape that a URDF file states for a link (#3640).
    Urdf,
}

impl BodySource {
    /// The words a check adds to each finding and each pass that it
    /// judged on a body of this source.
    #[must_use]
    pub fn judged_on(self) -> &'static str {
        match self {
            Self::Generated => "judged on a generated model",
            Self::Urdf => "judged on a URDF machine model",
        }
    }
}

/// One closed body of one part, as outward triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// The index of the part in [`MachineSpec::parts`].
    pub part: usize,
    pub part_id: String,
    pub kind: BodyKind,
    pub source: BodySource,
    pub triangles: Vec<Triangle>,
}

/// The machine model: the bodies, the notes, and the checked chain that
/// [`MachineModel::pose`] moves them along.
#[derive(Clone, Debug)]
pub struct MachineModel {
    /// The bodies in part order, each in the frame of its part (on a
    /// generated model with no offset: the machine frame at axis zero).
    pub bodies: Vec<Body>,
    /// One line for each body that was not made, with the part id; on a
    /// URDF model also each `<visual>` fallback and each disagreement of
    /// a URDF `<limit>` with the machine-file travel.
    pub notes: Vec<String>,
    links: Vec<Link>,
    /// Empty on a generated model (a pose names part ids); one for each
    /// driven axis on a URDF model (a pose names axis letters).
    drives: Vec<pose::Drive>,
    limits: Vec<MechanicalLimit>,
    tool_part: Option<usize>,
    table_part: Option<usize>,
}

impl MachineModel {
    /// The id of each part, in part order (a URDF link name on a URDF model).
    pub fn part_ids(&self) -> impl Iterator<Item = &str> {
        self.links.iter().map(|l| l.id.as_str())
    }

    /// The index of the parent of part `part` (lower than `part`); `None`
    /// on a root and for an index that is not a part.
    #[must_use]
    pub fn part_parent(&self, part: usize) -> Option<usize> {
        self.links.get(part).and_then(|l| l.parent)
    }

    /// The index of the part that carries the spindle (URDF `tool_link`).
    #[must_use]
    pub fn tool_part(&self) -> Option<usize> {
        self.tool_part
    }

    /// The index of the part that carries the workpiece (URDF `table_link`).
    #[must_use]
    pub fn table_part(&self) -> Option<usize> {
        self.table_part
    }

    /// Where the origin of the frame of part `part` is in the machine
    /// frame for `values` (as [`MachineModel::pose`] takes them), with a
    /// body on that part or not.
    ///
    /// # Errors
    /// The refusal of [`MachineModel::pose`], or a part that is not in the chain.
    pub fn part_origin(&self, part: usize, values: &[(&str, f64)]) -> Result<[f64; 3], String> {
        let stated = pose::joint_values(&self.links, &self.drives, values)?;
        pose::frames(&self.links, stated)?.get(part).map(|f| f.apply([0.0; 3])).ok_or_else(|| format!("machine model: pose: part {part} is not in the chain"))
    }

    /// The bodies in the machine frame for `values`. On a generated
    /// model: one `(part id, axis value)` for each linear part (mm) and
    /// each rotary part (degrees). On a URDF model: one `(axis letter,
    /// axis value)` for each driven axis. A joint with no value, a value
    /// for a fixed or unknown part or axis, a name stated two times and a
    /// non-finite value refuse by name. No value is clamped to a limit.
    pub fn pose(&self, values: &[(&str, f64)]) -> Result<Vec<Body>, String> {
        let stated = pose::joint_values(&self.links, &self.drives, values)?;
        let frames = pose::frames(&self.links, stated)?;
        let mut out = Vec::with_capacity(self.bodies.len());
        for body in &self.bodies {
            let frame = frames
                .get(body.part)
                .ok_or_else(|| format!("machine model: pose: part {} is not in the chain", body.part_id))?;
            let at = |p: Point3| {
                let [x, y, z] = frame.apply([p.x, p.y, p.z]);
                Point3::new(x, y, z)
            };
            let triangles: Vec<Triangle> =
                body.triangles.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect();
            if triangles.iter().any(|t| !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite())) {
                return Err(format!("machine model: pose: part {}: the posed body is not finite", body.part_id));
            }
            out.push(Body { triangles, ..body.clone() });
        }
        Ok(out)
    }
}
