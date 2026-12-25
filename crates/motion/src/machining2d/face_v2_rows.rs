//! The rows of the V2 Face (#4885): the envelope of the tool centres, the
//! region and the air beside the stock ends, the row guide of the kernel
//! and the order of the rows (zigzag, from the low edge). Every number
//! here is read back by the checks of `face_v2_stock` and the tests.
//! Provenance: our own design record `docs/decisions/4885-v2-face.md`;
//! zigzag (direction-parallel) rows as in Held, On the Computational
//! Geometry of Pocket Machining (1991); the facing practice of public
//! machining handbooks (rows run past the stock, the first row hangs over
//! the low edge).

use camcraft_pathkernel::entry::Area;
use camcraft_pathkernel::guide::{Curve, Family, GuideChoice, GuidePlanner, GuideSet, RowPlanner, RowsChoice};
use camcraft_pathkernel::order::{OrderedSet, StartSide};
use camcraft_pathkernel::plan::Cut;
use camcraft_pathkernel::{KernelRegion, Loop, MaterialSide, PlanarRegion, PlanePoint, Region, ToolShape, Verdict, WorkPlane};

use crate::machining2d::face::GenError;
use crate::machining2d::v2_shared::{named, refused};
use crate::geo2d::Point2;

/// The air (mm) that the first and the last point of a row keep from the stock.
pub(super) const AIR_MARGIN: f64 = 1.0;
/// The tolerance (mm) of the row guide.
const GUIDE_TOL: f64 = 0.001;
/// The relative slack of the stepover that the guide gets, so that `N - 1` gaps of one pitch are not read as `N`:
/// the regions are kept on a lattice of one micron, which moves a row by up to 0.5 um.
const PITCH_SLACK: f64 = 1e-6;
/// How far (mm) the lattice of the kernel can move a row from its exact place: each check of the rows allows it.
pub(super) const LATTICE_TOL: f64 = 1e-6;

/// The rows of one Face: `n` rows, `pitch` apart, in the rectangle of the tool centres.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    /// The stock rectangle `[x0, y0, x1, y1]`.
    pub stock: [f64; 4],
    /// The full swept radius, the flat radius and the air margin.
    pub r: f64,
    pub f: f64,
    pub g: f64,
    pub n: usize,
    pub pitch: f64,
    /// The stepover that the operation asks for: no row may take more.
    pub step: f64,
}

impl Layout {
    /// The rectangle of the tool centres `[u_lo, v_lo, u_hi, v_hi]`: the rows
    /// run from `AIR_MARGIN` past the swept disc at each end; the first row
    /// hangs over the low edge, so it takes one pitch and not the whole disc.
    pub(super) fn centres(&self) -> [f64; 4] {
        let [x0, y0, x1, y1] = self.stock;
        [x0 - self.r - self.g, y0 + self.pitch - self.r, x1 + self.r + self.g, y1 - self.f]
    }

    /// The `(y, x_from, x_to)` of each row of `cuts`, in the order cut.
    pub(super) fn rows_of(cuts: &[Cut]) -> Vec<(f64, f64, f64)> {
        cuts.iter()
            .filter_map(|c| {
                let pts = c.curve().pts();
                Some((pts.first()?.at().y, pts.first()?.at().x, pts.last()?.at().x))
            })
            .collect()
    }
}

/// The rows for the stock `stock`, a tool of swept diameter `d` and flat
/// width `flat`, and the stepover `step`. The step is held to the flat here,
/// and the pitch is the most even one that fits.
pub(super) fn layout(lead: &str, stock: [f64; 4], d: f64, flat: f64, step: f64) -> Result<Layout, GenError> {
    let [x0, y0, x1, y1] = stock;
    let (w, l) = (y1 - y0, x1 - x0);
    if !(stock.iter().all(|v| v.is_finite()) && w > 1e-6 && l > 1e-6) {
        return Err(refused(lead, "needs a stock with a width and a length: the area to face has no width"));
    }
    if !(flat.is_finite() && flat > 0.0 && d.is_finite() && d >= flat - 1e-9) {
        return Err(refused(lead, "needs a flat end mill or a face mill with a known flat cutting width"));
    }
    if step > flat + 1e-9 {
        return Err(refused(lead, &format!("stepover {step:.3} mm exceeds the flat cutting width {flat:.3} mm of this tool")));
    }
    let (r, f) = (0.5 * d, 0.5 * flat);
    let delta = r - f;
    let rows = ((w + delta) / step - 1e-9).ceil().max(2.0);
    if !(rows.is_finite() && rows <= 100_000.0) {
        return Err(refused(lead, "needs more rows than it plans (100000): use a larger stepover"));
    }
    Ok(Layout { stock, r, f, g: AIR_MARGIN.min(r), n: rows as usize, pitch: (w + delta) / rows, step })
}

fn rect_loop(lead: &str, [x0, y0, x1, y1]: [f64; 4]) -> Result<Loop, GenError> {
    named(lead, Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]))
}

/// The air beside the stock ends: tool-centre places whose disc keeps half the
/// air margin from the stock, from the rows' own ends outward and over the
/// whole height of the rows. The centre area itself is never air.
pub(super) fn air(lead: &str, l: &Layout) -> Result<Area, GenError> {
    let [x0, _, x1, _] = l.stock;
    let [u_lo, v_lo, u_hi, v_hi] = l.centres();
    let (lo, hi) = (v_lo - l.r, v_hi + l.r);
    let left = rect_loop(lead, [u_lo - l.r, lo, x0 - l.r - 0.5 * l.g, hi])?;
    let right = rect_loop(lead, [x1 + l.r + 0.5 * l.g, lo, u_hi + l.r, hi])?;
    let region = named(lead, Region::new(vec![left, right]))?;
    named(lead, Area::new(region))
}

/// The kernel region of the rows: the rectangle of the tool centres, its
/// loop as the stock edge, the air beside the stock ends, no keep-out.
pub(super) fn region(lead: &str, l: &Layout, plane: WorkPlane, tool: ToolShape, air: &Area) -> Result<KernelRegion, GenError> {
    let ring = rect_loop(lead, l.centres())?;
    let centre = named(lead, Region::new(vec![ring.clone()]))?;
    let p = PlanarRegion::new(plane, centre, MaterialSide::Inside, Vec::new(), vec![ring], air.region().clone(), Region::empty(), tool);
    Ok(KernelRegion::Planar(named(lead, p)?))
}

/// The rows of `region`, ordered low to high, the first one in the direction
/// `climb` gives and each next one the other way (zigzag). The curves are the
/// guide's own, each only turned; the order set checks that.
pub(super) fn cuts(lead: &str, l: &Layout, region: &KernelRegion, climb: bool) -> Result<Vec<Cut>, GenError> {
    let choice = named(lead, RowsChoice::new(0.0, l.pitch * (1.0 + PITCH_SLACK), false))?;
    let guide = match named(lead, RowPlanner.guide(region, &GuideChoice::Rows(choice), GUIDE_TOL))? {
        Verdict::Done { out, fallbacks, .. } if fallbacks.is_empty() => out,
        Verdict::Done { .. } | Verdict::Incomplete { .. } => return Err(refused(lead, "could plan only part of the rows, or only by a fallback")),
        Verdict::Refused(r) => return Err(refused(lead, &format!("is refused: {r}"))),
    };
    let mut curves: Vec<Curve> = Vec::new();
    for (i, c) in guide.curves().iter().enumerate() {
        let pts = c.pts();
        let (a, b) = (pts.first(), pts.last());
        let (Some(a), Some(b)) = (a, b) else { return Err(refused(lead, "found a row with no point")) };
        if pts.len() != 2 || (a.at().y - b.at().y).abs() > 1e-9 || c.family() != Family::Row || c.closed() {
            return Err(refused(lead, "found a row that is not one straight piece along X"));
        }
        let to_plus = (i % 2 == 0) == climb;
        let mut run: Vec<PlanePoint> = pts.to_vec();
        if (a.at().x < b.at().x) != to_plus {
            run.reverse();
        }
        curves.push(named(lead, Curve::new(run, None, false, c.k(), Family::Row))?);
    }
    check_rows(lead, l, &guide, &curves)?;
    curves.into_iter().map(|c| named(lead, Cut::new(c, None))).collect()
}

/// The rows must be `n` in number, one pitch apart, from the first to the
/// last centre line, and be the guide's curves, only turned.
fn check_rows(lead: &str, l: &Layout, guide: &GuideSet, curves: &[Curve]) -> Result<(), GenError> {
    let [_, v_lo, _, v_hi] = l.centres();
    let ys: Vec<f64> = curves.iter().filter_map(|c| c.pts().first()).map(|p| p.at().y).collect();
    let even = ys.windows(2).all(|w| (w[1] - w[0] - l.pitch).abs() < 2.0 * LATTICE_TOL && w[1] - w[0] <= 2.0 * l.f + 1e-9);
    let ends = ys.first().is_some_and(|y| (y - v_lo).abs() < LATTICE_TOL) && ys.last().is_some_and(|y| (y - v_hi).abs() < LATTICE_TOL);
    if l.pitch > l.step + 1e-9 || l.pitch > 2.0 * l.f + 1e-9 {
        return Err(refused(lead, "found rows that are farther apart than the stepover or the flat"));
    }
    if ys.len() != l.n || !even || !ends {
        return Err(refused(lead, &format!("found rows that are not evenly spread over the stock ({} rows for {}, pitch {:.4}, first Y{:.4} for Y{v_lo:.4}, last Y{:.4} for Y{v_hi:.4})", ys.len(), l.n, l.pitch, ys.first().copied().unwrap_or(f64::NAN), ys.last().copied().unwrap_or(f64::NAN))));
    }
    let start = curves.first().and_then(|c| c.pts().first()).map_or(Point2::new(0.0, 0.0), PlanePoint::at);
    named(lead, OrderedSet::new(guide, curves.to_vec(), start, StartSide::Outside)).map(|_| ())
}

/// The first obstacle that the assembly can touch along the rows, as text; `None` when all keep clear. The reach is
/// read on the rows as emitted (their true ends and lines), so a row that the guide grew by its tolerance is read as
/// it is. An obstacle reaches the bands whose lowest point at the lowest cut is under its top: the cutter, then the
/// shank and the holder, each with its own radius. Exact contact counts as touching. Nothing is dropped for lying
/// inside the stock rectangle: a part or a fixture standing there is read as it is.
pub(super) fn obstacle_in_reach<'a>(l: &Layout, cuts: &[Cut], obstacles: &[super::Obstacle], bands: impl Iterator<Item = &'a super::Band> + Clone, lowest: f64) -> Option<String> {
    let pts: Vec<_> = cuts.iter().flat_map(|c| c.curve().pts().iter().map(|q| q.at())).collect();
    let (u_lo, u_hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.x), b.max(q.x)));
    let (v_lo, v_hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.y), b.max(q.y)));
    let [sx0, sy0, sx1, sy1] = l.stock;
    obstacles.iter().find_map(|o| {
        let [x0, y0, z0, x1, y1, z1] = o.bx;
        let band = bands.clone().filter(|b| lowest + b.lo < z1 - 1e-6).max_by(|a, b| a.r.total_cmp(&b.r))?;
        let reach = band.r.max(l.r);
        let (dx, dy) = ((x0 - u_hi).max(u_lo - x1).max(0.0), (y0 - v_hi).max(v_lo - y1).max(0.0));
        if dx.hypot(dy) > reach + 1e-6 {
            return None;
        }
        let inside = x0 < sx1 && x1 > sx0 && y0 < sy1 && y1 > sy0;
        let place = format!("{} at X{x0:.3} to X{x1:.3}, Y{y0:.3} to Y{y1:.3}, Z{z0:.3} to Z{z1:.3}", o.who);
        Some(if inside {
            format!("would cut into the {place}: it stands over the stock above the cut (the face cuts down to Z{lowest:.3})")
        } else {
            format!("has no safe air entry beside the stock: the {place} is within {:.3} mm of the cutter's path (the {} of the tool reaches {reach:.3} mm; rows run X{u_lo:.3} to X{u_hi:.3}, Y{v_lo:.3} to Y{v_hi:.3})", dx.hypot(dy), band.name)
        })
    })
}
