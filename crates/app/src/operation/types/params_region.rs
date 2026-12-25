//! The cutting region's height of `OpParams`. Split out of `params.rs`
//! (#7471, the 400-line law); a pure move.
//!
//! Provenance: our own operation model; no vendor material consulted.

use super::{Height, OpParams};

impl OpParams {
    /// The cutting region's height expression: the section/stadium plane
    /// for the depth-bounded kinds, the skim (or first-stage) plane for
    /// Face. Resolve it for a Z; the viewport draws the region loops
    /// there.
    #[must_use]
    pub fn region_height(&self) -> Height {
        match self {
            // The probe's region plane is its safe plane (#108): it
            // cuts no section.
            OpParams::Probe { clearance_z, .. } => *clearance_z,
            // The plasma contours are drawn on the plate's top (#670).
            OpParams::PlasmaProfile(p) => p.top_z,
            OpParams::WaterjetProfile(p) => p.top_z,
            OpParams::LaserProfile(p) => p.top_z,
            OpParams::CenterPunch(p) => p.top_z,
            // The wire's profile is drawn on the workpiece's top (#532).
            OpParams::WireContour(p) => p.top_z,
            // The electrode enters at the work top (#541).
            OpParams::SinkerBurn(p) | OpParams::SinkerSideBurn(super::super::sinker::SinkerSideBurnOp { burn: p, .. }) => p.top_z,
            OpParams::SlotUndercut(p) => p.top_z,
            OpParams::Face { top_z, cut_z, .. } => top_z.unwrap_or(*cut_z),
            OpParams::Contour { top_z, .. }
            | OpParams::Pocket { top_z, .. }
            | OpParams::Adaptive2D { top_z, .. }
            | OpParams::Offset2D { top_z, .. }
            | OpParams::VCarve { top_z, .. }
            | OpParams::Engrave { top_z, .. }
            | OpParams::Chamfer2D { top_z, .. }
            | OpParams::Circular { top_z, .. }
            | OpParams::Slot { top_z, .. }
            | OpParams::TrochoidalSlot { top_z, .. }
            | OpParams::Trace { top_z, .. }
            | OpParams::Drill { top_z, .. }
            | OpParams::Pocket3D { top_z, .. }
            | OpParams::Finish3D { top_z, .. }
            // The window's top: the highest TIP the ride may stand at.
            | OpParams::Deburr { top_z, .. } | OpParams::MultiAxisDeburr { top_z, .. }
            | OpParams::Contour5D { top_z, .. }
            | OpParams::Parallel5D { top_z, .. }
            | OpParams::Swarf { top_z, .. }
            | OpParams::AdvancedSwarf { top_z, .. }
            | OpParams::RotaryContour { top_z, .. }
            | OpParams::RotaryParallel { top_z, .. }
            | OpParams::RotaryOffset { top_z, .. }
            | OpParams::MultiAxisRough { top_z, .. }
            | OpParams::Flow5D { top_z, .. }
            | OpParams::MultiAxisContour { top_z, .. }
            | OpParams::Facing { top_z, .. }
            // The profile window: the heights bound the length of bar
            // the rungs and the ride walk (M5.2 B).
            | OpParams::ProfileRough { top_z, .. }
            | OpParams::ProfileFinish { top_z, .. }
            // The band window's high end; for parting it is the
            // bar's own top the blade rises from (M5.2 C).
            | OpParams::GrooveRough { top_z, .. }
            | OpParams::GrooveFinish { top_z, .. }
            // The window of turns: the lattice stands between these
            // two heights and nowhere outside them (M5.2 D).
            | OpParams::Part { top_z, .. }
            // The contour window bounds the face the ride walks -
            // the same promise in a narrower band (M5.2 E).
            | OpParams::Threading { top_z, .. }
            | OpParams::Chamfering { top_z, .. }
            | OpParams::TaperTurning { top_z, .. }
            // The form window's high station: the topmost valley's
            // crown stands at or below it (M5.2 E2).
            | OpParams::MultiPassTurning { top_z, .. }
            | OpParams::FormTurning { top_z, .. }
            // The bore window's high station: the wall the ride
            // ends at stands at or below it (M5.2 F).
            | OpParams::BoringTurning { top_z, .. }
            // The holes' entry plane: the region the ride dips under
            // begins where the model's mouths stand (M2.4 C).
            | OpParams::Bore { top_z, .. }
            | OpParams::Thread { top_z, .. } => *top_z,
            // The flow band's picks are its extent (#2826): no
            // section plane exists, so the shadow draws at the
            // clearance radius's plane - the probe's own answer.
            OpParams::RotaryFlow { clearance_z, .. } | OpParams::RotaryGuided { clearance_z, .. } => *clearance_z,
        }
    }
}
