//! The rapids plane of every `OpParams` kind, moved verbatim out of
//! `params.rs` (the 400-line law).
//!
//! Provenance: our own domain model; no vendor material consulted.

use super::super::height::Height;
use super::OpParams;

impl OpParams {
    /// The rapids plane, as expressed (every kind has one).
    #[must_use]
    pub fn clearance(&self) -> Height {
        match self {
            OpParams::PlasmaProfile(p) => p.clearance_z,
            OpParams::WaterjetProfile(p) => p.clearance_z,
            OpParams::LaserProfile(p) => p.clearance_z,
            OpParams::CenterPunch(p) => p.clearance_z,
            // A wire has no rapids plane (#532): it never lifts out of
            // the work; its travel plane is the workpiece's top.
            OpParams::WireContour(p) => p.top_z,
            OpParams::SinkerBurn(p) | OpParams::SinkerSideBurn(super::super::sinker::SinkerSideBurnOp { burn: p, .. }) => p.clearance_z,
            OpParams::SlotUndercut(p) => p.clearance_z,
            OpParams::Face { clearance_z, .. }
            | OpParams::Contour { clearance_z, .. }
            | OpParams::Pocket { clearance_z, .. }
            | OpParams::Adaptive2D { clearance_z, .. }
            | OpParams::Offset2D { clearance_z, .. }
            | OpParams::VCarve { clearance_z, .. }
            | OpParams::Engrave { clearance_z, .. }
            | OpParams::Chamfer2D { clearance_z, .. }
            | OpParams::Circular { clearance_z, .. }
            | OpParams::Slot { clearance_z, .. }
            | OpParams::TrochoidalSlot { clearance_z, .. }
            | OpParams::Trace { clearance_z, .. }
            | OpParams::Drill { clearance_z, .. }
            | OpParams::Pocket3D { clearance_z, .. }
            | OpParams::Finish3D { clearance_z, .. }
            | OpParams::Deburr { clearance_z, .. } | OpParams::MultiAxisDeburr { clearance_z, .. }
            | OpParams::Contour5D { clearance_z, .. }
            | OpParams::Parallel5D { clearance_z, .. }
            | OpParams::Swarf { clearance_z, .. }
            | OpParams::AdvancedSwarf { clearance_z, .. }
            | OpParams::RotaryContour { clearance_z, .. }
            | OpParams::RotaryParallel { clearance_z, .. }
            | OpParams::RotaryOffset { clearance_z, .. }
            | OpParams::MultiAxisRough { clearance_z, .. }
            | OpParams::Flow5D { clearance_z, .. }
            | OpParams::MultiAxisContour { clearance_z, .. }
            | OpParams::Facing { clearance_z, .. }
            | OpParams::ProfileRough { clearance_z, .. }
            | OpParams::ProfileFinish { clearance_z, .. }
            | OpParams::GrooveRough { clearance_z, .. }
            | OpParams::GrooveFinish { clearance_z, .. }
            | OpParams::Part { clearance_z, .. }
            | OpParams::Threading { clearance_z, .. }
            | OpParams::Chamfering { clearance_z, .. }
            | OpParams::TaperTurning { clearance_z, .. }
            | OpParams::MultiPassTurning { clearance_z, .. }
            | OpParams::FormTurning { clearance_z, .. }
            | OpParams::BoringTurning { clearance_z, .. }
            | OpParams::Bore { clearance_z, .. }
            | OpParams::Thread { clearance_z, .. }
            | OpParams::Probe { clearance_z, .. }
            // The radial reading's own number (#2826, #2774): the
            // clearance cylinder's radius about the stated axis.
            | OpParams::RotaryFlow { clearance_z, .. }
            | OpParams::RotaryGuided { clearance_z, .. } => *clearance_z,
        }
    }
}
