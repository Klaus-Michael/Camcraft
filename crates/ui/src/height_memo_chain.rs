//! #8491: the part of the height key that a setup reads from the setups
//! before it. A stock taken over from the setup before resolves through the
//! whole chain (`setup_stock::carry_refusal`, `effective_stock_aabb`), so a
//! change of a setup in the middle moves the heights of the last one.
//! Provenance: our own cache key over `camcraft_app::setup_stock`.

use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::setup_stock::{self, StockSource};
use flecs_ecs::prelude::World;

/// What a setup's carry reads of its record: pick, alignment, relative-to.
type Inputs = Option<(Option<StockSource>, Option<Location>, Option<String>)>;

/// The chain that the stock of one setup comes through.
#[derive(PartialEq)]
pub(super) struct Chain {
    /// Each setup in program order up to the one that is shown: its name,
    /// the name of its own stock, and what its carry reads.
    links: Vec<(String, String, Inputs)>,
    /// Why the chain is broken: this follows the machines of the setups too.
    refusal: Option<String>,
}

impl Chain {
    /// `None` for a setup with an own stock: it reads no other setup.
    pub(super) fn of(world: &World, setup: Option<&str>) -> Option<Self> {
        if !setup_stock::uses_carried_stock(world, setup) {
            return None;
        }
        let target = setup::effective(world, setup)?;
        let mut links = Vec::new();
        for name in setup::names(world) {
            let last = name == target;
            let stock = setup::stock_entity_name(world, Some(&name));
            let inputs = setup_stock::carry_inputs(world, &name);
            links.push((name, stock, inputs));
            if last {
                break;
            }
        }
        Some(Self { links, refusal: setup_stock::carry_refusal(world, &target) })
    }
}

#[cfg(test)]
#[path = "height_memo_chain_tests.rs"]
mod tests;
