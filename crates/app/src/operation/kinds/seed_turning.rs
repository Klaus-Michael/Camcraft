//! The turning kinds' retype seeds - Facing, the profile and groove
//! pairs, Part, Threading, Chamfer, Taper, Multi-pass, Form and Bore
//! (moved out of `kinds.rs` by the 400-line law; a pure move).
//!
//! Provenance: our own domain model; the kind families and the shared-field
//! carry-over rule are specced from public documentation of commercial CAM
//! workflows. No vendor source was consulted.

use super::super::types::{Height, HeightReference, OpParams};
use super::Carried;

/// The M5.2 stage A seed: the facing ladder's numbers, read the
/// wrap's way - `stepdown` is the AXIAL infeed one station takes off
/// the end. The carried window is the station range: whatever way
/// the machine stands the bar, the face to cut lies between top and
/// bottom heights.
pub(super) fn seed_facing(c: &Carried) -> OpParams {
    OpParams::Facing {
        tolerance: 0.05,
        clearance_z: c.clearance,
        // #1409: the heights are NOT folded either. Face has no floor,
        // so the fold hands every seed the mill's Bottom of Model
        // (#214) - and for a Facing that "bottom" is the finished
        // facing plane: the ladder would climb from the part's floor
        // and cut the whole part away. A facing removes the allowance
        // the stock holds above the part, so it runs from the stock's
        // top down to the part's top; a part already at length has
        // nothing between the two, and the generator says so.
        top_z: Height::of(HeightReference::TopOfStock, 0.0),
        bottom_z: Height::of(HeightReference::TopOfModel, 0.0),
        // The other number NOT folded: an infeed is bounded by twice
        // the nose's reach (the kernel's law), and the mill default
        // the fold carries would refuse against the house insert's
        // 0.8 mm nose the moment a user created the op. 0.5 is the
        // handbook rough-facing infeed, and it stands under 2r of
        // every TN row in the catalog.
        stepdown: super::FACING_STEPDOWN,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The M5.2 stage B rough seed: the facing ladder's shape spoken
/// radially - the same stepdown 0.5 (under twice the house insert's
/// nose, the same law read as a shell width), plus the leave the
/// finish takes off. 0.25 is the handbook finish allowance: a whole
/// nose's worth of chord sag at tolerance 0.05 leaves far less, so
/// the ride's own budget, not this number, shapes the finish.
pub(super) fn seed_profile_rough(c: &Carried) -> OpParams {
    OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The M5.2 stage B finish seed: the window and the feeds - there is
/// no infeed to answer for. The carried stepdown is deliberately
/// dropped: one ride IS the pattern.
pub(super) fn seed_profile_finish(c: &Carried) -> OpParams {
    OpParams::ProfileFinish {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The M5.2 stage C rough seed: the profile rough's shape on a
/// blade. The stepdown is the same 0.5 - under twice the blade's
/// tip reaches nothing here (the band has no nose to chord), but it
/// is the handbook grooving infeed, and it stays far under any
/// real bar's column. The leave is the same 0.25: a full skin the
/// finish plunge takes off.
pub(super) fn seed_groove_rough(c: &Carried) -> OpParams {
    OpParams::GrooveRough {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The stage C finish seed: the window and the feeds - one plunge
/// per center is the whole pattern, so there is no infeed to
/// answer for (and no leave: the floor IS the model).
pub(super) fn seed_groove_finish(c: &Carried) -> OpParams {
    OpParams::GrooveFinish {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The parting seed: the bar's top and the parting plane carried
/// as the window pair, the rung ladder's 0.5 infeed, the feeds.
/// The plane defaults to the document's bottom - where a part gets
/// cut off from the bar it was turned on.
pub(super) fn seed_part(c: &Carried) -> OpParams {
    OpParams::Part {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        stepdown: 0.5,
        feed: c.feed,
        plunge_feed: c.plunge,
        // The feeder signals are off by default: a seeded parting
        // operation says nothing the controller wasn't told to
        // expect (M5.2 G.2).
        bar_load: false,
        bar_advance: 0.0,
        bar_unload: false,
        bar_transfer: false,
        inspect_tol: 0.0,
        // #3469: the #3452 kerf - the cut-off piece is the part.
        kerf: crate::turning::PartKerf::default(),
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The threading seed: the window and feeds carried, and the
/// commonest thread in the shop as the modeled numbers - a 2 mm
/// pitch, its ISO 0.541 x P depth, and a quarter-pitch-of-depth
/// infeed ladder (three or four rungs to the root). The V itself
/// comes from the tool, never authored here (M5.2 D).
pub(super) fn seed_threading(c: &Carried) -> OpParams {
    OpParams::Threading {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        pitch: 2.0,
        depth: 1.08,
        infeed: 0.4,
        feed: c.feed,
        plunge_feed: c.plunge,
        infeed_plan: crate::turning::ThreadInfeed::default(),
        hand: crate::cl::ThreadHand::Right,
        thread_spec: None,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The chamfer seed: the window and feeds carried, and the common
/// angle - 45 degrees is what a chamfer is unless the drawing says
/// otherwise (M5.2 E). The face it promises must BE in the model
/// within the tolerance; the door, not this number, owns that
/// question, so a wrong model refuses by name rather than cutting
/// a cone the drawing never had.
pub(super) fn seed_chamfer(c: &Carried) -> OpParams {
    OpParams::Chamfering {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        angle_deg: 45.0,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The taper seed: the shop's mild cone - a metric-stationary
/// 20-to-16 across whatever window is carried, which is the
/// handbooks' commonest taper and the drawing's answer to a
/// collar. Diameters are the authored promise; the model keeps it
/// or the ride is refused (M5.2 E).
pub(super) fn seed_taper(c: &Carried) -> OpParams {
    OpParams::TaperTurning {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        bottom_dia: 20.0,
        top_dia: 16.0,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The multi-pass seed: the rough rung numbers carried whole from
/// stage B (the same 0.5 under twice the house insert's nose, the
/// same 0.25 handbook leave) and the handbook's answer for a
/// finishing sequence - three spring rides, each taking half of
/// what the last one sprang (M5.2 E).
pub(super) fn seed_multi_pass(c: &Carried) -> OpParams {
    OpParams::MultiPassTurning {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        stepdown: 0.5,
        stock_to_leave: 0.25,
        passes: 3,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The form seed: the window carried whole and the feeds the shop
/// runs a sink on - there is no depth to author, because the model
/// states it, and no crown to name here, because the gauge is
/// TOOL steel (M5.2 E2).
pub(super) fn seed_form(c: &Carried) -> OpParams {
    OpParams::FormTurning {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The boring seed: the window and feeds carried, the house
/// finishing tolerance, and nothing else - the wall the nose rides
/// is the hole the model already has, and the size it holds is
/// TOOL steel, the ground nose the bar carries (M5.2 F).
pub(super) fn seed_bore(c: &Carried) -> OpParams {
    OpParams::BoringTurning {
        tolerance: 0.05,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        feed: c.feed,
        plunge_feed: c.plunge,
        picks: crate::path_picks::PathPicks::default(),
    }
}
