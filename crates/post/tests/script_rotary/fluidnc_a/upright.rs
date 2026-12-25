//! #8076 slice 4: the way back to upright inside an operation that turns A, on the FluidNC post, in
//! step with the Grbl 1.1 post. The first upright move after a tilt states A0 and posts. A move that
//! states no angle while A stands off 0 is refused: it can mean upright or the angle that stands.
//!
//! Provenance: original toolpaths and record streams over our own machine file and posts. No vendor
//! material.
//!
//! Gate map (M4.4): covers assets/posts/fluidnc.cps, assets/machines/fluidnc-4axis.mch,
//! camcraft_post::post::rotary_a, camcraft_post::post::dump, camcraft_post::post::engine.

use super::{four, in_step, text_in_step};
use crate::grbl_indexed_a::{mv, section, words};
use crate::grbl_turning_a::upright::{stream, ANGLES};
use crate::grbl_turning_a::{on, TURNS};
use camcraft_post::cl::MoveKind::{Feed, Rapid};
use serde_json::json;

#[test]
fn a_stated_upright_move_after_a_tilt_posts_as_a0() {
    for a in ANGLES {
        for units in ["mm", "inch"] {
            let run = |back| text_in_step(&json!({ "Units": units }), &four(), &stream(a, back, true));
            let cut = run(Feed);
            assert!(cut.warnings.is_empty(), "A{a} {units}: {:?}", cut.warnings);
            let last = cut.program.lines().rfind(|l| l.contains(" A")).expect("a turning line");
            assert!(last.contains("G1 X") && last.contains(" A0 F"), "A{a} {units}: {last}\n{}", cut.program);
            assert!(cut.program.contains(&format!("{last}\nG94\nG1 X")), "A{a} {units}: {}", cut.program);
            let air = run(Rapid);
            assert!(air.warnings.is_empty(), "A{a} {units}: {:?}", air.warnings);
            let up = if units == "mm" { "G53 G0 Z-1\nG0 A0\nG0 X" } else { "G53 G0 Z-0.0394\nG0 A0\nG0 X" };
            assert!(air.program.contains(up) && !air.program.contains("G93"), "A{a} {units}: {}", air.program);
        }
    }
}

#[test]
fn a_move_with_no_angle_is_refused_while_a_stands_off_upright() {
    for a in ANGLES {
        for back in [Feed, Rapid] {
            let out = text_in_step(&json!({}), &four(), &stream(a, back, false));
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
    let out = in_step(&json!({}), &four(), &section("Wrap", TURNS, moves));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G0 A0\nG0 X0 Y0\nG0 X0 Y0 Z30\nG1 X3 Y0 Z20 F600\n"), "{}", out.program);
    let first = in_step(&json!({}), &four(), &section("Wrap", TURNS, vec![mv(Rapid, 8.0, 2.0, 37.0, None)]));
    assert!(first.warnings.is_empty(), "{:?}", first.warnings);
    assert!(first.program.contains("G53 G0 Z-1\nG0 A0\nG0 X3 Y0\nG0 X3 Y0 Z30\n"), "{}", first.program);
}
