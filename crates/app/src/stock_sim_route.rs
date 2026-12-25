//! The setups that the stock passes on its way into a setup (#8770).
//!
//! The program sim and the rest go from operation to operation, so a setup
//! with no operation was in neither. Two such setups state the stock that a
//! later one stands on:
//!
//! - **The setup that an old copy was made from.** A setup that takes what the
//!   one before it leaves holds a copy of that block. When the copy is old, the
//!   stock starts on the real block.
//! - **A setup with its own stock**, between two others: a new block in a
//!   different hold, whatever its size, or a clip in the same hold to a block
//!   that the user set.
//!
//! How a stock enters a setup depends on the setup directly before it. So the
//! way is each setup, one after the other, or the one step when that step gives
//! the same stock. It never jumps over some of them.
//!
//! In each other case the way is the one step that it was, so the paths, the
//! stamps and the verdicts of such a document stay.
//! Provenance: our own design; plain re-clamp practice.

#[path = "stock_sim_old_copy.rs"]
mod old_copy;

use flecs_ecs::prelude::World;

use crate::setup_stock::{self, StockSource};

/// How a setup gets its stock from a setup before it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Carry,
    Clip,
    NewBlock,
}

fn kind(world: &World, from: &str, to: &str) -> Kind {
    match setup_stock::between(world, from, to) {
        StockSource::FromPrevious => Kind::Carry,
        StockSource::Own if setup_stock::same_hold(world, from, to) => Kind::Clip,
        StockSource::Own => Kind::NewBlock,
    }
}

/// The setups that the stock enters after `frame`, in order; the last one is
/// `to`. With no `frame` the program starts: the first one is the setup whose
/// block it starts on.
pub(crate) fn route(world: &World, frame: Option<&str>, to: Option<&str>) -> Vec<Option<String>> {
    let Some(name) = to else { return vec![None] };
    let way = match frame {
        None => from_the_start(world, name),
        Some(from) => between(world, from, name),
    };
    way.unwrap_or_else(|| vec![name.to_owned()]).into_iter().map(Some).collect()
}

/// Whether a clip from the block of `from` to the own block of `to` can leave
/// another stock than the block of `to` (#8911). A model that is all inside the
/// block of `from` is what the clip leaves.
pub(crate) fn blocks_differ(world: &World, from: Option<&str>, to: Option<&str>) -> bool {
    from.zip(to).is_some_and(|(from, to)| !old_copy::model_inside(world, from, to) && old_copy::differs(world, from, to))
}

fn from_the_start(world: &World, name: &str) -> Option<Vec<String>> {
    if !old_copy::is_old(world, Some(name)) {
        return None;
    }
    let mut way = vec![name.to_owned()];
    while setup_stock::uses_carried_stock(world, Some(&way[0])) {
        let Some(before) = setup_stock::previous(world, &way[0]) else { break };
        way.insert(0, before);
    }
    Some(way)
}

/// Each setup after `from`, when the one step from `from` to `name` gives a
/// different stock; `None` when it gives the same.
fn between(world: &World, from: &str, name: &str) -> Option<Vec<String>> {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let (a, b) = at(from).zip(at(name)).filter(|(a, b)| a + 1 < *b)?;
    let other = |i: usize| old_copy::own_other_block(world, &names[i - 1], &names[i]);
    let own_stock_between = (a + 1..b).any(|i| match kind(world, &names[i - 1], &names[i]) {
        Kind::NewBlock => true,
        Kind::Clip => other(i),
        Kind::Carry => false,
    });
    let last_differs = || match (kind(world, &names[b - 1], name), kind(world, from, name)) {
        (Kind::NewBlock, Kind::NewBlock) | (Kind::Clip, Kind::Clip) | (Kind::Carry, Kind::Carry) => false,
        (Kind::Clip, Kind::Carry) => other(b),
        // The own block of `name` is not read by a carry. While it is a right
        // copy, the clip to it gives the same stock.
        (Kind::Carry, Kind::Clip) => old_copy::is_old(world, Some(name)),
        _ => true,
    };
    (own_stock_between || last_differs()).then(|| names[a + 1..=b].to_vec())
}
