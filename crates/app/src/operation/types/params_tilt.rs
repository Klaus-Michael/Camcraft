//! The 3+2 index accessor of `OpParams` (M5.1 stage B): which kinds
//! carry a tilt. Split out of `params.rs` (#7472, the 400-line law).
//!
//! Provenance: our own design notes (M5.1 stage B, #7472); no vendor
//! material consulted.

use super::{OpParams, Tilt};

impl OpParams {
    /// The 3+2 index, if this kind carries one (M5.1 stage B): the
    /// five planar kinds do, the rest answer None - an exhaustive
    /// match, so giving tilt to another kind means answering here
    /// with the compiler witnessing it.
    #[must_use]
    pub fn tilt(&self) -> Option<Tilt> {
        match self {
            OpParams::Face { tilt, .. }
            | OpParams::Contour { tilt, .. }
            | OpParams::Pocket { tilt, .. }
            | OpParams::Adaptive2D { tilt, .. }
            | OpParams::Offset2D { tilt, .. }
            | OpParams::VCarve { tilt, .. }
            // The M2.4 B trio are planar rides like the five above -
            // the index reads their plane the same way.
            | OpParams::Engrave { tilt, .. }
            | OpParams::Chamfer2D { tilt, .. }
            | OpParams::Circular { tilt, .. }
            | OpParams::Slot { tilt, .. }
            | OpParams::Trace { tilt, .. } => *tilt,
            // The probe touches along the machine's axes (#108); the
            // torch stands vertical over a flat plate (#670); the
            // trochoid carries no index (#220 slice 1).
            OpParams::Probe { .. } | OpParams::PlasmaProfile(_) | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_) | OpParams::CenterPunch(_) | OpParams::TrochoidalSlot { .. } => None,
            // The wire stands vertical (#532): a taper is a pose per
            // move (#290 D2, #536), never a 3+2 index.
            OpParams::WireContour(_) => None,
            // The electrode burns straight down Z (#541, #545).
            OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) => None,
            // The undercut's Z law is upright (#1444): no 3+2 index.
            OpParams::SlotUndercut(_) => None,
            // The 5-axis kinds (M5.1 C) are the third answer, not the
            // second: the PART stands still and the TOOL AXIS moves -
            // a 3+2 index inside them would command the machine to
            // hold a pose the stamp is already writing per move.
            OpParams::Drill { .. }
            | OpParams::Pocket3D { .. }
            | OpParams::Finish3D { .. }
            // The deburr ride poses the cone by the EDGE's own lean,
            // not by a machine index: the axis stands vertical over
            // the edge point and the generatrix does the breaking -
            // a 3+2 index would fight the one fact the ride is (M2.5 E B).
            | OpParams::Deburr { .. } | OpParams::MultiAxisDeburr { .. }
            | OpParams::Contour5D { .. }
            | OpParams::Parallel5D { .. }
            | OpParams::Swarf { .. }
            | OpParams::AdvancedSwarf { .. }
            // Rotary is the same answer for the same reason (M5.1 E):
            // the axis fit frames the path, and the pose law answers
            // per move - an index would fight both.
            | OpParams::RotaryContour { .. }
            | OpParams::RotaryParallel { .. }
            | OpParams::RotaryOffset { .. }
            // The stamped ladder is that answer too: the poses ARE
            // the orientation, written per move (M5.1 stage E3).
            | OpParams::MultiAxisRough { .. }
            // Flow is the stage-C answer spoken on curved lines, and
            // the drive-curve contour poses the same way - the axis
            // law reads the vertex's own fan of planes per move.
            | OpParams::Flow5D { .. }
            | OpParams::MultiAxisContour { .. }
            // Turning is the rotary answer spoken on a lathe: the WORK
            // spins and the fitted axis frames the path - an index
            // would command a pose the kinematics already own.
            | OpParams::Facing { .. }
            | OpParams::ProfileRough { .. }
            | OpParams::ProfileFinish { .. }
            // The blade kinds are the same kinematic: the work spins,
            // the band sinks radially (M5.2 C).
            | OpParams::GrooveRough { .. }
            | OpParams::GrooveFinish { .. }
            // Threading is the same kinematic spoken on a helix: the
            // spindle itself is the C axis the pass walks (M5.2 D).
            | OpParams::Part { .. }
            | OpParams::Threading { .. }
            // The contour rides are that kinematic across a face:
            // the work spins, the nose chases the modeled skin
            // (M5.2 E).
            | OpParams::Chamfering { .. }
            | OpParams::TaperTurning { .. }
            // The crown gauge is that kinematic sunk straight in:
            // the work spins, the band holds one station still
            // (M5.2 E2).
            | OpParams::MultiPassTurning { .. }
            | OpParams::FormTurning { .. }
            // The boring bar is that kinematic inside a hole: the
            // work spins, the nose walks the wall (M5.2 F).
            | OpParams::BoringTurning { .. }
            // Standalone boring and thread milling ride the hole list
            // in plain world XY - the drilling family's own answer
            // (M2.4 C): a tilted plane has no round hole to find.
            | OpParams::Bore { .. }
            | OpParams::Thread { .. }
            // Rotary Flow is the stated-axis answer the same way
            // (#2826): the kernel poses radially about the stated
            // line, per move - an index would fight the pose law.
            | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. } => None,
        }
    }
}
