//! The planar ladder's helix entry placement (moved out of `descent.rs`
//! for the 400-line law, #5612): the orbit closes on the pass start where
//! some center a radius off it has the orbit's room, else at the floor's
//! widest room. Provenance: helical interpolation as public G-code manuals
//! describe it; the room laws are this crate's (`entry::disc_clears`,
//! `entry::dive_room`). No vendor material consulted.

use crate::cl::lattice;
use crate::entry::{disc_clears, dive_room};
use crate::geo2d::{Point2, Region};
use crate::links::helix_turns;

use super::descent::{Hel, Lvl};
use super::descent_pass_room::{along_pass, links_to};
use super::levels::{Cert, Motion};

/// The helix onto `e`: placed so its orbit closes ON `e` (M11.3 - no
/// link, no second dive) where some center a radius off `e` has the
/// orbit's room, else at the floor's widest room with a link to `e`.
/// Radii from the op's down to the user's minimum.
pub(super) fn plan_helix(
    l: &Lvl,
    e: Point2,
    z: f64,
    from: f64,
    pitch_of: impl Fn(f64) -> f64,
    m: &Motion,
) -> Result<Hel, &'static str> {
    if let Some(disk) = m.ring_links.as_ref().and_then(|rl| rl.circular) {
        // The tangent law joins the orbit onto a ring start `e`; at the
        // disc centre - a bore's sweep-pass start (#3756) - it has no
        // tangent by definition, and the room law below places it.
        let rho = (e.x - disk.center.x).hypot(e.y - disk.center.y);
        if rho > 1e-12 {
            return super::circular::circular_flat::plan_helix(&disk, e, z, from, pitch_of, m);
        }
    }
    let room: &Region = l.cen.room();
    let mut why = "the widened disc fits nowhere at this level";
    for r in m.links.approach.helix_radii(m.helix_radius) {
        let Some(t) = helix_turns(from - z, r, pitch_of(r)) else {
            why = "the helix pitch asks too many turns";
            continue;
        };
        if let Cert::RingDisk { center, radius, .. } = l.cen {
            if let Some(c) = super::circular_helix::tangent_center(*center, *radius, e, r) {
                return Ok(Hel { start: e, center: c, turns: t, r, from, link_arc: None });
            }
            why = "no helix fits inside this ring with a chord long enough to post";
            continue;
        }
        // On the pass start, else on the first pass a little along it
        // (linked back to the start at depth on the pass's own line).
        let starts = std::iter::once(e).chain(along_pass(l, m).into_iter().filter(|&q| links_to(l, q, e)));
        for q in starts {
            for k in 0..8 {
                let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
                if disc_clears(room, c, r + 1e-3) {
                    return Ok(Hel { start: q, center: c, turns: t, r, from, link_arc: None });
                }
            }
        }
        // The found point is the orbit's CENTER; the dive starts at its
        // near side, `rh` west - one radius of center-room certifies the
        // whole swept tube exactly (`entry::dive_room`).
        if let Some(c) = dive_room(room, r + 1e-3) {
            let s = Point2::new(lattice(c.x - r), lattice(c.y));
            let center = Point2::new(lattice(s.x + r), lattice(s.y));
            return Ok(Hel { start: s, center, turns: t, r, from, link_arc: None });
        }
    }
    Err(why)
}
