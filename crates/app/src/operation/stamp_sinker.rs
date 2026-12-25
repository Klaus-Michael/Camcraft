//! Sinker EDM burn and side-burn stamp terms (#541, #543, #544, #545, #546),
//! split from `stamp.rs` by the 400-line law (#7588).
//! Provenance: our own staleness digest design (`stamp`).

use std::hash::Hasher;

use super::*;

pub(super) fn write(
    world: &World,
    op_name: &str,
    setup: Option<&str>,
    params: &OpParams,
    h: &mut impl Hasher,
) {
    let wf = |h: &mut dyn Hasher, v: f64| h.write(&v.to_bits().to_le_bytes());
    // #541: the sinker burn places its tip one spark gap above the floor,
    // read from the setup machine's condition - a re-stated gap (or a
    // condition gone) is a different burn, marked Stale through here.
    // (The electrode itself - kind and face width - is `stamp_tool`'s.)
    // #544: so is a re-stated orbit list or maximum orbit radius.
    if let OpParams::SinkerBurn(p) = params {
        h.write(b"sinker-gap");
        match super::super::sinker_op::burn_gap(world, setup, p) {
            Ok(g) => wf(h, g),
            Err(e) => h.write(e.as_bytes()),
        }
        // #543: a rough or finish reads its condition's undersize, and a
        // finish the rough it follows - a re-stated undersize, or a
        // rough added, removed or re-sized, is a different judgement.
        if let Some(read) = super::super::sinker_pass::read_pass(world, op_name, setup, p) {
            h.write(b"sinker-pass");
            match read {
                Ok(r) => {
                    wf(h, r.undersize);
                    if let Some((name, u)) = r.rough {
                        h.write(name.as_bytes());
                        wf(h, u);
                    }
                }
                Err(e) => h.write(e.as_bytes()),
            }
        }
        // #546: and the condition's stated wear rate - a re-stated rate
        // is a different (compensated) burn. Nothing when unstated.
        if let Some(r) = super::super::sinker_wear_op::condition_wear(world, setup, p) {
            h.write(b"sinker-wear");
            wf(h, r);
        }
    }
    // #545: the side burn's gap too, behind its allowance law.
    if let OpParams::SinkerSideBurn(p) = params {
        h.write(b"sinker-side-gap");
        match super::super::sinker_side_op::side_gap(world, setup, p) {
            Ok(g) => wf(h, g),
            Err(e) => h.write(e.as_bytes()),
        }
    }
}
