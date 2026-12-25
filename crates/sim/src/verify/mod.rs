//! Static verification of generated toolpaths: warnings a path can carry
//! before anything is posted.
//!
//! Provenance: segment intersection by the orientation predicate is
//! textbook computational geometry (O'Rourke, "Computational Geometry in
//! C", public material); the tool-reach checks formalize the shop
//! practice of comparing cutter reach against wall height (machine-tool
//! handbooks). The rest-material model below is our own conservative
//! approximation, stated in full where it is used. No vendor source was
//! consulted.
//!
//! Eight checks, each with the exact condition that raises it:
//!
//! - [`Warning::Crossing`] - two Feed moves whose Z ranges overlap cross
//!   in XY. Proper crossings only: touching at a shared vertex (a closed
//!   trace loop, a serpentine join) is not a crossing. Grid-bucketed
//!   (`crossing`, M11.4 C round 4: the all-pairs pair set exactly,
//!   [`crossed_pairs_all`] its reference). `Mode::Envelope`
//!   stands it down - crossed raster families overlap by design, and the
//!   chord that matters there is measured by law (f) instead;
//!   `Mode::Revolve` and `Mode::Radial` stand it down because the XY
//!   reading of a posed path says nothing true about paths that share
//!   an axis line (meridian plunges at the spindle axis, cross-drilled
//!   holes at their intersection - both are the machined part).
//! - [`Warning::Gouge`] - a cutter center closer to a region boundary
//!   than `r - leave - tol`, i.e. the disc bites past the finish surface
//!   it is supposed to touch. Engrave paths (trace) deliberately sit on
//!   boundaries, so `Mode::Engrave` skips it; Envelope and Revolve skip
//!   it because tangency IS their geometry (rings tangent to the model,
//!   lathes tracing the meridian); `Mode::Radial` skips it because a
//!   plunge chord crosses the silhouette wall head-on - d = 0 is the
//!   hole's mouth, not a gouge (M5.2 F2); `Mode::Cone` skips it because
//!   the generatrix ride puts the axis ON the edge and the virtual tip
//!   inside the corner the chamfer makes - both are the promise, and
//!   unlike Engrave the shank law keeps speaking (M2.5 E B).
//! - [`Warning::ShankHit`] - uncut material inside the shank or holder
//!   above the current cut. An upright band is its own vertical
//!   cylinder. A leaning band is the capped cylinder it is (#5645):
//!   the upright column that holds it is only a reject, and a sample
//!   the column reaches while the cylinder misses is not a hit. A
//!   sample the cylinder meets is read at the band's lowest rim, so a
//!   dip inside the face still convicts. When
//!   the caller passes the stock solid, a stock conviction is dropped
//!   only when the whole band disc stands above that solid. A miss of
//!   the reading keeps the hit, and no solid keeps the corner cap
//!   (#4816). An
//!   axis with no direction keeps that column, and
//!   [`Warning::ShankEnclosure`] names the reading and how far it may
//!   stand past the cylinder. Rest material: at a boundary sample
//!   q (region and stock loop vertices and edge midpoints, nudged a hair
//!   inside so membership is unambiguous), material survives above height h iff
//!   `h < m(q)`, where `m(q)` is the stock top when q is part (never cut)
//!   or, when q is removable stock, the deepest cut level whose path
//!   swept q. A band bottomed at `cut_z + flute_len` (shank) or
//!   `cut_z + flute_len + shank_len` (holder) with radius above the
//!   flute's to q, with material still above it, collides. Sampling at
//!   vertices and edge midpoints is conservative, not exact. Engrave
//!   never poses and `Mode::Radial` stands down (M5.2 F2): the column
//!   enclosure of a fully horizontal band is a vertical slab over the
//!   part's own walls - the kernel's door margins are the shank law
//!   for a live tool. The fixture form of this law (c2) is pose-aware
//!   3-D and speaks every mode.
//! - [`Warning::SweepHit`] - the assembly meets material DURING a pose
//!   change (M5.1 stage G, law (c3) in [`sweep`]): a coordinated block
//!   drives table and head at once, so the reachable set between the
//!   move's commanded letters includes every lerp of them at every
//!   point along (and down) the path. Both endpoints pass (c); the
//!   grid in between may not. Area/Boundary paths only; moves (c)
//!   already convicted are skipped; advisory by nature - the same
//!   angles the replay timeline turns on screen.
//! - [`Warning::RapidInStock`] - a lateral rapid whose XY path still
//!   has material above it - under the clearance plane or (#2121) at
//!   it: a plane set inside the stock is no promise of air, so every
//!   lateral rapid under the stock top is read against the column,
//!   and one at the plane is re-read by the operation layer against
//!   the solids under it ([`acquit_traverses_by_solids`]) and what the
//!   program ahead cut ([`acquit_traverses_by_prior`]) - or (#96) a
//!   vertical rapid DOWN whose end lies below the surface standing at
//!   its column: the stock top, lowered by the cuts before it in this
//!   path (a peck's re-entry above its own earlier plunge is clean)
//!   and - read by the operation layer through [`acquit_by_prior`] -
//!   by what the setup's earlier operations cut. A vertical retract
//!   UP rides the tool's own kerf and stays exempt.
//!   `Mode::Revolve` stands this law down too (M5.2 D): a lathe insert
//!   is a point in XY and its whole form lives in the meridian, so the
//!   column law misreads every threading pull-out - which slides along
//!   the flanks of its own cut V - as a plunge through solid. The
//!   turning rapids' safety rides the kernel's clearance radius and
//!   the meridian scan; fixture steel (d2) still speaks every mode.
//!   `Mode::Radial` leaves the column on the same reading inverted
//!   (M5.2 F2): a horizontal bore is a tunnel the height field cannot
//!   see, so the retract sliding out along its own kerf reads as
//!   lateral travel under solid stock. Its rapids answer to a solid
//!   reading instead (#79, `rapids_radial`): the flute body, posed,
//!   against the stock prism (footprint under the top) minus the kerf
//!   the cuts before it swept - a station change through uncut stock
//!   convicts, a retract up its own hole does not.
//! - [`Warning::ShankHit`] again, from the cycle list: a hole whose
//!   entry-to-bottom span exceeds flute + shank + holder (for a cycle
//!   that cuts its own bore: the first band wider than the cutter,
//!   #4697) pushes the assembly below the entry surface no matter what the path looks
//!   like. The move laws cannot see this at a matched drill - the
//!   plunge sweeps exactly its own disc, so the hole's rim samples
//!   fall inside the flute radius where law (c)'s annulus is empty -
//!   which is why the reach law reads the cycles, not the moves.
//! - [`Warning::FixtureHit`] - the tool assembly passes through a
//!   fixture box (M3.2 stage B). Workholding steel is never cut and
//!   never gouge-relevant; it joins exactly two laws: (c2), every
//!   cutting move's swept cylinder stack - flute column, shank band,
//!   holder band - against every box, where a jaw in the path is a
//!   crash like uncut material is, and (d2), the tool body along a
//!   rapid - with no clearance or kerf exemptions, because steel is
//!   never removed material. A POSED move (held or stated pose off
//!   the upright) is also swept with its real pose - the whole stack
//!   as flat-ended bands along the lerped pose ([`posed_steel`], M13.8): a
//!   radial index under a bar's equator carries its holder toward the
//!   chuck, and the column enclosures never looked there. Z contact within
//!   [`crate::fixture::FIXTURE_HIT_TOL`]
//!   of a face is silent (mating surfaces touch by design); everything
//!   else errs toward HIT.
//! - [`Warning::PlungeTooDeep`] - a feed plunge (d3, #3679) whose disc
//!   meets stock that the cuts before it did not clear, and whose
//!   cutter takes more of that stock in the one move than one
//!   stepdown of the operation - the move's own bite, the lesser of
//!   its start and the floor, so a tip a rapid already stood inside
//!   stock answers for its own descent only. The floor is the rest
//!   model's own `surface_before` under the full disc (a dive beside a
//!   tab reads the tab's stock top, not the level its centre passed
//!   through), each sample judged at the tool's height there, the
//!   worst sample named once, and the program ahead's own surface
//!   acquits a dive the same way it acquits a rapid
//!   ([`acquit_plunge_by_prior`]). Advisory by the #3525 pattern: the
//!   risk is the tool load, not a gouge or a collision, so the
//!   finding names the dive and the post is not held.
//!   [`VerifyContext::plunge_stepdown`] gates it: `None` keeps every
//!   kind that cuts no levels silent.
//! - [`Warning::RampTooSteep`] - a feed move (d5, #5447) that goes down
//!   steeper than the tool's maximum ramp angle (a catalogue's RMPX)
//!   while stock stands under the cutter's flat: a ramp, a helix or a
//!   plunge into stock past what the tool is made for. A helix reads
//!   its exact pitch angle; steep feeds that follow each other are one
//!   descent, capped at the descent's start (#5626 review), and the
//!   program ahead's own surface acquits it
//!   ([`acquit_ramp_by_prior`]). Advisory by the
//!   #3525 pattern, and [`VerifyContext::max_ramp_deg`] gates it:
//!   `None`, a tool that states no limit, keeps it silent.
//! - [`Warning::Envelope`] - the measured verdict of a 3-D finish
//!   (`Mode::Envelope`, law (f) below): the swept ball envelope cuts
//!   below, or leaves above, the model surface by more than
//!   `finish_tol` plus the scan's quantization floor. It replaces
//!   [`Warning::Gouge`] for ball paths, whose tangency the distance
//!   law would misjudge. Its posed half, law (f2) in [`contact`]:
//!   in `Mode::Envelope` every cutting move holding a LEANING pose
//!   claims contact (the lean is a function of the contact normal),
//!   so its ball centre - tip plus `r` along the pose - must stand
//!   within `r + finish_tol + leave` (plus the stamp's 0.01 contact
//!   lattice) of the mesh, or the verdict reports the gap as rest.
//!   Shank escapes in air are excused exactly where the upright band
//!   stack at the same centre would enter the solid. This is what
//!   convicts a pose turned about the tip instead of the ball centre
//!   (the ridge rest law only judges points two passes came near, so
//!   an all-air pass never reaches it).
//!
//! Beside the warnings, one positive verdict (M13.8): an upright
//! program whose every cut stands above all material provably cuts
//! nothing ([`cuts_no_material`]). The laws above are silent on it -
//! no ball meets the part - so the operation layer names it with a
//! note instead of letting that silence pass as a judged finish.
//!
//! With [`VerifyContext::model`] set (the 3-D pocket, M2.1a) the
//! boundary is depth-dependent: the gouge law adds the model's
//! cross-section strictly above each move's deepest plane, the reach
//! laws sample those sections' walls like any other island, and rest
//! material counts from the deepest plane whose section does not hold
//! the column - cutting around an island removes nothing inside it.
//! Sections only see what a plane cuts, so the model also answers the
//! solid law (b2, [`solid_hits`]): the whole assembly at every sampled
//! tip along every move, against the mesh's solid - the blind floor no
//! level slices, the slab hanging over a ring, an undercut lip.
//!
//! Conservative by design: it may warn where nothing is wrong (a wall
//! thinner than the sampling, an exotic holder shape), it must never
//! stay silent about the seven classes above. The hard post-gate that
//! blocks on these lands with the post processor (M2.3); until then the
//! operation layer attaches them to the operation for display.
//!
//! Arc moves are flattened to chords before the laws run
//! ([`Move::chords`]) at `gouge_tol`: a chord sits within that
//! tolerance of the arc it samples, which is exactly the slack the
//! radial laws already grant - so no violation beyond tolerance hides
//! in an arc. Warnings keep indexing *moves*; an arc is one move, so
//! swapping chords for arcs never shifts an index.


pub use crate::tools::ToolGeom;


mod air;
// #5747: the opening traverse from the tool-change position against each 'Do not touch' item.
mod avoid_approach;
mod avoid_links;
mod avoid_poly;

pub use avoid_approach::{ApproachLow, avoid_approach_low, avoid_approach_low_posed};
pub use avoid_links::{AVOID_LINK_GAP, elevate_rapid_links};
pub mod avoid;
mod axis_door;
mod arc_bulge;
mod arc_wall;
mod arc_wall_plane;
mod c_steel;
mod chain_steel;
pub mod clearance;
mod contact;
mod crossing;
mod crossing_apart;
mod crossing_arcs;
mod crossing_joint;
mod crossing_meet;
mod cut_index;
mod engine;
mod entry_advice;
mod excess;
mod facet_grid;
mod fine_bore;
mod finish;
pub use finish::{finish_ball_leave, rotary_ball_leave};
// #7409: law (f) against the part grown by a rotary ball program's allowance.
#[cfg(test)]
mod finish_leave_tests;
#[cfg(test)]
mod finish3d_leave_tests;
mod first_traverse;
mod first_traverse_posed;
// #3525: a cut deeper than the flute length, named by its cause.
mod flute_reach;
mod hidden;
mod hidden_span;
mod hole_wall;
mod kerf_reach;
mod kerf_stock_top;
mod laws;
mod live_traverse;
mod mesh_posed;
mod mesh_steel;
mod midpose;
// #5770: program-order rapid-vs-stock check over a Dexel grid.
mod nc_rapids;
// #672: the plasma through-cut laws (cut order, kerf crossing, tip-up).
pub mod plasma;
// #534: the wire EDM 2.5D laws (kerf, threading, slug).
pub mod wire;
mod posed_steel;
// #7520: the gouge read of a flat or bull-nose cutter on a leaning move.
// #8197: the dip of that cutter's rim into the part.
mod posed_dip;
mod posed_erode;
mod posed_gouge;
mod prior;
mod prior_bound;
// #7112: a mark's depth re-read on the surface the program ahead left.
mod prior_mark;
mod prior_traverse;
mod prior_leave;
mod body_bands;
mod probe;
// #3367: the tool meridian's atoms against `Cutter::atoms`.
#[cfg(test)]
mod probe_meridian_tests;
mod rapids;
mod rapids_posed;
mod rapids_radial;
mod reach;
// #4696: the points law (c) reads along a straight move.
mod reach_points;
#[cfg(test)]
mod reach_reference;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod reach_letter_tests;
#[cfg(test)]
mod reach_letter_probe;
#[cfg(test)]
mod failed_slice_tests;
mod sample_grid;
// #5625: one cut plane of samples at a time. The path's discs are indexed once.
mod disc_index;
#[cfg(test)]
mod disc_index_tests;
mod band_read;
mod sample_batch;
mod sample_close;
// #4816: the one guard of the stock-solid acquittal.
mod solid_cap;
mod rest;
// #3831: the prismatic Z slabs a ramped path sections once.
mod slab;
#[cfg(test)]
mod slab_tests;
// #3615: the exact Y-slab point-location index over a cached slice.
mod slice_index;
#[cfg(test)]
mod slice_refusal_tests;
mod rotary;
// #6716: the radial field the rotary law reads, and the spots it names.
mod rotary_field;
mod rotary_geom;
pub(crate) mod seat;
mod shaped_rest;
mod section;
mod solid;
mod solid_index;
mod stack_span;
mod stock_top;
mod plunge_stock_top;
mod stock_top_shell;
mod sweep;
// #5625: law (c3) over one plane's samples, merged after every plane.
mod sweep_batch;
mod tilt_band;
mod tilt_span;
mod traverse_solids;
mod swept;
mod thread_bore;
mod thread_opening;
// #7461: the thread-wall grant is the cutting edge's on a cutting arc.
#[cfg(test)]
mod thread_wall_grant_tests;
mod turn_cells;
mod turn_hidden;
mod turning_chain;
mod types;
mod warning;
pub(crate) mod wall_sliver;
mod wall_sliver_run;
#[cfg(test)]
mod wall_sliver_tests;
mod warning_text;
// #6716: the moves a warning names and the display fold of a list.
mod warning_fold;
pub use warning_fold::{first_move, fold_warnings_located, moves_named};
// #5859: the kind names of the verify findings, for the post warnings too.
mod warning_kind;
pub use warning_kind::kind_and_move;
// #1444: the undercut cutters' Z-move and neck law.
mod undercut;
// #3679: the feed plunge depth law (d3).
mod plunge_depth;
// #5681: law (d4), descents into thin stock the prism footprint misses.
mod thin_stock;
pub use thin_stock::ThinStock;
// #5447: the ramp limit law (d5).
mod ramp_limit;
mod upright;
// The body length an upright ball reaches through (finish envelope, `scan_reach`).
mod upright_reach;
mod workholding;
mod corner_relief;

pub use corner_relief::CornerReliefZone;

pub use avoid::{AVOID_PAD, AVOID_VERIFY_TOL, AvoidItem, AvoidSpec, avoid_hits, avoid_hits_named};
pub use excess::{band_growth, excess_floor, excess_floor_for, strict_floor, PROMISED_CHORD, WIDE_CHORD_LIMIT};
pub use first_traverse::{box_top, first_traverse_low, first_traverse_low_swept, swept_top, SweptSteel};
pub use first_traverse_posed::{first_traverse_low_posed, posed_top, PosedTurn, PosedWork};
pub use live_traverse::{live_first_traverse, LiveHit, LiveSolids, LiveStart, LiveUnjudged};
pub use nc_rapids::{PlungeChain, PlungeFault, PlungeTool, RapidStockOut, StockRapidSection, simulate_and_check_rapids, simulate_stock_and_spindle};
pub use entry_advice::{AdvisedEntry, entry_advice};
pub use types::{FallbackCause, FixturePart, Mode, VerifyContext, Warning};
pub use warning::{EnvelopeOver, EnvelopeUnjudgedWhy};
#[doc(hidden)]
pub use crossing::{crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};
#[doc(hidden)]
pub use crossing_meet::DESCENT_DEPTH_TOL;
pub use crossing_joint::VERTEX_SNAP_SHARE;
pub use laws::CROSSING_TOUCH;
pub use engine::{verify, verify_bodies, verify_bodies_with_prior};
pub use finish::verify_finish_envelope;
pub use flute_reach::{flute_note, flute_reach};
pub use thread_bore::{CHORD_CREDIT, ThreadBore};
pub use air::cuts_no_material;
pub use prior::{acquit_by_prior, acquit_plunge_by_prior, prior_ball_surface, prior_material_top, prior_surface};
pub use prior_mark::acquit_marks_by_prior;
pub use ramp_limit::acquit_ramp_by_prior;
pub use undercut::acquit_undercut_by_prior;
pub use prior_traverse::{acquit_traverses_by_prior, prior_capsule_top, Traverse};
pub use prior_leave::{convict_rapids_through_leave, is_vertical_rapid, part_top_in_disc, LeaveLaw, FEED_NEAR, LEAVE_TOL, VERTICAL_TOL};
pub use traverse_solids::acquit_traverses_by_solids;
pub use stock_top::acquit_by_stock_top;
pub use plunge_stock_top::acquit_plunge_by_stock_top;
pub use kerf_stock_top::acquit_kerf_by_stock_top;
pub use laws::{
    bands_vs_fixtures, bands_vs_fixtures_held, rapids_vs_fixtures, rapids_vs_fixtures_held,
    rapids_vs_fixtures_spindle,
};
pub use workholding::{
    bands_vs_workholding, bands_vs_workholding_held, rapids_vs_workholding,
    rapids_vs_workholding_held, Workholding,
};
pub use body_bands::{BodyBands, NeckBands, BODY_BANDS_CAP};
pub use probe::Cutter;
pub use rotary::{rotary_hits, RotaryAxis, RotaryLaw};
pub use turning_chain::{ChainLink, ChainSpan, TurningChain};
pub use chain_steel::{chain_work_hits, WorkHit, STEP_MM};
pub use hole_wall::{HoleAxis, WALL_SAG, hole_is_round};
pub use seat::{seat_skin, undersides, MARK_FLOOR};
pub use solid::{SolidLaw, solid_hits, solid_hits_relieved, solid_hits_threaded, solid_hits_walled, stack_hits};
pub use mesh_steel::{mesh_refined, steel_stack, MeshSteel, SteelBand};
#[doc(hidden)]
pub use contact::posed_contact;
