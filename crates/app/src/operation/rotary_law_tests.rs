//! Unit pins of `rotary_law` (#904): the radial field law's band and rapid allowances on a model imported coarser than promised - each shrinks by the excess while a positive allowance is left, and reads untightened past that. Our own fixtures; no vendor material.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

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
fn cutter() -> verify::Cutter {
    verify::Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 3.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

/// The law's warnings for one upright move along the bar's crown with
/// the tip at height `z`, the part an r 6 bar in an r 10 bar of stock.
fn verdict(kind: MoveKind, z: f64, tolerance: f64, excess: f64) -> Vec<Warning> {
    verdict_cutter(kind, z, tolerance, excess, &cutter())
}

/// [`verdict`] with a given cutter: the same single move over the same
/// part and stock, judged with the tool the test states.
fn verdict_cutter(kind: MoveKind, z: f64, tolerance: f64, excess: f64, cut: &verify::Cutter) -> Vec<Warning> {
    let m = Move { rotary: None, kind, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: (kind != MoveKind::Rapid).then_some(300.0), arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let mut warns = Vec::new();
    rotary_into(&mut warns, &path, &bar(6.0), Some(&bar(10.0)), cut, (tolerance, excess), None);
    warns
}

/// The tip height at which `hit` first stops holding, coming down from
/// `clear` (no hit) toward `struck` (hit): the law's own threshold.
fn threshold(clear: f64, struck: f64, hit: impl Fn(f64) -> bool) -> f64 {
    assert!(!hit(clear) && hit(struck), "the bracket holds the threshold");
    let (mut lo, mut hi) = (struck, clear);
    // 14 halvings of a bracket a few millimetres wide: 0.2 microns.
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if hit(mid) { lo = mid } else { hi = mid }
    }
    hi
}

const EXCESS: f64 = 0.007;

#[test]
fn the_band_allowance_gives_a_coarse_models_excess_back() {
    // A cut along the crown: the ball carves its own kerf, and the
    // wider shank meets the stock standing beside it once the tip is
    // deep enough. The depth it may stand in is the allowance.
    let hit = |excess: f64| move |z: f64| !verdict(MoveKind::Feed, z, 0.1, excess).is_empty();
    let full = threshold(9.0, 6.0, hit(0.0));
    let coarse = threshold(9.0, 6.0, hit(EXCESS));
    // The shank is convicted sooner on the coarse model - by the
    // excess, read along the field's ray (a few percent off vertical).
    assert!(coarse > full, "stricter, never looser: {coarse} vs {full}");
    assert!((coarse - full - EXCESS).abs() < 0.0015, "by the excess: {}", coarse - full);
    // Between the two: silent today, a shank hit on the coarse model.
    let between = 0.5 * (full + coarse);
    assert!(verdict(MoveKind::Feed, between, 0.1, 0.0).is_empty());
    assert!(matches!(verdict(MoveKind::Feed, between, 0.1, EXCESS).as_slice(), [Warning::ShankHit { at: 0, .. }]));
    // Past the bound (nothing of the 0.01 mm left) the law reads
    // untightened: the program gate refuses the operation instead.
    assert!((threshold(9.0, 6.0, hit(GOUGE_TOL)) - full).abs() < 1e-9);
}

#[test]
fn the_rapid_allowance_gives_a_coarse_models_excess_back() {
    // A rapid along the crown: the ball may graze the stock's skin by
    // the operation's finish budget (0.1 mm), no more.
    let hit = |excess: f64| move |z: f64| !verdict(MoveKind::Rapid, z, 0.1, excess).is_empty();
    let full = threshold(10.5, 9.0, hit(0.0));
    let coarse = threshold(10.5, 9.0, hit(EXCESS));
    assert!(coarse > full, "stricter, never looser: {coarse} vs {full}");
    assert!((coarse - full - EXCESS).abs() < 0.0015, "by the excess: {}", coarse - full);
    let between = 0.5 * (full + coarse);
    assert!(verdict(MoveKind::Rapid, between, 0.1, 0.0).is_empty());
    assert_eq!(verdict(MoveKind::Rapid, between, 0.1, EXCESS), vec![Warning::RapidInStock { at: 0 }]);
    // A rapid a millimetre in the stock is convicted either way; one a
    // millimetre clear is silent either way.
    assert!(!verdict(MoveKind::Rapid, 9.0, 0.1, 0.0).is_empty() && !verdict(MoveKind::Rapid, 9.0, 0.1, EXCESS).is_empty());
    assert!(verdict(MoveKind::Rapid, 11.0, 0.1, 0.0).is_empty() && verdict(MoveKind::Rapid, 11.0, 0.1, EXCESS).is_empty());
    // The rapid allowance is the finish budget: it keeps tightening
    // while the excess leaves it positive, and reads plain past that.
    assert!((threshold(10.5, 9.0, hit(0.1)) - full).abs() < 1e-9);
}

/// #6716 pin (the issue's first half): a rotary program on a clear part
/// with a long stick-out produces no shank/holder warnings. The flute
/// reaches far past the stock's skin and the bands stand above every
/// standing radius, so the law is silent.
#[test]
fn a_long_stick_out_over_a_clear_part_is_silent() {
    let long = verify::Cutter { flute_len: 30.0, ..cutter() };
    let w = verdict_cutter(MoveKind::Feed, 9.0, 0.1, 0.0, &long);
    assert!(w.is_empty(), "a clear part with a long stick-out warns nothing: {w:?}");
}

/// #6716 pin (the issue's second half): a program whose band genuinely
/// meets standing stock produces the localized warning - the finding
/// names the spot on the material and the depth the band stands inside
/// it, never a bare line.
#[test]
fn a_real_hit_names_its_spot_and_its_shortfall() {
    let w = verdict_cutter(MoveKind::Feed, 6.0, 0.1, 0.0, &cutter());
    let hits: Vec<&Warning> = w.iter().filter(|x| matches!(x, Warning::ShankHit { .. })).collect();
    assert!(!hits.is_empty(), "the struck bracket convicts: {w:?}");
    for w in hits {
        let Warning::ShankHit { point, short_mm, .. } = w else { continue };
        let p = point.expect("the finding names the spot");
        assert!(p.iter().all(|c| c.is_finite()), "a finite spot: {p:?}");
        // The spot stands on the material: its radius about the fitted
        // X axis lies between the part's and the stock's, a cell either
        // side (the field reads cell centres).
        let r = (p[1] * p[1] + p[2] * p[2]).sqrt();
        assert!((5.0..=11.5).contains(&r), "the spot is on the material's skin: {p:?} r={r}");
        assert!(*short_mm > 0.0, "the finding names the depth: {short_mm}");
        // And the text says what the data carries.
        let text = Warning::ShankHit { at: 0, part: false, point: Some(p), short_mm: *short_mm }.to_string();
        assert!(text.contains("X") && text.contains("mm short of the standing stock"), "{text}");
    }
}

/// The obround of #7565 (two R19 halves, 50 mm flats) grown by `g`,
/// extruded along X from -20 to 20: arcs of 72 chords, open ends.
fn obround(g: f64) -> Vec<Triangle> {
    let mut s = Vec::new();
    for (cy, a0) in [(25.0, -90.0f64), (-25.0, 90.0)] {
        for k in 0..=72 {
            let a = (a0 + 180.0 * f64::from(k) / 72.0).to_radians();
            s.push((cy + (19.0 + g) * a.cos(), (19.0 + g) * a.sin()));
        }
    }
    let mut f = Vec::new();
    for i in 0..s.len() {
        let ((ya, za), (yb, zb)) = (s[i], s[(i + 1) % s.len()]);
        let (a, b) = (Point3::new(-20.0, ya, za), Point3::new(-20.0, yb, zb));
        let (c, d) = (Point3::new(20.0, yb, zb), Point3::new(20.0, ya, za));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

/// #7566 verify probe: one side pass along the obround's top flat at
/// the side drop's own pose (tool axis +Y, the flute lying on Z 19, the
/// tip 10 mm out along Y), slid to tip `tip` along Y and moved `push` mm
/// into the part, read by the rotary kinds' verdict law with the stock
/// grown by `g`.
fn side_pass_verdict(tip: f64, push: f64, g: f64) -> Vec<Warning> {
    use crate::multiaxis::axis::Axis;
    use crate::multiaxis::rotary_side_drop::{side_drop, Side, SideAxis, SideStation, SideTool};
    let part = obround(0.0);
    let line = SideAxis::Stated(Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) });
    let tool = SideTool { radius: 3.175, flute_len: 22.0 };
    // The basis of X puts +Y at angle pi (e1 = -Y).
    let at = |axial: f64| {
        let st = SideStation { angle: std::f64::consts::PI, axial, tip: 10.0, side: Side::Plus };
        let d = side_drop(&part, &line, &st, &tool, 0.01).expect("the flat is side-cut");
        (Point3::new(d.tip.x, tip, d.tip.z - push), d.axis)
    };
    let ((a, ax0), (b, _)) = (at(-10.0), at(10.0));
    let m = Move { rotary: None, kind: MoveKind::Feed, from: a, to: b, feed: Some(300.0), arc: None, axis: Some([ax0.x, ax0.y, ax0.z]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    // The project's 1/4 in ball: a 22 mm flute, 16 mm of shank, a 32 mm holder.
    let cut = verify::Cutter { radius: 3.175, corner_r: 3.175, tip_angle: 0.0, flute_len: 22.0, shank_radius: 3.175, shank_len: 16.0, holder_radius: 16.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None };
    let ax = verify::RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [1.0, 0.0, 0.0] };
    let stock = obround(g);
    let mut warns = Vec::new();
    rotary_into(&mut warns, &path, &part, Some(&stock), &cut, (0.01, 0.0), Some(&ax));
    warns
}

/// #7566 (decision `7565-rotary-side-contact`): the radial field law
/// reads a flute lying in contact on a flat under a rotary pose as a
/// cut, not a shank hit - silent on the finished part and under 1 mm
/// of finish stock. It is not blind to the pose: the same pass
/// slid to its tip at Y 0 puts the 32 mm holder (from Y 38) into the
/// R19 arc, and that is a shank hit on the part (the kernel itself
/// refuses that station: the flat then runs 25 mm up a 22 mm flute).
#[test]
fn a_flute_in_side_contact_reads_as_a_cut_not_a_shank_hit() {
    for g in [0.0, 1.0] {
        let w = side_pass_verdict(10.0, 0.0, g);
        assert!(w.is_empty(), "stock +{g}: the side pass is a clean cut: {w:?}");
    }
    let w = side_pass_verdict(0.0, 0.0, 0.3);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "the holder in the arc: {w:?}");
}
