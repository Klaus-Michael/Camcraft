//! What stands of the stock in a setup with "Its own stock" in the same hold
//! (#8770). The rest reads such a setup as uncut, which is the safe side for a
//! path. A probe that states the work offset needs the real height: the part
//! was not moved, so the cuts of the setups before it are in it.
//!
//! [`cuts_behind_a_clip`] says which cuts count, for the stamp and for the
//! height, and the program sim itself cuts them: there is no second walk here.
//! - A suppressed operation is not in the program, so its cut is not there.
//! - A setup on another machine starts on its own block (#404), as the rest
//!   reads it: no cut crosses a machine change.
//!
//! Provenance: our own design; the walk is the one of the program sim.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{Entry, Segment, all_ahead, carry, passed};
use crate::rest::ahead::digest_of;
use crate::stock_sim::{Dexel, plan_ops, refuse_unjudged};

/// The setups that the stock of `setup` passes with the cuts of the program in
/// them, from the block that it is made of, when a cut stands behind a clip.
/// `None` when the rest chain reads the same stock, with its own refusals.
///
/// # Errors
/// A cut that a refused carry takes on its way to the clip.
fn cuts_behind_a_clip(world: &World, name: &str, setup: Option<&str>) -> Result<Option<Vec<Segment>>, String> {
    let in_program = |n: &str| crate::model::find_by_name(world, n).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let consumer = crate::setup::effective(world, setup);
    let ahead = all_ahead(world, name, false).into_iter().filter(|a| a.cut && a.setup != consumer && in_program(&a.name)).collect();
    let mut segments = passed(world, ahead, consumer);
    let (mut start, mut cut, mut behind_clip, mut refused) = (0, false, false, None);
    for i in 1..segments.len() {
        let (from, to) = (segments[i - 1].setup.as_deref(), segments[i].setup.as_deref());
        cut |= !segments[i - 1].ops.is_empty();
        let other_machine = || from.zip(to).is_some_and(|(from, to)| carry::one_machine(world, from, to).is_err());
        match carry::entry(world, from, to) {
            Ok(Entry::Clip) if !other_machine() => behind_clip |= cut,
            Ok(Entry::Carry(turn)) => segments[i].turn = Some(turn),
            Ok(entry) => match taken_along(world, from, to).filter(|_| matches!(entry, Entry::Clip)) {
                // The cuts go with the part to the other machine, by a carry
                // that nothing can judge.
                Some(why) => (behind_clip, refused) = (behind_clip | cut, refused.or(Some(why))),
                None => (start, cut, behind_clip, refused) = (i, false, false, None),
            },
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    match refused {
        Some(why) if behind_clip => Err(why),
        _ => Ok(behind_clip.then(|| segments.split_off(start))),
    }
}

/// The refusal of the carry that takes the part to the machine of `to`, when a
/// setup between the two takes what the one before it leaves.
fn taken_along(world: &World, from: Option<&str>, to: Option<&str>) -> Option<String> {
    let names = crate::setup::names(world);
    let at = |name: Option<&str>| names.iter().position(|n| Some(n.as_str()) == name);
    let way = names.get(at(from)?..=at(to)?)?;
    let change = way.windows(2).rfind(|w| carry::one_machine(world, &w[0], &w[1]).is_err())?;
    carry::entry(world, Some(&change[0]), Some(&change[1])).err()
}

/// The digest of the program ahead, when a cut ahead stands in the stock of
/// `setup` behind a clip; `None` when the rest chain reads the same stock.
pub fn clipped_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-standing-v1");
    let segments = cuts_behind_a_clip(world, name, setup).unwrap_or_else(|why| {
        h.write(why.as_bytes());
        Some(Vec::new())
    })?;
    for s in segments {
        h.write(format!("{:?}", s.turn).as_bytes());
        h.write_u64(digest_of(&s.ops));
        h.write(s.setup.as_deref().unwrap_or("").as_bytes());
        if crate::operation::write_setup_stock(world, s.setup.as_deref(), &mut h).is_none() {
            h.write_u8(0xfe);
        }
    }
    Some(h.finish())
}

/// The stock that the program sim enters `setup` with, where a cut stands
/// behind a clip; `None` as for [`clipped_digest`].
///
/// # Errors
/// Each refusal of the program sim.
pub fn standing_stock(world: &World, name: &str, setup: Option<&str>) -> Result<Option<Dexel>, String> {
    let Some(segments) = cuts_behind_a_clip(world, name, setup)? else { return Ok(None) };
    let into = segments.last().and_then(|s| s.setup.clone()).ok_or("no setup")?;
    let ops: Vec<_> = segments.iter().flat_map(|s| &s.ops).filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let planned = plan_ops(world, &ops)?;
    if planned.is_empty() {
        return Err("the simulation cuts no operation before this setup".into());
    }
    refuse_unjudged(&planned)?;
    carry::walk(world, &planned, Some(&into), false)?.held.into_tops().map(Some)
}
