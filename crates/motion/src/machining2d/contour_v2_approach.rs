//! The Lead in / Lead out approach settings that the V2 2D Contour does not
//! plan yet, named one by one (#7777). Provenance: our own design record
//! `docs/decisions/7777-v2-contour-leads.md`.

use crate::approach::Approach;

/// The first Lead in / Lead out approach setting that is not its default
/// (#7777). Each field is named, so a new field does not compile until its
/// author decides. What the application lays over each generation is not a
/// user choice, and the level ladder reads `equal_steps`.
pub(super) fn setting(a: &Approach) -> Option<&'static str> {
    let d = Approach::DEFAULT;
    let Approach {
        ramp_angle,
        ramp_max_len,
        ramp_to_depth,
        helix_min_radius,
        helix_pitch,
        helix_angle,
        helix_cw,
        arc_radius,
        arc_sweep,
        arc_xy,
        predrilled,
        predrilled_only,
        plunge_height,
        feed_start,
        approach_distance,
        stock_top: _,
        rapid_at_stock_cap,
        equal_steps: _,
        typed_hole,
        ramp_feed,
        plunge_feed,
        retract_feed,
        lead_feed_pct: _,
        max_engagement,
        lead_out,
        ext_in,
        ext_out,
        lead_height,
        overlap: _,
        level_exit_arc,
        axis_start,
        axis_tol,
        compensation: _,
        center_cutting: _,
        tool_corner: _,
        tool_flute: _,
        material_top: _,
        stay_down_closed: _,
    } = *a;
    let set = [
        (lead_out != d.lead_out, "lead-out shape"),
        (ext_in != d.ext_in, "extension in"),
        (ext_out != d.ext_out, "extension out"),
        (lead_height != d.lead_height, "lead height"),
        (ramp_angle != d.ramp_angle || ramp_max_len != d.ramp_max_len || ramp_to_depth != d.ramp_to_depth, "ramp"),
        (
            helix_min_radius != d.helix_min_radius || helix_pitch != d.helix_pitch || helix_angle != d.helix_angle || helix_cw != d.helix_cw,
            "helix",
        ),
        (arc_radius != d.arc_radius || arc_sweep != d.arc_sweep || arc_xy != d.arc_xy, "arc ramp"),
        (predrilled != d.predrilled || predrilled_only != d.predrilled_only || typed_hole != d.typed_hole, "predrilled entry"),
        (plunge_height != d.plunge_height || approach_distance != d.approach_distance, "approach distance"),
        (feed_start != d.feed_start, "feed start"),
        (rapid_at_stock_cap != d.rapid_at_stock_cap, "rapid at the stock top"),
        (ramp_feed != d.ramp_feed || plunge_feed != d.plunge_feed || retract_feed != d.retract_feed, "entry feeds"),
        (max_engagement != d.max_engagement, "engagement limit"),
        (axis_start != d.axis_start || axis_tol != d.axis_tol, "axis start"),
        // #7479: the app's door already refuses it outside Rotary Offset;
        // a direct caller of V2 is refused by name too, never ignored.
        (level_exit_arc != d.level_exit_arc, "level lead-out arc"),
    ];
    set.into_iter().find_map(|(yes, what)| yes.then_some(what))
}
