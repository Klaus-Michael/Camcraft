//! The bore side's helix placement and earlier-band orbit crossing
//! check (split out of `contour_bore.rs` at the 400-line seam, #8810).
//!
//! Provenance: standard helical entry interpolation per public G-code
//! manuals and machining handbooks; the legality is the pocket ladders'
//! own (`entry::disc_clears`, `entry::dive_room`). No vendor material
//! consulted.

use crate::cl::{Move, MoveKind, PathBuilder, lattice};
use crate::entry::{disc_clears, dive_room, helix_about};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::arc_cross::seg_crosses_prior;
use super::arcs::ARC_FIT_TOL;
use super::contour_bore::{BoreStep, dist};
use super::contour_entry::Engage;
use super::descent::Lvl;
use super::descent_dive::dive_link;

/// The bore side's helix from `from` (M11.3): the orbit placed to close
/// ON the lead-in's start where a center a radius off it has the room, else
/// on the first cut a little along it, else on an earlier band's orbit that
/// still fits (#7158), else the floor's widest room with a link; radii down
/// to the minimum. A site that crosses a feed of an earlier band is passed
/// over ([`orbit_crosses`]). `None` (nothing posted) where none fits.
///
/// The site never depends on the level's own Z: a lower level starts at the
/// plane above (`BoreStep::opened`), which is open only under the orbit that
/// the level above flew. So each level of a band must take the same site.
#[allow(clippy::too_many_arguments)]
pub(super) fn helix_onto(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    along: &[Point2],
    pitch_of: &dyn Fn(f64) -> f64,
    leg: Point2,
    from: f64,
) -> Option<(Point2, Option<Point2>)> {
    let Engage { p, center, m, prior, .. } = *eng;
    let a = &p.links.approach;
    let BoreStep { e2, z, tz, .. } = *s;
    let fd = a.descent_feed(p.feed);
    for r in a.helix_radii(p.helix_radius) {
        let Some(t) = helix_turns(from - z, r, pitch_of(r)) else {
            continue;
        };
        let at_e = std::iter::once(e2).chain(along.iter().copied()).flat_map(|q| {
            (0..8).filter_map(move |k| {
                let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
                disc_clears(center, c, r + 1e-3).then_some((q, c))
            })
        });
        // #7158: an earlier band's own orbit, where it still fits: the
        // same circle descends through the column that band cleared.
        let earlier = earlier_orbits(prior, r).into_iter().filter(|&(_, c)| disc_clears(center, c, r + 1e-3));
        let room = std::iter::once_with(|| {
            dive_room(center, r + 1e-3).map(|c| {
                let d = Point2::new(c.x - r, c.y);
                (d, Point2::new(lattice(d.x + r), lattice(d.y)))
            })
        })
        .flatten();
        // The first site whose helix crosses no feed of an earlier band;
        // where every site does, the first one (the verifier names it).
        // Judged over the band's full depth, so each level answers the same.
        let top = (p.entry_top() + a.plunge_height.max(0.0)).min(p.clearance_z);
        let crosses = |&(d, c): &(Point2, Point2)| orbit_crosses(d, c, top, p.bottom_z, prior);
        let mut sites = at_e.chain(earlier).chain(room).peekable();
        let first = sites.peek().copied();
        let placed = if prior.is_empty() { first } else { sites.find(|s| !crosses(s)).or(first) };
        if let Some((d, c)) = placed {
            if leg.x != d.x || leg.y != d.y {
                b.push(MoveKind::Rapid, Point3::new(d.x, d.y, tz), None);
            }
            if r < p.helix_radius {
                b.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
            }
            b.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
            helix_about(b, d, c, from, z, t, fd, !a.helix_cw);
            return Some((d, dive_link(b, lvl, d, e2, z, m)));
        }
    }
    None
}

/// Does the circle about `c` through `d` cross a feed of `prior` at any
/// depth from `top` down to `bottom` (#7158)? Each chord is held over the
/// whole range, not over the turn that cuts it: the answer is the same for
/// each level of the band, and it never misses a crossing of one of them.
fn orbit_crosses(d: Point2, c: Point2, top: f64, bottom: f64, prior: &[Move]) -> bool {
    let mut orbit = PathBuilder::new(Point3::new(d.x, d.y, top));
    helix_about(&mut orbit, d, c, top, bottom, 1.0, 1.0, true);
    orbit.moves().iter().flat_map(|m| m.chords(ARC_FIT_TOL)).any(|(a0, a1)| seg_crosses_prior(a0, a1, top, bottom, prior))
}

/// The helix orbits of `prior` of radius `r` (#7158): `(start, center)`
/// of each descending arc, in move order, each start once. An orbit
/// flown again on its own circle and in its own sense crosses none of it.
fn earlier_orbits(prior: &[Move], r: f64) -> Vec<(Point2, Point2)> {
    let mut out: Vec<(Point2, Point2)> = Vec::new();
    for mv in prior {
        let Some(arc) = mv.arc.as_ref().filter(|_| mv.kind == MoveKind::Feed && mv.to.z < mv.from.z) else {
            continue;
        };
        let (d, c) = (Point2::new(mv.from.x, mv.from.y), Point2::new(arc.center.x, arc.center.y));
        if (dist(d, c) - r).abs() <= 1e-6 && !out.iter().any(|&(e, f)| e == d && f == c) {
            out.push((d, c));
        }
    }
    out
}
