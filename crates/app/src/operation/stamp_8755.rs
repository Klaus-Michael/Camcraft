//! The scoped salt of #8755: the probe of "Probe work offset" in a setup that
//! takes the stock of the one before it. A cache made before #8755 can hold
//! the height of the setup's own old copy of the block, and its stamp read the
//! right stock already. So each such probe reads Stale once. A probe of a user
//! and a probe in a setup with its own stock keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Write the #8755 salt into `h` for the setup probe on a carried stock.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let managed = || model::find_by_name(world, op_name).is_some_and(|e| model::operation_meta_of(world, &e).setup_work_offset_probe);
    if !matches!(params, OpParams::Probe { .. }) || !managed() {
        return;
    }
    if super::stamp_stock::carried_heights_salt(world, setup) {
        h.write(b"setup-probe-on-the-carried-stock-8755");
    }
    // #8770: the cuts that stand in the stock of a setup in the same hold.
    if let Some(d) = crate::rest::clipped_digest(world, op_name, setup) {
        h.write(b"setup-probe-after-a-cut-in-the-same-hold-8770");
        h.write_u64(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateSetup, History, SetSetupProbeWorkOffset, SetSetupStockSource, SetStock};
    use crate::operation::{SrcRef, current_stamp};
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;

    /// The stamps of the setup probe of Setup2, and of the same operation as a
    /// probe of a user.
    fn stamps(source: StockSource) -> [Option<crate::operation::GenStamp>; 2] {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "PRB-0400", tool).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
        }
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        let e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let op = model::operation_of(&world, &e).expect("op");
        let stamp = || current_stamp(&world, &op.tool, &SrcRef::Stock, &op.params, "ProbeWCS1", Some("Setup2"));
        let managed = stamp();
        let mut meta = model::operation_meta_of(&world, &e);
        meta.setup_work_offset_probe = false;
        e.entity_view(&world).set(meta);
        [managed, stamp()]
    }

    #[test]
    fn only_the_setup_probe_on_a_carried_stock_moves_its_stamp() {
        let [managed, own] = stamps(StockSource::FromPrevious);
        assert!(managed.is_some() && own.is_some());
        assert_ne!(managed, own, "an old cache of the setup probe reads stale");
        let [managed, own] = stamps(StockSource::Own);
        assert_eq!(managed, own, "its own stock: the target did not change");
    }
}
