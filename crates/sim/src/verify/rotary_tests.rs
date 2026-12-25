//! Pins of the rotary law's named findings (#6716): each finding names
//! the material it struck by that material's own skin and depth - the
//! part's surface `P` when the part was touched, the standing stock's
//! `M` otherwise - with the stock standing well above the part. Our own
//! fixtures: an r 6 bar of part inside an r 10 bar of stock.

use super::*;
use crate::cl::Move;

/// A bar of radius `r` laid along world X, from X -16 to 16.
fn bar(r: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..32 {
        let (a, b, c, d) = (v(j, -16.0), v(j + 1, -16.0), v(j, 16.0), v(j + 1, 16.0));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
        f.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), b, a));
        f.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), c, d));
    }
    f
}

/// A 6 mm ball on a 3 mm flute under a 10 mm shank: the shank's bottom
/// stands 3 mm above the tip, wider than the cut.
fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 3.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None }
}

/// The one finding of a feed move along the bar's crown with the tip at
/// height `z`: whether the part was struck, the named spot's radius
/// about the bar's axis, and the named depth.
fn finding(z: f64) -> (bool, f64, f64) {
    let m = Move { rotary: None, kind: MoveKind::Feed, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: Some(300.0), arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let w = rotary_hits(&path, &ax, Some(&bar(10.0)), &bar(6.0), &cutter(), &law);
    let [Warning::ShankHit { part, point: Some(p), short_mm, .. }] = w.as_slice() else {
        panic!("one named shank finding: {w:?}");
    };
    (*part, (p[1] * p[1] + p[2] * p[2]).sqrt(), *short_mm)
}

#[test]
fn a_part_hit_names_the_part_surface_and_the_part_depth() {
    // Tip at 2: the flute (radius 2..8 on the crown) is buried short of
    // the stock (10), and the shank's bottom (5) stands 1 mm inside the
    // part (6) and 5 mm inside the stock. The finding is a part hit: it
    // names the part's skin and the 1 mm, never the stock's 10 and 5.
    let (part, r, short) = finding(2.0);
    assert!(part, "the shank is below the part's surface");
    assert!((r - 6.0).abs() < 0.3, "the spot stands on the part's skin: r={r}");
    assert!(short > 0.5 && short < 1.5, "the depth inside the part, not the stock: {short}");
}

#[test]
fn a_stock_hit_names_the_stock_surface_and_the_stock_depth() {
    // Tip at 6: the shank's bottom (9) is 1 mm inside the stock (10) and
    // clear of the part (6). The finding names the stock's skin.
    let (part, r, short) = finding(6.0);
    assert!(!part, "the part is not touched");
    assert!((r - 10.0).abs() < 0.3, "the spot stands on the stock's skin: r={r}");
    assert!(short > 0.3 && short < 1.5, "the depth inside the stock: {short}");
}
