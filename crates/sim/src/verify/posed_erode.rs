//! The cutter's core at a true depth (#8168): the points of a flat or
//! bull-nose flute stack that stand deeper than `a` inside it, as atoms.
//! A part point inside this core is more than `a` deep in the cutter in
//! the true (Euclidean) sense; a point outside it is `a` deep at most.
//!
//! The posed sweep (#7520) reads its leaning intervals on this core, not
//! on the cutter with its allowance taken off radially: the radial reading
//! of a sloped corner is the true depth over the sine of the slope, and a
//! pose swing that moves a point of the part by `s` moves its true depth
//! by `s` at most, its radial reading by up to `s` over that sine.
//!
//! Derivation: a ball of radius `a` about a point at radius `x`, height
//! `z` lies in a solid of revolution of profile rho iff
//! `x + sqrt(a^2 - h^2) <= rho(z + h)` for each `|h| <= a`: the meridian
//! section eroded by a disc. The flat or bull-nose section is a convex
//! quadrant rounded by its corner, `Q + D(cr)` with `Q = {x <= R - cr,
//! z >= cr}`, so its erosion by `a` is `Q + D(cr - a)` for `a <= cr` - the
//! same corner with radius `cr - a`, raised by `a`, on a flute `R - a` -
//! and `Q - D(a - cr)` past it: a square end `R - a` raised by `a`
//! (support functions of convex sets, Schneider, "Convex Bodies", 1.7).
//! The flute top is not a cutting face: it is not eroded, so the core can
//! only hold more than the cutter's true core, never less.
//!
//! Provenance: textbook morphology of convex sets (Minkowski sum and
//! erosion by a disc, Serra 1982; Schneider 2014); our own composition
//! with `probe::Atom`. No vendor source.

use super::probe::{Atom, Prof};

/// The core of the flute stack `atoms` at true depth `a`, from the tip;
/// `None` when the stack is not a flat end or a bull nose this law can
/// erode exactly (a pilot, a point, an undercut head, a body band), when
/// the flute ends inside the corner (`top < cr`: its top is a sharp rim
/// on the sloped corner, and a ball does not roll into it, so the core
/// would stop short of the rim by about `a` over the slope's sine - a
/// shipped round insert has corner 6 on flute 5), or when `a` leaves no
/// core. The caller then keeps the radial reading, which never reads less
/// than the core would; at a sharp rim it too undercounts the rim's dip,
/// which the caller reads apart (#8197, [`super::posed_dip`]).
pub(super) fn eroded(atoms: &[Atom], a: f64) -> Option<Vec<Atom>> {
    if !(a.is_finite() && a > 0.0) || atoms.iter().any(|t| t.cap || t.seat) {
        return None;
    }
    let (r, cr, top) = match atoms {
        [Atom { z0, z1, prof: Prof::Flat(r), .. }] if *z0 == 0.0 => (*r, 0.0, *z1),
        [Atom { z0, z1, prof: Prof::Bull { flat, cr }, .. }] if *z0 == 0.0 => (flat + cr, *cr, *z1),
        [Atom { z0, z1: zb, prof: Prof::Bull { flat, cr }, .. }, Atom { z0: zf, z1, prof: Prof::Flat(r), .. }]
            if *z0 == 0.0 && zb == zf && (flat + cr - r).abs() <= 1e-12 * r.max(1.0) && *zb == *cr =>
        {
            (*r, *cr, *z1)
        }
        _ => return None,
    };
    let fine = |v: f64| v.is_finite() && v >= 0.0;
    if !(fine(r) && fine(cr) && fine(top) && cr <= r && cr <= top && a < r && a < top) {
        return None;
    }
    let edge = |z0: f64, z1: f64, prof: Prof| Atom { z0, z1, prof, cap: false, seat: false };
    let mut core = Vec::with_capacity(2);
    if a < cr {
        // The corner `cr - a` about the same centre: its bottom at `a`.
        let knee = cr.min(top);
        core.push(edge(a, knee, Prof::Bull { flat: r - cr, cr: cr - a }));
        if top > knee {
            core.push(edge(knee, top, Prof::Flat(r - a)));
        }
    } else {
        core.push(edge(a, top, Prof::Flat(r - a)));
    }
    Some(core)
}

#[cfg(test)]
#[path = "posed_erode_tests.rs"]
mod tests;
