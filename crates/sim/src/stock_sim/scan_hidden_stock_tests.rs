use super::super::kernel::part_surface;
use super::super::scan_hidden::{ScanBudget, hidden_rest};
use crate::geometry::{Point3, Triangle};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn box_tris(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = Vec::new();
    f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
    f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
    f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
    f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
    f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
    f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
    f
}

#[test]
fn banded_hidden_rest_with_stock_matches_whole_lattice_bit_for_bit() {
    let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
    part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
    let mut stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.7));
    stock.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.3)));
    let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
    let arcs = vec![None];
    let (x0, y0, cell, nx, ny) = (-9.0, -9.0, 0.5, 36, 36);
    let top = part_surface(&part, x0, y0, cell, nx, ny);
    let whole = hidden_rest(
        &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0),
        ScanBudget::SHIPPED, None, Some(&stock), None, None,
    )
    .expect("whole")
    .rest;
    let tight = ScanBudget { cells: 300, claims: 600, work: usize::MAX };
    let banded = hidden_rest(
        &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0),
        tight, None, Some(&stock), None, None,
    )
    .expect("banded")
    .rest;
    assert!((whole.0 - 0.7).abs() < 1e-9, "residual thickness 0.7 mm, got {}", whole.0);
    assert_eq!(banded.0.to_bits(), whole.0.to_bits(), "bit-for-bit parity");
    assert_eq!((banded.1.x, banded.1.y), (whole.1.x, whole.1.y));
}

#[test]
fn scoped_boundary_cell_catches_narrow_pick_and_filters_out_of_scope_witnesses() {
    use super::super::scan_hidden::HiddenRest;
    use crate::geo2d::{Loop, Point2, Region};
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
        Region::new(vec![Loop::new(vec![
            Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1),
        ]).expect("loop")]).expect("region")
    };
    let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
    part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
    let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
    let arcs = vec![None];
    // Grid cell [0.0, 0.5] x [0.0, 0.5] has center (0.25, 0.25).
    let (x0, y0, cell, nx, ny) = (-1.0, -1.0, 0.5, 6, 6);
    let top = part_surface(&part, x0, y0, cell, nx, ny);

    // 1. Narrow 0.16 mm scope [0.02, 0.18] misses center (0.25, 0.25); narrow rib inside scope blocks.
    let narrow_scope = rect(0.02, -0.4, 0.18, 0.4);
    let mut rib_in = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
    rib_in.extend(box_tris(p(0.04, -0.4, 1.9), p(0.16, 0.4, 4.0)));
    let r1 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, Some(&rib_in), None, Some(&narrow_scope)).expect("judged").rest;
    assert!(r1.0 > 1.5, "rib inside narrow off-center scope must report rest, got {}", r1.0);

    // 2. Full block stock with the same narrow off-center scope still reports rest via sub-scope witness.
    let full_stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.3));
    let r2 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, Some(&full_stock), None, Some(&narrow_scope)).expect("judged").rest;
    assert!(r2.0 > 5.0, "full stock under narrow off-center scope must report rest, got {}", r2.0);

    // 3. Cell center (0.25, 0.25) inside scope [0.20, 0.48], but stock rib [0.04, 0.16] is outside scope -> 0.0.
    let other_half = rect(0.20, -0.4, 0.48, 0.4);
    let r3 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, Some(&rib_in), None, Some(&other_half)).expect("judged").rest;
    assert_eq!(r3.0, 0.0, "out-of-scope witness in same cell must not trigger rest, got {}", r3.0);

    // 4. Empty scope fails closed with OverBudget (never silent 0.0).
    let empty = Region::empty();
    let r4 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, Some(&full_stock), None, Some(&empty));
    assert!(matches!(r4, Err(HiddenRest::OverBudget { .. })), "empty scope must fail closed, got {r4:?}");
}

#[test]
fn unscope_tangent_rib_keeps_the_cell_centre_rest() {
    // No scope: the rib misses (0.25, 0.25) and its witness stands nearer the pass; keep main's centre check.
    let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
    part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
    let stock = box_tris(p(0.02, -0.4, 1.9), p(0.16, 0.4, 4.0));
    let (x0, y0, cell, nx, ny) = (-1.0, -1.0, 0.5, 6, 6);
    let top = part_surface(&part, x0, y0, cell, nx, ny);
    let path_x = 0.25 - (3.0 + 0.04 + 0.15);
    let segs = vec![(p(path_x, -2.0, 2.0), p(path_x, 2.0, 2.0))];
    let arcs = vec![None];
    let r = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, Some(&stock), None, None).expect("judged").rest;
    assert!(r.0 > 0.12, "no-scope tangent rib must keep the cell-centre rest, got {}", r.0);
}

fn closed_cyl(r: f64, z_lo: f64, h: f64, tilt_deg: f64, rings: usize, segs: usize) -> Vec<Triangle> {
    let slope = tilt_deg.to_radians().tan();
    let pt = |idx: f64, z: f64| {
        let th = std::f64::consts::TAU * idx.rem_euclid(segs as f64) / segs as f64;
        p(r * th.cos(), r * th.sin() + (z - z_lo) * slope, z)
    };
    let mut tris = Vec::new();
    for ring in 0..rings {
        let (z0, z1) = (z_lo + h * ring as f64 / rings as f64, z_lo + h * (ring + 1) as f64 / rings as f64);
        let off = if ring % 2 == 0 { 0.0 } else { 0.5 };
        for s in 0..segs {
            let i0 = s as f64 + off;
            let (b0, b1, t0, t1) = (pt(i0, z0), pt(i0 + 1.0, z0), pt(i0 + 0.5, z1), pt(i0 + 1.5, z1));
            tris.push(Triangle::new(b0, b1, t0));
            tris.push(Triangle::new(b1, t1, t0));
        }
    }
    let top_off = if rings.is_multiple_of(2) { 0.0 } else { 0.5 };
    for s in 0..segs {
        tris.push(Triangle::new(p(0.0, 0.0, z_lo), pt((s + 1) as f64, z_lo), pt(s as f64, z_lo)));
        let i0 = s as f64 + top_off;
        tris.push(Triangle::new(p(0.0, h * slope, z_lo + h), pt(i0, z_lo + h), pt(i0 + 1.0, z_lo + h)));
    }
    tris
}

#[test]
fn hidden_rest_skips_vertical_curved_wall_chord_sliver() {
    let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
    let arcs = vec![None];
    // Closed 2-manifold vertical cylinder with 4 staggered rings (sagitta ~ 0.0048 mm):
    // sample across the rim at x ~ 5.0 where staggered wall slivers overlap in XY.
    let part = closed_cyl(5.0, 0.0, 10.0, 0.0, 4, 72);
    let (x0, y0, cell, nx, ny) = (4.99, -0.02, 0.002, 10, 20);
    let top = part_surface(&part, x0, y0, cell, nx, ny);
    let (rest, _) = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None, None, None).expect("judged").rest;
    assert_eq!(rest, 0.0, "vertical curved-wall sliver must not trigger hidden rest, got {rest}");

    // Counter-test: real steep overhang (0.5 mm run >= 0.02 mm) stays reported.
    let mut with_real = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.0));
    with_real.push(Triangle::new(p(-2.0, -0.25, 3.0), p(2.0, -0.25, 3.0), p(0.0, 0.25, 7.0)));
    with_real.push(Triangle::new(p(-2.0, -0.25, 4.0), p(2.0, -0.25, 4.0), p(0.0, 0.25, 8.0)));
    let top_real = part_surface(&with_real, -0.05, -0.05, 0.02, 5, 5);
    let (rest_real, _) = hidden_rest(&with_real, &segs, &arcs, &top_real, (-0.05, -0.05, 0.02), 5, 5, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None, None, None).expect("judged").rest;
    assert!(rest_real > 1.0, "real 0.5 mm-run steep overhang must still report hidden rest, got {rest_real}");
}

#[test]
fn hidden_rest_keeps_finely_subdivided_leaning_overhang() {
    let segs = vec![(p(-8.0, 0.0, 17.5), p(8.0, 0.0, 17.5))];
    let arcs = vec![None];
    let check = |part: &[Triangle], (x0, y0, cell, nx, ny): (f64, f64, f64, usize, usize), label: &str| {
        let top = part_surface(part, x0, y0, cell, nx, ny);
        let (rest, _) = hidden_rest(part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None, None, None).expect("judged").rest;
        assert!(rest > 1.0, "{label}: occluded floor must report hidden rest, got {rest}");
    };
    for &(n, t_junc, z_gap, label) in &[
        (1usize, false, 0.0, "1 strip"), (40, false, 0.0, "40 strips"),
        (60, false, 0.0, "60 strips"), (100, false, 0.0, "100 strips"),
        (100, true, 0.0, "T-junctions"), (100, false, 1e-6, "1e-6 gap"),
    ] {
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        let (z_lo, h, run) = (3.0, 11.43, 1.0);
        let mut q = |a: Point3, b: Point3, c: Point3, d: Point3| { part.push(Triangle::new(a, b, c)); part.push(Triangle::new(a, c, d)); };
        q(p(-6.0, -6.0, z_lo), p(-6.0, 0.0, z_lo), p(6.0, 0.0, z_lo), p(6.0, -6.0, z_lo));
        q(p(-6.0, -6.0, z_lo + h), p(6.0, -6.0, z_lo + h), p(6.0, run, z_lo + h), p(-6.0, run, z_lo + h));
        q(p(-6.0, -6.0, z_lo), p(6.0, -6.0, z_lo), p(6.0, -6.0, z_lo + h), p(-6.0, -6.0, z_lo + h));
        for i in 0..n {
            let at = |k: usize| (run * k as f64 / n as f64, z_lo + h * k as f64 / n as f64);
            let ((ya, mut za), (yb, mut zb)) = (at(i), at(i + 1));
            if i % 2 == 1 { za += z_gap; zb += z_gap; }
            let cols = if t_junc { if i % 2 == 0 { 3 } else { 4 } } else { 1 };
            for c in 0..cols {
                let (xa, xb) = (-6.0 + 12.0 * c as f64 / cols as f64, -6.0 + 12.0 * (c + 1) as f64 / cols as f64);
                q(p(xa, ya, za), p(xa, yb, zb), p(xb, yb, zb), p(xb, ya, za));
            }
        }
        check(&part, (-2.0, 0.105, 0.2, 20, 4), label);
    }
    // Tilted 2-deg staggered cylinder (50 rings) overhanging a lower ledge at Z = 2
    let mut tilted = box_tris(p(-12.0, -12.0, 0.0), p(12.0, 12.0, 2.0));
    tilted.extend(closed_cyl(10.0, 3.0, 11.43, 2.0, 50, 72));
    check(&tilted, (-0.5, 10.05, 0.05, 20, 6), "tilted 2-deg cylinder");
}
