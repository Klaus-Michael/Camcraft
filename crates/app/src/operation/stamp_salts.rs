//! The salts of an operation's area stamp: a generator fix that changes the
//! path of one narrow case salts that case alone, so its old caches read
//! Stale and every other saved project keeps its stamp. Split from
//! `boundary_ctx` (the 400-line law).
//!
//! Provenance: our own staleness design (see `stamp`).

use std::hash::Hasher;

use super::super::types::{BoundaryMode, OpParams, SrcRef};
use crate::schema::Operation;

/// Write the salts that `op` takes; one of the three switches off is the
/// stamp of a project saved before that fix (the test seams; #8397 has its
/// own, below).
pub(super) fn write(op: &Operation, salt_5678: bool, salt_5998: bool, salt_8063: bool, h: &mut std::hash::DefaultHasher) {
    let a = &op.area;
    // #5678: a 3D Pocket on picked faces whose one Boundary edit is a
    // positive offset now grows the picked footprint. A path cached before
    // that read the footprint ungrown: the salt makes it read Stale. Only
    // this case is salted, so every other saved project keeps its stamp.
    let picked_pocket3d =
        matches!(op.params, OpParams::Pocket3D { .. }) && matches!(op.src, SrcRef::Selection(_));
    if salt_5678 && picked_pocket3d && a.grows_selection().is_some() {
        h.write(b"camcraft-pocket3d-picked-offset-5678");
    }
    // #5998: the same case under a negative offset now shrinks the picked
    // footprint; a path cached before cleared the unshrunk picks (the
    // defect) and reads Stale. Nothing else is salted.
    if salt_5998 && picked_pocket3d && a.shrinks_selection().is_some() {
        h.write(b"camcraft-pocket3d-picked-offset-5998");
    }
    // #8063: a 3D Finish whose include limits nothing is no longer clipped;
    // a path cached before had its arcs chorded into the part's corners.
    if salt_8063 && matches!(op.params, OpParams::Finish3D { .. }) && a.extra.iter().any(|b| b.mode == BoundaryMode::Include) {
        h.write(b"camcraft-finish3d-include-8063");
    }
    // #8397: a 2D Contour beside "Do not touch" items steps down where the
    // levels above left stock standing; a path cached before can feed two or
    // more stepdowns deep there. Which piece an item clips needs the whole
    // plan, so each contour with an item is salted, and no other operation.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8397() {
        h.write(b"camcraft-contour-do-not-touch-stepdown-8397");
    }
    // #8499: an open-chain 2D Contour beside "Do not touch" items steps down
    // where earlier levels left stock standing; separate salt from #8397 so
    // projects saved after #8397 also read Stale once for open chains.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8499() {
        h.write(b"camcraft-contour-open-do-not-touch-stepdown-8499");
    }
    if tabs_beside_an_item(op) {
        h.write(b"camcraft-contour-tabs-beside-item-8472");
    }
    // #8529: the same contours step a whole ring down where it starts at a
    // new place; a path cached after #8397 can hold a rapid into stock there.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8529() {
        h.write(b"camcraft-contour-do-not-touch-ring-start-8529");
    }
    // #8864: the same contours see a rest down to 0.02 mm thick; a path
    // cached before can cut a thinner one than 0.05 mm at the full depth.
    if matches!(op.params, OpParams::Contour { .. }) && !a.do_not_touch.is_empty() && !skip_8864() {
        h.write(b"camcraft-contour-do-not-touch-thin-rest-8864");
    }
    if lead_height_beside_an_item(op) {
        h.write(b"camcraft-contour-blocked-ring-lead-height-8902");
    }
}

/// #8902: a ring behind one that a "Do not touch" item blocks fully stops its
/// dive at the lead height again. A path cached before can cut the ridge under
/// the lead-in together with a full stepdown. Which ring an item blocks needs
/// the whole plan, so each contour with an item and a height is salted.
fn lead_height_beside_an_item(op: &Operation) -> bool {
    matches!(&op.params, OpParams::Contour { links, .. } if links.approach.lead_height > 0.0) && !op.area.do_not_touch.is_empty()
}

/// #8472: a "Do not touch" item that trims a tabbed 2D Contour no longer
/// takes its tabs away. A path cached before can cut through all of them.
fn tabs_beside_an_item(op: &Operation) -> bool {
    matches!(op.params, OpParams::Contour { tab_count, .. } if tab_count > 0) && !op.area.do_not_touch.picks.is_empty()
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8397): digest as a project saved before the salt did.
    static SKIP_8397: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#8499): digest as a project saved before the open-chain salt did.
    static SKIP_8499: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#8529): the same for the ring-start salt.
    static SKIP_8529: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#8864): the same for the thin-rest salt.
    static SKIP_8864: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_8864() -> bool {
    SKIP_8864.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8864() -> bool {
    false
}

#[cfg(test)]
fn skip_8529() -> bool {
    SKIP_8529.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8529() -> bool {
    false
}

#[cfg(test)]
fn skip_8397() -> bool {
    SKIP_8397.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8397() -> bool {
    false
}

#[cfg(test)]
fn skip_8499() -> bool {
    SKIP_8499.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_8499() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_8397_tests.rs"]
mod contour_items_8397_tests;

#[cfg(test)]
#[path = "stamp_8499_tests.rs"]
mod contour_open_items_8499_tests;

#[cfg(test)]
#[path = "stamp_8529_tests.rs"]
mod contour_ring_start_8529_tests;

#[cfg(test)]
#[path = "stamp_8864_tests.rs"]
mod contour_thin_rest_8864_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{FeatureSel, GeoSel, OpType, seed_params};

    #[test]
    fn only_a_tabbed_contour_beside_an_item_takes_the_8472_salt() {
        let case = |kind: OpType, tabs: u32, item: bool| {
            let mut op = Operation {
                tool: "EM".into(),
                src: SrcRef::Entity("part".into()),
                params: seed_params(kind.ordinal()),
                stamp: None,
                setup: None,
                area: Default::default(),
                coolant: Default::default(),
                after: Default::default(),
                suppressed: false,
                spindle_rpm: None,
            };
            if let OpParams::Contour { tab_count, .. } = &mut op.params {
                *tab_count = tabs;
            }
            if item {
                op.area.do_not_touch.picks.push(GeoSel { entity: "clamp".into(), feature: FeatureSel::Face(0) });
            }
            // The #8397, #8499, #8529 and #8864 salts take every contour with an item.
            SKIP_8397.set(true);
            SKIP_8499.set(true);
            SKIP_8529.set(true);
            SKIP_8864.set(true);
            let mut h = std::hash::DefaultHasher::new();
            write(&op, true, true, true, &mut h);
            SKIP_8397.set(false);
            SKIP_8499.set(false);
            SKIP_8529.set(false);
            SKIP_8864.set(false);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        assert!(case(OpType::Contour, 3, true), "the cache without its tabs reads stale");
        assert!(!case(OpType::Contour, 3, false), "no item: the stamp is the one it had");
        assert!(!case(OpType::Contour, 0, true), "no tabs: the stamp is the one it had");
        assert!(!case(OpType::Pocket, 0, true), "another kind keeps its stamp");
    }

    #[test]
    fn only_a_contour_with_a_lead_height_beside_an_item_takes_the_8902_salt() {
        let digest = |kind: OpType, height: f64, item: bool| {
            let mut op = Operation {
                tool: "EM".into(),
                src: SrcRef::Entity("part".into()),
                params: seed_params(kind.ordinal()),
                stamp: None,
                setup: None,
                area: Default::default(),
                coolant: Default::default(),
                after: Default::default(),
                suppressed: false,
                spindle_rpm: None,
            };
            if let OpParams::Contour { links, .. } | OpParams::Pocket { links, .. } = &mut op.params {
                links.approach.lead_height = height;
            }
            if item {
                op.area.do_not_touch.picks.push(GeoSel { entity: "clamp".into(), feature: FeatureSel::Face(0) });
            }
            let mut h = std::hash::DefaultHasher::new();
            write(&op, true, true, true, &mut h);
            h.finish()
        };
        let moves = |kind: OpType, item: bool| digest(kind, 2.0, item) != digest(kind, 0.0, item);
        assert!(moves(OpType::Contour, true), "the cache with the deep dive reads stale");
        assert!(!moves(OpType::Contour, false), "no item: the stamp is the one it had");
        assert!(!moves(OpType::Pocket, true), "another kind keeps its stamp");
    }
}
