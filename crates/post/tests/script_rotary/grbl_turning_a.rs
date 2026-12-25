//! #8076 slice 2: on the machine model "Grbl 4-axis" the Grbl 1.1 post writes the operations that
//! turn A. An A that changes between the passes is an index at the machine's safe height, in G94. An
//! A that turns in a cut is G93: each G1 has its own F, the operation's feed over the length of the
//! tip's path on the turning part, and G94 comes back after it.
//!
//! Provenance: original record streams over our own machine file and post; the documentation pages
//! named in docs/decisions/8076-grbl-a-turning.md. No vendor material, no firmware source.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary grbl_turning_a::`
//!
//! Gate map (M4.4): covers assets/posts/grbl.cps, assets/machines/grbl-4axis.mch,
//! camcraft_post::post::engine, camcraft_post::post::machine_travel, camcraft_post::post::program_bounds.

mod refusals; // one pin per named refusal
pub(super) mod upright; // the way back to A0, stated and not stated

use super::grbl_indexed_a::{at, face, mirrored, param, post, post_in, section, words, FOUR, NOTES, ORG};
use camcraft_post::cl::MoveKind::{self, Feed, Rapid};
use camcraft_post::post::cnc;
use serde_json::{json, Value};
use std::path::Path;

pub(super) const TURNS: &str = "simultaneous 5-axis";
const FEED: f64 = 600.0; // the feed of every cut of `mv`, mm/min
const TRAVEL: &str = r#""travel": { "min": -180.0, "max": 180.0 }"#;
const G93_NOTES: [&str; 2] = [
    "(A TURNS DURING A CUT: G93 INVERSE TIME, F ON EACH G1, THEN G94)",
    "(THE BUILD MUST SUPPORT G93 AND READ A IN DEGREES)",
];

/// The template with an A travel of `lo` to `hi`.
pub(super) fn travel(lo: f64, hi: f64) -> Value {
    assert!(FOUR.contains(TRAVEL));
    mirrored(&FOUR.replace(TRAVEL, &format!(r#""travel": {{ "min": {lo:?}, "max": {hi:?} }}"#)))
}

/// A tip on the radial of its own angle, `r` from the A centerline.
pub(super) fn on(kind: MoveKind, x: f64, r: f64, a: f64) -> cnc::Record {
    at(kind, x, 0.0, r, a)
}

/// Rotary Guided along a straight edge: A holds in each pass, and turns only in the rapids between.
pub(super) fn between() -> Vec<cnc::Record> {
    let pass = |x0: f64, x1: f64, a: f64| vec![on(Feed, x0, 20.0, a), on(Feed, x1, 20.0, a), on(Feed, x1, 30.0, a)];
    let mut moves = vec![on(Rapid, 0.0, 30.0, 170.0)];
    moves.extend(pass(0.0, 40.0, 170.0));
    moves.extend([on(Rapid, 30.0, 30.0, 175.0), on(Rapid, 10.0, 30.0, 180.0), on(Rapid, 0.0, 30.0, -175.0)]);
    moves.extend(pass(0.0, 40.0, -175.0));
    section("Guided", TURNS, moves)
}

/// A helix on a 20 mm radius, a ring at one X (a pure rotation), a move with no turn, one long turn
/// that must be split, and a second pass after a turn in the air.
pub(super) fn turning() -> Vec<cnc::Record> {
    let mut moves = vec![on(Rapid, 0.0, 30.0, -90.0), on(Feed, 0.0, 20.0, -90.0)];
    moves.extend((1..=6).map(|i| on(Feed, f64::from(i), 20.0, -90.0 + 4.0 * f64::from(i))));
    moves.extend((1..=5).map(|i| on(Feed, 6.0, 20.0, -66.0 + 2.0 * f64::from(i))));
    moves.extend([on(Feed, 16.0, 20.0, -56.0), on(Feed, 30.0, 18.0, -40.0), on(Feed, 30.0, 30.0, -40.0)]);
    moves.extend([on(Rapid, 15.0, 30.0, 0.0), on(Rapid, 0.0, 30.0, 40.0), on(Feed, 0.0, 20.0, 40.0)]);
    moves.extend([on(Feed, 2.0, 20.0, 43.0), on(Rapid, 2.0, 30.0, 43.0)]);
    section("Wrap", TURNS, moves)
}

/// One motion block of a program, with the position and the angle it starts from.
#[derive(Debug)]
struct Block<'a> {
    line: &'a str,
    rapid: bool,
    inverse: bool,
    from: [f64; 4],
    to: [f64; 4],
    f: Option<f64>,
}

/// Reads the X Y Z A moves in the work offset. `G53` Z is taken as a height far above the part.
fn read(nc: &str) -> Vec<Block<'_>> {
    let (mut pos, mut inverse, mut rapid) = ([f64::NAN; 4], false, true);
    let mut out = Vec::new();
    for line in nc.lines().filter(|l| !l.starts_with('(')) {
        let from = pos;
        let mut f = None;
        for w in line.split_whitespace() {
            let v: f64 = w[1..].parse().unwrap_or(f64::NAN);
            match (w.as_bytes()[0], w) {
                (_, "G0") => rapid = true,
                (_, "G1") => rapid = false,
                (_, "G93") => inverse = true,
                (_, "G94") => inverse = false,
                (b'X', _) => pos[0] = v,
                (b'Y', _) => pos[1] = v,
                (b'Z', _) => pos[2] = if line.starts_with("G53") { 150.0 + v } else { v },
                (b'A', _) => pos[3] = v,
                (b'F', _) => f = Some(v),
                _ => {}
            }
        }
        if line.contains("G0") || line.contains("G1 ") {
            out.push(Block { line, rapid, inverse, from, to: pos, f });
        }
    }
    out
}

/// The point of the part under the tip, `u` of the way along a move that runs all four axes straight.
fn on_part(from: &[f64; 4], to: &[f64; 4], u: f64) -> [f64; 3] {
    let v: Vec<f64> = (0..4).map(|k| from[k] + (to[k] - from[k]) * u).collect();
    let (s, c) = v[3].to_radians().sin_cos();
    [v[0] + ORG[0], v[1] * c - v[2] * s + ORG[1], v[1] * s + v[2] * c + ORG[2]]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// How far `p` is from the straight piece `a` to `b`.
fn off(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab: Vec<f64> = (0..3).map(|k| b[k] - a[k]).collect();
    let l2: f64 = ab.iter().map(|v| v * v).sum();
    let t = if l2 > 0.0 { ((0..3).map(|k| (p[k] - a[k]) * ab[k]).sum::<f64>() / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t])
}

/// Each G93 line of `nc`: one F of its own, and a time that is the length of the tip's path on the
/// part over `feed`. The length is measured here from 2,000 chords of the posted move. The post only
/// floors F at 0.001, so a line is never faster and at most that step slower. Returns their number.
pub(super) fn inverse_times_hold(nc: &str, feed: f64) -> usize {
    let mut n = 0;
    for b in read(nc).iter().filter(|b| b.inverse) {
        assert!(!b.rapid, "a rapid in G93: {}\n{nc}", b.line);
        assert_eq!(b.line.matches('F').count(), 1, "{}", b.line);
        let f = b.f.unwrap_or_else(|| panic!("a G93 feed with no F: {}\n{nc}", b.line));
        let p: Vec<_> = (0..=2000).map(|i| on_part(&b.from, &b.to, f64::from(i) / 2000.0)).collect();
        let length: f64 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
        let exact = feed / length;
        assert!(f <= exact * (1.0 + 1e-6) && f >= exact - 0.001 - exact * 1e-6, "{}: want F{exact:.4}\n{nc}", b.line);
        n += 1;
    }
    n
}

/// The feeds and rapids of `records` are met in order by the program: each end point is a posted
/// point of the part, and between two feeds the tip stays within `tol` of the straight move.
pub(super) fn follows(nc: &str, records: &[cnc::Record], tol: f64) {
    let blocks = read(nc);
    let mut k = 0;
    let mut last: Option<[f64; 3]> = None;
    let goals: Vec<_> = records.iter().filter_map(|r| if let cnc::Record::Move(m) = r { Some(m) } else { None }).collect();
    for m in goals {
        let goal = [m.x, m.y, m.z];
        let first = k;
        while k < blocks.len() && dist(on_part(&blocks[k].from, &blocks[k].to, 1.0), goal).is_nan()
            || k < blocks.len() && dist(on_part(&blocks[k].from, &blocks[k].to, 1.0), goal) > 2e-3
        {
            k += 1;
        }
        if m.kind == Rapid {
            // A rapid that turns A is posted as its angle only, unless the next move starts there.
            if k == blocks.len() {
                k = first;
            }
            last = Some(goal);
            continue;
        }
        assert!(k < blocks.len(), "{goal:?} is not posted\n{nc}");
        let start = last.expect("a feed starts somewhere");
        for b in blocks[first..=k].iter().filter(|b| !b.rapid) {
            for i in 0..=20 {
                let d = off(on_part(&b.from, &b.to, f64::from(i) / 20.0), start, goal);
                assert!(d <= tol, "{} leaves the move by {d}\n{nc}", b.line);
            }
        }
        k += 1;
        last = Some(goal);
    }
}

fn golden(name: &str, text: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/script_rotary/grbl_turning_a").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale", path.display());
}

#[test]
fn an_a_that_changes_only_between_passes_is_an_index_at_the_safe_height() {
    let records = [between(), face("Face")].concat();
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("between.nc", &out.program);
    assert!(!out.program.contains("G93"), "{}", out.program);
    assert!(G93_NOTES.iter().all(|n| !out.program.contains(n)), "no cut turns A: {}", out.program);
    // 180 to -175 is written inside -180 to 180, never A185.
    assert_eq!(words(&out.program, 'A'), ["A170", "A175", "A180", "A-175", "A0"]);
    follows(&out.program, &between(), 2e-3);
}

/// Every turn of A outside a G93 cut is a `G0 A` alone on its line, with Z at the safe height.
#[test]
fn a_rapid_turns_a_alone_and_only_at_the_safe_height() {
    for records in [between(), turning()] {
        let out = post(&mirrored(FOUR), &records);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let mut turns = 0;
        for b in read(&out.program).iter().filter(|b| b.rapid && b.line.contains('A')) {
            assert_eq!(b.line.split_whitespace().count(), 2, "{}", b.line);
            assert_eq!(b.from[2], 150.0, "{} is not at the safe height\n{}", b.line, out.program);
            turns += 1;
        }
        assert!(turns >= 3, "{}", out.program);
        assert!(words(&out.program, 'G').iter().any(|g| g == "G1"));
        let rapids = out.program.lines().filter(|l| l.starts_with("G0") || l.starts_with("G53"));
        assert!(rapids.clone().count() > 5 && rapids.into_iter().all(|l| !l.contains('F')), "{}", out.program);
    }
}

#[test]
fn an_a_that_turns_in_a_cut_is_g93_with_an_f_on_every_line() {
    let records = [turning(), face("Face")].concat();
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("turning.nc", &out.program);
    let lines = inverse_times_hold(&out.program, FEED);
    assert!(lines > 6 + 5 + 1 + 1, "the long turn is split: {lines} lines\n{}", out.program);
    // The post's 0.005 mm of bow, and the rounding of the words.
    follows(&out.program, &turning(), 0.005 + 2e-3);
}

/// Outside G93 each feed is the programmed mm/min again, and G94 is its own block before it.
#[test]
fn g94_is_stated_again_before_any_other_move_and_at_the_section_end() {
    let nc = post(&mirrored(FOUR), &turning()).program;
    let body: Vec<&str> = nc.lines().skip_while(|l| !l.starts_with("G0 A")).collect();
    let (mut inverse, mut left) = (false, 0);
    for l in &body {
        let turning_cut = l.contains("G1 ") && l.contains('A');
        inverse |= l.starts_with("G93");
        if *l == "G94" {
            assert!(inverse, "{nc}");
            (inverse, left) = (false, left + 1);
        }
        assert_eq!(turning_cut, inverse, "{l}\n{nc}");
        assert!(turning_cut || !l.contains("G1 ") || l.ends_with("F600"), "{l}\n{nc}");
    }
    assert_eq!(left, 3, "{nc}");
    // A section that ends in the cut.
    let mut open = turning();
    let end = open.len() - 2;
    assert!(matches!(open.remove(end), cnc::Record::Move(_)));
    let nc = post(&mirrored(FOUR), &open).program;
    let after: Vec<&str> = nc.lines().skip_while(|l| !l.contains(" A43 F")).skip(1).take(3).collect();
    assert_eq!(after, ["G94", "M9", "M5"], "{nc}");
}

/// A pure rotation has no X Y Z word that changes; its time comes from the arc of the tip.
#[test]
fn a_pure_rotation_is_timed_by_the_arc_of_the_tip() {
    let records = section("Ring", TURNS, vec![on(Rapid, 0.0, 20.0, 0.0), on(Feed, 0.0, 20.0, 1.0)]);
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    // 1 degree at 20 mm is 0.34907 mm: at 600 mm/min, F = 1718.873.
    assert!(out.program.contains("G93 G1 X0 Y0 Z20 A1 F1718.873\nG94\n"), "{}", out.program);
}

/// A rapid that turned A leaves Z at the safe height. The next move, of each kind, starts from the
/// end of that rapid: X Y first, then Z.
#[test]
fn the_tool_goes_down_to_the_end_of_a_turning_rapid_before_the_next_move() {
    let down = "G53 G0 Z0\nG0 A20\nG0 X5 Y0\nG0 X5 Y0 Z30\n";
    for (next, line) in [
        (on(Feed, 5.0, 30.0, 21.0), "G93 G1 X5 Y0 Z30 A21 F1145.915\n"),
        (on(Feed, 5.0, 20.0, 20.0), "G1 X5 Y0 Z20 F600\n"),
        (on(Rapid, 9.0, 30.0, 20.0), "G0 X9 Y0 Z30\n"),
    ] {
        let moves = vec![on(Rapid, 0.0, 30.0, 0.0), on(Feed, 0.0, 20.0, 0.0), on(Rapid, 5.0, 30.0, 20.0), next];
        let out = post(&mirrored(FOUR), &section("Wrap", TURNS, moves));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert!(out.program.contains(&format!("{down}{line}")), "want {line}{}", out.program);
    }
}

#[test]
fn a_cut_counts_a_past_180_and_the_next_pass_starts_inside_it() {
    let mut moves = vec![on(Rapid, 0.0, 30.0, 170.0), on(Feed, 0.0, 20.0, 170.0)];
    moves.extend([175.0, 180.0, -175.0, -170.0].map(|a| on(Feed, 1.0, 20.0, a)));
    moves.extend([on(Rapid, 1.0, 30.0, -170.0), on(Rapid, 0.0, 30.0, -165.0), on(Feed, 0.0, 20.0, -165.0)]);
    let out = post(&travel(-360.0, 360.0), &section("Lap", TURNS, moves));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let a = words(&out.program, 'A');
    let near = |v: f64| a.iter().any(|w| w[1..].parse::<f64>() == Ok(v));
    assert!(near(185.0) && near(190.0), "{a:?}");
    assert_eq!(a.last().map(String::as_str), Some("A-165"), "{a:?}");
    // The rapid off the last cut is at the pose that stands: no turn back.
    assert!(!near(-170.0), "{a:?}");
    assert!(inverse_times_hold(&out.program, FEED) >= 4);
}

#[test]
fn an_inch_program_keeps_the_time_of_the_move() {
    let ring = || section("Ring", TURNS, vec![on(Rapid, 0.0, 25.4, 0.0), on(Feed, 0.0, 25.4, 1.0)]);
    let out = post_in("inch", &mirrored(FOUR), &ring());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G93 G1 X0 Y0 Z1 A1 F1353.443\n"), "{}", out.program);
    assert!(post(&mirrored(FOUR), &ring()).program.contains(" Z25.4 A1 F1353.443\n"));
}

#[test]
fn the_header_says_what_a_g93_program_needs() {
    let nc = post(&mirrored(FOUR), &[face("Face"), turning()].concat()).program;
    let head: Vec<&str> = nc.lines().take_while(|l| !l.starts_with("G21")).collect();
    for n in NOTES.iter().chain(&G93_NOTES) {
        assert_eq!(head.iter().filter(|l| l == &n).count(), 1, "{n}\n{nc}");
        assert!(n.len() < 80, "Grbl's line buffer: {n}");
    }
}

/// A program that turns A in a cut, posted on every shipped machine but the template, is main's.
#[test]
fn every_other_shipped_machine_refuses_a_turning_operation_as_before() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let mut judged = 0;
    for e in std::fs::read_dir(dir).expect("the machine folder").filter_map(Result::ok) {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "mch") || path.ends_with("grbl-4axis.mch") {
            continue;
        }
        let mch = mirrored(&std::fs::read_to_string(&path).expect("the machine file"));
        for records in [between(), turning()] {
            // Some shipped machines are refused by the engine before the script runs.
            let run = camcraft_post::post::engine::run_with(super::grbl_indexed_a::POST, &mch, &cnc::serialize(&records), &json!({}));
            let Ok(out) = run else { continue };
            let last = out.warnings.last().map(String::as_str); // a slow spindle is named before it
            assert_eq!(last, Some("tilted move - the Grbl 1.1 post is 3-axis and has no rotary or RTCP output"), "{}", path.display());
            assert!(!out.program.contains("G93") && words(&out.program, 'A').is_empty(), "{}", path.display());
            judged += 1;
        }
    }
    assert!(judged > 60, "{judged}");
}

/// The start that an operation states itself does not make a feed a first move with a known angle.
#[test]
fn a_stated_start_carries_no_angle() {
    let mut records: Vec<_> = ["StartX", "StartY", "StartZ"].iter().map(|n| param(n, json!(1.0))).collect();
    records.extend(section("Wrap", TURNS, vec![on(Feed, 0.0, 20.0, 10.0)]));
    let out = post(&mirrored(FOUR), &records);
    assert_eq!(out.warnings, ["operation Wrap: the first move of an operation that turns A is a feed - the A angle of its start is not stated"]);
}
