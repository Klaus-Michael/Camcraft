use super::wall_sliver::vertical_wall_sliver_mask;
use crate::geometry::{Point3, Triangle};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// Closed 2-manifold staggered cylinder/cone/tilted-cylinder with bottom & top caps
/// (and optional 45-degree top chamfer). Every edge has exactly one partner.
fn closed_staggered_cylinder(
    r0: f64,
    r1: f64,
    h: f64,
    tilt_deg: f64,
    rings: usize,
    segs: usize,
    chamfer_top: bool,
) -> (Vec<Triangle>, usize) {
    let slope = tilt_deg.to_radians().tan();
    let pt = |rad: f64, idx: f64, z: f64| {
        let wrapped = idx.rem_euclid(segs as f64);
        let th = std::f64::consts::TAU * wrapped / segs as f64;
        p(rad * th.cos(), rad * th.sin() + z * slope, z)
    };
    let mut tris = Vec::new();
    for ring in 0..rings {
        let (f0, f1) = (ring as f64 / rings as f64, (ring + 1) as f64 / rings as f64);
        let (ra, za) = (r0 + (r1 - r0) * f0, h * f0);
        let (rb, zb) = (r0 + (r1 - r0) * f1, h * f1);
        let base_off = if ring % 2 == 0 { 0.0 } else { 0.5 };
        for s in 0..segs {
            let i0 = s as f64 + base_off;
            let b0 = pt(ra, i0, za);
            let b1 = pt(ra, i0 + 1.0, za);
            let t0 = pt(rb, i0 + 0.5, zb);
            let t1 = pt(rb, i0 + 1.5, zb);
            tris.push(Triangle::new(b0, b1, t0));
            tris.push(Triangle::new(b1, t1, t0));
        }
    }
    let wall_count = tris.len();
    // Bottom cap at z = 0
    let bot_c = p(0.0, 0.0, 0.0);
    for s in 0..segs {
        tris.push(Triangle::new(bot_c, pt(r0, (s + 1) as f64, 0.0), pt(r0, s as f64, 0.0)));
    }
    // Optional 45-degree top chamfer + top cap
    let top_off = if rings.is_multiple_of(2) { 0.0 } else { 0.5 };
    let (top_r, top_z) = if chamfer_top {
        for s in 0..segs {
            let i0 = s as f64 + top_off;
            let (b0, b1) = (pt(r1, i0, h), pt(r1, i0 + 1.0, h));
            let (c0, c1) = (pt(r1 - 1.0, i0, h + 1.0), pt(r1 - 1.0, i0 + 1.0, h + 1.0));
            tris.push(Triangle::new(b0, b1, c1));
            tris.push(Triangle::new(b0, c1, c0));
        }
        (r1 - 1.0, h + 1.0)
    } else {
        (r1, h)
    };
    let top_c = p(0.0, top_z * slope, top_z);
    for s in 0..segs {
        let i0 = s as f64 + top_off;
        tris.push(Triangle::new(top_c, pt(top_r, i0, top_z), pt(top_r, i0 + 1.0, top_z)));
    }
    (tris, wall_count)
}

fn push_quad(tris: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    tris.push(Triangle::new(a, b, c));
    tris.push(Triangle::new(a, c, d));
}

/// Closed 2-manifold block whose front wall follows the polyline `profile` of
/// `(y, z)` points from `z = 0` to `z = h`, with end caps sharing every edge.
fn closed_profile_block(w: f64, profile: &[(f64, f64)]) -> (Vec<Triangle>, usize) {
    let mut tris = Vec::new();
    for win in profile.windows(2) {
        let ((y0, z0), (y1, z1)) = (win[0], win[1]);
        push_quad(&mut tris, p(0.0, y0, z0), p(0.0, y1, z1), p(w, y1, z1), p(w, y0, z0));
    }
    let front_count = tris.len();
    let (y_bot, z_bot) = profile[0];
    let (y_top, z_top) = profile[profile.len() - 1];
    push_quad(&mut tris, p(0.0, 0.0, z_bot), p(0.0, y_bot, z_bot), p(w, y_bot, z_bot), p(w, 0.0, z_bot));
    push_quad(&mut tris, p(0.0, 0.0, z_top), p(w, 0.0, z_top), p(w, y_top, z_top), p(0.0, y_top, z_top));
    push_quad(&mut tris, p(0.0, 0.0, z_bot), p(w, 0.0, z_bot), p(w, 0.0, z_top), p(0.0, 0.0, z_top));
    // Left (x = 0) and right (x = w) end caps sharing every front-profile edge
    let (l0, r0) = (p(0.0, 0.0, z_bot), p(w, 0.0, z_bot));
    for win in profile.windows(2) {
        let ((y0, z0), (y1, z1)) = (win[0], win[1]);
        tris.push(Triangle::new(l0, p(0.0, y1, z1), p(0.0, y0, z0)));
        tris.push(Triangle::new(r0, p(w, y0, z0), p(w, y1, z1)));
    }
    tris.push(Triangle::new(l0, p(0.0, 0.0, z_top), p(0.0, y_top, z_top)));
    tris.push(Triangle::new(r0, p(w, y_top, z_top), p(w, 0.0, z_top)));
    (tris, front_count)
}

#[test]
fn staggered_vertical_cylinder_chord_slivers_are_skipped() {
    let (tris, wall_count) = closed_staggered_cylinder(10.0, 10.0, 10.0, 0.0, 20, 72, true);
    let mask = vertical_wall_sliver_mask(&tris);
    assert!(mask[..wall_count].iter().all(|&s| s), "every closed vertical cylinder chord sliver must be skipped");
    assert!(mask[wall_count..].iter().all(|&s| !s), "caps and 45-deg chamfer must stay kept");
}

#[test]
fn tilted_staggered_cylinder_overhangs_are_kept() {
    // Pins Check 2 (local horizontal-normal sectors): at 1 and 2 deg with 50/80
    // staggered rings, every facet has cos_z < 0.15 and dr < chord sagitta, so
    // Check 1 alone sees isolated slivers and full-circumference averaging cancels
    // to ~0. Local sector profiling keeps every overhanging facet.
    for tilt_deg in [1.0, 2.0, 5.0] {
        for rings in [20usize, 50, 80] {
            let (tris, wall_count) = closed_staggered_cylinder(10.0, 10.0, 11.43, tilt_deg, rings, 72, false);
            let mask = vertical_wall_sliver_mask(&tris);
            assert!(
                mask[..wall_count].iter().all(|&s| !s),
                "tilted cylinder ({tilt_deg} deg, {rings} rings): all wall facets must be kept"
            );
        }
    }
}

#[test]
fn staggered_drafted_cone_overhang_is_kept() {
    // Pins smooth-slope attachment: T_down has cos_z >= 0.15 while T_up has cos_z < 0.15.
    let (tris, wall_count) = closed_staggered_cylinder(10.0, 11.0, 11.43, 0.0, 200, 72, false);
    let mask = vertical_wall_sliver_mask(&tris);
    assert!(mask[..wall_count].iter().all(|&s| !s), "every staggered drafted cone facet must be kept");
}

#[test]
fn narrow_leaning_tab_on_wide_planar_vertical_wall_is_kept() {
    // Pins Check 1 uniquely: a closed 2-manifold block where a 1 mm-wide leaning
    // tab (1.0 mm overhang over 60 strips) shares the horizontal seam at z = 5
    // with a 101 mm-wide planar vertical wall (same h = (0, +1)). Check 2's
    // width-weighted mean run is ~1/101 = 0.0099 mm (< 0.02 mm), so removing
    // Check 1 turns this test red.
    let (h, run, n, z_base) = (11.43, 1.0, 60usize, 5.0);
    let z_top = z_base + h;
    let mut tris = Vec::new();
    // 1 mm-wide leaning tab on x in [0, 1], z in [5, 16.43]
    for i in 0..n {
        let (f0, f1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (y0, y1) = (10.0 + run * f0, 10.0 + run * f1);
        let (z0, z1) = (z_base + h * f0, z_base + h * f1);
        push_quad(&mut tris, p(0.0, y0, z0), p(0.0, y1, z1), p(1.0, y1, z1), p(1.0, y0, z0));
    }
    let tab_count = tris.len();
    // Planar vertical lower front wall (x in [0, 1] and [1, 101], z in [0, 5])
    // and 100 mm-wide upper vertical wall (x in [1, 101], z in [5, 16.43])
    push_quad(&mut tris, p(0.0, 10.0, 0.0), p(0.0, 10.0, z_base), p(1.0, 10.0, z_base), p(1.0, 10.0, 0.0));
    push_quad(&mut tris, p(1.0, 10.0, 0.0), p(1.0, 10.0, z_base), p(101.0, 10.0, z_base), p(101.0, 10.0, 0.0));
    push_quad(&mut tris, p(1.0, 10.0, z_base), p(1.0, 10.0, z_top), p(101.0, 10.0, z_top), p(101.0, 10.0, z_base));
    // Perpendicular step cap at x = 1 closing the tab overhang (h = (+1, 0))
    let pivot = p(1.0, 10.0, z_base);
    for i in 0..n {
        let (f0, f1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (y0, y1) = (10.0 + run * f0, 10.0 + run * f1);
        let (z0, z1) = (z_base + h * f0, z_base + h * f1);
        tris.push(Triangle::new(pivot, p(1.0, y0, z0), p(1.0, y1, z1)));
    }
    tris.push(Triangle::new(pivot, p(1.0, 10.0 + run, z_top), p(1.0, 10.0, z_top)));
    // Left end cap (x = 0) sharing every tab edge and base edge
    let l0 = p(0.0, 0.0, 0.0);
    tris.push(Triangle::new(l0, p(0.0, 10.0, z_base), p(0.0, 10.0, 0.0)));
    for i in 0..n {
        let (f0, f1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (y0, y1) = (10.0 + run * f0, 10.0 + run * f1);
        let (z0, z1) = (z_base + h * f0, z_base + h * f1);
        tris.push(Triangle::new(l0, p(0.0, y1, z1), p(0.0, y0, z0)));
    }
    tris.push(Triangle::new(l0, p(0.0, 0.0, z_top), p(0.0, 10.0 + run, z_top)));
    // Right end cap (x = 101)
    let r0 = p(101.0, 0.0, 0.0);
    tris.push(Triangle::new(r0, p(101.0, 10.0, 0.0), p(101.0, 10.0, z_base)));
    tris.push(Triangle::new(r0, p(101.0, 10.0, z_base), p(101.0, 10.0, z_top)));
    tris.push(Triangle::new(r0, p(101.0, 10.0, z_top), p(101.0, 0.0, z_top)));
    // Back (y = 0), bottom (z = 0), top caps (z = z_top)
    push_quad(&mut tris, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 0.0, z_top), p(0.0, 0.0, z_top));
    push_quad(&mut tris, p(1.0, 0.0, 0.0), p(101.0, 0.0, 0.0), p(101.0, 0.0, z_top), p(1.0, 0.0, z_top));
    push_quad(&mut tris, p(0.0, 0.0, 0.0), p(0.0, 10.0, 0.0), p(1.0, 10.0, 0.0), p(1.0, 0.0, 0.0));
    push_quad(&mut tris, p(1.0, 0.0, 0.0), p(1.0, 10.0, 0.0), p(101.0, 10.0, 0.0), p(101.0, 0.0, 0.0));
    push_quad(&mut tris, p(0.0, 0.0, z_top), p(1.0, 0.0, z_top), p(1.0, 10.0 + run, z_top), p(0.0, 10.0 + run, z_top));
    push_quad(&mut tris, p(1.0, 0.0, z_top), p(101.0, 0.0, z_top), p(101.0, 10.0, z_top), p(1.0, 10.0, z_top));

    let mask = vertical_wall_sliver_mask(&tris);
    assert!(mask[..tab_count].iter().all(|&s| !s), "every narrow leaning tab facet must be kept");
}

#[test]
fn interleaved_vertical_quantized_flatter_sliver_and_edge_fail_closed() {
    // 1. 40 steep strips (run 0.015 mm, h 0.2 mm) interleaved with 0.05 mm vertical strips
    let mut prof_vert = vec![(10.0, 0.0)];
    let (mut y, mut z) = (10.0, 0.0);
    for i in 0..40 {
        y += 0.015;
        z += 0.2;
        prof_vert.push((y, z));
        if i + 1 < 40 {
            z += 0.05;
            prof_vert.push((y, z));
        }
    }
    let (tris_v, front_v) = closed_profile_block(20.0, &prof_vert);
    let mask_v = vertical_wall_sliver_mask(&tris_v);
    for i in 0..40 {
        let base = i * 4; // 2 steep tris + 2 vertical tris per pair
        assert!(!mask_v[base] && !mask_v[base + 1], "interleaved steep strip {i} must be kept");
    }
    assert!(front_v > 0);

    // 2. 3-decimal quantized 1-deg leaning plane (400 strips): alternating vertical & 0.001 mm steps
    let prof_q: Vec<(f64, f64)> = (0..=400)
        .map(|k| {
            let f = k as f64 / 400.0;
            let zq = 11.43 * f;
            let yq = ((10.0 + zq * 1.0_f64.to_radians().tan()) * 1000.0).round() / 1000.0;
            (yq, zq)
        })
        .collect();
    let (tris_q, front_q) = closed_profile_block(20.0, &prof_q);
    let mask_q = vertical_wall_sliver_mask(&tris_q);
    let kept_steep = (0..front_q).filter(|&k| !mask_q[k]).count();
    assert!(kept_steep >= 300, "quantized 1-deg leaning strips must stay kept, got {kept_steep}");

    // 3. 40 steep strips (0.015 mm) interleaved with 53-deg flatter slivers (0.002 mm)
    let mut prof_flat = vec![(10.0, 0.0)];
    let (mut yf, mut zf) = (10.0, 0.0);
    for i in 0..40 {
        yf += 0.015;
        zf += 0.2;
        prof_flat.push((yf, zf));
        if i + 1 < 40 {
            yf += 0.002;
            zf += 0.0015; // ~53 deg from vertical (cos_z = 0.8 >= 0.65)
            prof_flat.push((yf, zf));
        }
    }
    let (tris_f, front_f) = closed_profile_block(20.0, &prof_flat);
    let mask_f = vertical_wall_sliver_mask(&tris_f);
    assert!(mask_f[..front_f].iter().all(|&s| !s), "all steep + 53-deg sliver strips must be kept");

    // 4. Non-finite normal length (1e155 mm) fails closed (kept); zero-area skipped
    let huge = Triangle::new(p(0.0, 0.0, 0.0), p(1e155, 0.0, 0.0), p(0.0, 1e155, 1e155));
    let zero = Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(2.0, 0.0, 0.0));
    assert!(!vertical_wall_sliver_mask(&[huge])[0], "overflowed normal must fail closed");
    assert!(vertical_wall_sliver_mask(&[zero])[0], "zero-area facet must be skipped");
}
