//! #2673 pin for whole-model 2D Contour: the thin strip that
//! `FRESH_HALF_WIDTH` lets stand to Top Z. A ring whose sweep reaches less
//! than 0.05 mm outside the sweeps cut before it is not stepped down from
//! Top Z (`contour_whole_reach`): it cuts that strip at its first level,
//! the full height from Top Z at once. On a slow chamfer each band's outline
//! grows by such a strip. The test measures the widest and the tallest strip
//! a pass cuts, from the generated path.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_whole, contour_whole_reach).
//!
//! Provenance: our own tapered manifold test mesh; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies};
use camcraft_motion::machining3d::Entry3D;

/// A regular `N`-gon of circumradius `r` (counter-clockwise).
fn ngon(r: f64) -> Vec<(f64, f64)> {
    (0..N).map(|k| (std::f64::consts::TAU * k as f64 / N as f64).sin_cos()).map(|(s, c)| (r * c, r * s)).collect()
}

const N: usize = 64;

/// A round frustum (an `N`-gon cone): radius `lo` at Z 0, `hi` at `top`,
/// capped; `hi < lo` is a chamfer that grows outward below Top Z.
fn frustum(lo: f64, hi: f64, top: f64) -> Vec<Triangle> {
    let (b, t) = (ngon(lo), ngon(hi));
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    let mut f = Vec::new();
    for k in 1..N - 1 {
        f.push(Triangle::new(p(b[0], 0.0), p(b[k + 1], 0.0), p(b[k], 0.0)));
        f.push(Triangle::new(p(t[0], top), p(t[k], top), p(t[k + 1], top)));
    }
    for k in 0..N {
        let n = (k + 1) % N;
        f.push(Triangle::new(p(b[k], 0.0), p(b[n], 0.0), p(t[n], top)));
        f.push(Triangle::new(p(b[k], 0.0), p(t[n], top), p(t[k], top)));
    }
    f
}

fn params(top: f64, stepdown: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: top + 10.0,
        retract_z: top + 5.0,
        top_z: top,
        bottom_z: 0.0,
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The Z of each lap (a run of level feed moves), in path order.
fn laps(path: &Toolpath) -> Vec<f64> {
    let mut out = Vec::new();
    let mut open = false;
    for m in &path.moves {
        let level = m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9;
        if level && !open {
            out.push(m.to.z);
        }
        open = level;
    }
    out
}

/// The radius of the circle with the area of the part's section at `z`.
fn radius_at(f: &[Triangle], z: f64) -> f64 {
    let a = slice::slice(f, z + 1e-3).expect("section").area().abs();
    (a / std::f64::consts::PI).sqrt()
}

#[test]
fn a_slow_chamfer_cuts_strips_under_0_05_mm_at_full_height() {
    // A round chamfer that grows 0.02 mm per mm of depth, stepdown 2: each
    // band's outline is 0.04 mm wider than the one before it.
    let (top, step) = (20.0, 2.0);
    let f = frustum(20.4, 20.0, top);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, &f, &[], &params(top, step)).expect("whole contour");
    assert!(path.all_finite() && path.is_chained());

    // One lap at each flat level, each at its own level: every ring is cut
    // once, at the level where its outline appears, and none steps down
    // from Top Z (its strip is under `FRESH_HALF_WIDTH` on each side).
    let zs = laps(&path);
    let flat: Vec<f64> = (0..10).map(|k| top - step * (k + 1) as f64).collect();
    assert_eq!(zs, flat, "one lap per level: {:?}", path.notes);

    // The strip a ring cuts at its first pass: as wide as its outline grows
    // past the ring cut before it, as tall as from Top Z down to the pass
    // (the contour takes the material outside every sweep to stand to Top Z).
    let strips: Vec<(f64, f64)> =
        zs.windows(2).map(|w| (radius_at(&f, w[1]) - radius_at(&f, w[0]), top - w[1])).collect();
    let widest = strips.iter().map(|s| s.0).fold(0.0, f64::max);
    let tallest = strips.iter().map(|s| s.1).fold(0.0, f64::max);
    // Measured: 0.040 mm wide, 20 mm tall (the last ring, from Top Z 20 to
    // Z 0). `docs/user-guide/contour-whole-model.md` names it for the user;
    // `docs/decisions/4659-whole-model-contour-owed.md` records why it stands.
    assert!(widest > 0.035 && widest < 0.05, "widest strip {widest}: {strips:?}");
    assert!((tallest - top).abs() < 1e-9, "tallest strip {tallest}: {strips:?}");
}
