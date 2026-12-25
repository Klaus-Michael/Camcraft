//! Issues #5448 and #5695: law (c4)'s and law (c)'s stock convictions re-read against the stock's top
//! under the band, not the stock's highest point - the bound of
//! [`super::traverse_solids`] (#2121: the material over a plan region
//! stands no higher than the highest point of a closed mesh's facets
//! over it, each facet cut to the region, so a slope reads at its own
//! height there and not at its far end), read on the columns of the kerf
//! law. Our own design; no vendor material consulted.
//!
//! Law (c4) reads a column no move of the path has cut at
//! `VerifyContext::stock_top_z`, as the column law does: the highest
//! point of the stock and the part together. Where the stock under the
//! tool stands lower than that - the floor of a recess whose walls rise
//! above the setup's stock, a stepped casting, the low side of a tilted
//! block - a pass that runs under that height by more than the flute
//! length is convicted for a column that holds nothing so high: a level
//! pass 1 mm into such a floor on 3 mm of flute was named on every move.
//! [`acquit_kerf_by_stock_top`] re-reads the conviction the way
//! [`super::acquit_by_stock_top`] re-reads a dive (#1091) and
//! [`super::acquit_traverses_by_solids`] a traverse: each column's top
//! is the lower of the path's own rest and the highest the solids stand
//! over the column, and the conviction stands while law (c4) still names
//! the move on that reading.
//!
//! It only removes a conviction, and only a `ShankHit` on stock (`part:
//! false`) on an upright feed. A word on the part, a rapid's, a leaning
//! move's (the bound is read in plan) keeps its verdict.
//! - Law (c4)'s word, on a move it names on the path's own rest: it
//!   stands while (c4) still names the move on the capped reading.
//! - Law (c) gives a move one `ShankHit`, and (c4) adds none to a move
//!   law (c) named, so the word on a move may be law (c)'s as well. It
//!   stands unless every band wider than the cutter ends above the
//!   solids too, each band at its own height over the square that holds
//!   its disc.
//! - #5695: law (c)'s own word, on a move (c4) does not name. Law (c)
//!   holds an uncut column as material to the stock's highest point too,
//!   so a first pocket in the low part of a stepped stock given as a
//!   model was convicted on every move whose holder stood under the tall
//!   part, far from it. The same last clause re-reads it, and (c4) must
//!   not name the move on the capped reading either. Only in law (c)'s
//!   own domain - the modes [`super::kerf_reach`] reads, a move with no
//!   rotary turn that keeps its pose (law (c3) skipped the mid-turn sweep
//!   of a move law (c) named) and is no cycle's first move (the cycle
//!   depth law's word): elsewhere a stock word is another law's.
//!
//! A coarse model (#864/#904) may stand up to its excess `e` outside its
//! facets, sideways and up: a column reads the facets within `e` of it
//! and every top rises by `e`. Fails closed, as those re-reads do: with
//! no solids, a solid that is not one closed outward shell
//! ([`super::stock_top_shell`]), or an excess or tolerance that is not a
//! finite number, every conviction stands. A column no facet stands over
//! holds no material: the solids bound everything the op can meet.

use super::facet_grid::FacetGrid;
use super::kerf_reach::{arc_heights, buried, kerf_bands, stands_down};
use super::reach_points::{reach_points, reach_step};
use super::rest::Rest;
use super::stock_top_shell::closed_shell;
use super::types::{VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// `warns` without law (c4)'s and law (c)'s stock convictions that the
/// solids under the band do not bear out (see the module doc). `solids` are the closed meshes
/// that bound the material the op can meet - the stock and the part - in
/// the path's own frame; `bodies` as the verdict read them.
pub fn acquit_kerf_by_stock_top(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    solids: &[&[Triangle]],
    z_tol: f64,
    warns: &mut Vec<Warning>,
) {
    let e = cx.model_excess;
    if solids.is_empty() || !z_tol.is_finite() || !e.is_finite() || !solids.iter().all(|s| closed_shell(s)) {
        return;
    }
    if !warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })) {
        return;
    }
    let kerf = kerf_bands(cx);
    let e = e.max(0.0);
    let r = cx.tool.radius;
    let cutter = super::Cutter::judged(cx.tool, cx.cutter);
    // The bands law (c) judges upright: a length, and wider than the cutter.
    let wide: Vec<(f64, f64, f64)> =
        cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.2 > 0.0 && b.1 > r).collect();
    let (chord_tol, grow) = (cx.gouge_tol, cx.band_growth().max(e));
    let (kerf_step, wide_step) = (reach_step(r, &kerf, chord_tol), reach_step(r, &wide, chord_tol));
    let rest = Rest::new(path, cx, chord_tol, bodies);
    // #7492: the solids' facets near each column, built at the first ask.
    let grid = std::cell::OnceCell::new();
    let top_under = |q: Point2, r: f64| grid.get_or_init(|| FacetGrid::new(solids)).top_under(q, r);
    // The highest material the solids allow over q: no facet over it, none.
    let solid_top = |q: Point2| top_under(q, e + z_tol).map_or(f64::NEG_INFINITY, |t| t + e);
    // #5695: where a stock word not law (c4)'s is law (c)'s own (module doc).
    let turning = super::sweep::turning_moves(path);
    let law_c = |at: usize, m: &crate::cl::Move| {
        !stands_down(cx)
            && !wide.is_empty()
            && m.rotary.is_none()
            && turning.get(at).is_some_and(|&t| !t)
            && !path.cycles.iter().any(|c| c.first_move == at)
    };
    warns.retain(|w| {
        let Warning::ShankHit { at, part: false, .. } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        if m.kind == MoveKind::Rapid || m.axis.is_some_and(|a| !is_upright(&a)) {
            return true;
        }
        let own = |q: Point2| rest.surface_before(q, at);
        let in_stock = |q: Point2| rest.in_stock(q);
        if (!buried(m, cx, &kerf, (chord_tol, kerf_step), &own, &in_stock) && !law_c(at, m))
            || rest.failed_slice().is_some()
        {
            return true; // neither law (c4)'s word nor law (c)'s, or a slice failed
        }
        let capped = |q: Point2| own(q).min(solid_top(q));
        if buried(m, cx, &kerf, (chord_tol, kerf_step), &capped, &in_stock) {
            return true; // the solids bear it out
        }
        // The word may be law (c)'s too: its bands end above the solids, or it stands. Law
        // (c) reads an arc at its end's Z; a helix is asked at its own heights as well.
        !reach_points(m, chord_tol, wide_step).into_iter().chain(arc_heights(m, chord_tol)).all(|(p, z)| {
            wide.iter().all(|&(above, band_r, _)| {
                top_under(p, band_r + grow).is_none_or(|top| z + above >= top + e - z_tol)
            })
        })
    });
}
