//! Setup-sheet fixture clearance report (#7223): minimum signed distance
//! from cutter, shank, and holder to each fixture of the setup, per
//! operation (and per drill hole when cycles exist), using the exact
//! collision geometry of [`crate::fixture_clearance`].
//!
//! Provenance: our own text; machine-shop setup-sheet convention,
//! behaviour only - see the module doc in `setup_sheet/mod.rs`.

use flecs_ecs::prelude::World;

use super::mm;
use crate::fixture_clearance::{self, location_label, ClearanceStatus};

pub(super) fn render_clearance(world: &World, ctx: Option<&str>, out: &mut String) {
    let rep = fixture_clearance::for_setup(world, ctx);
    out.push_str(&format!(
        "FIXTURE CLEARANCE (threshold {} mm, status {})\n",
        mm(rep.threshold_mm),
        rep.status.word(),
    ));
    if rep.fixtures.is_empty() {
        out.push_str("  (not checked: no fixtures in this setup)\n\n");
        return;
    }
    if rep.operations.is_empty() {
        out.push_str("  (not checked: no active operations in this setup)\n\n");
        return;
    }
    out.push_str(&format!(
        "  {:<14} {:<16} {:>9} {:>9} {:>9} {:>9}  {}\n",
        "OPERATION", "FIXTURE", "MIN mm", "CUTTER", "SHANK", "HOLDER", "AT"
    ));
    for op in &rep.operations {
        if !op.checked && op.entries.is_empty() {
            let why = op.not_checked_reason.as_deref().unwrap_or("not checked");
            out.push_str(&format!("  {:<14} (not checked: {why})\n", op.name));
            continue;
        }
        for e in &op.entries {
            let cl = &e.clearance;
            let opt = |p: Option<crate::verify::clearance::PartClearance>| {
                p.map_or_else(|| "-".to_owned(), |c| mm(c.distance_mm))
            };
            let flag = if e.collision {
                " [COLLISION]"
            } else if e.below_threshold {
                " [WARN]"
            } else {
                ""
            };
            let geom = if cl.used_mesh { "" } else { " [box]" };
            out.push_str(&format!(
                "  {:<14} {:<16} {:>9} {:>9} {:>9} {:>9}  {}{}{}\n",
                op.name,
                e.fixture,
                mm(cl.min_distance_mm),
                opt(cl.cutter),
                opt(cl.shank),
                opt(cl.holder),
                location_label(cl.move_index, cl.hole),
                geom,
                flag,
            ));
            for h in &cl.holes {
                let hflag = if h.distance_mm < 0.0 {
                    " [COLLISION]"
                } else if h.distance_mm < rep.threshold_mm {
                    " [WARN]"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "    hole {:>2} (X {}, Y {}): min {} mm (cutter {}, move {}){}\n",
                    h.hole,
                    mm(h.xy[0]),
                    mm(h.xy[1]),
                    mm(h.distance_mm),
                    h.cutter_mm.map_or_else(|| "-".to_owned(), mm),
                    h.move_index,
                    hflag,
                ));
            }
        }
    }
    for w in &rep.warnings {
        out.push_str(&format!("  WARNING: {}\n", w.message));
    }
    for nc in &rep.not_checked {
        out.push_str(&format!("  NOT CHECKED: {}\n", nc.reason));
    }
    if rep.status == ClearanceStatus::Pass {
        out.push_str("  All checked operations clear fixtures by at least the threshold.\n");
    }
    out.push('\n');
}
