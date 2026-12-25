//! Machining operations: what to cut, from where, and the generation
//! orchestration that turns an operation into a verified toolpath.
//!
//! Provenance: our own domain model - operation types, source geometry and
//! staleness tracking are specced from public documentation of commercial
//! CAM workflows; the algorithms invoked here live in `machining2d` and
//! `verify` with their own provenance. No vendor source was consulted.
//!
//! The operation is data (`SrcRef`, `OpParams`, `GenStamp`); the behavior
//! is the two free functions at the bottom:
//!
//! - [`generate`] resolves tool and source geometry in the current world,
//!   builds the cutting region, runs the matching `machining2d` generator
//!   with the tool's diameter injected, and verifies the result. Pure read:
//!   it never touches the world, so commands can run it at construction
//!   and replay its stored output byte-identically through undo/redo.
//! - [`current_stamp`] digests everything the cached path depends on.
//!   Staleness is derived from a stamp mismatch (AGENTS.md: no stored
//!   `Stale` flag), so an edit anywhere the digest reads - tool geometry,
//!   stock size and placement, model move, parameters - turns the cache
//!   grey without any command writing a status.
//!
//! Region rule per operation, at the level the paths live in:
//! - Face: the XY silhouette of the source (`slice::project`), cut plane
//!   from `cut_z`.
//! - Contour / Pocket / Trace: the source's cross-section at `top_z`
//!   (`slice::slice`, half-open; a grazing slice is retried one micron in).
//! - Slot: the closed-form stadium between the two endpoints.
//! - Drill: the XY silhouette again, plus one rim loop per hole whose rim
//!   the projection did not already carry - the rim is what makes the
//!   gouge law's tangency test mean something at a plunge.
//!
//! Meshes are sliced because STEP import is tessellate-only (no curve data
//! survives), which is also what makes STL, OBJ and STEP sources take the
//! identical path.
//!
//! A `SrcRef::Selection` builds its region from the picked features
//! instead: faces contribute their boundary loops projected to XY, closed
//! edge chains their ring projected to XY, coincident rims dedupe. Face
//! ops demand a near-horizontal face, Pocket demands a closed boundary,
//! and an open run is either a Contour centerline pass along its points
//! or, for a facing op, a limit extended out to the stock (M1.5.1) -
//! never a silent drop. Preview and generation read the same walk, so
//! the two cannot disagree about where that pass or that boundary runs.

use std::{collections::HashMap, hash::Hasher};

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::drilling::{self, CycleChoice, Hole};
use crate::finishing3d::{self, DeburrParams, Finish3DParams};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::feature::{self, LoopKind};
use crate::geometry::slice::{self, SliceError};
use crate::geometry::{Point3, transform_point};
use crate::machining2d::{self, ChamferParams, CircularParams, ContourParams, FaceParams, GenError, Lead, PocketParams, PocketStrategy, Side, SlotParams, TraceParams};
use crate::machining3d::{self, Entry3D, Pocket3DParams};
use crate::model;
use crate::schema::Operation;
use crate::verify::{self, VerifyContext, Warning};

pub mod selection_side;
mod floor_stock;
pub(crate) use floor_stock::floor_stock_depth_refusal;
mod heights;
pub use heights::*;
mod radial_heights;
pub use radial_heights::{RadialContext, ResolvedRadial, ball_center_fields, radial_context, radial_context_about, radial_context_about_scoped, radial_fields, radial_gate, resolve_one, resolve_radial};
mod heights_sel;
pub use heights_sel::*;
mod kinds;
pub use kinds::*;
mod pick_adaptive; mod pick_tabs; // #7882
mod pick_kinds;
pub use pick_kinds::*;
mod seed;
pub use seed::{free_name, free_name_avoiding, seed_condition, seed_face_plane, seed_for_tool, seed_params, seed_source};
// #6888: the seed behind every Auto row, one home for the pages and MCP.
mod auto_seed;
mod auto_seed_field;
pub use auto_seed::{AutoSeedError, Seed, SeedInputs, auto_seed};
pub use auto_seed_field::AutoField;
pub mod tool_law;
pub mod tool_gate;
mod indexable_gate;
mod params;
mod hole_digest;
mod hole_openings;
mod hole_dips;
pub mod slot_floor;
// #1531: which 3D Finish patterns a flat end mill or bull-nose cuts.
pub mod finish3d_tool;
mod finish3d_shaped;
mod finish3d_boundary;
mod trochoid_op;
pub use trochoid_op::TROCHOIDAL_SLOT_NO_PASS_ORDER;
mod failure;
pub use failure::{GenFailure, failure_of, lost_of, skipped_of};
mod stamp;
mod stamp_modules;
use stamp_modules::*;
mod stamp_air_stock;
mod finish_links;
mod waterline_reach;
mod stamp_deburr;
mod stamp_tool;
mod stamp_deburr_holder;
pub use stamp::*;
mod stamp_stock;
pub use stamp_stock::reads_setup_stock;
pub(crate) use stamp_stock::write_setup_stock;
mod material;
// #3544: Detect holes on a stock source names the stock and the models.
mod detect_source;
// #2496: a drill makes its own size; a wider hole is named.
mod drill_size;
// #6098: one picked hole in or out of a Drill, Bore or Thread list.
mod hole_pick;
mod hole_pick_order;
pub use hole_pick::{HolePick, HolePickAction, PickedHole, hole_pick_frame_problem, on_hole_wall, pick_hole};
mod sheet_tab_pick;
pub use sheet_tab_pick::{PickedTab, SheetTabView, TabPickAction, pick_sheet_tab, sheet_tabs_of};
// #6131: group detected holes by diameter and type; plan one op per group.
mod hole_groups;
pub use hole_groups::*;
// #3525: a cut deeper than the flute length is named first.
mod flute_law;
// #3448: a mill names the radial holes it cannot reach.
mod cross_reach;
// #2598: a Drill or Thread op's feed against its tool's stated feed.
pub mod feed_rating;
pub use material::*;
mod material_region;
pub(crate) use material_region::selection_drives_region;
mod circle_fit;
// #1504: the plain Slot's room read off two picked edges or a face.
mod slot_pick;
// #1868: the same room read off DXF sketch chains.
mod slot_sketch;
mod slot_sketch_path;
pub use slot_pick::{seed_slot_for_tool, slot_bound_of, slot_fit_of, slot_from_picks, slot_width_is_stated};
pub use circle_fit::{CIRCLE_FIT_TOL, circle_of_region, circular_fit_of};
mod material_source;
// #7188: the cone cap of a Z drill at its own holes, not the part top.
mod rim_top;
mod chamfer_note;
// #3555: Detect holes, split out of `material` (400-line law).
mod material_holes;
// #1071: the thread mill's major-circle rims and solid-law bores.
mod thread_rims;
mod footprint;
pub use footprint::machined_footprint;
mod probe;
// #108: the Probe operation's generation and protected-move law.
pub mod probe_op;
// #7729: the measurement results a probe operation carries after its
// controller log was imported. The component lives here, not in
// `schema.rs`: that file is past the 400-line law, and `failure` is the
// precedent for a component whose reader sits beside its computation.
pub mod probe_results;
pub use probe_results::{join_probe_results, ProbeEntry, ProbeResults, probe_results_of};
// #670: the Plasma Profile's seed and generation glue.
pub mod plasma_op;
// #1883: the Waterjet Profile's seed and generation glue.
pub mod waterjet_op;
// #3047: the Waterjet Profile's cut data from the nozzle's recipe.
pub mod waterjet_recipe;
// #4081: the laser profile's seed and generation glue.
pub mod laser_op;
// #5858: the waterjet and laser profiles' prepared geometry.
pub mod sheet_profile;
// #4081: the laser profile's contours from a whole placed DXF profile.
mod laser_sketch;
// #4587: the center punch's seed and generation glue.
pub mod punch_op;
// #894: the thread-milling operation's door, kernel plan and its two verdict readings.
pub mod thread_op;
mod thread_entry;
mod tap_entry;
mod bore_ahead;
mod thread_r_plane;
// #985: external threads - the boss door, the crest region, the neighbour law.
mod thread_boss;
pub mod wire_op;
// #4134: the Wire Contour's control / wear offset spans.
pub mod wire_comp;
mod agie_profile;
mod agie_die;
mod planner_switch;
pub use planner_switch::{PHASE1_KINDS, check_engine, planner_engine};
// #7382: the Settings choice of the planner, read at each collect.
pub mod planner_choice;
// #7534: the read-only stage trace of the operation graph pane.
pub mod stage_trace;
// #7534: the ports (label: value rows) of each node of that graph.
pub mod stage_ports;
// #7534: the rows of that graph that edit the operation (via the panel's command).
pub mod stage_edit;
mod stage_values;
pub(crate) use agie_profile::{AgieSketch, agie_job, agie_quality, agie_sketch_job};
mod wire_ruled;
pub(crate) mod wire_sketch;
pub(crate) mod wire_sketch_arcs;
mod agie_inspection;
mod agie_opening;
pub(crate) use agie_inspection::prepare_inspection;
pub use agie_inspection::{AgieInspectionReceipt, export_agie_inspection, has_agie_inspection_source};
// #534: the wire laws' inputs, read live at the post.
pub mod wire_verify;
// #541: the sinker EDM burn to depth.
pub mod sinker_op;
// #543: the sinker's rough and finish passes.
pub mod sinker_pass;
// #547: picked cavity faces read as a sinker electrode.
pub mod sinker_faces;
// #546: the sinker burn's electrode wear compensation.
pub mod sinker_wear_op;
// #545: the Sinker Side Burn's seed, laws and generation.
pub mod sinker_side_op;
// #1444: the Slot Undercut's seed and generation glue.
pub mod slot_undercut_op;
/// #1443: the V-Carve operation's seed and tool doors.
pub mod vcarve_op;
/// #1894: the Multi-Axis Deburr operation's seed, tool doors and kernel numbers.
pub mod multiaxis_deburr_op;
// #171: the Probe op seeded from one picked face, edge, vertex or round wall.
mod probe_pick;
mod probe_pick_round;
pub use probe_pick::{PROBE_AXIS_TOL_DEG, ProbeSeed, probe_account, probe_from_picks, probe_seed, seeded_params};
pub(crate) use probe::*;
mod selection;
mod deburr_picks;
mod side_chains;
pub use side_chains::{rotary_flow_sides, rotary_guided_guides, side_label};
mod contour_auto_pick;
pub use selection::*;
mod picks;
pub use picks::*;
mod pick_door;
pub use pick_door::{PickDoor, pick_door};
mod stitch;
use stitch::*;
mod patch_ring;
use patch_ring::push_patch_ring;
mod stitch_cross;
use stitch_cross::*;
mod open_band;
mod open_edge;
mod run_out;
use run_out::*;
mod area;
#[cfg(test)]
mod stock_top_frame;
use camcraft_motion::stock_top_frame::stock_top_in_frame;
use area::*;
pub mod avoid;
// #5747: the opening traverse against each 'Do not touch' item, through every pose.
mod avoid_approach;
mod avoid_overlap;
pub use avoid_overlap::ProtectedPicks;
pub use avoid::{overlap_issue as avoid_overlap_issue, route_links as route_avoid_links, verify_avoid};
mod pocket_memo;
pub use pocket_memo::pocket_slices;
mod selection_memo;
pub use selection_memo::{contour_auto_side_fresh, selection_account_fresh, selection_walks};
mod boundary;
pub use boundary::AreaCtx;
use boundary::AreaApplied;
mod boundary_include;
pub use boundary_include::{FINISH_INCLUDE_NOTE, INCLUDE_ADDS_NOTHING, finish_include_note};
mod boundary_reach;
mod boundary_turn;
mod face_beside;
mod face_job;
pub(crate) use face_job::planned_tool;
use camcraft_geometry::boundary_chains;
fn boundary_chain_error(error: boundary_chains::BoundaryError) -> GenError {
    match error {
        boundary_chains::BoundaryError::Invalid(s) => GenError::Invalid(s),
        boundary_chains::BoundaryError::Empty(s) => GenError::Empty(s),
        boundary_chains::BoundaryError::Geometry(e) => e.into(),
    }
}
mod contour_open;
// The Limit boundary of a 2D Contour: its rings cut only inside it.
mod contour_limit;
mod contour_sketch_pick;
mod sketch_mark;
mod sketch_memo;
pub use contour_sketch_pick::{SketchChainInfo, sketch_chain_infos_fresh, sketch_z_range_fresh};
pub use sketch_memo::{display_heights, sketch_chain_info_builds, sketch_chain_infos, sketch_z_builds, sketch_z_fresh_reads};
mod contour_sketch;
mod contour_sketch_open;
mod contour_chain_rows;
pub(crate) use contour_chain_rows::{reconcile_chain_rows, side_edit_sane, side_pick_sane};
mod chamfer_edge_z;
mod chamfer_sketch;
pub(crate) use chamfer_sketch::is_sketch_chamfer;
mod plasma_sketch;
pub(crate) mod area_sketch;
mod finish_clip;
pub(crate) mod finish_scope;
mod finish_picks;
mod finish_entry;
mod boundary_ctx;
mod boundary_picks;
pub(crate) mod boundary_sketch;
pub use boundary_picks::{PickShape, area_pick_issue, area_refusal, boundary_pick_shape, extend_to_loop, extend_to_loop_in, run_pick, toggle_run};
pub use boundary_ctx::op_stamp;
use boundary_ctx::*;
// #763: the one machining-frame seam — the composed door for an
// operation's world reads and CL wrap (part_alignment x Tilt).
mod frame;
pub use frame::OpFrame;
// #2389: a tilted op's reference heights read along its tool axis.
mod tilt_heights;
pub use tilt_heights::{fold_height, resolve_params_folded};
mod wcs_yaw;
pub(crate) mod corner_relief;
mod pass_start_stock;
mod corner_relief_sim;
mod contour_stock;
mod job;
pub use job::*;
mod generate;
pub mod body_judged;
/// #339 slice 5: links routed over the setup's fixtures.
pub mod fixture_route;
mod cross_entry;
mod cross_sag;
mod cross_part;
mod cross_spindle;
mod cross_stock;
mod cross_traverse;
/// #6094: cross holes refused on a machine with no turret, by name.
mod cross_turret;
mod drill_reach;
mod bore_reach;
mod bore_rings;
use camcraft_motion::break_through;
pub use bore_reach::DetectedHoles;
pub use break_through::BELOW_STOCK_NOTE;
mod drill_prior; mod deep_start_note; // #4095: the note of a deepened start with no pilot hole
mod carried_stock;
pub use carried_stock::{CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED, carried_problems};
pub(crate) use drill_prior::reads_prior;
mod plunge_solid;
mod predrilled_typed;
pub use predrilled_typed::{TYPED_HOLE_NEEDS_ENTRY, TYPED_HOLE_NOT_CENTER_CUTTING, TYPED_HOLE_POCKET_ONLY, TYPED_HOLE_POSED};
mod predrilled_entry;
pub(crate) use predrilled_entry::{cone_floor, CLEARANCE as ENTRY_CLEARANCE};
pub mod rest_op;
pub use rest_op::REST_PREDRILLED;
pub use predrilled_entry::{PREDRILLED_ONLY_NEEDS_ENTRY, PREDRILLED_ONLY_POCKET_ONLY};
#[cfg(test)]
mod rest_op_tests;
#[cfg(test)]
mod predrilled_entry_tests;
#[cfg(test)]
mod authored_law_tests;
mod rotary_law;
#[cfg(test)]
mod rotary_leave_tests;
#[cfg(test)]
mod rotary_stepdown_tests;
mod rotary_window;
pub(crate) mod spindle_law;
pub use spindle_law::{spindle_reading, SpindleReading, SPINDLE_TOL};
mod rotary_gate;
mod rotary_guided_arm; // #6462: the Rotary Guided generate arm.
mod rotary_flow_lean; // #7342: Rotary Flow's lean or shift, one or the other.
mod rotary_traverse;
mod rotary_picks;
mod air_law;
// #1595: the depth law an Engrave or Trace on the part carries itself.
pub mod mark_law;
// #1603: the part a pocket-family op keeps, judged on the op.
pub mod keep_law;
// #1749: the 3D Pocket's footprint past its open edges.
mod open_side;
pub use open_side::AIR_BAND_FIXTURE;
// #5681: the stock's whole silhouette, for the air entry and the post gate.
mod air_stock;
// #1628: the post's live re-judge of the parts `keep_law` keeps.
pub mod kept_rejudge;
// #864: what a kind's gouge laws need of its model's fidelity.
pub(crate) mod fidelity_law;
mod clearance_stock; mod exact_loop; pub mod exact_ride; mod exact_words; // #6594 S3a
// #6260: the dive, plunge and undercut re-reads on the sure prior grid.
mod prior_reread;
mod first_traverse;
mod first_traverse_entry;
mod first_traverse_live;
mod first_traverse_script_cache;
mod post_hold;
pub use post_hold::{hold_inputs, post_hold, status_word, HoldInputs, PostHold};
pub use first_traverse_live::{cache_revision as display_revision, effective_warnings as first_traverse_effective_warnings, entity_warnings as first_traverse_entity_warnings, entity_warnings_cached as first_traverse_entity_warnings_cached, post_warnings as first_traverse_post_warnings, post_warning, finding_of};
pub use first_traverse_script_cache::script_digest_computes;
mod first_traverse_posed;
pub(crate) use first_traverse_posed::turns_work;
mod first_traverse_table;
// #5798: the stock and part top in a tilted frame.
mod tilted_top;
mod top_stock; mod contour_exit; mod contour_travel;
// #5611: a contour tab's height counts from the stock's bottom under a through cut.
mod tab_stock;
mod stock_top_law;
// #266: a tap judged at its thread's core.
mod tap_core;
pub mod tap_pair;
pub use clearance_stock::{CLEARANCE_STOCK_WARNING, creation_advice as clearance_in_stock_advice};
// #3631: a 2D Pocket's tool that no position in its region fits, said at edit time.
mod pocket_fit;
pub use pocket_fit::pocket_fit_advice;
// #6383: a Threading insert as wide as the pitch, said at edit time.
mod thread_fit;
pub use thread_fit::{thread_fit_advice, thread_insert_too_wide};
pub use top_stock::{AIR_PASS_NOTE, CARRIED_STOCK_NOTE, TOP_STOCK_WARNING}; pub use contour_exit::EXIT_STOCK_NOTE;
mod turning_credit;
mod g76_start;
mod turning_axis;
mod turning_feeds;
mod turning_holder;
pub(crate) use turning_holder::body_axes as lathe_body_axes;
mod turning_holder_scene;
mod turning_holder_side;
mod turning_holder_steel;
pub use turning_holder_steel::STEEL_UNREAD_NOTE;
pub(crate) use turning_holder_steel::lathe_steel_hits;
mod turning_outline;
mod turning_rapids;
mod turning_pick_verdict;
pub(crate) use turning_pick_verdict::fixture_pick_links;
mod turning_pick_steel;
pub(crate) use turning_pick_steel::{lathe_footprint_steel_hits, picked_tool_steel_hits};
mod turning_stock;
pub use air_law::{AIR_NOTE, FACE_AIR_LEAD, FACE_AIR_NOTE};
pub use generate::*;
// #5680: the program ahead (`crate::rest`) reads each operation's leave.
pub(crate) use generate::stock_to_leave_of;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_thread_stamp;
pub mod types;
pub use types::*;
