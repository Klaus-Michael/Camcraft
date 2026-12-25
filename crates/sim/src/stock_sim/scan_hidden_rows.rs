//! Per-band row binning and occlusion judgment for the hidden-rest scan,
//! split from `scan_hidden.rs` by the 400-line law (#7588).
//! Provenance: ray crossings read as the union of the bodies (`solid_union`,
//! parity pairs of `solid_rest` where the facets disagree) judged by the
//! envelope's distance law, one row band at a time.

use super::super::scan_hidden_scope::{BoundaryScope, CellScope};
use super::super::scan_leave::lift_top;
use super::super::scan_reach::{Split, beyond};
use super::super::scan_turned::TurnedBand;
use super::{Frame, ScanBudget, Span, Stop};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::solid_rest::Claim;

/// Bin and judge the rows `ja..jb` from the facets `active` - the one
/// body the whole lattice and every band run (module law).
pub(super) fn judge_rows(
    f: &Frame,
    spans: &[Span],
    active: &[usize],
    stock_active: &[usize],
    (ja, jb): (usize, usize),
    budget: ScanBudget,
    work: &mut usize,
) -> Result<Split, Stop> {
    let nx = f.nx;
    let mut bins: Vec<Vec<Claim>> = (0..nx * (jb - ja)).map(|_| Vec::new()).collect();
    let mut claims = 0usize;
    for &k in active {
        let (Some(t), Some(Some((i0, i1, j0, j1)))) = (f.facets.get(k), spans.get(k)) else {
            continue;
        };
        for iy in (*j0).max(ja)..=(*j1).min(jb.saturating_sub(1)) {
            for ix in *i0..=*i1 {
                *work = work.saturating_add(1);
                let (cx, cy) = f.center(ix, iy);
                if let Some(cl) = crate::solid_rest::plane_claim(&t.a, &t.b, &t.c, cx, cy) {
                    bins[ix + (iy - ja) * nx].push(cl);
                    claims += 1;
                    if claims > budget.claims {
                        return Err(Stop::Claims);
                    }
                }
            }
            if *work > budget.work {
                return Err(Stop::Work(claims));
            }
        }
    }
    let stock_bins = f
        .stock
        .as_ref()
        .map(|sg| {
            sg.bin_rows(
                stock_active,
                (f.x0, f.y0, f.cell),
                nx,
                (ja, jb),
                budget,
                &mut claims,
                work,
            )
        })
        .transpose()?;
    let scope_bdy = f
        .scope
        .as_ref()
        .map(|sg| sg.boundary_mask((f.x0, f.y0, f.cell), nx, (ja, jb)));
    let mut out = Split::default();
    let mut hint = None;
    for iy in ja..jb {
        for ix in 0..nx {
            let idx = ix + (iy - ja) * nx;
            let bin = &bins[idx];
            if bin.is_empty() {
                continue;
            }
            let (cx, cy) = f.center(ix, iy);
            let cell_scope = f.scope.as_ref().map(|sg| {
                sg.classify_cell(
                    (f.x0, f.y0, f.cell),
                    (ix, iy),
                    (cx, cy),
                    scope_bdy.as_ref().is_some_and(|m| m[idx]),
                )
            });
            if matches!(cell_scope, Some(CellScope::Outside)) {
                continue;
            }
            let t = f.part[ix + iy * nx];
            if !t.is_finite() {
                continue; // the field sees nothing here; nor has this scan's ground
            }
            // #8129: the union of overlapping bodies, not their parity
            // pairs - a gap between two pairs there is solid part.
            let crate::solid_rest::Crossings::Paired(z) = crate::solid_union::union_crossings(bin, f.oriented) else {
                continue; // open shell: unknown never reports material
            };
            let bscope = match (&cell_scope, &f.scope) {
                (
                    Some(CellScope::Boundary { center_in, sub, bounds, witnesses }),
                    Some(sg),
                ) => Some(BoundaryScope {
                    scope: sg.scope(),
                    sub,
                    sub_bounds: *bounds,
                    center_in: *center_in,
                    witnesses,
                }),
                _ => None,
            };
            // Interval tops, high to low: the highest is the visible
            // surface; every lower one hides under a top above it.
            let chunks = z.as_chunks::<2>().0;
            for (k, c) in chunks.iter().enumerate() {
                let hi = c[1];
                // The part's next surface over this top: its recess's
                // roof (none known: infinite, and never an excuse).
                let roof = chunks.get(k + 1).map_or(f64::INFINITY, |n| n[0]);
                if hi >= t - f.floor {
                    continue; // not occluded: the ridge law already owns this top
                }
                // A top no upright pose of the ball can touch reads apart
                // (`scan_reach`), judged by the same law below. The ball is
                // the real one, not one grown by an allowance (#8072).
                let slot = if f.reach.is_some_and(|len| beyond(hi, roof, len, f.r - f.skin)) {
                    &mut out.beyond
                } else {
                    &mut out.rest
                };
                let best = slot.0;
                let stock_read = f
                    .stock
                    .as_ref()
                    .zip(stock_bins.as_ref())
                    .and_then(|(sg, sb)| {
                        sg.recess_thickness(
                            sb,
                            idx,
                            (ix, iy),
                            (hi, roof),
                            f.facets,
                            spans,
                            active,
                            stock_active,
                            bscope.as_ref(),
                            work,
                        )
                    });
                if stock_read.is_some_and(|(cap, _)| cap <= best) {
                    continue;
                }
                let (px, py) = stock_read
                    .and_then(|(_, pt)| pt)
                    .or_else(|| {
                        bscope
                            .as_ref()
                            .filter(|b| !b.center_in)
                            .and_then(|b| b.witnesses.first().copied())
                    })
                    .unwrap_or((cx, cy));
                let p = Point3::new(px, py, hi);
                // #1408, #2880: a top whose open recess the pass never
                // entered is another op's floor (`scan_turned`); one
                // the pass entered (or bridged) and stopped short of is
                // its rest (PR #1429 review).
                if f.band.is_some_and(|b| b.excuses(p, roof)) {
                    continue;
                }
                // The nearest ball center, exact (`scan_near`); a top
                // that cannot raise the worst is let go at its first
                // proof, which can never change the answer. A turning
                // path reads the top on its orbit too (#1408).
                let mut dmin = f.nearest(lift_top(p, bin, f.skin), best, &mut hint, work);
                for q in f.band.map(|b| b.turned(p)).unwrap_or_default() {
                    dmin = dmin.min(f.nearest(q, best, &mut hint, work));
                }
                // A turning op's leave is its promise (#1408, `scan_turned`).
                let leave = f.band.map_or(0.0, TurnedBand::leave);
                let rest = (dmin - (f.r - f.skin) - f.floor - leave).max(0.0);
                let rest = stock_read.map_or(rest, |(cap, _)| rest.min(cap));
                // #1408: a crease narrower than a turning nose is no
                // pass's of this insert (`scan_turned`), asked only
                // where it could raise the worst.
                if rest > best && f.band.is_some_and(|b| !b.touchable(p)) {
                    continue;
                }
                if rest > best {
                    *slot = (rest, Point2::new(px, py));
                }
            }
            if *work > budget.work {
                return Err(Stop::Work(claims));
            }
        }
    }
    Ok(out)
}
