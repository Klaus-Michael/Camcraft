//! The stated-axis law's own tests (#2772 parts 1-2): a revolve holds
//! its stated line and reads the same axis the fit reads; a stated
//! line the part does not turn about refuses by name; a helical part
//! refuses with the freeform's 4-axis wording - the radial kinds stay
//! locked until the radial drop slice can hold them.
//!
//! Provenance: our own fixtures; nothing of vendor binaries.

use super::*;
use crate::geometry::{Point3, Triangle};

const TAU: f64 = std::f64::consts::TAU;

/// The turned bar's meridian (rho, s): wall r6, shoulder, neck r5.
const MERIDIAN: [(f64, f64); 6] = [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];

/// The bar revolved about `axis` (0 = world X, laid; 1 = world Y;
/// 2 = world Z, standing), `n` facets around.
fn bar(axis: usize, n: usize) -> Vec<Triangle> {
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        match axis {
            0 => Point3::new(s, rho * th.cos(), rho * th.sin()),
            1 => Point3::new(rho * th.cos(), s, rho * th.sin()),
            _ => Point3::new(rho * th.cos(), rho * th.sin(), s),
        }
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..n {
            let k = (j + 1) % n;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

/// The reporter's kind of part (#2772): a 4-lobe helical sweep about
/// world X - the compressor rotor's lobes turning as x advances -
/// clamped ON the stated A line through the origin. Its normals share
/// no rotation axis (the free fit's own refusal).
fn rotor(turns: f64) -> Vec<Triangle> {
    let rate = turns * TAU / 32.0;
    let (nth, nx) = (96usize, 32usize);
    let rho = |th: f64| 5.0 + 1.5 * (4.0 * th).cos();
    let pt = |th_i: usize, x: f64| {
        let th = TAU * th_i as f64 / nth as f64;
        let (s, c) = (rate * x).sin_cos();
        let r = rho(th);
        let (bs, bc) = th.sin_cos();
        Point3::new(x, r * (bc * c - bs * s), r * (bs * c + bc * s))
    };
    let mut f = Vec::new();
    for thi in 0..nth {
        let tk = (thi + 1) % nth;
        for st in 0..nx {
            let (x0, x1) = (-16.0 + 32.0 * st as f64 / nx as f64, -16.0 + 32.0 * (st + 1) as f64 / nx as f64);
            let (a1, a2, b1, b2) = (pt(thi, x0), pt(tk, x0), pt(thi, x1), pt(tk, x1));
            f.push(Triangle::new(a1, a2, b2));
            f.push(Triangle::new(a1, b2, b1));
        }
    }
    let cap = |f: &mut Vec<Triangle>, x: f64, outward: bool| {
        let c = Point3::new(x, 0.0, 0.0);
        for thi in 0..nth {
            let tk = (thi + 1) % nth;
            let (a, b) = (pt(thi, x), pt(tk, x));
            f.push(if outward { Triangle::new(c, a, b) } else { Triangle::new(c, b, a) });
        }
    };
    cap(&mut f, -16.0, false);
    cap(&mut f, 16.0, true);
    f
}

/// A stated line through the world origin along `dir`, the work
/// offset's own position when the document sets none.
fn line(dir: [f64; 3]) -> Axis {
    canonical(dir, Point3::new(0.0, 0.0, 0.0)).expect("a direction")
}

/// The miter-cut cylinder (#5273): a tube along world X, radius `r`,
/// from the square end at `x0` to a far end cut by the 45-degree
/// plane `x + y = q`. The wall and the square end agree with X; the
/// angled end plane is the ONLY disagreeing face - an end feature,
/// like the lathe fit's flats and keyways.
fn mitered(r: f64, x0: f64, q: f64, n: usize) -> Vec<Triangle> {
    let ring = |x: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    // The cut's station at each bearing: the plane meets the wall at
    // x = q - y = q - r cos(th).
    let cut = |j: usize| q - r * (TAU * j as f64 / n as f64).cos();
    let mut f = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        let (a1, a2, b1, b2) = (ring(x0, j), ring(x0, k), ring(cut(j), j), ring(cut(k), k));
        f.push(Triangle::new(a1, a2, b2));
        f.push(Triangle::new(a1, b2, b1));
    }
    let (c0, cq) = (Point3::new(x0, 0.0, 0.0), Point3::new(q, 0.0, 0.0));
    for j in 0..n {
        let k = (j + 1) % n;
        // The square end: fan to the end's centre ...
        f.push(Triangle::new(c0, ring(x0, k), ring(x0, j)));
        // ... and the angled end plane: fan from the plane's own foot
        // of the axis (the ellipse's centre) to the cut ring.
        f.push(Triangle::new(cq, ring(cut(j), j), ring(cut(k), k)));
    }
    f
}

/// Every vertex of `facets` moved by `off`: a common model or WCS
/// translation (the review of PR #3674).
fn moved(facets: &[Triangle], off: [f64; 3]) -> Vec<Triangle> {
    let at = |p: Point3| Point3::new(p.x + off[0], p.y + off[1], p.z + off[2]);
    facets
        .iter()
        .map(|t| Triangle::new(at(t.a), at(t.b), at(t.c)))
        .collect()
}

#[test]
fn a_revolve_holds_its_stated_line_and_reads_the_fitted_axis() {
    let facets = bar(0, 16);
    let stated = line([1.0, 0.0, 0.0]);
    let held = holds(&facets, stated).expect("the bar turns about the stated line");
    let fitted = super::super::axis::fit(&facets).expect("the bar is a revolve");
    assert_eq!(held, fitted, "the stated line reads the very axis the fit reads");
    // The same judgement over several lines (a trunnion's pair) picks
    // the one that holds, in the caller's order.
    let standing = bar(2, 16);
    let held = holds_any(
        &standing,
        &[line([1.0, 0.0, 0.0]), line([0.0, 0.0, 1.0])],
    )
    .expect("the standing bar turns about the vertical line");
    assert_eq!(held, super::super::axis::fit(&standing).expect("the standing bar is a revolve"));
}

#[test]
fn the_canonical_line_is_signed_and_pinned_like_the_fit() {
    // Either sign of a stated direction is one line, and the origin is
    // pinned to the fit's own foot through the anchor.
    for dir in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [2.0, 0.0, 0.0]] {
        let ax = canonical(dir, Point3::new(30.0, 12.0, -8.0)).expect("a direction");
        assert_eq!(ax.dir, Point3::new(1.0, 0.0, 0.0), "{dir:?} signs one way");
        assert_eq!(ax.origin, Point3::new(0.0, 12.0, -8.0), "the line runs through the anchor, pinned to the fit's own foot");
    }
    let up = canonical([0.0, 0.0, -5.0], Point3::new(4.0, 5.0, 9.0)).expect("a direction");
    assert_eq!(up.dir, Point3::new(0.0, 0.0, 1.0));
    assert_eq!(up.origin, Point3::new(4.0, 5.0, 0.0), "the origin pins to the fit's foot");
    assert!(canonical([0.0, 0.0, 0.0], Point3::new(0.0, 0.0, 0.0)).is_none(), "zero is no direction");
    assert!(canonical([f64::NAN, 0.0, 0.0], Point3::new(0.0, 0.0, 0.0)).is_none(), "garbage is no direction");
}

#[test]
fn a_stated_line_the_part_does_not_turn_about_refuses_by_name() {
    // The laid bar with the line stated along Z: a revolve placed off
    // the stated line - the refusal names the part's own axis and the
    // acts that fix it, never a silent fall back to the fit.
    let facets = bar(0, 16);
    let e = judged_any(&facets, &[("A".into(), line([0.0, 0.0, 1.0]))]).expect_err("the bar does not turn about Z");
    let e = e.to_string();
    assert!(e.contains("disagree with the stated rotary line (A)"), "{e}");
    assert!(e.contains("they turn about their own axis"), "{e}");
    assert!(e.contains("Align the part on the stated line"), "{e}");
    assert!(e.contains("move the work offset"), "{e}");
    // A stated line off the part by a hair of the work offset's own
    // anchor still refuses: the line moved, not the part.
    let moved = canonical([1.0, 0.0, 0.0], Point3::new(0.0, 30.0, 0.0)).expect("a direction");
    let e = judged_any(&facets, &[("A".into(), moved)]).expect_err("the line stands 30 mm off the part");
    assert!(e.to_string().contains("they turn about their own axis"), "{e}");
}

#[test]
fn a_helical_part_refuses_the_stated_line_with_the_4_axis_wording() {
    // The reporter's kind of part: clamped ON the stated A line, its
    // lobes helical. The raster stays locked (the radial pose would
    // gouge), so the refusal keeps the freeform's wording - the fit
    // refuses the mesh too, which the message says honestly.
    let facets = rotor(2.0);
    assert!(super::super::axis::fit(&facets).is_err(), "the helical lobes share no rotation axis");
    let e = judged_any(&facets, &[("A".into(), line([1.0, 0.0, 0.0]))]).expect_err("the radial kinds stay locked on helical lobes");
    let e = e.to_string();
    assert!(e.contains("disagree with the stated rotary line (A)"), "{e}");
    assert!(e.contains("share no rotation axis"), "{e}");
    assert!(e.contains("Rotary Offset plans contact for a turned surface"), "{e}");
    assert!(e.contains("5-Axis"), "{e}");
}

#[test]
fn a_miter_cut_cylinder_holds_its_stated_line() {
    // #5273: the reporter's part. The wall and the square end agree
    // with X; the angled end plane is the only disagreeing face, an
    // end feature the band never machines - tolerated the way the
    // lathe fit tolerates flats and keyways. The judgement keeps the
    // STATED line itself - never a refit onto the part.
    let facets = mitered(10.0, 0.0, 40.0, 16);
    let stated = line([1.0, 0.0, 0.0]);
    let held = holds(&facets, stated).expect("the angled end plane is an end feature");
    assert_eq!(held, stated, "the judgement keeps the stated line itself");
    assert!(judged_any(&facets, &[("A".into(), stated)]).is_ok());
}

#[test]
fn a_two_ended_miter_still_refuses_by_name() {
    // The tolerance is a MINORITY law: cut BOTH ends at 45 degrees
    // and the disagreeing faces outgrow the fit's consensus share -
    // the part is mostly not revolved about X and keeps #2772's
    // refusal, worded by the freeform (no axis fits it).
    let n = 16usize;
    let (r, a, b) = (10.0, 10.0, 40.0);
    let ring = |x: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let cut = |end: f64, j: usize| end - r * (TAU * j as f64 / n as f64).cos();
    let mut facets = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        let (a1, a2, b1, b2) = (
            ring(cut(a, j), j),
            ring(cut(a, k), k),
            ring(cut(b, j), j),
            ring(cut(b, k), k),
        );
        facets.push(Triangle::new(a1, a2, b2));
        facets.push(Triangle::new(a1, b2, b1));
    }
    for end in [a, b] {
        let c = Point3::new(end, 0.0, 0.0);
        for j in 0..n {
            let k = (j + 1) % n;
            facets.push(Triangle::new(c, ring(cut(end, j), j), ring(cut(end, k), k)));
        }
    }
    let e = judged_any(&facets, &[("A".into(), line([1.0, 0.0, 0.0]))])
        .expect_err("two angled ends outgrow the minority");
    let e = e.to_string();
    assert!(e.contains("disagree with the stated rotary line (A)"), "{e}");
    assert!(e.contains("share no rotation axis"), "{e}");
}

#[test]
fn a_mitered_tube_refuses_a_line_the_wall_misses() {
    // The tolerance explains an anchor's own excursion, never a line
    // error: the same tube, stated 1 mm off its wall's axis, keeps the
    // refusal - the wall's own meeting share collapses.
    let facets = mitered(10.0, 0.0, 40.0, 16);
    let moved = canonical([1.0, 0.0, 0.0], Point3::new(0.0, 1.0, 0.0)).expect("a direction");
    let e = judged_any(&facets, &[("A".into(), moved)])
        .expect_err("a line 1 mm off the wall refuses");
    assert!(
        e.to_string().contains("disagree with the stated rotary line (A)"),
        "{e}"
    );
}

#[test]
fn an_empty_mesh_refuses_like_the_fit_does() {    let e = judged_any(&[], &[("A".into(), line([1.0, 0.0, 0.0]))]).expect_err("no surface");
    assert!(e.to_string().contains("no surface"), "{e}");
    assert!(holds_any(&[], &[line([1.0, 0.0, 0.0])]).is_none());
}

#[test]
fn a_common_translation_moves_the_hold_with_the_part() {
    // The radius the judge scales its gates by is read ABOUT THE
    // STATED LINE, never off the world origin (the review of PR
    // #3674): a part moved with its line - a common model or WCS
    // translation - holds exactly as it did at home, on every
    // coordinate axis, and reads the same axis the fit reads.
    for (axis, dir) in [(0usize, [1.0, 0.0, 0.0]), (1, [0.0, 1.0, 0.0]), (2, [0.0, 0.0, 1.0])] {
        for off in [
            [0.0, 0.0, 0.0],
            [10000.0, 0.0, 0.0],
            [0.0, 10000.0, 0.0],
            [0.0, 0.0, 10000.0],
            [-2500.0, 30.0, 480.0],
        ] {
            let facets = moved(&bar(axis, 16), off);
            let stated = canonical(dir, Point3::new(off[0], off[1], off[2])).expect("a direction");
            let held = holds(&facets, stated).expect("the moved part turns about its moved line");
            let fitted = super::super::axis::fit(&facets).expect("the moved bar is still a revolve");
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
            assert!(
                near(held.dir.x, fitted.dir.x)
                    && near(held.dir.y, fitted.dir.y)
                    && near(held.dir.z, fitted.dir.z)
                    && near(held.origin.x, fitted.origin.x)
                    && near(held.origin.y, fitted.origin.y)
                    && near(held.origin.z, fitted.origin.z),
                "{off:?} axis {axis}: the stated line reads the axis the fit reads"
            );
        }
    }
}

#[test]
fn a_wrong_line_refuses_on_every_plane_wherever_the_part_sits() {
    // The review of PR #3674: the same geometric disagreement gives
    // the same refusal wherever the part sits. A wrong line a hair
    // off the part's true axis - one on each coordinate plane -
    // refuses at home and after any common translation; the old
    // world-origin radius let the 1 mm error pass behind +10000 mm.
    let facets = bar(0, 16); // the true axis: world X through the origin
    let wrong = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), // parallel, 1 mm off in Y: the XY plane
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), // parallel, 1 mm off in Z: the XZ plane
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), // across the bar, in the YZ plane
    ];
    for off in [
        [0.0, 0.0, 0.0],
        [10000.0, 0.0, 0.0],
        [0.0, 10000.0, 0.0],
        [0.0, 0.0, 10000.0],
        [-2500.0, 30.0, 480.0],
    ] {
        let moved_facets = moved(&facets, off);
        for (dir, at) in wrong {
            let stated =
                canonical(dir, Point3::new(at[0] + off[0], at[1] + off[1], at[2] + off[2])).expect("a direction");
            let e = judged_any(&moved_facets, &[("A".into(), stated)])
                .expect_err("a wrong line refuses wherever the part sits");
            let e = e.to_string();
            assert!(
                e.contains("disagree with the stated rotary line (A)"),
                "{off:?} {dir:?} at {at:?}: {e}"
            );
            assert!(
                e.contains("they turn about their own axis"),
                "{off:?} {dir:?} at {at:?}: {e}"
            );
        }
        // The part's own line, moved with it, still holds.
        let own = canonical([1.0, 0.0, 0.0], Point3::new(off[0], off[1], off[2])).expect("a direction");
        assert!(holds(&moved_facets, own).is_some(), "{off:?}: the part keeps its own moved line");
    }
}

/// The miter-cut cylinder (#5273): the turned wall and the square end
/// agree with X; the 45-degree end face is the minority that does not.
fn miter_bar(n: usize) -> Vec<Triangle> {
    let meridian: [(f64, f64); 4] = [(0.0, -16.0), (6.0, -16.0), (6.0, 16.0), (0.0, 22.0)];
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        Point3::new(s, rho * th.cos(), rho * th.sin())
    };
    let mut f = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..n {
            let k = (j + 1) % n;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

/// The D-flat bar: a turned wall r10 with one flat chord, the minority
/// the robust fit sets aside while the wall vouches for the axis
/// (#2772's named shapes). `chord` is the flat plane's offset; a narrow
/// chord is a feature the plain fit reads round, a wide one leaves a
/// bearing gap even the consensus pass refuses - the scoped judge
/// takes the stated line either way.
fn dflat_bar(chord: f64, n: usize) -> Vec<Triangle> {
    let r = |th: f64| if th.cos() >= chord / 10.0 { chord / th.cos() } else { 10.0 };
    let pt = |th_i: usize, s: f64| {
        let th = TAU * th_i as f64 / n as f64;
        let rr = r(th);
        Point3::new(s, rr * th.cos(), rr * th.sin())
    };
    let mut f = Vec::new();
    for thi in 0..n {
        let tk = (thi + 1) % n;
        for st in 0..8 {
            let (s0, s1) = (-10.0 + 20.0 * st as f64 / 8.0, -10.0 + 20.0 * (st + 1) as f64 / 8.0);
            let (a1, a2, b1, b2) = (pt(thi, s0), pt(tk, s0), pt(thi, s1), pt(tk, s1));
            f.push(Triangle::new(a1, a2, b2));
            f.push(Triangle::new(a1, b2, b1));
        }
    }
    f
}

/// The lobed cylinder: rho varies with the azimuth (three lobes), a
/// capped tube along X - the screw rotor's untwisted cousin. Its
/// normal lines share no axis.
fn lobed_tube(n: usize) -> Vec<Triangle> {
    let rho = |th: f64| 8.0 + 3.0 * (3.0 * th).cos();
    let pt = |th_i: usize, x: f64| {
        let th = TAU * th_i as f64 / n as f64;
        let r = rho(th);
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for thi in 0..n {
        let tk = (thi + 1) % n;
        for st in 0..16 {
            let (x0, x1) = (-8.0 + 16.0 * st as f64 / 16.0, -8.0 + 16.0 * (st + 1) as f64 / 16.0);
            let (a1, a2, b1, b2) = (pt(thi, x0), pt(tk, x0), pt(thi, x1), pt(tk, x1));
            f.push(Triangle::new(a1, a2, b2));
            f.push(Triangle::new(a1, b2, b1));
        }
    }
    let cap = |f: &mut Vec<Triangle>, x: f64, outward: bool| {
        let c = Point3::new(x, 0.0, 0.0);
        for thi in 0..n {
            let tk = (thi + 1) % n;
            let (a, b) = (pt(thi, x), pt(tk, x));
            f.push(if outward { Triangle::new(c, a, b) } else { Triangle::new(c, b, a) });
        }
    };
    cap(&mut f, -8.0, false);
    cap(&mut f, 8.0, true);
    f
}

#[test]
fn the_scoped_judge_accepts_the_miter_end_and_the_dflat_the_fit_sets_aside() {
    // #5273: the stated line the wall turns about is accepted - the
    // angled end face is a minority end feature the robust fit sets
    // aside, never a reason to refuse the band machined on the wall.
    // The D-flat's chord is the same minority, read the same way.
    let miter = miter_bar(48);
    let stated = line([1.0, 0.0, 0.0]);
    let held = holds_any_scoped(&miter, &[stated]).expect("the miter cylinder takes the stated line");
    let fitted = super::super::axis::fit(&miter).expect("the miter cylinder is a revolve to the fit");
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(
        near(held.dir.x, fitted.dir.x)
            && near(held.dir.y, fitted.dir.y)
            && near(held.dir.z, fitted.dir.z)
            && near(held.origin.x, fitted.origin.x)
            && near(held.origin.y, fitted.origin.y)
            && near(held.origin.z, fitted.origin.z),
        "the scoped line reads the wall axis the fit reads: {held:?} vs {fitted:?}"
    );
    // The refusing form accepts too, by either stated name.
    let ax = judged_any_scoped(
        &miter,
        &[("the operation's stated axis".into(), line([1.0, 0.0, 0.0]))],
    )
    .expect("the miter cylinder generates on the stated line");
    assert_eq!(ax, held);
    // The D-flat: a NARROW chord is a feature the fit reads round (the
    // wall vouches, the chord set aside) and the scoped judge takes
    // the stated line; a WIDE chord leaves a bearing gap even the
    // consensus pass refuses - the scoped judge reads the part as the
    // freeform it then is and takes the stated line all the same. The
    // guard, not the gate, keeps that band honest.
    let narrow = dflat_bar(9.75, 64);
    let fitted = super::super::axis::fit(&narrow).expect("the narrow D-flat is a revolve to the fit");
    let held = holds_any_scoped(&narrow, &[line([1.0, 0.0, 0.0])])
        .expect("the narrow D-flat takes the stated line the wall turns about");
    assert!(
        near(held.dir.x, fitted.dir.x) && near(held.dir.y, fitted.dir.y) && near(held.dir.z, fitted.dir.z),
        "the D-flat's scoped line reads the wall axis: {held:?} vs {fitted:?}"
    );
    let wide = dflat_bar(8.0, 64);
    assert!(
        super::super::axis::fit(&wide).is_err(),
        "the wide chord's bearing gap refuses the free fit"
    );
    assert!(
        holds_any_scoped(&wide, &[line([1.0, 0.0, 0.0])]).is_some(),
        "the wide D-flat takes the stated line through the freeform path"
    );
}

#[test]
fn the_scoped_judge_takes_the_stated_line_on_the_freeform_the_fit_refuses() {
    // The reporter's part and its untwisted cousin: the whole-model
    // judge refuses both with the 4-axis wording; the scoped judge
    // reads them as the freeforms they are and takes the stated line -
    // the radial drop and the swept-ball guard keep the band honest.
    let rotor_facets = rotor(2.0);
    assert!(super::super::axis::fit(&rotor_facets).is_err(), "the helical lobes share no rotation axis");
    assert!(holds(&rotor_facets, line([1.0, 0.0, 0.0])).is_none(), "the whole-model judge still refuses the rotor");
    let held = holds_any_scoped(&rotor_facets, &[line([1.0, 0.0, 0.0])])
        .expect("the screw rotor takes the stated line through the scoped judge");
    assert_eq!(held, line([1.0, 0.0, 0.0]), "the stated line itself stands");
    let lobed = lobed_tube(72);
    assert!(
        super::super::axis::fit(&lobed).is_err(),
        "the lobed tube's normals share no rotation axis"
    );
    assert!(
        holds_any_scoped(&lobed, &[line([1.0, 0.0, 0.0])]).is_some(),
        "the lobed tube takes the stated line through the scoped judge"
    );
    // An empty mesh still answers nothing, scoped like unscoped.
    assert!(holds_any_scoped(&[], &[line([1.0, 0.0, 0.0])]).is_none());
    let e = judged_any_scoped(&[], &[("A".into(), line([1.0, 0.0, 0.0]))]).expect_err("no surface");
    assert!(e.to_string().contains("no surface"), "{e}");
}

#[test]
fn the_scoped_judge_still_refuses_a_trusted_revolution_on_another_line() {
    // The conflict detector: the laid bar is a revolve the fit trusts,
    // and a stated line it does not turn about refuses with the align
    // words - a genuinely different fitted axis is named, never
    // silently overridden. A hair off refuses at the whole-model
    // judge's own budget, and a common translation moves the verdict
    // with the part (the review of PR #3674).
    let facets = bar(0, 16);
    let wrong = [
        line([0.0, 0.0, 1.0]),
        canonical([1.0, 0.0, 0.0], Point3::new(0.0, 30.0, 0.0)).expect("a direction"),
        canonical([0.0, 1.0, 0.0], Point3::new(0.0, 0.0, 0.0)).expect("a direction"),
    ];
    for stated in wrong {
        let e = judged_any_scoped(&facets, &[("A".into(), stated)])
            .expect_err("a line the bar does not turn about refuses, scoped like unscoped");
        let e = e.to_string();
        assert!(e.contains("disagree with the stated rotary line (A)"), "{e}");
        assert!(e.contains("they turn about their own axis"), "{e}");
        assert!(e.contains("Align the part on the stated line"), "{e}");
    }
    // A hair off: the whole-model judge's own budget (3 % of the mean
    // radius - 0.18 mm on the r6 bar), not a looser scoped one.
    for dy in [1.0, 2.0] {
        let stated = canonical([1.0, 0.0, 0.0], Point3::new(0.0, dy, 0.0)).expect("a direction");
        let e = judged_any_scoped(&facets, &[("A".into(), stated)])
            .expect_err("the stated line stands off the part");
        assert!(e.to_string().contains("they turn about their own axis"), "{e}");
    }
    // Wherever the part sits, its own line holds and a wrong line
    // refuses - the same verdict the whole-model judge makes.
    for off in [[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [0.0, 10000.0, 0.0], [0.0, 0.0, 10000.0]] {
        let moved_facets = moved(&facets, off);
        let own = canonical([1.0, 0.0, 0.0], Point3::new(off[0], off[1], off[2])).expect("a direction");
        assert!(holds_any_scoped(&moved_facets, &[own]).is_some(), "{off:?}: the part keeps its own moved line");
        let cross = canonical([0.0, 0.0, 1.0], Point3::new(off[0], off[1], off[2])).expect("a direction");
        assert!(
            judged_any_scoped(&moved_facets, &[("A".into(), cross)]).is_err(),
            "{off:?}: a line across the bar refuses wherever the part sits"
        );
    }
}
