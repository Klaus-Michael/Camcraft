//! Drilling: hole recognition from the model's facets, and the cycle
//! generator that turns a hole list into a toolpath carrying both the
//! fully expanded move chain and a [`Cycle`] record per hole.
//!
//! Provenance: cycle semantics (drill, chip-break peck, deep-hole with
//! full retract and dwell, rigid tap, bore and back-bore, spot dimple)
//! follow the public RS-274 / ISO 6983 canned-cycle vocabulary; what a
//! hole IS - a closed cylindrical wall in the facet mesh - is general
//! machining knowledge applied to our own mesh model. No vendor data,
//! no post processors, no HSMWorks material consulted.
//!
//! Law of two truths: `moves` is the physical truth (verify, display,
//! simulation, the .cl dump all read it); `cycles` is the post's truth
//! (one canned block per hole, not a re-derivation from the chain).
//! They are produced together, from the same lattice-snapped numbers,
//! so they agree - and [`tests::agreement_moves_and_cycles_describe_the_same_holes`]
//! pins that: per cycle, starting at `first_move`, the moves that stay
//! on the hole's XY are its group, its first is a cut (positioning
//! rapids precede the group), and the group's deepest point is
//! `bottom_z`.
//!
//! Z-axis holes are the mill's whole story (2.5-D); M5.2 F2 added
//! the lathe's other half: recognition tries the wall's AXIS as a
//! finding (`recognize_cross` reads the same mesh for radial walls)
//! and `cross_drill` plunges them as pose-tagged chains from the
//! turret's X or Y station. The Z code is untouched by the
//! generalization - the candidate passes are independent readings
//! of one weld law. M13.5 A added the lathe's own Z hole: `axial`
//! wraps the same Z kernel in the doors and the meridian verdict an
//! on-axis drill from the turret answers to.

mod axial;
// #985: the bosses an external thread is milled on.
mod boss;
// #6780: the bottom-face mouth note, split from `hole.rs`.
mod bottom_note;
mod cylinder;
mod counterbore;
mod cross;
// #4798: the radial traverse law, split from `cross.rs`.
mod cross_travel;
mod cycle;
// #4095: the Deep cycle's optional deep-hole pecking chain.
mod deep_peck;
mod fine_bore;
// #7032: a local bore exit is an unresolved floor, not a confirmed one.
mod floor;
// #6131: hole classification and grouping by diameter and hole type.
mod group;
mod hole;
mod spot_to;
mod chain;
mod merge;
mod mouth;
// #3328: the hole order under the start and exit picks.
mod order;
mod pilot;
// #5613: advisory note when the R plane sits on a hole top.
mod r_plane_note;
mod recognize;
// #5776: a sharp chamfer mill spots.
mod spot_cone;
// #7189: the note that a spot cycle stopped above the hole's floor.
mod spot_note;
// #6853: a stored Z hole with part solid over its mouth is refused.
mod stored_solid;
// #3482: the chain of a rigid tap that breaks the chip.
mod tap_peck;
// #7012: a hole wall whose fit missed is named, never dropped silently.
mod unfitted;

#[cfg(test)]
#[allow(unused_imports)]
use {cross::*, cycle::*, hole::*, recognize::*};
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_recognize;
#[cfg(test)]
mod tests_unfitted;
#[cfg(test)]
mod tests_bottom_bore;
#[cfg(test)]
mod tests_bottom_bore_tilt;
#[cfg(test)]
mod tests_cross;
#[cfg(test)]
mod tests_backbore;
#[cfg(test)]
mod tests_fine_bore;
#[cfg(test)]
mod tests_spot_to;
#[cfg(test)]
mod tests_ream;
#[cfg(test)]
mod tests_tap_peck;
#[cfg(test)]
mod tests_auto_depth;
#[cfg(test)]
mod tests_guards;
#[cfg(test)]
mod tests_group;
#[cfg(test)]
mod tests_bore_door;
#[cfg(test)]
mod tests_spot_cone;
#[cfg(test)]
mod tests_kind_cycle;
#[cfg(test)]
mod tests_deep_peck;

pub use axial::{axial_doors, axial_warnings, AXIAL_TOL};
pub use boss::recognize_bosses;
pub use bottom_note::bottom_opening_note;
pub use counterbore::{recognize_counterbores, Counterbore};
pub use cross::{cross_drill, cross_drill_with_mesh_entry, CrossParams};
pub use cycle::{drill, drill_in};
pub use fine_bore::FINE_BORE_MAX_SHIFT_UM;
pub use floor::{floor_state, FloorState};
pub use group::{classify_hole, group_holes, HoleGroup, HoleType, DIAMETER_GROUP_TOL, TAP_MATCH_TOL};
pub use hole::{
    auto_kind, drill_point_length, through_tip_run, BreakThroughFrom, CrossHole, CycleChoice,
    CycleParams, Hole, AUTO_TOL, CHIP_BREAK, DEFAULT_R_CLEARANCE, SPOT_DEPTH, THROUGH_CLEAR,
};
pub use order::{hole_order, hole_under, in_order, HOLE_PICK_TOL};
pub use r_plane_note::{r_plane_on_top_note, R_PLANE_ON_HOLE_TOP_NOTE, R_PLANE_ON_TOP_TOL};
pub use spot_note::{spot_depth_note, SPOT_DEPTH_NOTE};
pub use recognize::{analyze, recognize, recognize_cross};
pub use spot_cone::spots;
pub use stored_solid::{stored_holes_in_air, stored_probe_points, PROBE_CLEAR};
pub use unfitted::{analyze_noted, Unfitted};

#[cfg(test)]
mod tests_cavity;
#[cfg(test)]
mod tests_counterbore;
#[cfg(test)]
mod tests_floor;
#[cfg(test)]
mod tests_opposite;
#[cfg(test)]
mod tests_punched_bar;
#[cfg(test)]
mod tests_tilted;
#[cfg(test)]
mod tests_user_values;
