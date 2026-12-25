//! #104: a named height warning over the operation's region, with credit for prior cuts.
//! Provenance: original shop-rule diagnostic; polygon intersection and a plane's maximum
//! at a clipped polygon vertex are standard computational geometry. No vendor material.

use super::drill_prior::PriorCell;
use super::{GenError, Loop, Point2, Region, Triangle, Z_TOL};
use crate::cl::Toolpath;
use crate::stock_sim::Columns;
mod level_stock;
pub(super) use level_stock::LevelStock;
pub use level_stock::AIR_PASS_NOTE;
#[cfg(test)]
use crate::stock_sim::Dexel;

// #6549: the stock top of a staged Face, read over its final path.
mod face_top;
pub(super) use face_top::{face_seed, settle as settle_face_top};
// #8152: the floors the cuts ahead cleared, read when the grid refuses a staged Face.
mod face_floor;
pub(super) use face_floor::Floors;

/// Stored in existing path notes, not a new persisted verifier variant. This is
/// advisory: the move-level collision laws still decide whether posting is safe.
pub const TOP_STOCK_WARNING: &str = "Top below stock:";

pub(super) fn note(
    path: &mut Toolpath,
    top: Option<f64>,
    region: &Region,
    stock: &[Triangle],
    prior: Option<&mut PriorCell>,
) {
    let Some(top) = top.filter(|z| z.is_finite()) else {
        return;
    };
    if let Some(remaining) = carried(Some(top), region, stock, prior) {
        path.notes.push(format!(
            "{TOP_STOCK_WARNING} the operation's top Z{top:.3} is below the stock top Z{remaining:.3} over its region - \
             approach rapids may enter uncut stock; raise Top or face first"
        ));
    }
}

/// #1559: the top of the material standing over `region` when it is
/// above the operation's `top` - the declared stock's highest surface
/// there, lowered by what the program ahead (`prior`) has cut. `None`
/// when nothing stands above the top (the common case), or the region
/// cannot be read (said in the log; the generator then keeps the top of
/// the cut and the move-level rapid law judges the entry as before).
pub(super) fn carried(
    top: Option<f64>,
    region: &Region,
    stock: &[Triangle],
    prior: Option<&mut PriorCell>,
) -> Option<f64> {
    // Simulate only when the raw comparison finds stock above the top;
    // share the same lazy prior used by reach/rapid laws. Unknown
    // removal never counts as air (#6555: the law is StockAtStart's).
    let raw = || regional_top(region, stock);
    match prior {
        Some(p) => p.carry_top(top, raw, region),
        None => crate::stock_sim::first_level_top(top, raw, Z_TOL, |_| None),
    }
}

/// #5641: a readable prior surface can lower the stock top used by a 2D
/// depth ladder, including when it is at or below the operation's Top.
/// Unknown removal leaves the generator's original stock top unchanged.
pub(super) fn remaining(region: &Region, stock: &[Triangle], prior: &mut PriorCell) -> Option<f64> {
    let raw = regional_top(region, stock)?;
    prior.lowered_top(raw, region)
}

fn regional_top(region: &Region, stock: &[Triangle]) -> Option<f64> {
    match raw_top(region, stock) {
        Ok(z) => z,
        Err(e) => {
            tracing::warn!("Top/stock reading could not read the region: {e}");
            None
        }
    }
}

/// #1559: does any plain entry of `path` (generated with nothing carried)
/// dive into the material `m` stands for? A vertical rapid down that ends
/// under the material standing under the tool's disc: the declared stock's
/// own top there (a stepped or
/// modelled stock may stand lower than its highest point, #1091), lowered
/// by the program ahead's surface (`verify::prior_surface`, #96) - the two
/// re-reads the rapid law makes, so this is the dive it would convict.
/// Unknown removal never counts as air.
pub(super) fn dives_into(
    path: &Toolpath,
    m: f64,
    stock: &[Triangle],
    prior: Option<&crate::stock_sim::Dexel>,
    tool_r: f64,
) -> bool {
    use crate::cl::MoveKind;
    for mv in &path.moves {
        if mv.kind != MoveKind::Rapid {
            // A feed below the regional maximum may still be in air
            // over lower stock. Keep checking later entries, including
            // entries into separate regions with taller stock.
            continue;
        }
        let vertical = (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) <= Z_TOL;
        if !(vertical && mv.to.z < mv.from.z && mv.to.z < m - Z_TOL) {
            continue;
        }
        let q = Point2::new(mv.to.x, mv.to.y);
        // The raw stock under the disc; a disc the stock does not reach
        // stands in air, one that cannot be read is the region's top.
        let raw = match disc(q, tool_r).map(|d| raw_top(&d, stock)) {
            Some(Ok(Some(z))) => z.min(m),
            Some(Ok(None)) => continue,
            _ => m,
        };
        // #7212: the rapid and plunge laws read the column that holds
        // each sample of the disc, so a wall or an island whose cells
        // stand within half a cell diagonal of the disc convicts the
        // dive. Read the prior over the same reach, never a narrower one.
        let under = prior
            .and_then(|d| {
                let cols = Columns::of_grid(d);
                let reach = tool_r + law_pad(cols.cell());
                crate::verify::prior_surface(&cols, q, reach)
            })
            .map_or(raw, |p| p.min(raw));
        if mv.to.z < under - Z_TOL {
            return true;
        }
    }
    false
}

/// #7212: half a cell diagonal of the prior grid - how far past the
/// tool's disc a column centre can be and still answer for a sample in
/// the disc. A cell size that no number can read pads by nothing.
fn law_pad(cell: f64) -> f64 {
    if cell.is_finite() && cell > 0.0 { cell * std::f64::consts::FRAC_1_SQRT_2 } else { 0.0 }
}

/// The tool's disc at `q` as a region (32 chords, circumscribed so it
/// never reads less than the disc).
pub(super) fn disc(q: Point2, r: f64) -> Option<Region> {
    if !(r.is_finite() && r > 0.0) {
        return None;
    }
    let n = 32;
    let rc = r / (std::f64::consts::PI / f64::from(n)).cos();
    let pts = (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            Point2::new(q.x + rc * t.cos(), q.y + rc * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).ok()?]).ok()
}

/// #1559: where a Contour's tool travels, for [`carried`]: inside a bore
/// the region itself; beside a wall (Outside, or Auto over a whole
/// section) the band one tool diameter wide around it - never the part's
/// own footprint, whose material the contour does not enter. A band that
/// cannot be built falls back to the region (a higher reading, never a
/// lower one: the entry only feeds further).
pub(super) fn contour_reach(region: &Region, inside: bool, tool_d: f64) -> Region {
    if inside || !(tool_d.is_finite() && tool_d > 0.0) {
        return region.clone();
    }
    region
        .offset(tool_d)
        .and_then(|grown| grown.difference(region))
        .ok()
        .filter(|band| !band.is_empty())
        .unwrap_or_else(|| region.clone())
}

/// The note a 2D ladder carries when its first descent fed through the
/// stock over its Top (#1559). Informational: the entry is safe, but the
/// first level engages the whole carried depth, which the user sees.
pub const CARRIED_STOCK_NOTE: &str = "Carried stock:";

pub(super) fn carried_note(path: &mut Toolpath, top: Option<f64>, material_top: Option<f64>) {
    if let (Some(top), Some(m)) = (top, material_top) {
        path.notes.push(format!(
            "{CARRIED_STOCK_NOTE} the operation's top Z{top:.3} is below the material over its region (Z{m:.3}) - \
             the first descent starts over that material and feeds down; the first level engages {:.3} mm",
            m - top
        ));
    }
}

/// The declared stock's highest surface over this region, not the global box
/// top: a tall feature elsewhere must not warn for a low local patch. Vertical
/// facets have no projected area; the caps meeting them supply the same height.
pub(super) fn raw_top(region: &Region, stock: &[Triangle]) -> Result<Option<f64>, GenError> {
    let mut top: Option<f64> = None;
    for t in stock {
        let (u, v) = (t.b - t.a, t.c - t.a);
        let det = u.x * v.y - u.y * v.x;
        if det.abs() <= 1e-12 {
            continue;
        }
        let footprint = Region::new(vec![Loop::new(vec![
            Point2::new(t.a.x, t.a.y),
            Point2::new(t.b.x, t.b.y),
            Point2::new(t.c.x, t.c.y),
        ])?])?;
        let clipped = region.intersect(&footprint)?;
        for q in clipped.loops().iter().flat_map(|l| l.points()) {
            let (x, y) = (q.x - t.a.x, q.y - t.a.y);
            let z = t.a.z + (x * v.y - y * v.x) / det * u.z + (u.x * y - u.y * x) / det * v.z;
            if !z.is_finite() {
                return Err(GenError::Invalid("non-finite stock surface".into()));
            }
            top = Some(top.map_or(z, |a| a.max(z)));
        }
    }
    Ok(top)
}

#[cfg(test)]
mod tests {
    /// The tests' grids read through the seam, as production does.
    fn prior_top_grid(region: &crate::geo2d::Region, dex: &super::Dexel) -> Option<f64> {
        crate::stock_sim::region_top(region, &crate::stock_sim::Columns::of_grid(dex))
    }
    use super::*;
    use crate::geometry::{Point3, cube};

    fn patch(x0: f64, x1: f64) -> Region {
        Region::new(vec![
            Loop::new(vec![
                Point2::new(x0, 1.0),
                Point2::new(x1, 1.0),
                Point2::new(x1, 3.0),
                Point2::new(x0, 3.0),
            ])
            .expect("loop"),
        ])
        .expect("region")
    }

    #[test]
    fn stock_top_is_local_and_disjoint_stock_is_silent() {
        let mut stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 4.0))
            .facets
            .to_vec();
        stock.extend(
            cube(Point3::new(10.0, 0.0, 0.0), Point3::new(15.0, 5.0, 20.0))
                .facets
                .iter()
                .copied(),
        );
        assert_eq!(raw_top(&patch(1.0, 3.0), &stock).expect("top"), Some(4.0));
        assert_eq!(
            raw_top(&patch(11.0, 13.0), &stock).expect("top"),
            Some(20.0)
        );
        assert_eq!(raw_top(&patch(6.0, 8.0), &stock).expect("top"), None);
    }

    #[test]
    fn a_sloped_stock_cap_is_read_at_the_region_not_its_far_vertex() {
        let t = Triangle::new(
            Point3::ZERO,
            Point3::new(10.0, 0.0, 10.0),
            Point3::new(0.0, 10.0, 0.0),
        );
        let top = raw_top(&patch(1.0, 3.0), &[t])
            .expect("top")
            .expect("overlap");
        assert!((top - 3.0).abs() < 1e-6, "{top}");
    }

    #[test]
    fn prior_credit_is_regional_and_partial_removal_keeps_the_highest_cell() {
        let mut dex = Dexel::block(0.0, 0.0, 20.0, 10.0, 10.0, 0.25).expect("grid");
        // A local pocket, not a globally faced block. Only this patch is clear.
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                if dex.center(ix, iy).x < 8.0 {
                    dex.lower(ix + iy * dex.nx, 5.0);
                }
            }
        }
        assert_eq!(prior_top_grid(&patch(2.0, 4.0), &dex), Some(5.0));
        assert_eq!(prior_top_grid(&patch(6.0, 10.0), &dex), Some(10.0));
        assert_eq!(prior_top_grid(&patch(30.0, 32.0), &dex), None);
    }

    #[test]
    fn equal_or_higher_top_and_unknown_prior_are_handled_without_new_post_rules() {
        let stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 10.0)).facets;
        for top in [10.0, 12.0] {
            let mut path = Toolpath::new(Vec::new());
            note(
                &mut path,
                Some(top),
                &patch(1.0, 3.0),
                &stock,
                Some(&mut PriorCell::new(None)),
            );
            assert!(path.notes.is_empty());
        }
        let mut path = Toolpath::new(Vec::new());
        note(
            &mut path,
            Some(5.0),
            &patch(1.0, 3.0),
            &stock,
            Some(&mut PriorCell::new(None)),
        );
        assert_eq!(path.notes.len(), 1);
        assert!(path.notes[0].contains("Z10.000"));
    }
    #[test]
    fn a_prior_with_no_finite_surface_is_unknown_not_clearance() {
        let mut dex = Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 0.25).expect("grid");
        for k in 0..dex.nx * dex.ny {
            dex.lower(k, f64::NEG_INFINITY);
        }
        assert_eq!(prior_top_grid(&patch(1.0, 3.0), &dex), None);
    }

    /// #6555: both tops read the stock at the start through
    /// `StockAtStart`, lowered by the grid the program ahead leaves.
    #[test]
    fn carried_and_remaining_tops_are_lowered_by_the_stock_at_start() {
        let stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 10.0)).facets.to_vec();
        let grid = || Dexel::block(0.0, 0.0, 5.0, 5.0, 7.0, 0.25).expect("grid");
        let mut cell = PriorCell::of_grids(Some(grid()), None);
        assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, Some(&mut cell)), Some(7.0));
        assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, None), Some(10.0));
        assert_eq!(remaining(&patch(1.0, 3.0), &stock, &mut cell), Some(7.0));
        let mut unknown = PriorCell::of_grids(None, None);
        assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, Some(&mut unknown)), Some(10.0));
        assert_eq!(remaining(&patch(1.0, 3.0), &stock, &mut unknown), None);
    }
}

#[cfg(test)]
#[path = "top_stock_entry_tests.rs"]
mod entry_tests;
