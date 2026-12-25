//! Height-plane helpers for `interact::height_planes` (split from `crates/ui/src/interact.rs`).

use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams};

use crate::state::State;

/// Whether the open draft's heights draw: its name is a real operation (a
/// typed name is not) and its eye is on.
pub(crate) fn operation_shown(state: &State) -> bool {
    let name = &state.op_ui.name;
    // #8304: a playback shows one setup, and the planes of another have no place in it.
    !name.is_empty() && !crate::play_setup::elsewhere(state, name)
        && !state.hidden_paths.contains(name)
        && model::find_by_name(&state.world, name).is_some_and(|e| model::operation_of(&state.world, &e).is_some())
}

/// How far a height's shape reaches past the stock: the open tool's radius
/// and 2 mm, so it always sits clear of the material. 0 with no tool.
pub(crate) fn tool_pad(state: &State) -> f64 {
    model::find_by_name(&state.world, &state.op_ui.tool)
        .and_then(|e| model::tool_of(&state.world, &e))
        .map(|t| t.diameter)
        .filter(|d| d.is_finite() && *d > 0.0)
        .map_or(0.0, |d| d * 0.5 + 2.0)
}

pub(crate) fn cut_depth(draft: &OpParams, resolve: &dyn Fn(Height) -> Option<f64>, h: Height) -> Option<f64> {
    let z = resolve(h)?;
    match draft.floor_stock() {
        Some(stock) if stock != 0.0 => {
            let cut = z + stock;
            cut.is_finite().then_some(cut)
        }
        _ => Some(z),
    }
}

/// Retract is the between-pass hop plane, every kind that stores one.
/// It draws at the effective hop - `min(retract, clearance)` of the
/// RESOLVED planes - because that is the Z the rapids actually travel
/// at, even when a legacy file parked retract above clearance. Kinds
/// whose retract is unset hop at clearance and get no extra plane: the
/// Clearance plane above already says where those rapids run.
pub(crate) fn hop_height(draft: &OpParams) -> Option<Height> {
    match draft {
        operation::OpParams::Contour { retract_z, .. } => Some(*retract_z),
        operation::OpParams::Pocket { retract_z, .. }
        // The roughing twins hop like their parent ladder (M2.4 A).
        | operation::OpParams::Adaptive2D { retract_z, .. }
        | operation::OpParams::Offset2D { retract_z, .. }
        | operation::OpParams::Pocket3D { retract_z, .. }
        | operation::OpParams::Finish3D { retract_z, .. }
        | operation::OpParams::Contour5D { retract_z, .. }
        | operation::OpParams::Parallel5D { retract_z, .. }
        | operation::OpParams::Swarf { retract_z, .. }
        | operation::OpParams::AdvancedSwarf { retract_z, .. }
        // The rotary twins store the hop the same way (M5.1 stage E).
        | operation::OpParams::RotaryContour { retract_z, .. }
        | operation::OpParams::RotaryParallel { retract_z, .. }
        // The stamped ladder keeps the pocket-family hop (M5.1 E3),
        // flow stores the finish's (M5.1 I), and the drive-curve
        // contour hops between its chain runs the same way (M5.1 J).
        | operation::OpParams::MultiAxisRough { retract_z, .. }
        | operation::OpParams::Flow5D { retract_z, .. }
        | operation::OpParams::MultiAxisContour { retract_z, .. }
        | operation::OpParams::Slot { retract_z, .. }
        | operation::OpParams::TrochoidalSlot { retract_z, .. }
        // The engrave twin hops where trace hops, the circular ladder
        // where the pocket hops, and the chamfer ride between its
        // chains the trace's way (M2.4 B) - all the store-either shape.
        | operation::OpParams::Trace { retract_z, .. }
        | operation::OpParams::VCarve { retract_z, .. }
        | operation::OpParams::Engrave { retract_z, .. }
        | operation::OpParams::Chamfer2D { retract_z, .. }
        | operation::OpParams::Circular { retract_z, .. }
        // The boring ride and the thread mill hop between holes the
        // drill's way - the same store-either shape (M2.4 C).
        | operation::OpParams::Drill { retract_z, .. }
        | operation::OpParams::Bore { retract_z, .. }
        | operation::OpParams::Thread { retract_z, .. } => *retract_z,
        // The wrap ladder stores no hop at all - its rapids ride
        // the kernel's law off the skin (M5.1 stage E2) - exactly
        // Face's answer of "hop at clearance, say nothing extra".
        // Facing is the same answer for the same reason (M5.2 A):
        // its rapids slide tangentially off the fresh face at the
        // clear radius, and the descent between rungs is a feed
        // move in air - no plane to name. The profile kinds say it
        // again (M5.2 B): their rungs slide radially in and out at
        // the window's ends, and the air between rungs is a rapid
        // at the clear radius, not a plane.
        // The blades say it a third time (M5.2 C): their rapids ride
        // the clear radius over the bar too, and Part's kerf ladder
        // lifts out and back at the same height - no hop plane. The
        // wave says it a fourth (M5.2 D): a thread's rungs pass over
        // the crest radius in the clear, never lifting to a plane.
        operation::OpParams::Face { .. }
        | operation::OpParams::RotaryOffset { .. }
        | operation::OpParams::Facing { .. }
        | operation::OpParams::ProfileRough { .. }
        | operation::OpParams::ProfileFinish { .. }
        | operation::OpParams::GrooveRough { .. }
        | operation::OpParams::GrooveFinish { .. }
        | operation::OpParams::Part { .. }
        // The contour rides name their rapids plane off the ride's
        // own reach too - no authored hop to draw (M5.2 E).
        | operation::OpParams::Threading { .. }
        // The gauge rapids plane names itself off the bar's radius
        // the same way - no authored hop to draw (M5.2 E2).
        | operation::OpParams::Chamfering { .. }
        | operation::OpParams::TaperTurning { .. }
        | operation::OpParams::MultiPassTurning { .. }
        // The boring bar hops to the axis, not to a plane - the
        // rapids in and out are the lead-off and lead-back, and the
        // travel home rides the clearance height (M5.2 F).
        | operation::OpParams::FormTurning { .. }
        | operation::OpParams::BoringTurning { .. }
        // The deburr ride says it too: every run starts and ends at
        // the clearance plane by the kernel's own word - no hop
        // height exists to author or draw (M2.5 E B).
        | operation::OpParams::Deburr { .. } | operation::OpParams::MultiAxisDeburr { .. }
        // The flow band's links ride the RETRACT RADIUS about the
        // stated axis (#2826) - a radius is no world-Z plane to draw:
        // `radial_view` draws it as a cylinder (#8007).
        | operation::OpParams::RotaryFlow { .. }
        // #6462: the guided passes' links ride the same radius.
        | operation::OpParams::RotaryGuided { .. }
        // The probe travels at its clearance plane only (#108), and
        // so does the torch between contours (#670).
        | operation::OpParams::Probe { .. }
        | operation::OpParams::PlasmaProfile(_)
        // #4587: the center punch travels at its clearance plane only.
        | operation::OpParams::CenterPunch(_)
        // The jet travels at its clearance plane only too (#1883).
        | operation::OpParams::WaterjetProfile(_) | operation::OpParams::LaserProfile(_)
        // The wire never lifts out of the work (#532): no hop plane.
        | operation::OpParams::WireContour(_) => None,
        // The electrode retracts to its approach plane only (#541).
        | operation::OpParams::SinkerBurn(_)
        | operation::OpParams::SinkerSideBurn(_) => None,
        // #1444: the undercut's feed-down plane at its entry station.
        operation::OpParams::SlotUndercut(p) => p.retract_z,
    }
}
