//! Whole-model 2D contour (#2597): a ring of a deeper band whose tool sweep
//! reaches outside every sweep cut so far starts at Top Z, not at the level
//! where its outline appeared. Without the stock solid (#2658:
//! [`ContourParams::stock_solid`], read by `contour_stock_start`) the
//! material outside the part is taken to stand up to Top Z, or up to the
//! stock top when that is over Top Z; a ring that enters it first at a deep
//! level would bury the tool (axial depth far over the stepdown). Such a
//! ring takes the levels above its first level ([`upper_levels`]), so each
//! pass is at most one stepdown under the one before it. A ring that
//! cannot be proven clear at those levels refuses by name. Provenance: the
//! 2.5D Z-level rule of published machining practice (no pass deeper than
//! the stepdown into uncut material) with polygon offset and difference from
//! textbook computational geometry; no vendor material consulted.

use std::ops::Range;

use crate::geo2d::Region;
use crate::geometry::Triangle;

use super::contour::PreparedBand;
use super::contour_depth::{Ladder, ladder, unread_error};
use super::contour_params::ContourParams;
use super::contour_stock_start::StockLevels;
use super::contour_whole_fence::Planned;
use super::face::GenError;
use super::levels::stock_over;

const SAME_LEVEL: f64 = 1e-6;
/// Half the width (mm) under which a strip of the new sweep outside the cut
/// sweeps is offset noise (two slices of one wall tessellate apart by the
/// arc sag), not uncut material: the strip must stay non-empty after an
/// inward offset by this much, so it is wider than 0.05 mm.
const FRESH_HALF_WIDTH: f64 = 0.025;

/// The area the tool covers when its center walks every ring of `center`:
/// the ring lines grown by the tool radius on both sides.
pub(super) fn band_sweep(center: &Region, r: f64) -> Result<Region, GenError> {
    Ok(center.offset(r)?.difference(&center.offset(-r)?)?)
}

/// `cover` grown by the sweep of each ring of `band` that keeps a level in
/// the emitted ladder `kept` (#2674). A ring that `trim_ladder` left with no
/// level cuts nothing in this band, so its sweep is not claimed as cut.
pub(super) fn grow_cover(cover: &Region, band: &PreparedBand, kept: &Ladder, r: f64) -> Result<Region, GenError> {
    let rings: Vec<_> = (0..band.loops.len()).filter(|&li| !kept.ring(li).is_empty()).collect();
    if rings.is_empty() {
        return Ok(cover.clone());
    }
    let cut = if rings.len() == band.loops.len() {
        band.center.clone()
    } else {
        Region::new(rings.iter().filter_map(|&li| band.loops.get(li).cloned()).collect())?
    };
    Ok(cover.union(&band_sweep(&cut, r)?)?)
}

/// Plans `entry` and grows `cover` by the rings its ladder cuts (#2674).
/// The cover is read from the very ladder that is emitted, so no call site
/// can claim the sweep of a ring that the trim left with no level.
pub(super) fn plan_band(planned: &mut Vec<Planned>, cover: &mut Region, entry: Planned, r: f64) -> Result<(), GenError> {
    *cover = grow_cover(cover, &entry.band, &entry.lad, r)?;
    planned.push(entry);
    Ok(())
}

/// The levels a fresh ring takes above its `first` level. With no stock over
/// Top Z (`over` is false, the predicate `cut_levels_under` keeps Top Z by),
/// the material stands up to Top Z and a level there cuts nothing: the flat
/// levels under Top Z. With stock over Top Z, the material stands up to the
/// stock top, and the first bite must be at most one stepdown:
/// - stock top under Top Z + stepdown: one stepdown at a time down from the
///   stock top. These levels are off the flat grid on purpose: a pass at
///   Top Z would share its plane with the ring cut there in band 0, and the
///   lead of one can cross the other (`Crossing`, `contour_whole_step` case 1).
/// - else only a pass at Top Z keeps the bite as small as band 0's own:
///   Top Z and the flat levels under it (`flat` holds Top Z then).
fn upper_levels(flat: &[f64], first: f64, over: bool, p: &ContourParams) -> Vec<f64> {
    let above = |z: f64| z > first + SAME_LEVEL;
    let stock = p.links.approach.stock_top.filter(|_| over);
    let Some(stock) = stock else {
        return flat.iter().copied().filter(|&z| above(z) && z < p.top_z - SAME_LEVEL).collect();
    };
    if stock - p.top_z >= p.stepdown - SAME_LEVEL {
        return flat.iter().copied().filter(|&z| above(z)).collect();
    }
    let mut zs = Vec::new();
    let mut z = stock - p.stepdown;
    // `stepdown` is validated positive and `first` is under Top Z, so the
    // walk ends; the cap is a second guard against a degenerate float.
    while above(z) && zs.len() < flat.len().saturating_add(2) {
        zs.push(z);
        z -= p.stepdown;
    }
    zs
}

/// `lad` with the [`upper_levels`] above its first level put in front of each ring
/// whose sweep reaches outside `cover` (the sweeps of every band cut so far).
/// `flat` is the operation's full level list from Top Z down.
pub(super) fn reach_up(
    band: &PreparedBand,
    lad: Ladder,
    cover: &Region,
    flat: &[f64],
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
) -> Result<Ladder, GenError> {
    if cover.is_empty() {
        return Ok(lad);
    }
    let r = p.tool_diameter * 0.5;
    let mut per_ring = lad.per_ring.clone();
    let over = stock_over(p.top_z, p.links.approach.stock_top, (p.top_z - p.bottom_z) * 1e-9);
    let mut stock = p.stock_solid.as_ref().map(StockLevels::new);
    for (li, l) in band.loops.iter().enumerate() {
        let Some(&first) = lad.ring(li).first() else { continue };
        let upper = upper_levels(flat, first, over, p);
        let Some(ring) = band.plan.get(li) else { continue };
        if upper.is_empty() {
            continue;
        }
        let disk = Region::new(vec![l.clone()])?;
        let sweep = disk.offset(r)?.difference(&disk.offset(-r)?)?;
        if sweep.difference(cover)?.offset(-FRESH_HALF_WIDTH)?.is_empty() {
            continue;
        }
        // #2658: with the stock known, from the first level where it stands in reach.
        let upper = match stock.as_mut() {
            Some(s) => s.start(l, &band.center, cover, upper, p),
            None => upper,
        };
        if upper.is_empty() {
            continue;
        }
        let mut why = Vec::new();
        let up = ladder(std::slice::from_ref(ring), part, bodies, &upper, p.top_z, r, p.stock_to_leave, &mut why);
        let unread = up.unread.first().cloned().flatten();
        if let Some(reason) = unread {
            let at = l.points().first().map_or((0.0, 0.0), |q| (q.x, q.y));
            let levels: Vec<String> = upper.iter().map(|z| format!("{z:.3}")).collect();
            let msg = format!(
                "whole-model contour: the outline that grows at Z {first:.3} (ring at ({:.3}, {:.3})) \
                 cannot be proven clear up to Top Z {:.3} - cannot section the levels above ({}): {reason}",
                at.0,
                at.1,
                p.top_z,
                levels.join(", "),
            );
            return Err(unread_error(msg, &reason, None));
        }
        if up.ring(0).len() != upper.len() {
            let at = l.points().first().map_or((0.0, 0.0), |q| (q.x, q.y));
            let levels: Vec<String> = upper.iter().map(|z| format!("{z:.3}")).collect();
            return Err(GenError::Invalid(format!(
                "whole-model contour: the outline that grows at Z {first:.3} (ring at ({:.3}, {:.3})) \
                 has uncut material above it up to Top Z {:.3}, and the ring cannot be proven clear at \
                 the levels above ({}) - a first pass at Z {first:.3} would bury the tool; {}",
                at.0,
                at.1,
                p.top_z,
                levels.join(", "),
                why.join("; ")
            )));
        }
        let mut mine = upper;
        mine.extend(per_ring.get(li).map_or(&[][..], |v| v.as_slice()));
        if let Some(slot) = per_ring.get_mut(li) {
            *slot = mine;
        }
    }
    let mut zs: Vec<f64> = per_ring.iter().flatten().copied().collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| a.to_bits() == b.to_bits());
    Ok(Ladder { zs, per_ring, unread: lad.unread })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::{Loop, Point2};
    use crate::geometry::{Point3, cube};
    use crate::machining2d::contour::prepare_band;
    use crate::machining2d::contour_params::{Lead, Side};
    use crate::machining3d::Entry3D;

    fn rect_region(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
        Region::new(vec![
            Loop::new(vec![
                Point2::new(x0, y0),
                Point2::new(x1, y0),
                Point2::new(x1, y1),
                Point2::new(x0, y1),
            ])
            .expect("loop"),
        ])
        .expect("region")
    }

    fn params() -> ContourParams {
        ContourParams {
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            clearance_z: 30.0,
            retract_z: 20.0,
            top_z: 15.0,
            bottom_z: 0.0,
            stepdown: 3.0,
            feed: 1200.0,
            plunge_feed: 400.0,
            climb: true,
            side: Side::Outside,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 0.0,
            tab_height: 0.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: crate::links::Links::PLANAR,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        }
    }

    /// #2674: a ring that keeps no level after `trim_ladder` cuts nothing,
    /// so its sweep does not enter the cover; the ring that keeps a level does.
    #[test]
    fn a_ring_trimmed_away_adds_nothing_to_the_cover() {
        let p = params();
        let region = rect_region(-30.0, -10.0, -10.0, 10.0).union(&rect_region(10.0, -5.0, 20.0, 5.0)).expect("two");
        let band = prepare_band(&region, &p).expect("band");
        assert_eq!(band.loops.len(), 2);
        // Ring 0 is the larger island (its center ring at x = -33),
        // ring 1 the smaller one (x = 23); only ring 0 keeps a level.
        let kept = Ladder { zs: vec![10.0], per_ring: vec![vec![10.0], vec![]], unread: vec![None, None] };
        let cover = grow_cover(&Region::empty(), &band, &kept, 3.0).expect("cover");
        assert!(cover.contains(Point2::new(-33.0, 0.0)), "the kept ring's sweep is cut");
        assert!(!cover.contains(Point2::new(23.0, 0.0)), "the trimmed ring's sweep is not cut");
        let all = Ladder { zs: vec![10.0], per_ring: vec![vec![10.0], vec![10.0]], unread: vec![None, None] };
        let both = grow_cover(&cover, &band, &all, 3.0).expect("cover");
        assert!(both.contains(Point2::new(23.0, 0.0)), "a ring with a level is cut");
    }

    #[test]
    fn reach_up_unreadable_upper_section_refuses_without_solid_below() {
        let p = params();
        let outer = rect_region(-20.0, -20.0, 20.0, 20.0);
        let band = prepare_band(&outer, &p).expect("band");
        let cover = band_sweep(&rect_region(-10.0, -10.0, 10.0, 10.0), 3.0).expect("cover");
        let flat = [12.0, 9.0, 6.0, 3.0, 0.0];
        let lad = Ladder {
            zs: vec![6.0, 3.0, 0.0],
            per_ring: vec![vec![6.0, 3.0, 0.0]],
            unread: vec![None],
        };

        // Closed lower plate plus an open vertical triangle across upper level Z 12.
        let mut facets: Vec<Triangle> =
            cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0)).facets.to_vec();
        let first_end = facets.len();
        facets.push(Triangle::new(
            Point3::new(0.0, 0.0, 11.5),
            Point3::new(2.0, 0.0, 11.5),
            Point3::new(1.0, 0.0, 12.5),
        ));
        let bodies = [0..first_end, first_end..facets.len()];

        let err = reach_up(&band, lad, &cover, &flat, &facets, &bodies, &p)
            .expect_err("unreadable upper level must refuse");
        assert!(matches!(err, GenError::Model(_)), "expected GenError::Model, got {err:?}");
        let msg = err.to_string();
        assert!(msg.contains("cannot section") && msg.contains("12.000"), "{msg}");
        assert!(
            !msg.contains("solid below")
                && !msg.contains("meets the part")
                && !msg.contains("uncut material"),
            "must not claim solid material when section failed: {msg}"
        );
    }

    /// #2658: the stock keeps the refusal of a level it stands over, and
    /// drops only the levels over which no stock stands in the ring's reach.
    #[test]
    fn reach_up_with_the_stock_refuses_where_stock_stands_and_drops_the_levels_over_it() {
        use crate::machining2d::contour_stock_start::StockSolid;
        let outer = rect_region(-20.0, -20.0, 20.0, 20.0);
        let cover = band_sweep(&rect_region(-10.0, -10.0, 10.0, 10.0), 3.0).expect("cover");
        let flat = [12.0, 9.0, 6.0, 3.0, 0.0];
        let lad = || Ladder { zs: vec![6.0, 3.0, 0.0], per_ring: vec![vec![6.0, 3.0, 0.0]], unread: vec![None] };
        let mut facets: Vec<Triangle> =
            cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0)).facets.to_vec();
        let first_end = facets.len();
        facets.push(Triangle::new(Point3::new(0.0, 0.0, 11.5), Point3::new(2.0, 0.0, 11.5), Point3::new(1.0, 0.0, 12.5)));
        let bodies = [0..first_end, first_end..facets.len()];
        let block = |z1: f64| {
            StockSolid::new(cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, z1)).facets.to_vec(), 0.0)
        };
        let tall = ContourParams { stock_solid: block(15.0), ..params() };
        let band = prepare_band(&outer, &tall).expect("band");
        let err = reach_up(&band, lad(), &cover, &flat, &facets, &bodies, &tall).expect_err("stock to Top Z");
        assert!(err.to_string().contains("cannot section") && err.to_string().contains("12.000"), "{err}");
        // A block to Z 8: no stock over Z 9 or Z 12, so the ring starts at Z 6
        // with its own ladder and the unread Z 12 is not cut.
        let low = ContourParams { stock_solid: block(8.0), ..params() };
        let lad_low = reach_up(&band, lad(), &cover, &flat, &facets, &bodies, &low).expect("no level over the stock");
        assert_eq!(lad_low.per_ring, vec![vec![6.0, 3.0, 0.0]]);
    }
}
