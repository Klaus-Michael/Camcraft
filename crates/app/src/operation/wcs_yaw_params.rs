//! The typed points an operation carries (centres, slot ends, holes,
//! corner reliefs, an edge follow's kept run, start and exit picks),
//! turned from Setup `S` into the generation frame `W_gen` by the WCS
//! yaw. Split out of `wcs_yaw.rs` (#6509 review, the 400-line law).
//!
//! Provenance: our own design notes (#3326, #6509); no vendor material
//! consulted.

use super::super::OpParams;
use super::Rot2;
use crate::geo2d::Point2;

pub(super) fn rotate_params(r: &Rot2, params: &mut OpParams) {
    match params {
        OpParams::Circular { center, .. } => *center = r.p2(*center),
        OpParams::Pocket { corner_relief, .. }
        | OpParams::Adaptive2D { corner_relief, .. }
        | OpParams::Offset2D { corner_relief, .. } => {
            for ov in &mut corner_relief.overrides {
                ov.at = r.p2(ov.at);
            }
        }
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            *a = r.p2(*a);
            *b = r.p2(*b);
        }
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
            for h in holes {
                h.xy = r.p2(h.xy);
            }
        }
        // #6509: the kept run's two points enter `W_gen` with the chain.
        OpParams::Trace { edge: Some(e), .. } => {
            if let Some(k) = &mut e.keep {
                for q in k.iter_mut() {
                    let p = r.p2(Point2 { x: q[0], y: q[1] });
                    *q = [p.x, p.y];
                }
            }
        }
        _ => {}
    }
    // #3326 review: each start and exit pick (#7882: and tab position) is stated in Setup `S` and
    // enters `W_gen` with the geometry that it names, for every kind. This is
    // the one place that turns a pick (the Slot of #3325 included): a second
    // loop in a kind's arm turns its picks two times. The stored picks stay in
    // model coordinates; these are the temporary generation-frame points.
    // #5781: the typed pre-drilled entry point is not turned here: it stays
    // in `S` and enters `W_gen` at its one reader, `predrilled_typed::with_typed`.
    if let Some(picks) = params.path_picks_mut() {
        for k in picks.start.iter_mut().chain(&mut picks.exit).chain(&mut picks.tabs) {
            k.xy = r.p2(k.xy);
        }
    }
}
