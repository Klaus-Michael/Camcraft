//! The section of one closed solid, chained by the mesh edges it crosses
//! (#8062). `slice` joins chord ends by position on a 1e-6 mm key. A few
//! nanometres over a flat floor, the outlines of two steep blocks whose
//! feet share a corner pass closer than that, the key joins them, and a
//! sound mesh reads as non-manifold. The edge that a point lies on tells
//! the two outlines apart at any distance.
//!
//! Provenance: marching a plane section through a triangle mesh over its
//! shared edges is textbook computational geometry; the closed, consistently
//! oriented 2-manifold that it needs is in Botsch et al., "Polygon Mesh
//! Processing", A K Peters 2010, ch. 1. The non-zero winding rule and the
//! signed area are in any polygon text. Our own code, no vendor material.
//!
//! Prime Directive: this never decides that a mesh is sound. The caller
//! gives it one body of `closed_solids`, and only after the position key
//! refused that body. Each edge that crosses the plane must then have one
//! chord that ends on it and one that starts there, and the outlines must
//! wind once about the material and not at all about the rest: no part may be
//! inside out, and the region must have the area that the winding gives. A
//! shell that overlaps itself fails one of the two.
//! The weld says only which facets share an edge. The points come from each
//! facet's own corners, and a weld that takes a corner over the plane, or
//! ends that stand apart by more than the weld, are no proof. Anything that
//! is not proved is `None`, and the caller keeps its refusal.

use std::collections::HashMap;

use super::slice::{crossing, z_snap};
use super::slice_bodies::{WELD_TOL_MM, Welder};
use crate::geo2d::{Loop, Point2, Region, SCALE};
use crate::geometry::{Point3, Triangle};

/// A mesh edge that crosses the plane: its corner under the plane, then
/// its corner at or over it.
type Crossed = (u32, u32);

/// How far (mm) the region's outline can stand from the section's: a point
/// moves up to 0.71 grid units when it is rounded, and an intersection that
/// the union makes is rounded again.
const OUTLINE_SHIFT: f64 = 2.0 / SCALE;

/// The section of `body` at `z`, or `None` when it is not proved.
pub(super) fn section_by_edge(body: &[Triangle], z: f64) -> Option<Region> {
    // The same half-open rule as `slice`: a corner on the plane is over it.
    // Each facet must read a corner as the welded corner reads, so all facets
    // about it agree, and a facet crosses the plane on two edges or on none.
    let snap = z_snap(z);
    let mut welder = Welder::default();
    // Facets run counterclockwise seen from outside, so a chord that goes
    // from the edge its facet descends to the edge it climbs has the
    // material on its left. The two facets of an edge run it opposite ways:
    // one chord ends on it, one starts there.
    let mut next: HashMap<Crossed, (Crossed, [Point2; 2])> = HashMap::new();
    let mut starts: Vec<Crossed> = Vec::new();
    for t in body {
        let mut corners = [(0_u32, false, Point3::ZERO); 3];
        for (slot, p) in corners.iter_mut().zip([t.a, t.b, t.c]) {
            let id = welder.id([p.x, p.y, p.z])?;
            let under = p.z < z - snap;
            if under != (welder.at(id)?.z < z - snap) {
                return None;
            }
            *slot = (id, under, p);
        }
        let [a, b, c] = corners;
        let (mut descends, mut climbs) = (None, None);
        let point = |lo: Point3, hi: Point3| {
            crossing(lo, lo.z, hi, if hi.z <= z + snap { z } else { hi.z }, z)
        };
        for ((p, p_under, p_at), (q, q_under, q_at)) in [(a, b), (b, c), (c, a)] {
            match (p_under, q_under) {
                (true, false) => climbs = Some(((p, q), point(p_at, q_at))),
                (false, true) => descends = Some(((q, p), point(q_at, p_at))),
                _ => {}
            }
        }
        if let (Some((from, start)), Some((to, end))) = (descends, climbs) {
            if next.insert(from, (to, [start, end])).is_some() {
                return None;
            }
            starts.push(from);
        }
    }

    let mut loops = Vec::new();
    let (mut area, mut length) = (0.0_f64, 0.0_f64);
    for start in starts {
        let Some((mut at, chord)) = next.remove(&start) else { continue }; // walked
        let mut ring = chord.to_vec();
        while at != start {
            let (to, chord) = next.remove(&at)?;
            ring.extend(chord);
            at = to;
        }
        // An end and the start that follows it are one edge read by its two
        // facets: one point, or copies of a corner that drifted apart.
        for (end, start) in ring.iter().skip(1).step_by(2).zip(ring.iter().skip(2).step_by(2).chain(ring.first())) {
            if (start.x - end.x).hypot(start.y - end.y) > WELD_TOL_MM {
                return None;
            }
        }
        for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            area += 0.5 * (p.x * q.y - q.x * p.y);
            length += (q.x - p.x).hypot(q.y - p.y);
        }
        // A ring of fewer than three distinct points encloses nothing. Its
        // area is in the sum, so the checks below hold this to that case.
        if let Ok(l) = Loop::new(ring) {
            loops.push(l);
        }
    }
    // `area` is the sum of winding number times area. With no part under
    // zero, each part counts at least once, so the sum is the region's area
    // only where each part counts exactly once. Without the first check, an
    // inside-out part could make up for an overlap.
    let slack = length * OUTLINE_SHIFT;
    if Region::inside_out_area(&loops).ok()? > slack {
        return None;
    }
    let region = Region::from_wound(&loops).ok()?;
    ((region.area() - area).abs() <= slack).then_some(region)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::slice::slice;
    use crate::geometry::{cube, cylinder};

    /// Where the position key can tell the outlines apart, the two ways to
    /// chain them give one section: planes between corners, on corners and
    /// within the slicer's snap of a corner.
    #[test]
    fn the_section_by_edge_is_the_section_by_position_where_both_can_read() {
        let turned = |f: &[Triangle]| -> Vec<Triangle> {
            // A turn about X and Y, so the facets lean every way.
            let (s, c) = 0.6_f64.sin_cos();
            let r = |p: Point3| {
                let (y, z) = (c * p.y - s * p.z, s * p.y + c * p.z);
                Point3::new(c * p.x + s * z, y, c * z - s * p.x)
            };
            f.iter().map(|t| Triangle::new(r(t.a), r(t.b), r(t.c))).collect()
        };
        let block = cube(Point3::new(-3.0, 1.0, 0.0), Point3::new(7.0, 6.0, 5.0)).facets.to_vec();
        let round = cylinder(8.0, 9.0, 48).facets.to_vec();
        let mut read = 0;
        for f in [turned(&block), turned(&round), block, round] {
            let mut zs: Vec<f64> = f.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).collect();
            zs.sort_by(f64::total_cmp);
            let (lo, hi) = (zs[0], zs[zs.len() - 1]);
            zs.extend((0..40).map(|k| lo + (f64::from(k) + 0.5) * (hi - lo) / 40.0));
            zs.extend([hi - 5e-11, hi + 5e-11, lo + 5e-11, hi + 1.0]);
            for z in zs {
                let Ok(plain) = slice(&f, z) else { continue };
                let edge = section_by_edge(&f, z).unwrap_or_else(|| panic!("no section by edge at {z}"));
                let odd = plain.difference(&edge).and_then(|a| Ok(a.area() + edge.difference(&plain)?.area()));
                assert!(odd.as_ref().is_ok_and(|a| *a < 1e-4), "z = {z}: they differ by {odd:?} mm2");
                read += usize::from(!plain.is_empty());
            }
        }
        assert!(read > 160, "only {read} planes gave a section");
    }

    /// A corner within the slicer's snap of the plane is on it. The top
    /// here falls 1e-9 mm to the left, so a point worked out by proportion
    /// would stand 0.5 mm inside it.
    #[test]
    fn a_corner_that_the_snap_puts_on_the_plane_is_the_point() {
        let mut f = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0)).facets.to_vec();
        for p in f.iter_mut().flat_map(|t| [&mut t.a, &mut t.b, &mut t.c]) {
            if p.z == 5.0 && p.x == 0.0 {
                p.z = 5.0 - 1e-9;
            }
        }
        let edge = section_by_edge(&f, 5.0 - 5e-11).expect("a closed box");
        assert!(edge.is_empty(), "{}", edge.area());
    }

    /// Copies of one corner 5e-5 mm apart in Z are one corner to the weld. On
    /// a wall their two points stand together; on a face that rises 2e-4 mm
    /// over 10 mm they stand millimetres apart, and no outline is proved.
    #[test]
    fn copies_of_a_corner_that_part_the_outline_are_refused() {
        for (rise, holds) in [(5.0, true), (2e-4, false)] {
            let mut f = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0)).facets.to_vec();
            for p in f.iter_mut().flat_map(|t| [&mut t.a, &mut t.b, &mut t.c]) {
                if p.z == 5.0 && p.x == 10.0 {
                    p.z += rise;
                }
            }
            let mut up = f.iter_mut().filter(|t| t.normal().z > 0.1);
            let t = up.next().expect("a top facet");
            for p in [&mut t.a, &mut t.b, &mut t.c] {
                if p.x == 0.0 {
                    p.z -= 5e-5;
                }
            }
            let r = section_by_edge(&f, 5.0 + 0.5 * rise);
            assert_eq!(r.is_some(), holds, "rise {rise}: {:?}", r.map(|r| r.area()));
        }
    }

    /// The proof is its own, too: it does not lean on the caller's.
    #[test]
    fn a_mesh_that_is_not_closed_and_consistent_has_no_section_by_edge() {
        let block = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0)).facets.to_vec();
        assert!(section_by_edge(&block, 2.5).is_some_and(|r| (r.area() - 100.0).abs() < 1e-9));
        for k in 0..block.len() {
            if block[k].normal().z.abs() > 0.5 {
                continue; // a cap does not meet the plane
            }
            let mut twice = block.clone();
            twice.push(block[k]);
            assert!(section_by_edge(&twice, 2.5).is_none(), "facet {k} is there twice");
            let mut open = block.clone();
            let t = open.remove(k);
            assert!(section_by_edge(&open, 2.5).is_none(), "facet {k} is missing");
            open.push(Triangle::new(t.a, t.c, t.b));
            assert!(section_by_edge(&open, 2.5).is_none(), "facet {k} is turned over");
        }
    }
}
