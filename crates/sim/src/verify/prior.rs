//! Issue #96 review: law (d)'s vertical dives read the stock the setup's earlier operations left standing (the re-machining rest grid), not only the raw block - our own reading of the shop rule "never traverse through uncut stock" on the dexel model; no vendor material consulted.

use super::reach_points::{reach_points, reach_step};
use super::types::{VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// `warns` without the convictions of vertical rapids DOWN that the
/// program ahead of this operation already made safe. Law (d) judges a
/// vertical dive against `min(this op's own cuts before it, the stock
/// top)` at its column; the operations ahead of it in the same setup
/// have cut too, and their rest grid `prior` is the third term of that
/// min. So a conviction stands exactly while the dive also ends below
/// the prior surface - an acquittal by the prior is the same verdict
/// the column law would give with the prior in its min.
///
/// Read conservatively: the prior surface under a dive is the HIGHEST
/// grid column the tool's disc of radius `tool_r` covers (the whole
/// footprint must have been cut, not just the centre); cells off the
/// grid are outside the stock (air); a disc that covers no cell, or a
/// cell whose height is not a number, leaves the conviction standing -
/// an unknown prior is the raw stock. Lateral rapids keep every
/// conviction: only the vertical dive's verdict is re-read here.
pub fn acquit_by_prior(path: &Toolpath, prior: &Columns<'_>, tool_r: f64, z_tol: f64, warns: &mut Vec<Warning>) {
    warns.retain(|w| {
        let Warning::RapidInStock { at } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let vertical_down = m.kind == MoveKind::Rapid && dx * dx + dy * dy <= z_tol * z_tol && m.to.z < m.from.z;
        if !vertical_down {
            return true;
        }
        match prior_surface(prior, Point2::new(m.to.x, m.to.y), tool_r) {
            Some(top) => m.to.z < top - z_tol,
            None => true,
        }
    });
}

/// `warns` without the convictions of law (d3), the feed plunge depth
/// (#3679), that the program ahead of this operation already made
/// safe. Law (d3) judges a feed descent against this op's own rest
/// floor - the surface its cuts before the dive left, capped at the
/// raw stock top - and the operations ahead of it in the same setup
/// have cut too: their grid `prior` is a third term of that floor's
/// min, the same acquittal [`acquit_by_prior`] gives a dive. A
/// conviction stands exactly while the dive's own bite also reaches
/// deeper than one stepdown below the prior surface.
///
/// Read conservatively, the dive's own rules: the prior surface under
/// the disc is the HIGHEST grid column of the read below (the whole
/// footprint must have been cut), and a dive whose tip
/// ends within one stepdown of that surface cannot convict at any
/// sample - the bite's floor is the lesser of the move's start, the
/// op's own floor and the prior's, and `lift_at` is never negative.
/// A prior that cannot be read (`None`) leaves the conviction
/// standing, and `!(.. <= ..)` reads a limit no number can read as no
/// acquittal - the law's own fail-closed form.
///
/// The disc reads the columns whose centre lies a cell half-diagonal
/// inside its rim ([`prior_plunge_surface`], #7281): a column at the rim
/// holds a height the grid cannot place inside or outside the disc, and
/// beside a wall it holds the wall's, which a tangent descent does not
/// cut. The read can miss a rim bite of up to a half-diagonal plus half
/// a cell (one cell diagonal at worst), and only on a grid of at most an
/// eighth of the radius; a coarser grid keeps the full-radius read.
pub fn acquit_plunge_by_prior(path: &Toolpath, prior: &Columns<'_>, tool_r: f64, z_tol: f64, warns: &mut Vec<Warning>) {
    warns.retain(|w| {
        let Warning::PlungeTooDeep { at, limit_mm, .. } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let feed_descent = m.kind != MoveKind::Rapid
            && dx * dx + dy * dy <= z_tol * z_tol
            && m.to.z < m.from.z - z_tol;
        if !feed_descent {
            return true; // not the plunge law's shape: keep the word
        }
        // The `partial_cmp` form is the law's own fail-closed
        // `!(.. <= ..)`: a limit no number can read is no acquittal.
        match prior_plunge_surface(prior, Point2::new(m.to.x, m.to.y), tool_r) {
            Some(top) => (top - m.to.z).partial_cmp(&(limit_mm + z_tol)).is_none_or(|o| o.is_gt()),
            None => true,
        }
    });
}

/// `warns` contains only the output of `reach::band_reach` and of law
/// (c4) (`kerf_reach`, #5448), before the engine joins it with the other
/// laws. Remove law (c)'s shank and holder
/// convictions that the material standing before this operation cannot
/// make. Law (c) holds a
/// part sample as material up to the stock top - it cannot know how high
/// the part stands there - so beside any wall a band below that top
/// convicts on every pass, whatever the program ahead cleared over it: a
/// deep bore under air an earlier rough (or a carried stock) already
/// cleared convicted on every level. The program ahead's grid `prior`
/// bounds every material from above, the part's included: at each point
/// law (c) reads ([`reach_points`]), a band whose bottom stands over the
/// HIGHEST prior column under its whole disc - the flutes' own kerf
/// included - meets nothing there. A conviction stands while any band at
/// any point does not, on a rapid or a leaning move, on a move that
/// changes the held pose (its mid-turn sweep was not asked), on a cycle's first
/// move (the cycle depth law's word, not the band law's), and wherever
/// [`prior_surface`] cannot read a disc that stands over columns - an
/// unknown prior is the raw stock. A disc wholly past the stock is not
/// unknown ([`past_the_stock`]): out there no column holds material, raw
/// or cut, so a contour that runs off the block's edge keeps its
/// acquittal for the stretch where its holder is over what the program
/// ahead cleared. The grid reads as the rapid law's acquittal reads it: a
/// sliver thinner than a cell between two cut column centres is below it.
///
/// Law (c4)'s bands in the kerf (#5448) read this path's own rest, raw
/// stock wherever the path did not cut, so they are read again with each
/// column's top the lower of that rest and the prior's column there
/// (`bodies` as the verdict read them): a conviction stands while they
/// still meet a top above the flutes. A point off the prior's grid is
/// read as law (c)'s re-read reads a disc there: wholly past the stock
/// it is air, at the grid's rim the boundary column answers - a body
/// carried in smaller than the declared block leaves air round it.
pub(super) fn acquit_reach_by_prior(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    prior: &Columns<'_>,
    z_tol: f64,
    warns: &mut Vec<Warning>,
) {
    let cutter = super::Cutter::judged(cx.tool, cx.cutter);
    let r = cx.tool.radius;
    // The bands law (c) judges upright: a length, and wider than the cutter.
    let bands: Vec<(f64, f64, f64)> =
        cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.2 > 0.0 && b.1 > r).collect();
    let (chord_tol, grow) = (cx.gouge_tol, cx.band_growth());
    let step = reach_step(r, &bands, chord_tol);
    let kerf = super::kerf_reach::kerf_bands(cx);
    let kerf_step = reach_step(r, &kerf, chord_tol);
    let rest = (!kerf.is_empty() && warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })))
        .then(|| super::rest::Rest::new(path, cx, chord_tol, bodies));
    // A move that changes the held pose keeps its conviction (#5381
    // review): law (c3) skipped its mid-turn sweep (or dropped the
    // sweep's stock word) because law (c) had convicted it, and the
    // upright test below reads only the END pose - a return home from
    // a lean swings the holder through material outside this disc.
    let turning = super::sweep::turning_moves(path);
    // Exact O(1) upper bound across the entire prior grid: when every finite
    // column in `prior` sits at or below `global_top` (and no column is
    // unknown or laid), any band at height >= global_top + z_tol clears all
    // prior material without scanning thousands of cells per sample point.
    // The outer move shortcut is strictly limited to straight moves (where Z
    // is monotonic between endpoints); arcs still sample `reach_points`.
    let global_top = prior.grid().and_then(|d| crate::stock_sim::sure_top(d, None));
    // #7104: a band over its disc's block maxima is over the disc itself.
    let blocks = super::prior_bound::BlockMax::new(prior);
    warns.retain(|w| {
        let Warning::ShankHit { at, .. } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        if turning.get(at).is_none_or(|&t| t) {
            return true;
        }
        if m.kind == MoveKind::Rapid || m.axis.is_some_and(|a| !is_upright(&a)) || path.cycles.iter().any(|c| c.first_move == at) {
            return true;
        }
        let over = (m.arc.is_none()
            && m.from.z.is_finite()
            && m.to.z.is_finite()
            && global_top.is_some_and(|g| {
                bands.iter().all(|&(above, _, _)| m.from.z.min(m.to.z) + above >= g + z_tol)
            }))
            || reach_points(m, chord_tol, step).iter().all(|&(p, z)| {
            bands.iter().all(|&(above, band_r, _)| {
                if let Some(g) = global_top
                    && z + above >= g + z_tol
                {
                    return true;
                }
                let rad = band_r + grow;
                let over = |top: f64| z + above >= top + z_tol;
                if blocks.as_ref().and_then(|b| b.bound(prior, p, rad)).is_some_and(over) {
                    return true;
                }
                match prior_surface(prior, p, rad) {
                    Some(top) => over(top),
                    // No column centre under the disc. Wholly past the
                    // stock it is over air; with its rim in a boundary
                    // cell it answers to that cell, read one cell out.
                    None => past_the_stock(prior, p, rad) || prior_surface(prior, p, rad + prior.cell()).is_some_and(over),
                }
            })
        });
        !over
            || rest.as_ref().is_some_and(|rest| {
                let top = |q: Point2| {
                    let own = rest.surface_before(q, at);
                    let ahead = match prior_surface(prior, q, 0.0) {
                        None if past_the_stock(prior, q, 0.0) => Some(f64::NEG_INFINITY),
                        None => prior_surface(prior, q, prior.cell()),
                        t => t,
                    };
                    ahead.map_or(own, |t| own.min(t))
                };
                super::kerf_reach::buried(m, cx, &kerf, (chord_tol, kerf_step), &top, &|q| rest.in_stock(q))
                    || rest.failed_slice().is_some()
            })
    });
}

/// Whether the disc (q, r) stands wholly past the prior's columns: q's
/// own cell is not one, and no column's centre lies within a cell of
/// the disc. Cells off the grid are outside the stock (air), so a band
/// over such a disc has nothing under it to meet - which is not the
/// same word as a disc [`prior_surface`] cannot read. The cell of
/// margin keeps the edge conservative: a disc whose rim stands in a
/// boundary cell short of its centre is not past the stock, and the
/// acquittal reads that cell instead. Input that is not a number is not
/// air either: `false`, the conviction's side.
fn past_the_stock(dex: &Columns<'_>, q: Point2, r: f64) -> bool {
    let cell = dex.cell();
    if !(r.is_finite() && r >= 0.0 && cell > 0.0 && q.x.is_finite() && q.y.is_finite()) {
        return false;
    }
    if dex.col(q).is_some() {
        return false;
    }
    let o = dex.origin();
    let reach = r + cell;
    let rr = reach + cell * 0.5;
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0);
    let hi = |v: f64, o: f64, n: usize| ((v + rr - o) / cell).ceil().min(n as f64);
    let (ix0, ix1) = (lo(q.x, o.x), hi(q.x, o.x, dex.nx()));
    let (iy0, iy1) = (lo(q.y, o.y), hi(q.y, o.y, dex.ny()));
    let r2 = reach * reach;
    let (mut iy, mut ix);
    iy = iy0;
    while iy < iy1 {
        ix = ix0;
        while ix < ix1 {
            let c = dex.center(ix as usize, iy as usize);
            let (ex, ey) = (c.x - q.x, c.y - q.y);
            if ex * ex + ey * ey <= r2 && dex.col(c).is_some() {
                return false;
            }
            ix += 1.0;
        }
        iy += 1.0;
    }
    true
}

/// The highest material the prior stock holds under the disc (q, r):
/// `None` when the disc covers no column or a height is unreadable.
/// Issue #89: drilling's reach, R-plane and holder laws read the same
/// conservative surface the rapid law does. Read through the column
/// seam (#585, M7.3): a rest grid or a field stock answers alike.
pub fn prior_surface(dex: &Columns<'_>, q: Point2, r: f64) -> Option<f64> {
    visit_disc_columns(dex, q, r, 0.0, |_d2, z| z)
}

/// The highest prior column under the disc (q, r), for the plunge
/// acquittal (#7281): each column whose centre lies within `r` less the
/// cell half-diagonal (so the whole column lies inside the disc), plus q's own
/// column (a disc narrower than a cell still stands on one). A column at
/// the rim is below the grid's resolution: its material can stand
/// outside the disc, as a wall's does beside a tangent descent. The read
/// tests column centres, so a standing column can reach up to a
/// half-diagonal plus half a cell inside the rim along a grid axis (one
/// cell diagonal on a diagonal) and stay out of the read; material that
/// reaches farther in stands in a column of the read. A grid coarser
/// than an eighth of the radius (`auto_cell`'s own law) does not resolve
/// the rim at all: there the full-radius [`prior_surface`] read stays.
/// `None` as [`prior_surface`] gives it, and for a radius that is not a
/// number.
fn prior_plunge_surface(dex: &Columns<'_>, q: Point2, r: f64) -> Option<f64> {
    if !(r.is_finite() && r >= 0.0) {
        return None;
    }
    // A grid coarser than an eighth of the radius does not resolve the
    // rim: keep the full-radius read there (the safe side).
    if dex.cell() > r * 0.125 + 1e-9 {
        return prior_surface(dex, q, r);
    }
    let inner = (r - dex.cell() * std::f64::consts::FRAC_1_SQRT_2).max(0.0);
    visit_disc_columns(dex, q, inner, 0.0, |_d2, z| z)
}

/// The minimum ball-tip height over the prior stock under a ball of
/// radius `r` centred laterally at `q` (#5837): each column within
/// horizontal reach `r` (conservatively widening `d` inward by the cell
/// half-diagonal) places a bottom-hemisphere constraint
/// `tip_z >= z_col - (r - sqrt(r^2 - d_min^2))`. Returns `None` when
/// no column lies in range or any height is unreadable.
pub fn prior_ball_surface(dex: &Columns<'_>, q: Point2, r: f64) -> Option<f64> {
    let cell = dex.cell();
    let pad = cell * std::f64::consts::FRAC_1_SQRT_2;
    let r2 = r * r;
    visit_disc_columns(dex, q, r, pad, |d2, z| {
        let d_min = (d2.sqrt() - pad).max(0.0);
        if d_min >= r {
            z - r
        } else {
            z - (r - (r2 - d_min * d_min).max(0.0).sqrt())
        }
    })
}

fn visit_disc_columns(
    dex: &Columns<'_>,
    q: Point2,
    r: f64,
    pad: f64,
    needed_tip: impl Fn(f64, f64) -> f64,
) -> Option<f64> {
    let cell = dex.cell();
    if !(r.is_finite() && r >= 0.0 && cell > 0.0 && q.x.is_finite() && q.y.is_finite()) {
        return None;
    }
    let o = dex.origin();
    let reach = r + pad;
    // Every cell whose centre lies in the padded disc, plus q's own
    // cell (a disc narrower than a cell still stands on one).
    let rr = reach + cell * 0.5;
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0);
    let hi = |v: f64, o: f64, n: usize| ((v + rr - o) / cell).ceil().min(n as f64);
    let (ix0, ix1) = (lo(q.x, o.x), hi(q.x, o.x, dex.nx()));
    let (iy0, iy1) = (lo(q.y, o.y), hi(q.y, o.y, dex.ny()));
    let mut top: Option<f64> = dex.col(q).map(|(ix, iy)| dex.top_at(ix, iy));
    let r2 = reach * reach;
    let (mut iy, mut ix);
    iy = iy0;
    while iy < iy1 {
        ix = ix0;
        while ix < ix1 {
            let c = dex.center(ix as usize, iy as usize);
            let (ex, ey) = (c.x - q.x, c.y - q.y);
            let d2 = ex * ex + ey * ey;
            if d2 <= r2
                && let Some((cx, cy)) = dex.col(c)
            {
                let z = dex.top_at(cx, cy);
                if z.is_nan() {
                    return None;
                }
                let tip = needed_tip(d2, z);
                top = Some(top.map_or(tip, |t| t.max(tip)));
            }
            ix += 1.0;
        }
        iy += 1.0;
    }
    top.filter(|t| !t.is_nan())
}

/// Like [`prior_surface`], but reads retained continuous carried spans on a
/// column grid when available so an undercut air gap or cut-through overhang
/// is seen as air rather than a single column top (#5622). A record-free
/// prior of a laid bar reads its tiles against the bar's analytic floor, so
/// a through hole is air and not a phantom cone top below the underside
/// (#8703). Falls back to [`prior_surface`] (fail-closed) when no finite
/// continuous history is present, an exact ray exceeds its budget, or the
/// grid is not a laid cylinder.
pub fn prior_material_top(dex: &Columns<'_>, q: Point2, r: f64, z_slack: f64) -> Option<f64> {
    if let Some(Ok(top)) = dex.grid().and_then(|g| g.carried_top_in_disk(q, r, z_slack)) {
        return top;
    }
    if let Some(top) = dex.grid().and_then(|g| g.record_free_top_in_disk(q, r)) {
        return top;
    }
    prior_surface(dex, q, r)
}

#[cfg(test)]
#[path = "prior_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "prior_plunge_tests.rs"]
mod plunge_tests;

#[cfg(test)]
#[path = "prior_record_free_tests.rs"]
mod record_free_tests;
