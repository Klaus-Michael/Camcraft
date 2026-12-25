//! A tapered turned thread (#5565): every pass rides the taper line
//! the plan states, its depth kept below the local crest; the cycle
//! record states the taper and the diameters at its end; the verdicts
//! judge the tapered path; a bad taper is refused by name, never
//! clamped. The fixture is a made-up M20 x 1.5 form on a 1 in 16 taper
//! (the pipe-thread taper), big end toward the chuck; every expected
//! number is worked by hand.
//!
//! Provenance: the 1 in 16 taper on diameter of taper pipe threads
//! (ASME B1.20.1, ISO 7-1, public standards); the checks are our own.
//!
//! Gate map (M4.4): covers camcraft_motion::turning (thread kernel,
//! ThreadInfeed::taper, thread_taper, attach_cycle, thread_warnings).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_motion::cl::{MoveKind, ThreadHand, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::verify::Warning;
use camcraft_motion::turning::{
    thread_planned_in, thread_warnings, ThreadDips, ThreadInfeed, ThreadParams, MAX_TAPER, PIPE_TAPER,
};

const TAU: f64 = std::f64::consts::TAU;
const TOL: f64 = 0.05;
/// Crest radius at z 8, the big end.
const MAJOR: f64 = 10.0;
const PITCH: f64 = 1.5;
const DEPTH: f64 = 0.6134 * PITCH;

fn half() -> f64 {
    DEPTH * (30.0_f64).to_radians().tan()
}

/// The crest radius at `z` of a thread that tapers by `taper` on
/// diameter, growing toward the chuck (-Z), `MAJOR` at z 8.
fn crest(taper: f64, z: f64) -> f64 {
    MAJOR - taper * 0.5 * (z - 8.0)
}

/// The bar: a 60-degree V every 1.5 from z 8 to z 20 (nine valleys)
/// whose crests and roots stand on the taper, 16 ways round.
fn bar(taper: f64) -> Vec<Triangle> {
    let h = half();
    let big = crest(taper, 8.0 - h);
    let mut m = vec![(0.0, -40.0), (big, -40.0), (big, 8.0 - h)];
    for k in 0..9 {
        let c = 8.0 + PITCH * f64::from(k);
        m.push((crest(taper, c) - DEPTH, c));
        m.push((crest(taper, c + h), c + h));
        if k < 8 {
            m.push((crest(taper, c + PITCH - h), c + PITCH - h));
        }
    }
    let end = crest(taper, 8.0 + 8.0 * PITCH + h);
    m.extend([(end, 70.0), (0.0, 70.0)]);
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for seg in m.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..16 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn params() -> ThreadParams {
    ThreadParams {
        tolerance: TOL,
        clearance_z: 30.0,
        top_z: 20.3,
        bottom_z: 7.7,
        pitch: PITCH,
        depth: DEPTH,
        infeed: 0.4,
        feed: 0.0,
        plunge_feed: 40.0,
        insert_width: 2.0 * half(),
        form_angle: 60.0,
        hand: ThreadHand::Right,
    }
}

fn plan(taper: f64) -> ThreadInfeed {
    ThreadInfeed { taper, ..ThreadInfeed::default() }
}

fn run(model: &[Triangle], taper: f64) -> Toolpath {
    thread_planned_in(model, &params(), &plan(taper), None).expect("the thread cuts")
}

fn refusal(model: &[Triangle], plan: &ThreadInfeed) -> String {
    format!("{:?}", thread_planned_in(model, &params(), plan, None).expect_err("refused"))
}

fn radius(p: Point3) -> f64 {
    p.x.hypot(p.y)
}

#[test]
fn every_half_turn_of_a_pipe_taper_stands_its_depth_below_the_local_crest() {
    let path = run(&bar(PIPE_TAPER), PIPE_TAPER);
    // By hand: the ladder 0.4, 0.8 and the root 0.9201 below the crest,
    // and the crest grows 1/32 of radius per mm toward the chuck.
    let depths = [0.4, 0.8, DEPTH];
    let mut pass = 0usize;
    let mut arcs = 0usize;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        if m.arc.is_none() {
            let want = crest(PIPE_TAPER, m.to.z) - depths[pass.min(2)];
            assert!((radius(m.to) - want).abs() < 1e-6, "plunge {pass}: {} vs {want}", radius(m.to));
            pass += 1;
            continue;
        }
        arcs += 1;
        let d = depths[(pass - 1).min(2)];
        for p in [m.from, m.to] {
            let want = crest(PIPE_TAPER, p.z) - d;
            assert!((radius(p) - want).abs() < 1e-6, "pass {pass} at z {}: {} vs {want}", p.z, radius(p));
        }
        assert!((m.to.z - m.from.z + PITCH * 0.5).abs() < 1e-9, "the lead is untouched: {m:?}");
        assert_eq!(ThreadHand::of_move(m), Some(ThreadHand::Right));
    }
    assert_eq!(pass, 3);
    assert_eq!(arcs, 3 * 8 * 2);
    // The finished root ends at the big end, z 8: 12 x 1/32 = 0.375 of
    // radius larger than where it entered at z 20.
    let last = path.moves.iter().rev().find(|m| m.arc.is_some()).expect("a half-turn");
    assert!((radius(last.to) - (MAJOR - DEPTH)).abs() < 1e-6, "the root at the big end: {}", radius(last.to));
}

#[test]
fn the_record_states_the_taper_and_the_diameters_at_its_end() {
    let path = run(&bar(PIPE_TAPER), PIPE_TAPER);
    assert_eq!(path.threads.len(), 1, "{:?}", path.notes);
    let t = path.threads[0];
    assert!(t.is_sane(&path.moves), "{t:?}");
    assert_eq!(t.taper, PIPE_TAPER);
    assert!((t.end.z - 8.0).abs() < 1e-9 && (t.start.z - 20.0).abs() < 1e-9, "{t:?}");
    assert!((t.minor_diameter - 2.0 * (MAJOR - DEPTH)).abs() < 1e-6, "{t:?}");
    assert!((t.major_diameter - 2.0 * MAJOR).abs() < 1e-6, "{t:?}");
    assert!((t.height - DEPTH).abs() < 1e-6, "{t:?}");
    // A straight thread's record states no taper.
    let straight = run(&bar(0.0), 0.0);
    assert_eq!(straight.threads[0].taper, 0.0);
}

#[test]
fn the_verdict_judges_the_tapered_path_and_convicts_a_straight_one() {
    let model = bar(PIPE_TAPER);
    let tapered = run(&model, PIPE_TAPER);
    let warns = thread_warnings(&model, &tapered, 2.0 * half(), 60.0, TOL);
    assert!(warns.is_empty(), "a flush tapered thread reported: {warns:?}");
    // Cut straight, the passes hold the big end's depth over the whole
    // window: 12 x 1/32 = 0.375 too deep at the small end - a gouge.
    let straight = run(&model, 0.0);
    let warns = thread_warnings(&model, &straight, 2.0 * half(), 60.0, TOL);
    assert!(!warns.is_empty(), "a straight thread on a taper was judged whole");
}

#[test]
fn a_taper_on_a_straight_bar_never_stands_below_its_crest() {
    // The taper line is the lowest of its slope above the silhouette:
    // on a straight bar it touches the crest at the entry and stands
    // above it toward the chuck - shallower, never a gouge. By hand:
    // 0.01 over 12.3 mm lifts the far end 0.0615, past the 0.05
    // tolerance, so the verdict reports that rest; 0.002 lifts it 0.0123
    // and the verdict is silent.
    let model = bar(0.0);
    let path = run(&model, 0.01);
    let warns = thread_warnings(&model, &path, 2.0 * half(), 60.0, TOL);
    assert!(!warns.is_empty(), "the shallow end goes unreported");
    for w in &warns {
        assert!(matches!(w, Warning::Envelope { gouge_mm, rest_mm, .. } if *gouge_mm == 0.0 && *rest_mm > TOL), "{w:?}");
    }
    assert!(thread_warnings(&model, &run(&model, 0.002), 2.0 * half(), 60.0, TOL).is_empty());
    for m in path.moves.iter().filter(|m| m.arc.is_some()) {
        assert!(radius(m.to) >= MAJOR - DEPTH - 1e-9, "deeper than the root: {m:?}");
    }
}

#[test]
fn a_bad_taper_is_refused_by_name_never_clamped() {
    let model = bar(PIPE_TAPER);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let why = refusal(&model, &plan(bad));
        assert!(why.contains("taper") && why.contains("not a number"), "{why}");
        assert!(!plan(bad).is_sane());
    }
    for steep in [MAX_TAPER, -MAX_TAPER, 2.5] {
        let why = refusal(&model, &plan(steep));
        assert!(why.contains("too steep") && why.contains("under 1"), "{why}");
        assert!(!plan(steep).is_sane());
    }
    // Review 6430117984: a taper the stream's 6 decimals would write as
    // 0 (a straight thread) is refused, never posted straight.
    for tiny in [1e-7, -4e-7, 9.9e-7] {
        let why = refusal(&model, &plan(tiny));
        assert!(why.contains("too small") && why.contains("straight"), "{tiny}: {why}");
        assert!(!plan(tiny).is_sane());
    }
    assert!(plan(1e-6).is_sane() && plan(-1e-6).is_sane());
    let dips = ThreadInfeed { dips: ThreadDips { interval: 4.0, height: 0.3, length: 0.0 }, ..plan(PIPE_TAPER) };
    let why = refusal(&model, &dips);
    assert!(why.contains("chip-break dips") && why.contains("tapered"), "{why}");
    // A taper that lifts a pass above the rapids' clearance radius.
    let why = refusal(&bar(0.0), &plan(0.9));
    assert!(why.contains("clearance radius"), "{why}");
    assert!(plan(PIPE_TAPER).is_sane() && plan(-PIPE_TAPER).is_sane() && ThreadInfeed::default().taper == 0.0);
}

/// A smooth 1 in 16 cone over the whole window: no groove at all.
fn smooth_cone(taper: f64) -> Vec<Triangle> {
    let m = [(0.0, -40.0), (crest(taper, -40.0), -40.0), (crest(taper, 70.0), 70.0), (0.0, 70.0)];
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for seg in m.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..16 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

/// Review 6430117984 (SHOULD-FIX 4): the phase is read from the grooves
/// below the taper line, so a cone's own fall is no valley - a smooth
/// tapered bar has nothing to thread, at either sign; the grooved bar
/// still finds its phase.
#[test]
fn a_smooth_tapered_bar_has_no_valley_to_thread() {
    for taper in [PIPE_TAPER, -PIPE_TAPER] {
        let why = refusal(&smooth_cone(taper), &plan(taper));
        assert!(why.contains("nothing to thread"), "{taper}: {why}");
    }
    assert!(!run(&bar(-PIPE_TAPER), -PIPE_TAPER).threads.is_empty());
}
