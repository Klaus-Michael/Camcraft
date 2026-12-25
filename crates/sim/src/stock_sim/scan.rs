//! Split from `stock_sim.rs` by M5.0.1; structure only.

use super::kernel::{MAX_CELLS_PER_AXIS, StockError, part_surface};
use super::scan_arc::ScanArc;
use super::field_lathe::LatheAxis;
use super::scan_hidden::{hidden_rest, HiddenRest, ScanBudget};
use super::scan_turned::TurnedBand;

#[path = "scan_path.rs"]
mod path;
pub(super) use path::{center_segments_tagged, dist_pt_seg3};

use crate::cl::Move;
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

/// The centre path: segments, the XY arc piece each one stands for
/// (`scan_arc`; `None` for a straight one), and their ring ids.
pub(super) type CenterPath = (Vec<(Point3, Point3)>, Vec<Option<ScanArc>>, Vec<u32>);

/// The envelope verdict for a finishing path (M2.2a), on a stated
/// lattice, measured not assumed. Two truths, each read by the law
/// that is exact for it. Gouge is facet truth (M5.2 E): the exact
/// distance from each model triangle to each instant's ball center,
/// and `r` minus it where positive - a surface standing inside the
/// swept envelope. A column floor cannot say that honestly (it is
/// inflated by 1/cos on tilts, blind on walls, and convicts a pass
/// running legitimately under an overhang); two convex sets can.
/// Rest is distance truth at RIDGES: a
/// model surface point that stands within the pass's promise band
/// (`r + tol + floor` of at least two chords the center path ran
/// over) or that the pass FLANKS (the nearest feet of two passes on
/// opposite sides of it within one ball diameter, a ball able to touch
/// it - M13.8, #212, `ridge_scan`), and how far outside every ball it
/// stood. Two band
/// contacts is exactly what "this op rolled a stepdown ladder over
/// you" promises, so what stands outside both is scallop left on the
/// pass's own word; the band alone caps that word at `tol` (a point
/// inside it is within `tol` of a ball), so the flank is what lets
/// a too-wide spacing convict. A point with one graze (a lone ring's annulus,
/// the box's footprint square) or none (a flat shelf, the crown
/// above the top ring, untouched walls) was never promised anything
/// by this pass: its leftover is rest machining's jurisdiction
/// (M2.3), law there, not a silence here. Gating rest by "this pass
/// cut this column" instead was tried and is dead code - a ball
/// reaching a column's surface is the same event as a center standing
/// within `r + floor` of that point (prove it: `cut <= t + floor`
/// rearranges to `dist^2 <= (r + floor)^2`), so it can never report
/// above tolerance. Proved, not observed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnvelopeReport {
    /// Worst depth by which the model surface stood INSIDE the swept
    /// envelope (`r - distance`, and a path that buried its centers in
    /// material reads the saturation value `r` - as deep as a distance
    /// measurement can say). 0.0 when the envelope never reached the
    /// surface. Not a trench depth: the column's "how far below the
    /// wanted surface" phrasing died with the column law (M5.2 E).
    pub gouge_mm: f64,
    /// Worst distance the model surface stood OUTSIDE the swept
    /// envelope at a ridge the pass promised to roll over (two band
    /// contacts; single grazes and untouched columns are law, not
    /// this number). M2.2d: the union with the solid truth - material
    /// standing hidden under an occluding top grows this number too,
    /// measured by the same distance law. The union is in the FIELD
    /// only; the ridge predicate above is untouched by it.
    pub rest_mm: f64,
    /// Worst distance the model surface stood outside every ball at a
    /// point the pass FLANKED (M13.8 B / M13.9 / #212, `ridge_scan`):
    /// the nearest feet of two passes on opposite sides within one
    /// ball diameter, a tangent ball able to touch it, no band contact. The spacing's own scallop -
    /// a quality reading, kept apart from `rest_mm` (which `Envelope`
    /// convicts on) so it can be reported without blocking. 0.0 when
    /// no flanked point stood outside the band.
    pub scallop_mm: f64,
    /// XY of the worst flanked point, `scallop_mm`'s place.
    pub scallop_at: Point2,
    /// The lattice's cell size, so a caller can state the
    /// quantization floor of these numbers honestly.
    pub cell: f64,
    /// XY of the largest single deviation.
    pub at: Point2,
    /// Whether the hidden-rest half was judged (M13.1): over its
    /// budget the scan answers `OverBudget` and `rest_mm` speaks for
    /// the ridge law alone - "not judged", never a zero that reads
    /// like "no rest".
    pub hidden: HiddenRest,
    /// Worst depth of material hidden under the part's own roof where no
    /// upright pose of the ball can touch it (`envelope_scan_upright`,
    /// `scan_reach`), read by the hidden half's law and kept OUT of
    /// `rest_mm`: what stands there is not this pass's rest. 0.0 for every
    /// other scan.
    pub beyond_reach_mm: f64,
    /// XY of the worst `beyond_reach_mm` point.
    pub beyond_reach_at: Point2,
}

/// The envelope verdict for a ball-mill path: the moves carry TIP
/// positions (the whole codebase's convention) and a ball's tip sits
/// `r` under its center, so the centers are the tips lifted by `r`.
pub fn envelope_scan(facets: &[Triangle], moves: &[Move], r: f64, tol: f64) -> Result<EnvelopeReport, StockError> {
    envelope_scan_lift(facets, moves, r, tol, r, ScanBudget::SHIPPED, (None, 0.0, 0.0), None, None, None)
}

/// `envelope_scan` with the setup stock solid (#5617): hidden tops under an
/// overhang only count rest up to the stock thickness standing in their recess.
pub fn envelope_scan_with_stock(facets: &[Triangle], stock: Option<&[Triangle]>, moves: &[Move], r: f64, tol: f64) -> Result<EnvelopeReport, StockError> {
    envelope_scan_lift(facets, moves, r, tol, r, ScanBudget::SHIPPED, (None, 0.0, 0.0), stock, None, None)
}

/// `envelope_scan_with_stock` scoped to a target XY region (`picks` / `area` /
/// `do_not_touch`): gouge verification still checks the full model while
/// hidden-rest checks only columns inside `scope`.
pub fn envelope_scan_with_stock_scope(
    facets: &[Triangle], stock: Option<&[Triangle]>, scope: Option<&Region>, moves: &[Move], r: f64, tol: f64,
) -> Result<EnvelopeReport, StockError> {
    envelope_scan_lift(facets, moves, r, tol, r, ScanBudget::SHIPPED, (None, 0.0, 0.0), stock, None, scope)
}

/// `envelope_scan` under a stated hidden-rest budget (M13.1): the
/// same verdict, with the budget a caller can name - and a test can
/// shrink to watch the scan say "not judged".
pub fn envelope_scan_within(facets: &[Triangle], moves: &[Move], r: f64, tol: f64, budget: ScanBudget) -> Result<EnvelopeReport, StockError> {
    envelope_scan_lift(facets, moves, r, tol, r, budget, (None, 0.0, 0.0), None, None, None)
}

/// The same law for a path whose positions ARE the envelope centers
/// (M5.2 E): a turning generator walks its nose CENTER along the
/// offset, so the mill's `+r` tip lift would tilt every ball off the
/// skin it rode - exactly `r·(1 - 1/cos n̂_z)` INTO a face whose
/// material stands above it (the chamfer's phantom gouge) and the same
/// depth OUT of every face tilting the other way (a blindness no
/// passing test showed, because a vacuous clean passes). One
/// convention per kind, chosen by the caller that knows the kind.
pub fn envelope_scan_centers(facets: &[Triangle], moves: &[Move], r: f64, tol: f64) -> Result<EnvelopeReport, StockError> {
    envelope_scan_turned(facets, moves, r, tol, (None, 0.0))
}

/// `envelope_scan_centers` for a turning path whose spindle is known
/// (#1408, `scan_turned`): the hidden-rest half reads each hidden top
/// on its orbit about `axis`, excuses one outside the axial band the
/// nose centres travel or one the nose (grown by the op's `leave`)
/// cannot touch, and lets `leave` stand. `(None, _)` is
/// `envelope_scan_centers`, bit for bit.
pub fn envelope_scan_turned(
    facets: &[Triangle], moves: &[Move], r: f64, tol: f64, (axis, leave): (Option<LatheAxis>, f64),
) -> Result<EnvelopeReport, StockError> {
    envelope_scan_lift(facets, moves, r, tol, 0.0, ScanBudget::SHIPPED, (axis, leave, 0.0), None, None, None)
}

/// The one body every scan above runs; `reach` is an upright ball's
/// body length (`scan_reach`), `None` for every law before it.
#[allow(clippy::too_many_arguments)]
pub(super) fn envelope_scan_lift(
    facets: &[Triangle],
    moves: &[Move],
    r: f64,
    tol: f64,
    center_lift: f64,
    budget: ScanBudget,
    (axis, leave, skin): (Option<LatheAxis>, f64, f64),
    stock: Option<&[Triangle]>,
    reach: Option<f64>,
    scope: Option<&Region>,
) -> Result<EnvelopeReport, StockError> {
    if !(r.is_finite() && r > 0.0) {
        return Err(StockError::Invalid(format!(
            "envelope ball radius {r} is not finite-positive"
        )));
    }
    if !tol.is_finite() {
        return Err(StockError::Invalid(format!(
            "envelope tolerance {tol} is not finite"
        )));
    }
    let tol = tol.max(0.0);
    let (mut bx0, mut by0, mut bx1, mut by1) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for t in facets {
        for v in [t.a, t.b, t.c] {
            if !(v.x.is_finite() && v.y.is_finite() && v.z.is_finite()) {
                return Err(StockError::Invalid("model has a non-finite vertex".into()));
            }
            bx0 = bx0.min(v.x);
            bx1 = bx1.max(v.x);
            by0 = by0.min(v.y);
            by1 = by1.max(v.y);
        }
    }
    if stock.is_some_and(|s| s.iter().any(|t| !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()))) {
        return Err(StockError::Invalid("stock model has a non-finite vertex".into()));
    }
    if facets.is_empty() || bx1 <= bx0 || by1 <= by0 {
        return Ok(EnvelopeReport::default()); // no footprint to measure on
    }
    // One eighth of the tool radius sees a scallop the tolerance must
    // keep; the floor and the span growth keep the grid honest on
    // dust motes and stadiums alike (MAX_CELLS discipline, applied
    // before allocation, never after).
    let mut cell = ((r - skin) * 0.125).max(1e-4); // #7409: the real ball's (`scan_leave`)
    cell = cell.max((bx1 - bx0) / 1023.0).max((by1 - by0) / 1023.0);
    let margin = r + cell;
    let (x0, y0) = (bx0 - margin, by0 - margin);
    let nx = (((bx1 - bx0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    let ny = (((by1 - by0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    if nx > MAX_CELLS_PER_AXIS || ny > MAX_CELLS_PER_AXIS {
        return Err(StockError::Invalid(format!(
            "envelope grid would be {nx}x{ny} cells; at most {MAX_CELLS_PER_AXIS} per axis"
        )));
    }
    // The arc tessellation of the measurement: the generator's own
    // chord law - every XY shortcut keeps tolerance/4 (the march law,
    // the ring law) - so the scan's discretization error never
    // outweighs the promise it is measuring. A cell-derived budget
    // was tried: at the r/8 lattice it shortens an arc by a sagitta
    // of cell/4, which exceeds the tol + floor gate itself, and a
    // tangential ring's chords then dig a phantom trench the emitted
    // G2 arc never cut. This budget only ever tightens the yardstick:
    // the machine follows the true arc, chord or not. Since #413 the
    // chords only index: every distance is read off the arc piece each
    // one stands for (`scan_arc`), so this budget sizes pieces, not
    // error.
    let chord_tol = (tol * 0.25).max(1e-9);
    let (segs, arcs, rings) = center_segments_tagged(moves, center_lift, chord_tol);
    let part = part_surface(facets, x0, y0, cell, nx, ny);
    let floor = cell * cell / (2.0 * (r - skin)); // the sagitta one cell can hide
    let mut rep = EnvelopeReport {
        cell,
        at: Point2::new(0.0, 0.0),
        ..Default::default()
    };
    let mut worst = 0.0f64;
    // Gouge: the facet truth (M5.2 E). Every model triangle against
    // every ball-center instant, by the exact distance of two convex
    // sets - no column, no floor, no height field in the verdict. A
    // flush ride reads 0 by construction (distance == r); a tangent
    // chamfer ride under its own top cap reads 0, because no ball
    // ever reached inside the cap's facets; and the r/2 mixup still
    // reads its ~3 mm, because distance is the whole story. The Dexel
    // sweep that answered this question before is dead in the scan -
    // it inflated tilts by 1/cos, saw nothing on walls, and convicted
    // legitimate under-passes, and no column reading can be fixed
    // into honesty from those.
    let (gouge, gouge_at) = super::gouge::facet_gouge(facets, &segs, &arcs, r, x0, y0, cell, nx, ny)?;
    rep.gouge_mm = gouge;
    if gouge > worst {
        worst = gouge;
        rep.at = gouge_at;
    }
    // Rest: the distance truth at ridges - surface points the center
    // path passed by twice inside the promise band, or FLANKED within
    // one ball diameter (M13.8, #212, `ridge_scan`). The band is what the
    // stepdown law swore, so a point outside every ball there is this
    // path's own failure, while a once-grazed or never-touched point
    // is another op's job (the law above). The band alone could never
    // report above tolerance (a point inside it is within `tol` of a
    // ball by construction - the same proof as the dead column gate);
    // the flank reads past it: a point with feet on opposite sides is
    // between two passes, and what stands outside every ball there is
    // the spacing's own scallop - unless no ball could touch the point
    // at all (a crease narrower than the ball), which is excused.
    let lat = super::ridge_scan::Lattice { part: &part, x0, y0, cell, nx, ny };
    let ridge = super::ridge_scan::ridge_rest(facets, &segs, &arcs, &rings, &lat, (r, tol, floor, skin));
    rep.rest_mm = ridge.rest_mm;
    if let Some(at) = ridge.rest_at
        && ridge.rest_mm > worst
    {
        rep.at = at;
    }
    // Its own reading, never `rest_mm` (M13.9): scallop over
    // tolerance is a quality defect, reported beside the envelope
    // verdict, not folded into what blocks the post.
    rep.scallop_mm = ridge.scallop_mm;
    rep.scallop_at = ridge.scallop_at;
    // Solid truth behind the height field (M2.2d): material tops the
    // visible surface OCCLUDES - a ceiling's shadow over a floor -
    // judged by this same distance law. The union lives in the FIELD:
    // the ridge numbers above stand as computed, predicate untouched.
    // #1408: a turning path's hidden tops read as the turning work
    // sees them (`scan_turned`); a mill's band is `None`.
    let band = axis.and_then(|a| TurnedBand::of(a, &segs, facets, (r, leave, tol)));
    match hidden_rest(
        facets,
        &segs,
        &arcs,
        &part,
        (x0, y0, cell),
        nx,
        ny,
        r,
        (floor, skin),
        budget,
        band.as_ref(),
        stock,
        reach,
        scope,
    ) {
        Ok(split) => {
            let (hidden, hidden_at) = split.rest;
            if hidden > rep.rest_mm {
                rep.rest_mm = hidden;
                rep.at = hidden_at;
            }
            (rep.beyond_reach_mm, rep.beyond_reach_at) = split.beyond;
        }
        Err(unjudged) => rep.hidden = unjudged, // said by name, never a zero
    }
    Ok(rep)
}

// ---- M2.3 stage A: the program-level sim ------------------------------
