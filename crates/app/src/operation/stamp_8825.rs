//! The scoped salt of #8825 and #8826. A Face with its Cut Z under the stock
//! bottom is refused now, and a Face with a mill typed under its widest
//! sweep plans a wider descent and run-on. A cache made before is the older
//! program, so it reads Stale once and cannot post. A tilted Face reads its
//! stock along the tool axis, and a Face in a setup that takes the stock of an
//! earlier one reads the body left there. This salt repeats neither reading:
//! each such Face is salted. Every other Face, and every other kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8127
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::model;

/// Whether this op is a Face that #8825 refuses or #8826 lays differently.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if !matches!(params, OpParams::Face { .. }) {
        return false;
    }
    if params.tilt().is_some() || crate::setup_stock::uses_carried_stock(world, setup) {
        return true;
    }
    let wider = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| t.swept_diameter() > t.diameter);
    let under = || {
        let bottom = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| b.min.z);
        let cut = super::resolve_params(world, setup, Some(src), params).ok().and_then(|h| h.bottom);
        bottom.zip(cut).is_some_and(|(b, c)| c < b)
    };
    wider || under()
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        h.write(b"face-floor-and-sweep-8825");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FACE_FLOOR_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FACE_FLOOR_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateIndexableMill, CreateSetup, History, SetSetupStockSource, SetStock};
    use crate::component_library::builtins;
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;
    use crate::tools::Tool;

    #[test]
    fn only_a_face_that_8825_or_8826_changes_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let stock = StockShape::Box { dx: 80.0, dy: 50.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
        let square = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", square).expect("tool"));
        let part_of = |id: &str| builtins().into_iter().find(|c| c.component.id() == id).expect("built-in");
        let (body, insert) = (part_of("builtin:body:face-mill-50-se1204"), part_of("builtin:insert:SEHT120408"));
        h.execute(&world, CreateIndexableMill::new(&world, "FM60", &body, Some(&insert), 4, &[]).expect("face mill"));
        let wide = model::find_by_name(&world, "FM60").and_then(|e| model::tool_of(&world, &e)).expect("tool");
        h.execute(&world, AddTool::new(&world, "FM50", Tool { diameter: 50.0, ..wide }).expect("nominal size"));
        let salted_in = |setup: Option<&str>, tool: &str, p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_FACE_FLOOR_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, tool, &SrcRef::Stock, p, "Op", setup).expect("digest");
                SKIP_FACE_FLOOR_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let salted = |tool: &str, p: &OpParams| salted_in(None, tool, p);
        let face = |z: f64, lean: Option<Tilt>| {
            let mut p = seed_params(OpType::Face.ordinal());
            if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
                (*cut_z, *clearance_z, *tilt) = (Height::fixed(z), Height::fixed(30.0), lean);
            }
            p
        };
        assert!(salted("EM8", &face(-1.0, None)), "under the stock: stale");
        assert!(!salted("EM8", &face(0.0, None)), "at the bottom: kept");
        assert!(!salted("EM8", &face(5.0, None)), "inside the stock: kept");
        assert!(salted("FM50", &face(5.0, None)), "typed under its sweep: stale");
        assert!(!salted("FM60", &face(5.0, None)), "typed at its sweep: kept");
        let lean = Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 5.0] };
        assert!(salted("EM8", &face(5.0, Some(lean))), "tilted: stale");
        assert!(!salted("FM50", &seed_params(OpType::Pocket.ordinal())), "another kind: kept");
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        assert!(!salted_in(Some("Setup1"), "EM8", &face(5.0, None)), "its own stock: kept");
        assert!(salted_in(Some("Setup2"), "EM8", &face(5.0, None)), "the stock of an earlier setup: stale");
    }
}
