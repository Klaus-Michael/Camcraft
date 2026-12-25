//! #7036: an envelope check that cannot judge a path says so by name.
//! Before the fix, a missing model, a missing finish tolerance or a refused
//! envelope scan read "move N cuts past the finish surface" at the first
//! cutting move - a gouge that nothing measured. The verdict must still
//! hold the post, and a measured gouge must still read as one.
//!
//! Provenance: our own fixtures; a ball whose tip stands `d` under a flat
//! face has its centre `r - d` from the face (elementary geometry).
//!
//! Gate map (#7036): covers camcraft_sim::verify (finish, warning, warning_text) and
//! camcraft_sim::stock_sim (scan, gouge).

use camcraft_sim::cl::{ArcMove, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, Cutter, EnvelopeOver, EnvelopeUnjudgedWhy, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const TOL: f64 = 0.05;
const HALF: f64 = 15.0;

/// A flat square plate of half side `HALF`, top at Z 0, `n` x `n` squares.
fn plate(n: usize) -> Vec<Triangle> {
    let s = 2.0 * HALF / n as f64;
    let p = |i: usize, j: usize| Point3::new(-HALF + s * i as f64, -HALF + s * j as f64, 0.0);
    let mut f = Vec::with_capacity(2 * n * n);
    for i in 0..n {
        for j in 0..n {
            f.push(Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    f
}

fn region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-HALF, -HALF),
        Point2::new(HALF, -HALF),
        Point2::new(HALF, HALF),
        Point2::new(-HALF, HALF),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// The shape of a finish's start: a zero-length rapid, a rapid down, a
/// plunge to the face (move 2, the first cut), then `rows` feeds with the
/// ball tip `d` under the face.
fn finish_path(d: f64, rows: usize, len: f64) -> Toolpath {
    let start = Point3::new(-10.0, -10.0, 25.0);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, start, start, None),
        Move::new(MoveKind::Rapid, start, Point3::new(-10.0, -10.0, 2.0), None),
        Move::new(MoveKind::Plunge, Point3::new(-10.0, -10.0, 2.0), Point3::new(-10.0, -10.0, -d), Some(300.0)),
    ];
    let mut x = -10.0;
    for _ in 0..rows {
        moves.push(Move::new(MoveKind::Feed, Point3::new(x, -10.0, -d), Point3::new(x + len, -10.0, -d), Some(1200.0)));
        x += len;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

fn ball() -> ToolGeom {
    ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 }
}

fn judge(path: &Toolpath, model: Option<&[Triangle]>, finish_tol: Option<f64>) -> Vec<Warning> {
    judge_with(path, model, finish_tol, |_| None)
}

/// As `judge`, with the cutter that `cutter` builds from the tool: a
/// flat or bull-nose end mill takes the other arm of the envelope law.
fn judge_with(
    path: &Toolpath,
    model: Option<&[Triangle]>,
    finish_tol: Option<f64>,
    cutter: impl Fn(&ToolGeom) -> Option<Cutter>,
) -> Vec<Warning> {
    judge_in(Mode::Envelope, path, model, finish_tol, cutter)
}

fn judge_in(
    mode: Mode,
    path: &Toolpath,
    model: Option<&[Triangle]>,
    finish_tol: Option<f64>,
    cutter: impl Fn(&ToolGeom) -> Option<Cutter>,
) -> Vec<Warning> {
    let wall = region();
    let tool = ball();
    let cx = VerifyContext {
        region: &wall,
        model,
        tool: &tool,
        mode,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol,
        cutter: cutter(&tool),
        ..Default::default()
    };
    verify(path, &cx)
}

/// The one unjudged verdict in `warns`, its text checked: it names the
/// first cut, holds the post, and never reads as a gouge.
fn unjudged(warns: &[Warning]) -> EnvelopeUnjudgedWhy {
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })),
        "nothing was measured, so nothing may read as a gouge: {warns:?}"
    );
    let found: Vec<_> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::EnvelopeUnjudged { at, why } => Some((*at, *why, w)),
            _ => None,
        })
        .collect();
    let [(at, why, w)] = found[..] else {
        panic!("expected exactly one unjudged envelope: {warns:?}");
    };
    assert_eq!(at, 2, "reported at the first cutting move");
    assert!(w.blocks_post(), "an unjudged envelope holds the post");
    let text = w.to_string();
    assert!(text.starts_with("finish envelope NOT JUDGED from move 2: "), "{text}");
    assert!(!text.contains("cuts past"), "{text}");
    why
}

#[test]
fn no_model_reads_not_judged_not_a_gouge() {
    let warns = judge(&finish_path(0.0, 4, 2.0), None, Some(TOL));
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoModel);
}

#[test]
fn no_tolerance_reads_not_judged_not_a_gouge() {
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), None);
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoTolerance);
}

#[test]
fn a_refused_scan_reads_not_judged_not_a_gouge() {
    // A non-finite tolerance is one input the scan refuses.
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), Some(f64::INFINITY));
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::ScanRefused);
    let text = Warning::EnvelopeUnjudged { at: 2, why: EnvelopeUnjudgedWhy::ScanRefused }.to_string();
    assert!(text.contains("envelope scan refused"), "{text}");
}

#[test]
fn a_judged_path_that_touches_reads_nothing() {
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), Some(TOL));
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. } | Warning::EnvelopeUnjudged { .. })),
        "a ball riding the face is judged clean: {warns:?}"
    );
}

#[test]
fn a_measured_gouge_still_reads_as_a_gouge() {
    // Hostile: the ball sinks 0.3 mm into the face from the first cut on.
    let facets = plate(2);
    let warns = judge(&finish_path(0.3, 4, 2.0), Some(&facets), Some(TOL));
    let gouge = warns.iter().find_map(|w| match w {
        Warning::Envelope { gouge_mm, .. } => Some(*gouge_mm),
        _ => None,
    });
    assert!(gouge.is_some_and(|g| (g - 0.3).abs() < 1e-6), "the 0.3 mm gouge is measured: {warns:?}");
    assert!(!warns.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })), "{warns:?}");
    // #7088: a gouge over its gate keeps the text that leads with the
    // gouge at the move nearest it.
    let env = warns.iter().find(|w| matches!(w, Warning::Envelope { .. }));
    assert!(matches!(env, Some(Warning::Envelope { over: Some(EnvelopeOver::Gouge), .. })), "{warns:?}");
    let text = env.map(ToString::to_string).unwrap_or_default();
    assert!(text.starts_with("finish envelope near move ") && text.contains("0.3000 mm gouge"), "{text}");
}

#[test]
fn an_envelope_with_only_rest_over_its_gate_leads_with_the_rest() {
    // #7088: the gouge is inside tolerance and the rest is over it. The
    // text leads with the rest and names its point, not the move that is
    // nearest in XY (that move can stand far above the rest).
    let rest = Warning::Envelope {
        at: 9,
        gouge_mm: 0.0157,
        rest_mm: 6.5521,
        over: Some(EnvelopeOver::Rest { x: 12.5, y: -3.25 }),
    };
    let text = rest.to_string();
    assert_eq!(text, "finish envelope: 6.5521 mm rest left at X12.500 Y-3.250 (gouge 0.0157 mm, inside tolerance)");
    assert!(!text.contains("move"), "{text}");
    // Both over, and a cache saved before #7088: the gouge text stands.
    for over in [Some(EnvelopeOver::Gouge), None] {
        let w = Warning::Envelope { at: 9, gouge_mm: 0.8, rest_mm: 0.0092, over };
        assert_eq!(w.to_string(), "finish envelope near move 9: 0.8000 mm gouge, 0.0092 mm rest");
    }
}

/// The trial's cause, reduced: a model so dense, under so many short
/// feeds, that the gouge scan of #7036 passed its 60M-pair budget and
/// refused. Since #7090 the walk bounds each bin and facet by a 3-D box,
/// so the plate is judged: clean, as a ball riding the face must be.
#[test]
#[ignore = "heavy lane: 720k facets under 4000 feeds; run with --release -- --ignored"]
fn a_dense_plate_under_many_feeds_is_judged() {
    let facets = plate(600);
    let started = std::time::Instant::now();
    let warns = judge(&finish_path(0.0, 4000, 0.005), Some(&facets), Some(TOL));
    eprintln!("720k-facet plate judged in {:.2} s", started.elapsed().as_secs_f64());
    eprintln!("verdicts: {warns:?}");
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. } | Warning::EnvelopeUnjudged { .. })),
        "the dense plate is judged clean: {warns:?}"
    );
}

fn flat(tool: &ToolGeom) -> Option<Cutter> {
    Some(Cutter::flat(tool))
}

fn bull_nose(tool: &ToolGeom) -> Option<Cutter> {
    Some(Cutter { corner_r: 1.0, ..Cutter::flat(tool) })
}

#[test]
fn a_flat_or_bull_nose_without_model_or_tolerance_reads_not_judged() {
    let path = finish_path(0.0, 4, 2.0);
    let facets = plate(2);
    for cutter in [flat, bull_nose] {
        let warns = judge_with(&path, None, Some(TOL), cutter);
        assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoModel);
        let warns = judge_with(&path, Some(&facets), None, cutter);
        assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoTolerance);
        let warns = judge_with(&path, Some(&facets), Some(f64::NAN), cutter);
        assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::ScanRefused);
    }
}

#[test]
fn a_flat_or_bull_nose_arc_move_reads_not_judged_at_the_arc() {
    let mut path = finish_path(0.0, 4, 2.0);
    // Move 3 turns into a half circle: a shape the straight-cut law cannot measure.
    path.moves[3].arc = Some(ArcMove::xy(Point2::new(-9.0, -10.0), true));
    let facets = plate(2);
    for cutter in [flat, bull_nose] {
        let warns = judge_with(&path, Some(&facets), Some(TOL), cutter);
        assert!(!warns.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{warns:?}");
        let found: Vec<_> = warns
            .iter()
            .filter(|w| matches!(w, Warning::EnvelopeUnjudged { .. }))
            .collect();
        assert_eq!(found, [&Warning::EnvelopeUnjudged { at: 3, why: EnvelopeUnjudgedWhy::Unjudgeable }], "{warns:?}");
        assert!(found[0].blocks_post());
    }
}

#[test]
fn a_flat_or_bull_nose_measured_gouge_still_reads_as_a_gouge() {
    let facets = plate(2);
    for cutter in [flat, bull_nose] {
        let warns = judge_with(&finish_path(0.3, 4, 2.0), Some(&facets), Some(TOL), cutter);
        assert!(warns.iter().any(|w| matches!(w, Warning::Gouge { at: 2 })), "{warns:?}");
        assert!(!warns.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })), "{warns:?}");
    }
}

#[test]
fn every_reason_has_its_exact_text_and_never_claims_a_clean_scan() {
    let text = |why| Warning::EnvelopeUnjudged { at: 5, why }.to_string();
    let tail = " - gouge and rest are unknown";
    for (why, reason) in [
        (EnvelopeUnjudgedWhy::NoModel, "no model to measure against"),
        (EnvelopeUnjudgedWhy::NoTolerance, "the operation states no finish tolerance"),
        (
            EnvelopeUnjudgedWhy::ScanRefused,
            "the envelope scan refused (a model too dense for its budget, or a non-finite input)",
        ),
        (
            EnvelopeUnjudgedWhy::Unjudgeable,
            "a move or cutter shape that the law cannot measure (an arc, a tilted move)",
        ),
    ] {
        assert_eq!(text(why), format!("finish envelope NOT JUDGED from move 5: {reason}{tail}"));
    }
}

/// #3370 review: a cutter read by its drawn outline (here a 6 mm taper
/// with a 2 mm flat tip) is neither the flat end the level law measures
/// nor the ball the scan rolls. Read as a flat end mill of its full
/// radius, the rest law claimed stock cleared that the narrow tip never
/// reached. Its envelope is not judged, and the post is held.
#[test]
fn an_outline_cutter_is_not_judged_as_a_flat_end() {
    use camcraft_tools::taper::TaperTip;
    use camcraft_tools::tools::{Tool, ToolKind};
    let t = Tool { tip_form: TaperTip::Flat, tip_diameter: 2.0, ..camcraft_tools::undercut::cutter(ToolKind::Taper, 2.0 * R, 15.0, 2.0 * R, 40.0, 30.0) };
    let facets = plate(2);
    // Rotary mode too: since #7523 it sweeps a flat or bull-nose cutter.
    for mode in [Mode::Envelope, Mode::Rotary] {
        let warns = judge_in(mode, &finish_path(0.0, 4, 2.0), Some(&facets), Some(TOL), |_| {
            let c = Cutter::of(&t);
            assert!(c.outline.is_some(), "the taper reads its outline");
            Some(c)
        });
        assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::Unjudgeable, "{mode:?}");
    }
}
