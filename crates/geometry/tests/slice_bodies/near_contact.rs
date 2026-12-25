//! #8062: outlines of one closed shell that pass each other closer than
//! the slicer's 1e-6 mm key are sectioned, not called non-manifold.
//!
//! Gate map: covers camcraft_geometry::geometry::slice (the by-edge
//! section in `slice_by_edge`).
//!
//! Provenance: hand-built height grids; every expected area is worked out
//! by hand from the grid lines.

use super::{boxed, close, inverted, non_manifold};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::slice::{material_above, material_overhead, slice};
use camcraft_geometry::geometry::{Point3, Triangle};

const LOW: f64 = 8.0;
const HIGH: f64 = 10.0;

/// A closed solid over a grid: the top at `HIGH` where `high(row, column)`
/// holds and at `LOW` elsewhere, the bottom at 0. Each cell is split from
/// its first corner to the opposite one.
fn relief(xs: &[f64], ys: &[f64], high: impl Fn(usize, usize) -> bool) -> Vec<Triangle> {
    let top = |j: usize, i: usize| Point3::new(xs[i], ys[j], if high(j, i) { HIGH } else { LOW });
    let bot = |j: usize, i: usize| Point3::new(xs[i], ys[j], 0.0);
    let mut f = Vec::new();
    let mut quad = |p, q, r, s| f.extend([Triangle::new(p, q, r), Triangle::new(p, r, s)]);
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    for j in 0..ny {
        for i in 0..nx {
            quad(top(j, i), top(j, i + 1), top(j + 1, i + 1), top(j + 1, i));
            quad(bot(j, i), bot(j + 1, i), bot(j + 1, i + 1), bot(j, i + 1));
        }
    }
    for i in 0..nx {
        quad(bot(0, i), bot(0, i + 1), top(0, i + 1), top(0, i));
        quad(bot(ny, i + 1), bot(ny, i), top(ny, i), top(ny, i + 1));
    }
    for j in 0..ny {
        quad(bot(j + 1, 0), bot(j, 0), top(j, 0), top(j + 1, 0));
        quad(bot(j, nx), bot(j + 1, nx), top(j + 1, nx), top(j, nx));
    }
    f
}

const GRID: [f64; 4] = [0.0, 4.9, 5.1, 10.0];

/// Lower right and upper left of the 10 x 10 plate.
fn corner_to_corner(j: usize, i: usize) -> bool {
    (j <= 1) != (i <= 1)
}

/// Both feet at the floor: a 5.1 x 5.1 square less half of the middle cell.
const FEET: f64 = 2.0 * (5.1 * 5.1 - 0.02);

/// The issue's smallest case, 60 facets: two steep blocks on a flat floor,
/// the feet meeting at the low corners of the middle cell. At the floor
/// the outlines pass 1e-7 to 3e-7 mm apart.
#[test]
fn two_blocks_that_meet_at_a_low_corner_slice_just_over_their_floor() {
    let f = relief(&GRID, &GRID, corner_to_corner);
    assert_eq!(f.len(), 60);
    for r in [material_above(&f, LOW), material_overhead(&f, LOW), slice(&f, LOW + 3e-6)] {
        let r = r.unwrap_or_else(|e| panic!("{e}"));
        assert!(close(r.area(), FEET), "{} is not {FEET}", r.area());
        for (x, y, solid) in [(8.0, 2.0, true), (2.0, 8.0, true), (2.0, 2.0, false), (8.0, 8.0, false)] {
            assert_eq!(r.contains(Point2::new(x, y)), solid, "X{x} Y{y}");
        }
    }
}

/// The mirror of it under the top face: two pits that meet at a high
/// corner stay two pits. A pit read as material, or the plate read as air,
/// is the wrong answer this guards.
#[test]
fn two_pits_that_meet_at_a_high_corner_slice_just_under_the_top_face() {
    let f = relief(&GRID, &GRID, |j, i| !corner_to_corner(j, i));
    let r = slice(&f, HIGH - 3e-6).unwrap_or_else(|e| panic!("{e}"));
    assert!(close(r.area(), 100.0 - FEET), "{} is not {}", r.area(), 100.0 - FEET);
    for (x, y, solid) in [(8.0, 2.0, false), (2.0, 8.0, false), (2.0, 2.0, true), (8.0, 8.0, true)] {
        assert_eq!(r.contains(Point2::new(x, y)), solid, "X{x} Y{y}");
    }
}

/// A pit behind a knife-edge ridge: at the ridge line the pit's outline
/// lies on the plate's outline, so nesting cannot say that it is inside.
/// The facets' winding says it. With the ridge at the left and front, then
/// at the right and back: a point test takes only one of the two as inside.
#[test]
fn a_pit_on_the_plate_outline_is_not_filled() {
    // The pit is rows and columns 2 and 3. The plate's low rim, a ramp up
    // to the ridge at 0.2, is the first row and column, or the last.
    let left = [0.0, 0.2, 0.4, 6.0, 6.2, 10.0];
    let right = [0.0, 3.8, 4.0, 9.6, 9.8, 10.0];
    for (side, g, rim, pit, plate) in [("left", left, 0, 3.0, 8.0), ("right", right, 5, 7.0, 2.0)] {
        let f = relief(&g, &g, |j, i| j != rim && i != rim && !((2..=3).contains(&j) && (2..=3).contains(&i)));
        let r = slice(&f, HIGH - 3e-6).unwrap_or_else(|e| panic!("{side}: {e}"));
        // The plate inside its ridge, less the pit: a 6 x 6 square less half
        // of the cells at its upper left and lower right corners.
        let want = 9.8 * 9.8 - (6.0 * 6.0 - 0.04);
        assert!(close(r.area(), want), "{side}: {} is not {want}", r.area());
        assert!(!r.contains(Point2::new(pit, pit)), "{side}: the pit is open");
        assert!(r.contains(Point2::new(plate, pit)) && r.contains(Point2::new(pit, plate)), "{side}: the plate stands");
    }
}

/// The near contact beside another solid that shares walls with it: each
/// body is read its own way, and the sections are united.
#[test]
fn a_near_contact_in_one_of_several_solids_is_sectioned() {
    let mut f = relief(&GRID, &GRID, corner_to_corner);
    f.extend(boxed(20.0, 0.0, 0.0, 30.0, 10.0, 12.0));
    let r = material_above(&f, LOW).unwrap_or_else(|e| panic!("{e}"));
    assert!(close(r.area(), FEET + 100.0), "{}", r.area());
}

/// What is not proved a closed outward shell keeps the refusal, near
/// contact or not: a missing facet, an inside-out shell, a cavity.
#[test]
fn a_near_contact_in_a_faulty_mesh_is_still_refused() {
    let good = relief(&GRID, &GRID, corner_to_corner);
    // A bottom facet: the plane over the floor still closes without it.
    let k = good.iter().position(|t| t.a.z + t.b.z + t.c.z == 0.0).expect("a bottom facet");
    let mut open = good.clone();
    open.remove(k);
    let mut cavity = good.clone();
    cavity.extend(inverted(&boxed(7.0, 1.0, 1.0, 9.0, 3.0, 9.0)));
    let mut doubled = good.clone();
    doubled.push(good[k]);
    for (what, f) in [("open", open), ("inside out", inverted(&good)), ("cavity", cavity), ("doubled facet", doubled)] {
        let r = material_above(&f, LOW);
        assert!(non_manifold(r.clone()), "{what}: {:?}", r.map(|r| r.area()));
    }
}

/// A closed shell that overlaps itself is no solid: beside a near contact
/// its section's area does not agree with the facets', and the refusal
/// stands. (The grid runs back from X16.2, so the foot of the block at
/// X12..16 and the next one stand in each other, by 2.4 mm and by 0.01 mm.)
#[test]
fn a_near_contact_in_a_shell_that_overlaps_itself_is_still_refused() {
    for start in [14.0, 16.39] {
        let xs = [0.0, 4.9, 5.1, 10.0, 11.8, 12.0, 16.0, 16.2, start - 0.2, start, 18.0, 18.2, 20.0];
        let f = relief(&xs, &GRID, |j, i| match i {
            0..=2 => corner_to_corner(j, i),
            5 | 6 | 9 | 10 => j <= 1,
            _ => false,
        });
        let r = material_above(&f, LOW);
        assert!(non_manifold(r.clone()), "X{start}: {:?}", r.map(|r| r.area()));
    }
}

/// The same with an inside-out part that makes up for the overlap in a sum
/// of signed areas. The feet at X11.8..16.2 and X13.8..18.2 overlap by 2.4 mm,
/// which counts once too often. The grid runs back from X30 to X28.8 under
/// a third block, so its foot counts as -1.2 mm where the union has +1.2.
#[test]
fn an_inside_out_part_does_not_make_up_for_an_overlap() {
    let xs = [
        0.0, 4.9, 5.1, 10.0, 11.8, 12.0, 16.0, 16.2, 13.8, 14.0, 18.0, 18.2, 30.0, 29.9, 29.0, 28.8, 40.0,
    ];
    let f = relief(&xs, &GRID, |j, i| match i {
        0..=2 => corner_to_corner(j, i),
        5 | 6 | 9 | 10 | 13 | 14 => true,
        _ => false,
    });
    let r = material_above(&f, LOW);
    assert!(non_manifold(r.clone()), "{:?}", r.map(|r| r.area()));
}

/// The relief `f` with one facet cut out and its three edges drawn to
/// `tip` instead (straight, or by way of a prism up to `by`), the new
/// facets first in the list.
fn drawn_to(f: &[Triangle], k: usize, by: Option<f64>, tip: Point3) -> Vec<Triangle> {
    let mut rest = f.to_vec();
    let t = rest.remove(k);
    let foot = [t.a, t.b, t.c];
    let ring = foot.map(|p| Point3::new(p.x, p.y, by.unwrap_or(p.z)));
    let mut out = Vec::new();
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        out.push(Triangle::new(tip, ring[i], ring[j]));
        if by.is_some() {
            out.push(Triangle::new(foot[i], foot[j], ring[j]));
            out.push(Triangle::new(foot[i], ring[j], ring[i]));
        }
    }
    out.extend(rest);
    out
}

/// The plate that the two tests below draw a facet out of: the relief of
/// `corner_to_corner`, on a wider plate with a corner at X20 Y10.
fn wide(blocks_high: bool) -> Vec<Triangle> {
    let xs = [0.0, 4.9, 5.1, 10.0, 15.0, 20.0, 25.0, 30.0];
    let ys = [0.0, 4.9, 5.1, 10.0, 15.0, 20.0];
    relief(&xs, &ys, |j, i| (j <= 3 && i <= 3 && corner_to_corner(j, i)) == blocks_high)
}

/// A facet at `z` with a corner at X25 Y15.
fn facet_at(f: &[Triangle], z: f64) -> usize {
    let on = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| p.z == z);
    let near = |t: &Triangle| t.a.x == 25.0 && t.a.y == 15.0;
    f.iter().position(|t| on(t) && near(t)).expect("a facet")
}

/// The closed-solid proof welds corners up to 1e-4 mm apart. Where that
/// takes a corner over the plane, the outline is not proved and the refusal
/// stands. Here the tip of a needle hangs 5e-5 mm over a floor corner, and
/// the floor about it read as material (186.79 mm2 for 115.48).
#[test]
fn a_floor_corner_that_the_weld_lifts_over_the_plane_is_refused() {
    let f = wide(true);
    let f = drawn_to(&f, facet_at(&f, LOW), Some(20.0), Point3::new(20.0, 10.0, LOW + 5e-5));
    let r = slice(&f, LOW + 1e-6);
    assert!(non_manifold(r.clone()), "{:?}", r.map(|r| r.area()));
}

/// The mirror: a hollow from below ends 5e-5 mm under a corner of the top
/// face, and the plate about that corner read as air.
#[test]
fn a_top_corner_that_the_weld_drops_under_the_plane_is_refused() {
    let f = wide(false);
    let f = drawn_to(&f, facet_at(&f, 0.0), None, Point3::new(20.0, 10.0, HIGH - 5e-5));
    let r = slice(&f, HIGH - 1e-6);
    assert!(non_manifold(r.clone()), "{:?}", r.map(|r| r.area()));
}
