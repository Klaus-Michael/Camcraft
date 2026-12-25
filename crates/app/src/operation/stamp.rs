

use super::*;

/// Inputs an operation depends on: tool (name and numerics), parameters,
/// and the source's placement and shape. `None` when a referenced entity
/// is gone - an unresolvable digest is never equal to a stored one, which
/// is exactly the "Stale" reading a deleted tool should give.
/// The digest of an operation's inputs as they stand right now.
/// `op_name` is the operation's own name: re-machining digests the
/// program AHEAD of it (M3.1 D), and its position can be edited, so
/// the name is part of the question. Callers that build a stamp for an
/// operation that has no entity yet (or none that matters) pass `""`,
/// which reads as "no predecessors" and writes no rest term.
/// The generator-output version (#3704): the second rule at the salt. A
/// change of generator output that fixes a defect bumps this number in the
/// same PR, and every cache a project saved under the old number reads
/// Stale once and clears on regenerate. A refactor whose output stays
/// byte-identical does not bump it.
/// 2 (#2443): Auto chose a drill cycle from the depth below the R plane,
/// not the depth in material, so a shallow hole under a tall R plane got
/// a peck cycle; a cache with the old cycle reads Stale.
/// 3 (#4798): the drill kernels changed an entered peck below 0.25 d, and a radial through hole
/// stopped without the drill point; a cache with the old pecks or the old depth reads Stale.
/// 4 (#5781): under a WCS yaw a 2D Pocket plunged down a typed pre-drilled entry point at the
/// turned place; a cache with the old plunge reads Stale.
/// 5 (#5640): a pocket-family include that adds no area refuses by name (`INCLUDE_ADDS_NOTHING`)
/// instead of cutting the whole area; a cache from the 4 law (#5781 only) reads Stale and the post
/// refuses it.
/// 6 (#6048): a 2D Pocket step below the 1 um posting lattice is refused by name; a cache with the
/// old zero-word moves reads Stale.
/// 7 (#6138): a lower level's entry rapid of a 2D Contour, Bore, Circular, Pocket or Adaptive stops
/// at the plunge height over the floor above; a cache with the old low entry rapid reads Stale.
/// 8 (#6555): the 2D Offset, Adaptive, Circular and Contour levels read the stock the program ahead
/// left (or a note says why not); a cache with the old level at Top reads Stale.
pub const GENERATOR_OUTPUT_VERSION: u64 = 8;

#[must_use]
/// `setup` is the operation's declared setup (M3.2 A): the stock entity,
/// the resolved heights and the re-machining mask all read it, so an
/// operation that switches setups stamps like the world it would
/// machine. `None` is the first setup - bit-for-bit the old stamp in a
/// document without setups (the implicit-setup law).
pub fn current_stamp(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
) -> Option<GenStamp> {
    stamp_at(world, tool_name, src, params, op_name, setup, GENERATOR_OUTPUT_VERSION)
}

#[cfg(test)]
thread_local! {
    /// Test seam (#5766): digest as a document saved before the salt did.
    static SKIP_R_PLANE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#5617): digest as a document saved before the hidden-rest salt did.
    static SKIP_HIDDEN_REST_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam: digest as a document saved before the upright-reach salt did.
    static SKIP_UPRIGHT_REACH_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#7262): digest as a document saved before Finish3D scope verification.
    static SKIP_FINISH_SCOPE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_r_plane_salt() -> bool {
    SKIP_R_PLANE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_r_plane_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_hidden_rest_salt() -> bool {
    SKIP_HIDDEN_REST_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_hidden_rest_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_upright_reach_salt() -> bool {
    SKIP_UPRIGHT_REACH_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_upright_reach_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_finish_scope_salt() -> bool {
    SKIP_FINISH_SCOPE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_finish_scope_salt() -> bool {
    false
}

/// The digest at an explicit generator-output version - the test seam for
/// the #3704 rule: version - 1 is the stamp a document saved before a bump
/// carries.
pub(super) fn stamp_at(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
) -> Option<GenStamp> {
    stamp_salted(world, tool_name, src, params, op_name, setup, generator_version, true)
}

/// [`stamp_at`] with the #5681 thin-stock salt on or off - the test seam
/// for that salt: `false` is the stamp a document saved before #5681
/// carries.
#[allow(clippy::too_many_arguments)] // stamp_at's inputs and the one salt seam
fn stamp_salted(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
    thin_stock_5681: bool,
) -> Option<GenStamp> {
    stamp_full(world, tool_name, src, params, op_name, setup, generator_version, thin_stock_5681, SKIN_SALT)
}

/// The skin-law salt: #5680, moved by #6190 (a rapid's corner band no
/// longer reads cleared, so a 5680-era cache reads Stale once).
const SKIN_SALT: &[u8] = b"pocket3d-skin-lift-6190";

/// The stamp a project saved under an older skin law carries: `salt` is
/// that law's salt, empty before #5680 (the test seam of that salt).
#[cfg(test)]
fn stamp_skin_era(world: &World, tool_name: &str, src: &SrcRef, params: &OpParams, op_name: &str, setup: Option<&str>, salt: &[u8]) -> Option<GenStamp> {
    stamp_full(world, tool_name, src, params, op_name, setup, GENERATOR_OUTPUT_VERSION, true, salt)
}

// One slot per input the digest reads, plus the #5681 and skin-law seams.
#[allow(clippy::too_many_arguments)]
fn stamp_full(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
    thin_stock_5681: bool,
    skin_salt: &[u8],
) -> Option<GenStamp> {
    let mut h = std::hash::DefaultHasher::new();
    // v2: From+Offset heights and their resolved sources feed the digest.
    // v3 (#2152): the rapid law began to judge a traverse AT the
    // clearance plane (#2121). The post gate trusts the verdicts a cache
    // carries, so a cache judged under the old law must not read fresh:
    // it reads Stale once and the post refuses it until a regenerate.
    // v4 (#2901): the opening rapid of a clearance-seeded path starts
    // over its own entry, not over the WCS origin (#2382). A v3 cache
    // holds the invented rapid from the origin, and its fixture and
    // rapid verdicts judged it: it reads Stale once and regenerates.
    // Bump this salt again whenever a verify law a cache records changes.
    h.write(b"camcraft-op-stamp-v4");
    // #3704: generator output changes bump the version or write a scoped
    // salt so affected caches read Stale and cannot post before regeneration.
    h.write_u64(generator_version);
    // #4062: cached milling envelopes have no finished-part verdict
    // for vertical rapids until the operation is generated again.
    let kind = params.kind().info();
    if kind.mode == crate::verify::Mode::Envelope && kind.section != Section::Turning {
        h.write(b"vertical-rapid-part-4062");
    }
    // #5617: milling Envelope and Rotary hidden-rest now reads the setup stock
    // solid; pre-fix saved caches can hold a stale blocking Envelope warning
    // until regenerated. Turning envelopes use `envelope_scan_turned`.
    if matches!(kind.mode, crate::verify::Mode::Envelope | crate::verify::Mode::Rotary)
        && kind.section != Section::Turning
        && !skip_hidden_rest_salt()
    {
        h.write(b"finish-envelope-hidden-rest-stock-5617");
    }
    // #7262: Finish3D hidden-rest now scopes to the target finish surface; pre-fix
    // saved Finish3D caches can hold a stale blocking warning until regenerated.
    if matches!(params, OpParams::Finish3D { .. }) && !skip_finish_scope_salt() {
        h.write(b"finish3d-hidden-rest-scope-7262");
    }
    // #7461: the thread-wall grant is the cutting edge's on a cutting arc
    // only. An internal thread cached before it may hold a shank, holder,
    // rapid or straight feed in the wall that was judged clean: it reads
    // Stale once and the regenerate judges it again. Only internal Thread
    // ops carry that grant (`thread_op::bores`), so no other op churns.
    if matches!(params, OpParams::Thread { external: false, .. }) {
        h.write(b"thread-wall-grant-edge-on-arc-7461");
    }
    // A ball's hidden rest beyond its upright reach (a closed cross bore, an
    // undercut) no longer holds the post: it is named as an advisory
    // (`stock_sim::scan_reach`). A cache saved before can hold the old blocking
    // Envelope warning, so it reads Stale until regenerated: every milling
    // Envelope kind, the verify's scope (a multi-axis pass may stand upright).
    // Rotary passes and turning noses keep the old law and their stamps.
    if kind.mode == crate::verify::Mode::Envelope && kind.section != Section::Turning && !skip_upright_reach_salt() {
        h.write(b"finish-envelope-upright-reach");
    }
    // Closed model chamfers now verify the arcs that will post (#6382: Auto on picked rings is salted too).
    if super::contour_auto_pick::chamfer_stamp_salt(src, params, &mut h) {
        h.write(b"closed-model-chamfer-arcs-4411");
    }
    // #4649: published sketch chamfers could cache overlapping rides before
    // selection validation. Regenerate those caches without churning models.
    let sketch_chamfer = super::is_sketch_chamfer(world, src, params);
    if sketch_chamfer {
        h.write(b"closed-sketch-chamfer-selection-4649-v2");
    }
    // #5609: a pocket on a picked layer could cache a path made without a
    // loop that the chainer rejected. Those caches read Stale; a layer that
    // chains whole keeps its stamp.
    if super::area_sketch::lost_picked_geometry(world, src, params) {
        h.write(b"picked-layer-lost-loop-5609");
    }
    // #5680: a 3D Pocket that keeps less stock than an operation ahead of
    // it feeds its links through the skin that operation left, and verify
    // judges its rapids against that skin. Only those caches read Stale
    // once; a 3D Pocket with no thicker leave ahead keeps its stamp.
    if !skin_salt.is_empty() && crate::rest::thicker_leave_ahead(world, op_name, params) {
        h.write(skin_salt);
    }
    // #5821: the 2D start-side air entry reads a model stock's whole silhouette.
    super::stamp_air_stock::write(world, setup, params, &mut h);
    super::stamp_8755::write(world, op_name, setup, params, &mut h); // #8755: the setup probe on the stock that its setup stands on
    super::stamp_8118::write(params, &mut h); // #8118: the finishing march's run ends; the traverse-law salts (#2965 to #3100, #6021), in their old order
    traverse::write(world, setup, params, &mut h);
    super::stamp_8367::write(params, &mut h); // #8367: the ridge under a vertical lead-in height
    super::stamp_8368::write(params, &mut h); // #8368: a 2D Contour's lower-level depth (Keep down ring link, bore-side stand-in dive)
    super::stamp_6124::write(src, params, &mut h); // #6124: whole-model 3D roughs
    super::stamp_6548::write(params, &mut h); // #6548: closed-ring stay-down
    super::stamp_6168::write(params, &mut h); // #6168: Rotary Offset uncut stock
    super::stamp_7026::write(params, &mut h); // #7026: contour seam arc
    super::stamp_7122::write(params, &mut h); // #7122: a rest leg reads its coarse leg
    super::stamp_7117::write(params, &mut h); // #7117: tab rides
    super::stamp_8369::write(params, &mut h); // #8369: tab leads
    super::stamp_8471::write(params, &mut h); // #8471: tabs with Blend turns
    super::stamp_7342::write(params, &mut h); // #7342: lean and shift
    super::stamp_7346::write(params, &mut h); // #7346: contour travel reach
    let stamp_face = matches!(params, OpParams::Face { .. });
    #[cfg(test)]
    let stamp_face = stamp_face && !face_feed_tests::skip_salt();
    if stamp_face {
        h.write(b"face-feed-height-stage-6549");
    }
    face_sweep::write(params, &mut h); // #8152: a Face reads the stock under its tool's swept disc
    super::stamp_8398::write(params, &mut h); // #8398: the bore side's straight Ramp chord meets at most one step of stock
    super::stamp_7498::write(params, &mut h); // #7498: the ladder's entry descent at the plunge feed
    super::stamp_6594::write(world, src, params, &mut h); // #6594: exact edge loops
    super::stamp_8105::write_picks(src, params, &mut h); // #8105: the finish clip keeps arcs
    super::failure::lost_salt(params, &mut h); // #7072: lost-coverage notes
    super::stamp_7442::write(params, &mut h); // #7442: the 2D Chamfer entry from its retract plane
    super::stamp_8407::write(world, tool_name, params, &mut h); // #8407: rows wider than the tip of the tool clears
    super::stamp_8540::write(world, tool_name, params, &mut h); // #8540: a 2D Pocket stepover wider than the tip of the tool clears
    super::stamp_8136::write(world, tool_name, params, &mut h); // #8136: a Waterline stepover past one tool radius
    super::stamp_8127::write(world, tool_name, params, &mut h); // #8127: a Face whose tool's flat is narrower than its stepover or its diameter
    super::stamp_8134::write(world, tool_name, params, &mut h); // #8134: a V-Carve floor stepover that leaves ribs
    super::stamp_8135::write(world, tool_name, params, &mut h); // #8135: a Slot Undercut stepover that leaves strips
    super::stamp_8271::write(world, tool_name, params, &mut h); // #8271: a Face whose flat is narrower than its tool states what stays
    super::stamp_8279::write(params, &mut h); // #8279: the 2D Contour arc entry's rapid stop
    super::stamp_8330::write(params, &mut h); // #8330: a kept-down contour ramps along its rounded ring
    super::stamp_8795::write(params, &mut h); // #8795: a stay-down arc whose chord the levels above cut
    super::stamp_8488::write(src, params, &mut h); // #8488: 3D paths on picked faces - the face map of another facet order
    super::stamp_8137::write(params, &mut h); // #8137: every Trochoidal Slot - the cusp law reads the channel width too
    // #3406: turning the part changes generation and verification,
    // including the axial Drill law. A mode edit invalidates the cache.
    if crate::part_in_spindle::of(world, setup).is_some() {
        h.write(crate::part_in_spindle::work_kind(world, setup).word().as_bytes());
    }
    super::stamp_tool::write(world, tool_name, setup, params, &mut h)?; // #8143: a tap digests the speed of its setup's row
    super::stamp_8267::write(params, &mut h);
    super::stamp_8444::write(params, &mut h);
    super::stamp_8810::write(params, &mut h);
    super::stamp_8825::write(world, tool_name, setup, src, params, &mut h); // #8825, #8826: a Face under the stock bottom, or typed under its widest sweep
    ring_feed::write(params, &mut h); // the feed law of 3D ring levels
    if let OpParams::WireContour(op) = params {
        super::wire_op::stamp_condition(world, setup, tool_name, op, &mut h);
        wire_tab::write(world, setup, tool_name, op, &mut h); // a tab narrower than the wire (#8678)
    }
    sinker::write(world, op_name, setup, params, &mut h);
    params.stamp_with(world, setup, Some(src), &mut h);
    super::stamp_8208::write(params, &mut h); // #8208: the chord's own middle
    super::stamp_8416::write(params, &mut h); // #8416: 3D Finish Ramp diagonal link exact clearance
    super::contour_sketch_pick::stamp_authored_direction(world, src, params, &mut h);
    if let OpParams::Deburr { exclude_edges, .. } | OpParams::MultiAxisDeburr { exclude_edges, .. } = params {
        super::deburr_picks::stamp_inputs(world, setup, src, exclude_edges, &mut h)?;
    }
    // #5637 (holder's own outline): a Multi-Axis Deburr cache saved before the holder
    // sweep can hold an old path or a false gouge under `OpStatus::Ok`: Stale once.
    super::stamp_deburr_holder::salt(world, tool_name, params, &mut h);
    super::stamp_deburr::write(params, &mut h);
    super::stamp_8191::write(params, &mut h); // #8191: the march's chord cap
    // #2848: a rotary op's picks named the whole model before. A path
    // cached under that reading is stale until the op is generated again.
    if matches!(src, SrcRef::Selection(_))
        && matches!(params, OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. } | OpParams::RotaryOffset { .. })
    {
        h.write(b"rotary-picked-faces-v1");
    }
    // #5681: a 3D Pocket on a stock read from a model proves its air
    // entry against the stock's whole silhouette now, and its post gate
    // reads law (d4) there. A cache made before can hold a plunge through
    // a thin flange with no verdict on it: it reads Stale once. A box or
    // cylinder stock keeps its stamp.
    if thin_stock_5681 && matches!(params, OpParams::Pocket3D { .. }) && super::stamp_stock::stock_from_model(world, setup) {
        h.write(b"thin-stock-air-5681");
    }
    // #3452: a part-off cached before the kerf moved to the chuck side of
    // the end face cut half a blade into the part. Such a path is stale
    // until the op is generated again (and judged by the kerf law).
    if matches!(params, OpParams::Part { .. }) {
        h.write(b"part-off-kerf-side-v1");
    }
    // #8181: a kind that the V2 planner plans digests that choice, so a
    // path of the other planner reads Stale after DEBUGGING V2 PATHS flips;
    // the v1 stamp is the stamp of before, and other kinds do not change.
    if super::planner_choice::Planner::of(world).plans_v2(params) {
        h.write(b"planner-v2-8181");
    }
    setup_frame::write(world, setup, params, &mut h);
    source::write(world, setup, src, params, op_name, sketch_chamfer, &mut h)?;
    // Issue #156 (generalising #77/#91's Drill term): every op whose verdict reads
    // the setup's stock beside its source - the rapid-in-stock laws, the prior
    // acquittal, the reach, R-plane and meridian laws - digests that stock, so a
    // stock edit after generation reads Stale and the post refuses until it is
    // regenerated. The set is `stamp_stock::reads_setup_stock`'s.
    if super::stamp_stock::reads_setup_stock(src) {
        super::stamp_stock::write_setup_stock(world, setup, &mut h)?;
    }
    // M3.1 D re-machining: the program AHEAD is an input too - a 3D
    // pocket consumes what earlier operations leave standing, so when
    // their recorded PATHS or their order move, its cached path no
    // longer describes the same cut. With nothing ahead of it nothing
    // is written: first operations' and other kinds' stamps are
    // bit-for-bit what they were before stage D (the inert-data law).
    // Issue #89: an axial Drill's reach, R-plane and holder laws read
    // what the program ahead removed. Issue #109: so does every
    // unposed op's rapid law (prior acquittal, pilot and facing
    // credits) - each carries the digest (one-time Stale, by design).
    // #319: a posed op in a setup entered with a carried body judges the
    // stock that body spans, so it digests the same chain - only then.
    let digest = super::boundary_ctx::rest_term::term(world, op_name, setup, || {
        if super::drill_prior::reads_prior(params) { crate::rest::ahead::stepdown_digest(world, op_name, setup, params) } else { crate::rest::carried_digest(world, op_name, setup) }
    });
    if let Some(digest) = digest {
        h.write_u8(b'R');
        h.write_u64(digest);
    }
    super::tap_pair::stamp_into(&mut h, world, op_name, tool_name, params, setup); // #6125
    // M3.2 B what-the-program-clamps-to is deliberately NOT here.
    // Workholding - user fixtures and the machine-derived table and
    // spindle bands - rides the post's LIVE verification gate, exactly
    // like the M2.3 machine limits: "load the roomy one and the same
    // program still posts" is the user-facing law, and the gate
    // re-checks the steel here and now, so a moved vise can never post
    // silently without churning a single stamp. Generation still
    // reports fixture warnings early (the verify call below reads the
    // boxes live); staleness from workholding is the failure mode this
    // keeps out (see RECOMMENDED.md, the M2.3-law extension).
    Some(GenStamp(h.finish()))
}

#[path = "stamp_setup.rs"]
mod setup_frame;

#[path = "stamp_8152.rs"]
mod face_sweep;

#[path = "stamp_sinker.rs"]
mod sinker;

#[path = "stamp_source.rs"]
mod source;
pub(crate) use source::write_sketch_digest;

#[path = "stamp_status.rs"]
mod status;
pub use status::{stale_reason, status_of};

#[path = "stamp_stale.rs"] mod stamp_stale;
pub use stamp_stale::edit_state::{EditState, edit_state_of, kept_overrides};

#[path = "stamp_swarf.rs"]
mod swarf;

#[path = "stamp_traverse.rs"]
mod traverse;

#[cfg(test)]
#[path = "stamp_6549_tests.rs"]
mod face_feed_tests;

#[path = "stamp_wire_tab.rs"]
mod wire_tab;
#[path = "stamp_ring_feed.rs"]
mod ring_feed;

#[cfg(test)]
#[path = "stamp_test_modules.rs"]
mod test_modules;
