//! Provenance: caller-thread preparation of the #6555 document stock prefix.

use std::collections::HashMap;
use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use super::super::ahead::Ahead;
use super::super::credit::raised;
use super::{Cutter, Kind, Plan, Run, State, key, store};
use crate::cl::Move;
use crate::schema::Toolpath;
use crate::stock_sim::carry::{Held, first_held};
use crate::stock_sim::{self, Backend, Dexel, Stock};

pub(in crate::rest) fn stage(world: &World, setup: Option<&str>, min_r: f64, ahead: &[Ahead]) -> Result<Option<Plan>, String> {
    collect(world, setup, min_r, ahead, true)
}

pub(in crate::rest) fn stage_rest(world: &World, setup: Option<&str>, min_r: f64, ahead: &[Ahead]) -> Result<Option<Plan>, String> {
    collect(world, setup, min_r, ahead, false)
}

fn collect(world: &World, setup: Option<&str>, min_r: f64, ahead: &[Ahead], verify: bool) -> Result<Option<Plan>, String> {
    #[cfg(test)]
    super::record_stage();
    if stock_sim::carry_engine() != Backend::Column || ahead.iter().any(|op| op.nose.is_some()) {
        return Ok(None);
    }
    let Some((root, cell)) = key::stock(world, setup, min_r) else { return Ok(None) };
    let bounds = verify.then(|| stock_sim::stock_box_xy(world, setup)).flatten();
    let entities: HashMap<_, _> = crate::setup::operation_order(world).into_iter().collect();
    let mut keys = Vec::new();
    let mut sources = Vec::new();
    let mut cap_runs = Vec::new();
    let mut batch = false;
    let mut prefix = root;
    for op in ahead.iter().filter(|a| a.cut) {
        let Some(&entity) = entities.get(&op.name) else { return Ok(None) };
        let cutter = Cutter::of(op);
        let found = entity.entity_view(world).try_get::<&Toolpath>(|path| {
            let moves = raised(&path.path.moves, op.lift);
            let moves = &*moves;
            prefix = key::next(prefix, op, path.path_sig(), moves);
            batch |= cutter.atom(moves).needs_column_batch_validation();
            if let Some(bounds) = bounds.filter(|_| !cutter.drill) {
                let moves: Vec<_> = moves.iter().filter(|m| Dexel::is_box_strip_candidate(m, bounds)).copied().collect();
                #[cfg(test)]
                super::record_move_copies(moves.len());
                if !moves.is_empty() {
                    cap_runs.push(Run { cutter, moves });
                }
            }
        });
        if found.is_none() {
            return Ok(None);
        }
        keys.push(prefix);
        sources.push((entity, cutter, op.lift));
    }
    if keys.is_empty() {
        return Ok(None);
    }
    let store = store::of(world);
    let left = store.deepest(Kind::Left, root, &keys, batch);
    let sure = verify.then(|| store.deepest(Kind::Sure, root, &keys, batch));
    let from = left.as_ref().map_or(0, |(i, _)| *i)
        .min(sure.as_ref().map_or(keys.len(), |s| s.as_ref().map_or(0, |(i, _)| *i)));
    let seed = if from == 0 {
        let Held::Plain(Stock::Column(dex)) = first_held(world, setup, min_r)? else { return Ok(None) };
        if dex.cell.to_bits() != cell.to_bits() || !dex.has_plain_column_history() {
            return Ok(None);
        }
        // The chain is plain columns of one setup (#8212): its prior
        // keeps no cut records; the tiles already carry each cut result.
        let mut dex = dex;
        dex.drop_cut_records();
        Some(Arc::new(dex))
    } else {
        None
    };
    let base = |hit: Option<(usize, State)>| {
        hit.or_else(|| seed.as_ref().map(|d| (0, Ok(Arc::clone(d)))))
            .ok_or("the stock chain has no base")
    };
    let left = base(left)?;
    let sure = sure.map(base).transpose()?;
    let mut runs = Vec::new();
    for &(entity, cutter, lift) in &sources[from..] {
        let Some(moves) = path_moves(world, entity, lift) else { return Ok(None) };
        runs.push(Run { cutter, moves });
    }
    Ok(Some(Plan { store, root, keys, left, sure, runs_from: from, runs, cap: bounds.map(|b| (b, cap_runs)), batch }))
}

/// The path of the column that the operation surely removed ([`raised`]).
fn path_moves(world: &World, entity: Entity, lift: f64) -> Option<Vec<Move>> {
    entity.entity_view(world).try_get::<&Toolpath>(|path| super::copy_moves(&raised(&path.path.moves, lift)))
}

/// Fill the original batch plan when the chain cannot model its input.
pub(in crate::rest) fn load_moves(world: &World, ahead: &mut [Ahead]) {
    let entities: HashMap<_, _> = crate::setup::operation_order(world).into_iter().collect();
    for op in ahead.iter_mut().filter(|a| a.cut) {
        op.moves = entities.get(&op.name).and_then(|&e| path_moves(world, e, op.lift)).unwrap_or_default();
    }
}
