//! #5365: the Haas dialect reads `G74`, its left-hand tapping cycle (the same words as `G84`, under
//! `S.. M4`), so CamCraft reads back a left-hand tap that its own Haas post wrote; every other dialect
//! refuses the word by name, and a tap whose spindle runs the other way is refused, never read.
//! Provenance: Haas Mill NGC Operator's Manual 2025 (Tapping Cycles p. 224, G74 left-hand tapping
//! p. 371, M03/M04 p. 436), behaviour only; the program is the shape `assets/posts/haas.cps` posts
//! (see `crates/post/tests/script_cycles/haas_left_hand_tap.rs`).

use camcraft_cl::cl::{CycleKind, MoveKind};
use camcraft_gcode::{Dialect, GcodeError, ParseOptions, ReferencePositions, SpindleDir};

use crate::parse_in_time;

/// The posted golden of `haas.cps` for a tapping section (`crates/app/tests/golden/nc/haas/tap_plate.nc`)
/// as the post writes it for `PARAM TapHand left` (#5137): `S500 M4` and the `G74` cycle blocks.
const HAAS_LEFT_HAND_TAP: &str = "\
%
(VMC 3-AXIS)
G21
(SETUP: Setup1)
(OPERATION: Tap1 - TAP - G54)
G17 G90 G94 G54 G40 G49 G80
(T5 M10X1.5 TAP - TAP D10)
T5 M6
G43 H5
S500 M4
M8
G53 G0 Z0.
G0 X15. Y15.
G0 Z5.
G0 X15. Y15. Z0.
G99
G74 X15. Y15. Z-12. R0. F750.
X22. Y15.
G80
G0 X15. Y15. Z5.
M9
M5
G91 G28 Z0
G28 X0 Y0
G90
M30
%
";

/// The posted program, read with `dialect`. The program moves in the machine frame (`G53`, `G28`).
fn posted_with(dialect: Dialect) -> Result<camcraft_gcode::ParsedProgram, GcodeError> {
    let options = ParseOptions {
        dialect,
        references: ReferencePositions::zero(),
        ..Default::default()
    };
    parse_in_time(HAAS_LEFT_HAND_TAP, &options)
}

fn opts(dialect: Dialect) -> ParseOptions {
    ParseOptions {
        dialect,
        ..Default::default()
    }
}

/// One tapping cycle of `nc`, in `dialect`: the hole's first move kind and its feed-down end.
fn tap_chain(nc: &str, dialect: Dialect) -> (CycleKind, MoveKind, MoveKind) {
    let p = parse_in_time(nc, &opts(dialect)).unwrap_or_else(|e| panic!("{nc:?} must read: {e:?}"));
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.cycles.len(), 1, "{nc:?}");
    let c = &tp.cycles[0];
    assert!(tp.is_chained(), "{nc:?}");
    (c.kind, tp.moves[c.first_move].kind, tp.moves[c.first_move + 1].kind)
}

#[test]
fn the_haas_dialect_reads_a_posted_left_hand_tap() {
    assert!(Dialect::haas().g74_left_tap, "the Haas manual gives G74 as the left-hand tap");
    let p = posted_with(Dialect::haas())
        .unwrap_or_else(|e| panic!("the Haas post's own left-hand tap must read back: {e:?}"));
    let tapped: Vec<&camcraft_gcode::ParsedSection> = p
        .sections
        .iter()
        .filter(|s| !s.toolpath.cycles.is_empty())
        .collect();
    assert_eq!(tapped.len(), 1, "one tapping section, of {}: {:#?}", p.sections.len(), p.sections);
    let s = tapped[0];
    // The hand is the program's own M4: the tap the reader expands is a left-hand tap.
    assert_eq!(s.spindle_dir, SpindleDir::Ccw, "the section taps under M4");
    let cycles = &s.toolpath.cycles;
    assert_eq!(cycles.len(), 2, "G74 taps two holes, the second a modal X/Y block");
    for c in cycles {
        assert_eq!(c.kind, CycleKind::Tap);
        assert!((c.bottom_z + 12.0).abs() < 1e-9, "{c:?}");
        assert!(c.r_z.abs() < 1e-9, "{c:?}");
    }
    // A tapping chain feeds in and feeds back out at the tap's feed, in both holes.
    for c in cycles {
        assert_eq!(s.toolpath.moves[c.first_move].kind, MoveKind::Feed, "{c:?}");
        assert_eq!(s.toolpath.moves[c.first_move + 1].kind, MoveKind::Feed, "{c:?}");
    }
}

#[test]
fn every_other_dialect_refuses_g74_by_name() {
    for d in [
        Dialect::rs274(),
        Dialect::fanuc(),
        Dialect::linuxcnc(),
        Dialect::tormach(),
        Dialect::grblhal(),
        Dialect::tinyg(),
        Dialect::carvera(),
    ] {
        let name = d.name.clone();
        assert!(!d.g74_left_tap, "{name}: only Haas gives G74 as a tapping cycle");
        let e = posted_with(d.clone()).expect_err(&name);
        let text = e.to_string();
        assert!(
            matches!(&e, GcodeError::UnsupportedCode { code, .. } if code == "G74"),
            "{name}: G74 must be refused by name, not by the generic ISO-mode arm: {e:?}"
        );
        assert!(
            text.contains("does not give G74 as a tapping cycle") && text.contains(&name),
            "{name}: the refusal must say why, and which profile: {text}"
        );
        assert!(text.contains("unsupported G74:"), "{name}: {text}");
    }
}

#[test]
fn g74_under_m3_is_refused() {
    // The left-hand tap turns the spindle counter-clockwise (M4). Under M3 the tap would cut
    // against the thread it asks for; the reader refuses it by name instead of reading it.
    let nc = "G21 G90 G17\nS500 M3\nG0 X0 Y0 Z10.\nG99 G74 X0 Y0 Z-5. R2. F500\nG80\n";
    let e = parse_in_time(nc, &opts(Dialect::haas())).expect_err(nc);
    assert!(matches!(e, GcodeError::InvalidCycle { line: 4, .. }), "{e:?}");
    let text = e.to_string();
    assert!(text.contains("G74 (left-hand tap)") && text.contains("M4"), "{text}");
}

#[test]
fn g84_under_m4_is_refused() {
    // The right-hand tap turns the spindle clockwise (M3); under M4 it taps left-hand, which is
    // the G74 cycle on the controls that state it.
    let nc = "G21 G90 G17\nS500 M4\nG0 X0 Y0 Z10.\nG99 G84 X0 Y0 Z-5. R2. F500\nG80\n";
    for d in [Dialect::haas(), Dialect::fanuc(), Dialect::linuxcnc()] {
        let name = d.name.clone();
        let e = parse_in_time(nc, &opts(d)).expect_err(&name);
        assert!(matches!(e, GcodeError::InvalidCycle { line: 4, .. }), "{name}: {e:?}");
        let text = e.to_string();
        assert!(text.contains("G84 (right-hand tap)") && text.contains("M3"), "{name}: {text}");
    }
}

#[test]
fn a_haas_left_hand_tap_is_never_the_right_hand_chain() {
    // `cl::Cycle` states the kind, not the hand: G74 and G84 write the same tap chain (feed in and
    // back out at the pitch), and the hand is the spindle direction the program states. So the two
    // read alike when the spindle agrees, and the same G74 word under M3 is refused, not read as
    // its right-hand counterpart.
    let left = "G21 G90 G17\nS500 M4\nG0 X0 Y0 Z10.\nG99 G74 X0 Y0 Z-5. R2. F500\nG80\n";
    let right = left.replace("M4", "M3").replace("G74", "G84");
    let (left_kind, l_down, l_up) = tap_chain(left, Dialect::haas());
    let (right_kind, r_down, r_up) = tap_chain(&right, Dialect::haas());
    assert_eq!((left_kind, l_down, l_up), (CycleKind::Tap, MoveKind::Feed, MoveKind::Feed));
    assert_eq!((left_kind, l_down, l_up), (right_kind, r_down, r_up));
    // A G74 under M3 is not the same chain: it is refused before any move is emitted.
    let reversed = left.replace("M4", "M3");
    assert!(parse_in_time(&reversed, &opts(Dialect::haas())).is_err(), "{reversed:?}");
}

#[test]
fn a_tap_with_no_stated_spindle_direction_is_not_a_direction_conflict() {
    // The reader refuses a stated contradiction, not a program that states no direction: no
    // spindle word (or M5) leaves the hand to the machine, and the block is read as before.
    let nc = "G21 G90 G17\nG0 X0 Y0 Z10.\nG99 G74 X0 Y0 Z-5. R2. F500\nG80\n";
    assert!(parse_in_time(nc, &opts(Dialect::haas())).is_ok(), "{nc:?}");
    let stopped = "G21 G90 G17\nS500 M4\nM5\nG0 X0 Y0 Z10.\nG99 G74 X0 Y0 Z-5. R2. F500\nG80\n";
    assert!(parse_in_time(stopped, &opts(Dialect::haas())).is_ok(), "{stopped:?}");
}

/// #8015: each section of `nc` read in `dialect`, as (has a cycle, spindle direction).
fn spindle_by_section(nc: &str, dialect: Dialect) -> Vec<(bool, SpindleDir)> {
    let p = parse_in_time(nc, &opts(dialect)).unwrap_or_else(|e| panic!("{nc:?} must read: {e:?}"));
    p.sections.iter().map(|s| (!s.toolpath.cycles.is_empty(), s.spindle_dir)).collect()
}

#[test]
fn a_haas_tap_starts_a_stopped_spindle_for_its_own_moves_only() {
    // Haas AP-602 X1 (G84, p. 2): "The canned cycle starts and stops the spindle as needed."
    // The two holes tap with the spindle turning clockwise; the feed after `G80` has no
    // spindle word and runs with the spindle stopped.
    let right = "G21 G90 G17\nS500\nG0 X0 Y0 Z10.\nG99 G84 X0 Y0 Z-5. R2. F500\nX5.\nG80\nG1 X10. F300\n";
    assert!(Dialect::haas().tap_starts_spindle);
    let got = spindle_by_section(right, Dialect::haas());
    assert_eq!(
        got,
        vec![(false, SpindleDir::Off), (true, SpindleDir::Cw), (true, SpindleDir::Cw), (false, SpindleDir::Off)],
        "{right:?}"
    );
    // Each other profile keeps the program's own stopped spindle in the cycle.
    for d in [Dialect::rs274(), Dialect::fanuc(), Dialect::linuxcnc(), Dialect::tormach()] {
        let name = d.name.clone();
        assert!(!d.tap_starts_spindle, "{name}");
        let got = spindle_by_section(right, d);
        assert!(got.iter().all(|&(_, s)| s == SpindleDir::Off), "{name}: {got:?}");
    }
}

#[test]
fn a_haas_tap_with_no_speed_or_a_left_hand_tap_keeps_the_spindle_stopped() {
    // No `S` word, or `S0`: the cycle has no speed to start (the Haas post refuses such a
    // tap), so the tap stays a stopped-spindle cut. A `G74` is not started either: no public
    // Haas mill text says that the control starts the spindle for it.
    let right = "G21 G90 G17\nS500\nG0 X0 Y0 Z10.\nG99 G84 X0 Y0 Z-5. R2. F500\nX5.\nG80\nG1 X10. F300\n";
    let no_s = right.replace("S500\n", "");
    let s0 = right.replace("S500", "S0");
    let left = right.replace("G84", "G74");
    for nc in [no_s.as_str(), s0.as_str(), left.as_str()] {
        assert_eq!(spindle_by_section(nc, Dialect::haas()), vec![(true, SpindleDir::Off)], "{nc:?}");
    }
}

#[test]
fn a_haas_tap_under_a_running_spindle_keeps_its_section() {
    // The posted left-hand tap states `S500 M4`: one tapping section, as before #8015.
    let nc = "G21 G90 G17\nS500 M3\nG0 X0 Y0 Z10.\nG99 G84 X0 Y0 Z-5. R2. F500\nX5.\nG80\nG1 X10. F300\n";
    assert_eq!(spindle_by_section(nc, Dialect::haas()), vec![(true, SpindleDir::Cw)]);
}
