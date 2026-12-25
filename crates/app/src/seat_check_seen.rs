//! What the document cannot judge, the user can check at the machine (#8305,
//! `seat_check`): the word that he did, and when it ends.
//! Provenance: our own design, the `Hang` word of a part that hangs in the jaws.

use std::hash::Hasher;

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::{Finding, Level, NOT_KNOWN, Scene, Steel, carriers, finding};
use crate::geometry::{Aabb, Triangle};
use crate::schema::FixtureDef;
use crate::{held_stock, model};

/// The user's word that the part hangs in the jaws with a gap under it: the
/// setup, and every number that the word was given for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hang {
    pub setup: String,
    pub at: Vec<f64>,
}

impl Hang {
    /// Is this the word for `now`? The numbers may differ by file dust only.
    #[must_use]
    pub fn stands_for(&self, now: &Hang) -> bool {
        self.setup == now.setup
            && self.at.len() == now.at.len()
            && self.at.iter().zip(&now.at).all(|(a, b)| (a - b).abs() <= 1e-4)
    }
}

/// The word that the user checked the seat of what stands in `setup` by eye.
/// It ends when the stock, a part or one of the fixtures changes: its place, its
/// own sizes, or the mesh that it was imported as.
pub(super) fn seen_word(world: &World, setup: &str, tagged: &[Steel]) -> Option<Hang> {
    let mut at = held_stock::signature(world, setup)?.to_vec();
    let corners = |b: Aabb| [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
    let shape = |name: &str| model::find_by_name(world, name).and_then(|e| model::facets_of(world, &e));
    for s in tagged {
        let (p, q) = (s.at.pos, s.at.rot);
        at.extend([p.x, p.y, p.z, q[0], q[1], q[2], q[3]]);
        at.extend(s.solid.map(corners).into_iter().flatten());
        at.extend(sizes(&s.def));
        at.extend(digest("", super::is_plain(&s.def).then(|| shape(&s.name)).flatten().as_deref()));
    }
    for (name, e) in model::model_entities(world).into_iter().filter(|(_, e)| crate::setup_align::is_part(world, e)) {
        at.extend(model::entity_world_aabb(world, &e).map(corners).into_iter().flatten());
        at.extend(digest(&name, shape(&name).as_deref()));
    }
    Some(Hang { setup: setup.to_owned(), at })
}

/// Two numbers that change with each size and choice of a fixture. The word itself
/// is not one of them, and neither is the word that a gap is right (#8329:
/// confirming a gap must not unconfirm a seat).
pub(super) fn sizes(def: &FixtureDef) -> [f64; 2] {
    digest(&format!("{:?}", FixtureDef { hangs: None, gap_word: None, ..def.clone() }), None)
}

/// Two numbers that change with `words` and with a mesh.
fn digest(words: &str, mesh: Option<&[Triangle]>) -> [f64; 2] {
    let mut h = std::hash::DefaultHasher::new();
    h.write(words.as_bytes());
    for p in mesh.into_iter().flatten().flat_map(|t| [t.a, t.b, t.c]) {
        for v in [p.x, p.y, p.z] {
            h.write_u64(v.to_bits());
        }
    }
    let key = h.finish();
    [f64::from((key >> 32) as u32), f64::from(key as u32)]
}

/// The stock is known to one grid cell only: what is further off than that has
/// its finding in `out`. The steel that has the part (`holders`) and fits within
/// the cell is held until the user compared the model with the machine. `within`:
/// what differs there, for him to read first.
pub(super) fn within_a_cell(s: &Scene, holders: &[String], within: &[Finding], out: &mut Vec<Finding>) {
    // A height cannot be confirmed over a face that is read to a cell.
    out.iter_mut().filter(|f| f.setup == s.setup && f.level == Level::Hold).for_each(|f| f.hang = None);
    let has_it = |t: &Steel| {
        if holders.is_empty() { carriers::has_top(&t.def) && carriers::under_the_piece(s, t) } else { holders.contains(&t.name) }
    };
    // Only a hold stands in for this hold: a warning on the same steel is one more
    // doubt, not an answer.
    let named = |t: &Steel| out.iter().any(|f| f.level == Level::Hold && f.setup == s.setup && f.fixture == t.name);
    let judged = s.tagged.iter().filter(|t| has_it(t) && !named(t));
    let more: Vec<Finding> = judged
        .filter_map(|t| {
            let differs = within.iter().find(|f| f.fixture == t.name && f.level == Level::Hold).map_or("no difference", |f| f.what.as_str());
            let what = format!(
                "it fits the stock to one grid cell, and the side faces of that stock are read to {:.3} mm only. Measured: {differs}. In the model it stands at Z {:.3} mm",
                s.held.cell(),
                t.at.pos.z
            );
            unless_seen(finding(&t.name, &s.setup, &s.held.from, Level::Hold, NOT_KNOWN, what), s.word.as_ref(), t)
        })
        .collect();
    out.extend(more);
}

/// `f` with `word` for an answer; `None` when `steel` has that word.
pub(super) fn unless_seen(mut f: Finding, word: Option<&Hang>, steel: &Steel) -> Option<Finding> {
    f.hang = word.cloned();
    let said = steel.def.hangs.as_ref().zip(word).is_some_and(|(said, now)| said.stands_for(now));
    (!said).then_some(f)
}

/// A part over a carrier, and no jaws in the setup have it.
const NOT_GRIPPED: &str = "fixture_not_gripped";

impl Finding {
    /// Is the word of the user here that something which is not in the model holds the part?
    #[must_use]
    pub fn held_unseen(&self) -> bool {
        self.hang.is_some() && self.kind == NOT_GRIPPED
    }
}

/// `f` on carrier `t` with its word. The part hangs only in jaws (`holders`). With none
/// in the setup, the word is that something which is not in the model has the part, and
/// the post keeps a warning.
pub(super) fn unless_held(s: &Scene, mut f: Finding, t: &Steel, holders: &[&Steel]) -> Option<Finding> {
    if !holders.is_empty() || f.hang.is_none() {
        return s.unless_said(f, t);
    }
    f.kind = NOT_GRIPPED;
    // Not the word of a part that hangs in jaws, which an older file can have.
    if let Some(word) = &mut f.hang {
        word.at.push(-1.0);
    }
    s.unless_said(f.clone(), t).or_else(|| {
        let what = format!("{}. By your word, something that is not in the model holds the part", f.what);
        Some(s.unchecked(&t.name, what))
    })
}
