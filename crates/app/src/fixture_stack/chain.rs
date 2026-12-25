//! The chain of seats under a fixture (#8329): one rule says when a contact
//! clears a gap. The rule can only be wrong on the safe side.
//!
//! **The rule.** A gap under a fixture is held, unless the same fixture rests
//! with a flat, level face on something that stands on the table, directly or
//! through such contacts only, and the fixture under the gap is shown to stand
//! in the same way. In doubt it is held, and the user can confirm.
//!
//! - Nothing else clears a gap: no line, no slope, no pin that reaches in, no
//!   area, and no guess about which of two fixtures is the upper one.
//! - A fixture stands on the table when it rests on nothing, touches nothing
//!   and has no gap to anything, and when each other such fixture of the same
//!   stack starts at the same height beside it. A pin that hangs in a bore, or
//!   goes through its plate, is in the plan of the plate: it ends no chain.
//! - A clamp and a jaw ([`super::stands`]) end no chain.
//!
//! Provenance: our own design; a graph walk (textbook reachability) over
//! plain shop practice, a stack of workholding that stands on the table.

use super::pair::{self, Dist};
use super::plan::over;
use super::{CONTACT_TOL, Steel, stands};

/// One judged fixture and what is under it.
#[derive(Default)]
struct Node {
    /// It rests on these.
    seats: Vec<usize>,
    /// It rests on these, touches them, reaches into them or has a gap to them.
    under: Vec<usize>,
    /// These go all the way through it, and it does not rest on them.
    through: Vec<usize>,
    /// Each gap, the best reading first and then the smallest.
    gaps: Vec<(usize, Dist)>,
    /// The budget ended before these were read.
    unread: Vec<usize>,
}

/// A fixture that is held.
pub(super) struct Held {
    pub(super) i: usize,
    /// The gap that the hold names first, then each other one.
    pub(super) gaps: Vec<(usize, f64)>,
    pub(super) unread: Vec<usize>,
    /// It rests on these, and none of them is shown to stand.
    pub(super) rests: Vec<usize>,
}

fn node(all: &[Steel], i: usize, pairs: &mut usize) -> Node {
    let mut n = Node::default();
    for k in (0..all.len()).filter(|&k| k != i) {
        let Some(here) = pair::read(&all[i], &all[k], pairs) else {
            n.unread.push(k);
            continue;
        };
        if here.seat || here.into || here.gap.is_some() {
            n.under.push(k);
        }
        let (a, b) = (&all[i].solid, &all[k].solid);
        if here.into && b.min.z < a.min.z && b.max.z > a.max.z {
            n.through.push(k);
        }
        if here.seat {
            n.seats.push(k);
        }
        n.gaps.extend(here.gap.map(|g| (k, g)));
        n.gaps.extend(here.also.iter().map(|&mm| (k, Dist::Level(mm))));
    }
    n.gaps.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    n
}

/// Each fixture that `next` leads to from `i`, without `i` unless a way goes
/// back to it.
fn reach(nodes: &[Option<Node>], i: usize, next: fn(&Node) -> &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut at = Some(i);
    let mut read = 0;
    while let Some(k) = at {
        for &t in nodes[k].as_ref().map_or(&[][..], next) {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        at = out.get(read).copied();
        read += 1;
    }
    out
}

/// Each fixture that is held, from `first` down. `said` tells if the user
/// confirmed one.
pub(super) fn held(all: &[Steel], first: Vec<usize>, pairs: &mut usize, said: impl Fn(&Held) -> bool) -> Vec<Held> {
    let mut nodes: Vec<Option<Node>> = all.iter().map(|_| None).collect();
    let mut todo = first;
    let mut next = 0;
    while let Some(&i) = todo.get(next) {
        next += 1;
        if !stands(&all[i].def) {
            continue;
        }
        let n = node(all, i, pairs);
        for &k in n.under.iter().chain(&n.unread) {
            if !todo.contains(&k) {
                todo.push(k);
            }
        }
        nodes[i] = Some(n);
    }

    let hangs = |i: usize| nodes.iter().flatten().any(|n| n.through.contains(&i));
    let on_table = |i: usize| !hangs(i) && nodes[i].as_ref().is_some_and(|n| n.under.is_empty() && n.unread.is_empty());
    let grounded = |i: usize| {
        let ends: Vec<usize> = reach(&nodes, i, |n| &n.under).into_iter().filter(|&k| on_table(k)).collect();
        let beside = |a: &Steel, b: &Steel| (a.solid.min.z - b.solid.min.z).abs() <= CONTACT_TOL && !over(&a.solid, &b.solid);
        reach(&nodes, i, |n| &n.seats).iter().any(|k| ends.contains(k) && ends.iter().all(|e| e == k || beside(&all[*k], &all[*e])))
    };
    let mut out: Vec<Held> = Vec::new();
    for &i in &todo {
        let Some(n) = &nodes[i] else { continue };
        // A low plate that a bolt or a post goes through is no end of a chain,
        // so nothing compares it with the end: a gap over it stays.
        let clear = |k: usize| on_table(k) || grounded(k);
        let rests = !n.gaps.is_empty() && grounded(i);
        let gaps: Vec<(usize, f64)> = n.gaps.iter().filter(|(k, _)| !(rests && clear(*k))).map(|&(k, g)| (k, g.mm())).collect();
        if !gaps.is_empty() || !n.unread.is_empty() {
            out.push(Held { i, gaps, unread: n.unread.clone(), rests: n.seats.clone() });
        }
    }
    // One wrong height makes one hold: a fixture that rests on a held one
    // waits for its answer. When the user confirms the lower one, the upper
    // one is asked with its own distance, so one word never covers two.
    let open: Vec<usize> = out.iter().filter(|h| !h.gaps.is_empty() && !said(h)).map(|h| h.i).collect();
    let below = |i: usize| reach(&nodes, i, |n| &n.seats);
    out.retain(|h| !h.unread.is_empty() || !below(h.i).iter().any(|k| *k != h.i && open.contains(k) && !below(*k).contains(&h.i)));
    out
}
