//! The questions to the steel of one setup (`seat_check`): each kind of
//! workholding by its own rule, then who carries the piece.
//! Provenance: our own design over the rules of its sibling files.

use super::{Finding, Scene, Steel, carriers, other, vise_seat};

/// Judge the steel in `s`. The names of what has the piece: the vises, chucks
/// and plates with a mod vise.
pub(super) fn steel(s: &Scene, out: &mut Vec<Finding>) -> Vec<String> {
    // What can hold the piece besides a vise: a chuck, or a mod vise under it.
    let chuck_of = |t: &Steel| t.def.accessory.clone().filter(crate::accessory::chuck::is_chuck);
    let mod_vise = |t: &Steel| {
        let blocks = |o: &Steel| o.def.mod_jaw.is_some() && o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name);
        t.def.plate.plate.is_some() && s.tagged.iter().any(blocks) && carriers::under_the_piece(s, t)
    };
    let gripped = s.tagged.iter().any(|t| chuck_of(t).is_some() || mod_vise(t));
    let laid = s.tagged.iter().any(|t| carriers::carry(&t.def) != carriers::Carry::Never && carriers::under_the_piece(s, t));
    let (vises, mut holders) = vise_seat::judge_all(s, gripped || laid);
    out.extend(vises);
    for t in &s.tagged {
        if let Some(a) = chuck_of(t) {
            out.extend(other::chuck(s, t, &a));
            holders.push(t);
        } else if let Some(plate) = t.def.plate.plate.as_ref().filter(|_| mod_vise(t)) {
            out.extend(other::mod_vise(s, t, plate));
            holders.push(t);
        }
    }
    out.extend(carriers::judge(s, &holders));
    out.extend(carriers::stack(s));
    holders.iter().map(|t| t.name.clone()).collect()
}
