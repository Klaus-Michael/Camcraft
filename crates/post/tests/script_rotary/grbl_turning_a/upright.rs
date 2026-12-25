//! #8076: the way back to upright inside an operation that turns A. The app's stream states A0 on
//! the first upright move after a tilt, and that move posts like each other turn. A move that
//! states no axis has no A word there: it is refused while A stands off 0, because the word is
//! missing for an upright move in a `.cl` text and for a held angle in the app's stream.
//!
//! Provenance: original toolpaths and record streams over our own machine file and post. No vendor
//! material.
//!
//! Gate map (M4.4): covers assets/posts/grbl.cps, assets/machines/grbl-4axis.mch,
//! camcraft_post::post::dump, camcraft_post::post::engine.

use super::{follows, inverse_times_hold, on, FEED, TURNS};
use crate::grbl_indexed_a::{mirrored, mv, param, post_in, section, words, FOUR};
use camcraft_post::cl::MoveKind::{self, Feed, Rapid};
use camcraft_post::cl::{Move, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{self, cnc, engine, Dump};
use serde_json::json;

pub(crate) const ANGLES: [f64; 3] = [-4.0, 4.0, 90.0];

/// The tip on the radial of angle `a` about the X axis through the origin.
fn tip(x: f64, r: f64, a: f64) -> Point3 {
    let (s, c) = a.to_radians().sin_cos();
    Point3 { x, y: -r * s, z: r * c }
}

/// An operation cut at `a`, then moved to the upright pose by a `back` move; `stated` says if the
/// two upright moves state their axis. The stream is the one that the app writes.
pub(crate) fn stream(a: f64, back: MoveKind, stated: bool) -> String {
    let r = if back == Rapid { 30.0 } else { 20.0 };
    let points = [(Rapid, 0.0, 30.0, a), (Feed, 0.0, 20.0, a), (Feed, 5.0, r, a), (back, 6.0, r, 0.0), (Feed, 9.0, 20.0, 0.0)];
    let mut from = tip(0.0, 40.0, a);
    let moves = points.map(|(kind, x, r, at)| {
        let m = Move::new(kind, from, tip(x, r, at), (kind != Rapid).then_some(FEED));
        from = m.to;
        let (s, c) = at.to_radians().sin_cos();
        if at != 0.0 || stated { m.with_axis(if at == 0.0 { [0.0, 0.0, 1.0] } else { [0.0, -s, c] }) } else { m }
    });
    let d = Dump { op_name: "Wrap", tool_number: 1, tool_name: "BN-0600", tool_diameter: 6.0, rpm: 6000.0, clearance_z: 40.0, retract_z: 30.0, wcs: 1, ..Default::default() };
    let mut records = vec![param("SectionMode", json!(TURNS))];
    records.extend(post::dump(&Toolpath::new(moves.to_vec()), &d));
    cnc::serialize(&records)
}

fn run(units: &str, stream: &str) -> engine::PostOutput {
    engine::run_with(crate::grbl_indexed_a::POST, &mirrored(FOUR), stream, &json!({ "Units": units })).expect("the post runs")
}

#[test]
fn a_stated_upright_move_after_a_tilt_posts_as_a0() {
    for a in ANGLES {
        for units in ["mm", "inch"] {
            let cut = run(units, &stream(a, Feed, true));
            assert!(cut.warnings.is_empty(), "A{a} {units}: {:?}", cut.warnings);
            let last = cut.program.lines().rfind(|l| l.contains(" A")).expect("a turning line");
            assert!(last.contains("G1 X") && last.contains(" A0 F"), "A{a} {units}: {last}\n{}", cut.program);
            assert!(cut.program.contains(&format!("{last}\nG94\nG1 X")), "A{a} {units}: {}", cut.program);
            let air = run(units, &stream(a, Rapid, true));
            assert!(air.warnings.is_empty(), "A{a} {units}: {:?}", air.warnings);
            assert!(air.program.contains("G53 G0 Z0\nG0 A0\nG0 X") && !air.program.contains("G93"), "A{a} {units}: {}", air.program);
        }
        // The time and the path of the cut back to upright, in the job's own work offset.
        let cut = section("Wrap", TURNS, vec![on(Rapid, 0.0, 30.0, a), on(Feed, 0.0, 20.0, a), on(Feed, 6.0, 20.0, 0.0)]);
        let out = post_in("mm", &mirrored(FOUR), &cut);
        assert!(inverse_times_hold(&out.program, FEED) >= 1, "{}", out.program);
        follows(&out.program, &cut, 0.005 + 2e-3);
    }
}

#[test]
fn a_move_with_no_angle_is_refused_while_a_stands_off_upright() {
    for a in ANGLES {
        for back in [Feed, Rapid] {
            let text = stream(a, back, false);
            assert!(!text.contains(" A 0 "), "the app's stream holds the angle: {text}");
            let out = run("mm", &text);
            let want = format!(
                "operation Wrap: move without an A angle while A stands at A{a} in an operation that turns A - it can mean upright or the angle that stands; state A0 for an upright move"
            );
            assert_eq!(out.warnings, [want]);
            assert_eq!(words(&out.program, 'A'), [format!("A{a}")], "no turn is guessed: {}", out.program);
            assert!(!out.program.contains(" X6") && !out.program.contains(" X9"), "{}", out.program);
        }
    }
}

/// At A0 the two readings of a missing angle agree.
#[test]
fn a_move_with_no_angle_at_a0_posts() {
    let moves = vec![on(Rapid, 0.0, 30.0, 4.0), on(Rapid, 0.0, 30.0, 0.0), mv(Feed, 8.0, 2.0, 27.0, None)];
    let out = post_in("mm", &mirrored(FOUR), &section("Wrap", TURNS, moves));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G0 A0\nG0 X0 Y0\nG0 X0 Y0 Z30\nG1 X3 Y0 Z20 F600\n"), "{}", out.program);
    // Nothing stands before the first move: it is the upright index of each operation.
    let first = post_in("mm", &mirrored(FOUR), &section("Wrap", TURNS, vec![mv(Rapid, 8.0, 2.0, 37.0, None)]));
    assert!(first.warnings.is_empty(), "{:?}", first.warnings);
    assert!(first.program.contains("G53 G0 Z0\nG0 A0\nG0 X3 Y0\nG0 X3 Y0 Z30\n"), "{}", first.program);
}
