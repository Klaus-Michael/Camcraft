//! The floor-stepover laws of the V-carve's flat clearing (#8134): a
//! stepover that leaves bands the cone cannot reach is refused by name,
//! and the ridge reading proves no full-depth rib stands at the named
//! limit. Split out of `v_carve.rs` to keep the 400-line law.
//! Provenance: the V-cone geometry of machine-tool handbooks (the
//! half-angle ties width to depth); the cases are #8134's report.
//! Gate map (#8134): covers camcraft_motion::machining2d (v_carve,
//! vcarve_reach).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{v_carve, VCarveParams};

const TOP: f64 = 0.0;

fn poly(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])]).unwrap()
}

/// A 90 degree V-bit, 12 mm wide: the cut is as deep as it is wide on
/// each side, so the numbers below read off the drawing.
fn params() -> VCarveParams {
    VCarveParams {
        angle_deg: 90.0,
        tool_diameter: 12.0,
        clearance_z: 10.0,
        retract_z: Some(3.0),
        top_z: TOP,
        bottom_z: -6.0,
        stepdown: 6.0,
        feed: 600.0,
        plunge_feed: 200.0,
        flat_clear: false,
        flat_stepover: 0.25,
    }
}

fn dist_to_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    if dd == 0.0 {
        return (p.x - a.x).hypot(p.y - a.y);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0);
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

fn dist_to_outline(region: &Region, p: Point2) -> f64 {
    let mut best = f64::INFINITY;
    for l in region.loops() {
        let pts = l.points();
        for i in 0..pts.len() {
            best = best.min(dist_to_seg(p, pts[i], pts[(i + 1) % pts.len()]));
        }
    }
    best
}

/// The height over the floor (mm) of the highest ridge in `region`, read
/// from the cone swept along the path's moves on the floor plane, on a
/// grid `pitch` apart. A ridge as high as the depth is a rib.
fn highest_ridge(region: &Region, path: &Toolpath, p: &VCarveParams, depth: f64, pitch: f64) -> f64 {
    const LEVEL: f64 = 1e-3;
    let tan_half = (p.angle_deg.to_radians() * 0.5).tan();
    let floor = p.top_z - depth;
    let cuts: Vec<(Point2, Point2)> = path
        .moves
        .iter()
        // A slanted wall's samples stand a rounding off the floor.
        .filter(|m| m.kind != MoveKind::Rapid && m.from.z.max(m.to.z) < floor + LEVEL)
        .map(|m| (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)))
        .collect();
    let (lo, hi) = region.bounds().unwrap();
    let (nx, ny) = (((hi.x - lo.x) / pitch) as i32, ((hi.y - lo.y) / pitch) as i32);
    let mut worst = 0.0f64;
    for i in 0..=nx {
        for j in 0..=ny {
            let q = Point2::new(lo.x + f64::from(i) * pitch, lo.y + f64::from(j) * pitch);
            // The floor alone: past the reach of the wall pass's own flank.
            if !region.contains(q) || dist_to_outline(region, q) < depth * tan_half + 0.02 {
                continue;
            }
            let near = cuts.iter().map(|&(a, b)| dist_to_seg(q, a, b)).fold(f64::INFINITY, f64::min);
            let ridge = (LEVEL + near / tan_half).min(depth);
            worst = worst.max(ridge);
        }
    }
    worst
}

/// #8134: the issue's carving: a 90 degree cone 2 mm deep cuts 4 mm wide.
fn flat(step: f64) -> VCarveParams {
    VCarveParams { tool_diameter: 6.0, bottom_z: -2.0, stepdown: 5.0, flat_clear: true, flat_stepover: step, ..params() }
}

#[test]
fn a_floor_stepover_past_half_the_cone_is_refused_by_name() {
    let recess = rect(0.0, 0.0, 40.0, 30.0);
    for step in [1.991, 2.0, 5.0, 20.0] {
        let why = v_carve(&recess, &flat(step)).expect_err("ribs").to_string();
        let want = format!("floor stepover {step:.3} mm leaves bands the tool cannot reach (at most 1.990 mm");
        assert!(why.contains(&want), "{why}");
        // Off, the value is not read.
        assert!(v_carve(&recess, &VCarveParams { flat_clear: false, ..flat(step) }).is_ok(), "{step}");
    }
    // Shallower, the cone is narrower: the limit follows the depth, not
    // the tool. The final level sets it, not the stepdown.
    let why = v_carve(&recess, &VCarveParams { bottom_z: -0.5, ..flat(1.0) }).expect_err("ribs").to_string();
    assert!(why.contains("at most 0.490 mm") && why.contains("0.500 mm deep"), "{why}");
    assert!(v_carve(&recess, &VCarveParams { stepdown: 0.5, ..flat(1.5) }).is_ok());
    // Too shallow for any stepover: the text names the way out, no 0 limit.
    let why = v_carve(&recess, &VCarveParams { bottom_z: -0.015, ..flat(0.25) }).expect_err("no width").to_string();
    assert!(why.contains("carve deeper") && !why.contains("at most"), "{why}");
}

#[test]
fn no_full_depth_rib_stands_at_the_named_limit_and_the_default_is_unchanged() {
    // Widths a ring apart and between, a concave L-shape and a triangle.
    let mut shapes: Vec<Region> = [20.0, 21.1, 22.3, 23.9].iter().map(|w| rect(0.0, 0.0, 26.0, *w)).collect();
    shapes.push(Region::new(vec![poly(&[(0.0, 0.0), (24.0, 0.0), (24.0, 13.0), (13.0, 13.0), (13.0, 26.0), (0.0, 26.0)])]).unwrap());
    shapes.push(Region::new(vec![poly(&[(0.0, 0.0), (30.0, 0.0), (15.0, 26.0)])]).unwrap());
    for region in &shapes {
        let path = v_carve(region, &flat(1.99)).expect("the named limit");
        let ridge = highest_ridge(region, &path, &flat(1.99), 2.0, 0.2);
        assert!(ridge < 2.0 - 1e-6, "a rib stands {ridge} mm high");
        assert!(path.notes.iter().any(|n| n.contains("ridges up to 2.000 mm")), "{:?}", path.notes);
    }
    let recess = rect(0.0, 0.0, 40.0, 30.0);
    let path = v_carve(&recess, &flat(0.25)).expect("the default");
    assert!(highest_ridge(&recess, &path, &flat(0.25), 2.0, 0.7) <= 0.27);
    assert!(path.notes.is_empty(), "{:?}", path.notes);
}

#[test]
fn a_floor_too_narrow_for_a_rib_takes_any_stepover_and_says_so() {
    // 7.9 mm wide: the wall passes stand 3.9 mm apart, within the 4 mm cone.
    let region = rect(0.0, 0.0, 30.0, 7.9);
    let path = v_carve(&region, &flat(20.0)).expect("no rib can stand");
    assert!(highest_ridge(&region, &path, &flat(20.0), 2.0, 0.1) < 2.0);
    assert!(path.notes.iter().any(|n| n.contains("laid no ring")), "{:?}", path.notes);
    // A stroke with no floor at all has nothing to say.
    let path = v_carve(&rect(0.0, 0.0, 30.0, 3.0), &flat(20.0)).expect("no floor");
    assert!(path.notes.is_empty(), "{:?}", path.notes);
    // A little wider, a rib can stand.
    assert!(v_carve(&rect(0.0, 0.0, 30.0, 8.1), &flat(20.0)).is_err());
}