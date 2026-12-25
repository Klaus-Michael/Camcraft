//! #7479 slice A: the tangential lead of Rotary Parallel and Rotary
//! Contour on the kernels' own posed paths - the laid raster, the laid
//! rings and the standing rings with radial heights. Each radial plunge
//! either becomes a lead-in that stops two lead radii off its pass start,
//! or stays a plunge that a note names. Each lead holds one pose (the
//! rotary does not turn). The leads are counted in the summary note.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis::rotary_lead_posed
//! over rotary_parallel_radial and rotary_contour_radial.
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::axis::fit;
use camcraft_sim::verify::Cutter;
use camcraft_motion::multiaxis::{rotary_contour_radial, rotary_lead_posed, rotary_parallel_radial, AxisControl, RadialHeights, RotaryLead};

const TAU: f64 = std::f64::consts::TAU;
/// The ball radius (a 2 mm ball nose) and the lead radius.
const R: f64 = 1.0;
const LEAD: f64 = 1.0;

/// The test tool: a ball of radius R on 2 mm of flute, a 1.5 mm shank (wider
/// than the ball, as on the catalog's small balls) 30 mm long, and a
/// 10 mm holder above it.
fn cutter() -> Cutter {
    Cutter { radius: R, corner_r: R, tip_angle: 0.0, flute_len: 2.0, shank_radius: 1.5, shank_len: 30.0, holder_radius: 10.0, holder_len: 40.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A closed round bar of radius 3, `len` long, standing on +z.
fn bar(n: usize, len: f64) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / n as f64;
        p3(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for j in 0..n {
        t.push(Triangle::new(v(j, 0.0, 0.0), v(j + 1, 3.0, 0.0), v(j, 3.0, 0.0)));
        t.push(Triangle::new(v(j, 3.0, 0.0), v(j + 1, 3.0, 0.0), v(j + 1, 3.0, len)));
        t.push(Triangle::new(v(j, 3.0, 0.0), v(j + 1, 3.0, len), v(j, 3.0, len)));
        t.push(Triangle::new(v(j, 3.0, len), v(j + 1, 3.0, len), v(j, 0.0, len)));
    }
    t
}

/// The same bar laid along +x.
fn laid(f: Vec<Triangle>) -> Vec<Triangle> {
    let l = |q: Point3| p3(q.z, q.x, q.y);
    f.into_iter().map(|t| Triangle::new(l(t.a), l(t.b), l(t.c))).collect()
}

fn finish(top_z: f64, bottom_z: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(1.5),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: top_z + 5.0,
        retract_z: None,
        top_z,
        bottom_z,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

fn radial() -> RadialHeights {
    RadialHeights { clearance: Some(9.0), retract: Some(7.0), ..RadialHeights::NONE }
}

fn still() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: None }
}

fn centre(m: &Move) -> Point3 {
    let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    p3(m.to.x + R * a[0], m.to.y + R * a[1], m.to.z + R * a[2])
}

/// The two counts of the summary note.
fn written(on: &Toolpath, kind: &str) -> (usize, usize) {
    let note = on
        .notes
        .iter()
        .find(|n| n.starts_with(&format!("{kind}: tangential leads of")))
        .unwrap_or_else(|| panic!("no summary note: {:?}", on.notes));
    let nums: Vec<usize> = note.split(' ').filter_map(|w| w.parse().ok()).collect();
    (nums[0], nums[1])
}

/// The lead law on a whole program: every plunge of the program without
/// leads is either a lead-in or a named refusal; every written lead-in's
/// plunge stops 2 lead radii off the pass start it joins, and its moves
/// hold one pose up to that join; the counts agree with the notes.
fn check(off: &Toolpath, on: &Toolpath, kind: &str) {
    let (ins, outs) = written(on, kind);
    let plunges = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    let kept_in = on.notes.iter().filter(|n| n.contains("keeps its plunge")).count();
    assert!(ins > 0 && outs > 0, "{kind}: no lead written on a plain bar: {:?}", on.notes);
    assert_eq!(ins + kept_in, plunges, "{kind}: a plunge is neither led nor named: {:?}", on.notes);
    let plunged: Vec<Point3> = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to).collect();
    let fed: Vec<Point3> = off.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect();
    let mut led = 0usize;
    for (i, m) in on.moves.iter().enumerate() {
        if m.kind != MoveKind::Plunge || plunged.contains(&m.to) {
            continue;
        }
        // The lead-in: chords under the plunge's pose until the first
        // cut move of the program without leads; that move starts on
        // the join.
        let k = (i + 1..on.moves.len()).find(|&k| fed.contains(&on.moves[k].to)).expect("the lead joins a cut");
        let pose = m.axis.expect("a lead holds a pose");
        assert!(on.moves[i..k].iter().all(|q| q.axis == Some(pose)), "{kind}: the rotary turned during a lead-in");
        let join = on.moves[k].from;
        let join = p3(join.x + R * pose[0], join.y + R * pose[1], join.z + R * pose[2]);
        let d = centre(m) - join;
        assert!((d.dot(d).sqrt() - 2.0 * LEAD).abs() < 1e-6, "{kind}: the plunge stops {} off the pass, not 2r", d.dot(d).sqrt());
        led += 1;
    }
    assert_eq!(led, ins, "{kind}: the note counts {ins} lead-ins, the moves {led}");
    assert!(on.moves.windows(2).all(|w| w[1].from == w[0].to), "{kind}: the program broke its chain");
}

fn lead() -> RotaryLead {
    RotaryLead::Tangential { radius: LEAD }
}

#[test]
fn the_parallel_raster_takes_its_leads() {
    let facets = laid(bar(32, 20.0));
    let ax = fit(&facets).expect("a laid bar has an axis");
    let off = rotary_parallel_radial(&facets, None, &finish(3.0, -3.0), &still(), radial()).expect("passes");
    let on = rotary_lead_posed(off.clone(), &facets, &ax, (R, 0.0, &cutter()), lead(), 0.01, "Rotary Parallel").expect("leads");
    check(&off, &on, "Rotary Parallel");
}

#[test]
fn the_laid_rings_take_their_leads() {
    let facets = laid(bar(32, 20.0));
    let ax = fit(&facets).expect("a laid bar has an axis");
    let off = rotary_contour_radial(&facets, &finish(17.0, 3.0), &still(), radial()).expect("rings");
    let on = rotary_lead_posed(off.clone(), &facets, &ax, (R, 0.0, &cutter()), lead(), 0.01, "Rotary Contour").expect("leads");
    check(&off, &on, "Rotary Contour");
}

#[test]
fn the_standing_rings_take_their_leads() {
    let facets = bar(32, 20.0);
    let ax = fit(&facets).expect("a standing bar has an axis");
    let off = rotary_contour_radial(&facets, &finish(17.0, 3.0), &still(), radial()).expect("rings");
    let on = rotary_lead_posed(off.clone(), &facets, &ax, (R, 0.0, &cutter()), lead(), 0.01, "Rotary Contour").expect("leads");
    check(&off, &on, "Rotary Contour");
}

#[test]
fn a_lead_over_the_retract_radius_leaves_every_pass_as_it_was() {
    // 2 * 3.5 off a radius-4 centre stands at 11: over the radius-8
    // retract cylinder and the radius-10 clearance one.
    let facets = laid(bar(32, 20.0));
    let ax = fit(&facets).expect("a laid bar has an axis");
    let off = rotary_parallel_radial(&facets, None, &finish(3.0, -3.0), &still(), radial()).expect("passes");
    let big = RotaryLead::Tangential { radius: 3.5 };
    let on = rotary_lead_posed(off.clone(), &facets, &ax, (R, 0.0, &cutter()), big, 0.01, "Rotary Parallel").expect("leads");
    assert_eq!(on.moves, off.moves, "a lead that does not fit keeps every plunge and lift");
    assert_eq!(written(&on, "Rotary Parallel"), (0, 0));
    assert!(on.notes.iter().any(|n| n.contains("keeps its plunge") && n.contains("does not fit")), "{:?}", on.notes);
    assert!(on.notes.iter().any(|n| n.contains("keeps its lift") && n.contains("does not fit")), "{:?}", on.notes);
}

#[test]
fn off_is_the_kernel_path_bit_for_bit() {
    let facets = laid(bar(32, 20.0));
    let ax = fit(&facets).expect("a laid bar has an axis");
    let off = rotary_parallel_radial(&facets, None, &finish(3.0, -3.0), &still(), radial()).expect("passes");
    let same = rotary_lead_posed(off.clone(), &facets, &ax, (R, 0.0, &cutter()), RotaryLead::None, 0.01, "Rotary Parallel").expect("off");
    assert_eq!(same, off);
}

/// A shaft laid along +x: radius 3 up to x = 12, then a square shoulder
/// out to radius 6 up to x = 20. Its profile in (x, radius):
const STEP: [(f64, f64); 6] = [(0.0, 0.0), (0.0, 3.0), (12.0, 3.0), (12.0, 6.0), (20.0, 6.0), (20.0, 0.0)];

fn stepped(n: usize) -> Vec<Triangle> {
    let v = |j: usize, (x, r): (f64, f64)| {
        let th = TAU * j as f64 / n as f64;
        p3(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for j in 0..n {
        for w in STEP.windows(2) {
            t.push(Triangle::new(v(j, w[0]), v(j + 1, w[0]), v(j + 1, w[1])));
            t.push(Triangle::new(v(j, w[0]), v(j + 1, w[1]), v(j, w[1])));
        }
    }
    t.retain(|f| (f.b - f.a).cross(f.c - f.a).dot((f.b - f.a).cross(f.c - f.a)) > 1e-18);
    t
}

/// How far the point `q` stands off the round shaft (its profile, which
/// the facets stand inside by their sagitta only).
fn off_step(q: Point3) -> f64 {
    let (x, r) = (q.x, q.y.hypot(q.z));
    STEP.windows(2)
        .map(|w| {
            let (ax, ar, dx, dr) = (w[0].0, w[0].1, w[1].0 - w[0].0, w[1].1 - w[0].1);
            let t = (((x - ax) * dx + (r - ar) * dr) / (dx * dx + dr * dr)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(r - ar - t * dr)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_lead_beside_a_shoulder_keeps_the_stock_to_leave() {
    // #7477: with 1 mm to leave the pass stands 2 mm off the shaft, and
    // so must every lead move - a 0.5 mm lead that swings toward the
    // shoulder is not written (read at the ball radius alone, every lead
    // was written and the nearest stood 1.5 mm off the shoulder).
    let (s, small) = (1.0, RotaryLead::Tangential { radius: 0.5 });
    let facets = stepped(64);
    let ax = fit(&facets).expect("a shaft has an axis");
    let band = RadialHeights { top: Some(4.5), bottom: Some(2.0), ..radial() };
    let off = camcraft_motion::multiaxis::rotary_parallel_leave(&facets, None, None, ax, &finish(6.0, -6.0), &still(), band, s).expect("passes");
    let on = rotary_lead_posed(off.clone(), &facets, &ax, (R, s, &cutter()), small, 0.01, "Rotary Parallel").expect("leads");
    let kept: Vec<Point3> = off.moves.iter().map(|m| m.to).collect();
    let near = on.moves.iter().filter(|m| !kept.contains(&m.to)).map(|m| off_step(centre(m))).fold(f64::INFINITY, f64::min);
    let pass = off.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| off_step(centre(m))).fold(f64::INFINITY, f64::min);
    assert!(pass >= R + s - 0.06, "the pass itself stands {pass:.4} mm off the part");
    let (ins, outs) = written(&on, "Rotary Parallel");
    assert!(ins > 0 && outs > 0, "no lead is written where the allowance is clear: {:?}", on.notes);
    assert!(near >= R + s - 0.06, "a lead's ball centre stands {near:.4} mm off the part, inside the {} mm of the ball and the stock to leave", R + s);
    assert!(on.notes.iter().any(|n| n.contains("keeps its") && n.contains("grown by the 1.000 mm stock to leave")), "{:?}", on.notes);
}
