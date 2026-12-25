//! #2886 (part of #1445): fine boring on the Fanuc post. Fanuc's G76
//! stops the spindle at its orientation position at the bottom, shifts
//! the tip by Q and rapids out. A program cannot state the direction of
//! that shift: the control's parameter No. 5101 sets it. So the post
//! writes G76 only when the machine file states the direction the control
//! shifts (`spindle.fine_bore_shift`: `+X`, `-X`, `+Y` or `-Y`) and the
//! operation's own shift lies along it, with Q its length. A shift along
//! any other direction would push the tip into the finished wall, so it
//! is refused by name, as is an unstated direction and a G76 under G68
//! control rotation. The golden in `tests/golden/fine_bore/fanuc.nc` is
//! our mapping's regression record, not a reading taken on a control.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_cycles fine_bore_fanuc::`
//!
//! Gate map (M4.4): covers assets/posts/fanuc.cps (G76 Q),
//! camcraft_post::post::machine_installation (fineBoreShift),
//! camcraft_post::machine::judge (stated_fine_bore_shift).

use super::fine_bore_cycle::{blocks, program, read, repo, stream_of, BOTTOM, FEED, HOLES, HOP, R, SHIFT};
use crate::recorded;

use camcraft_post::cl::{Cycle, CycleKind, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, dump, engine, Dump};
use serde_json::{json, Value};

/// The shift length of these tests, mm.
const S: f64 = 0.3;

/// The shift that each stated direction asks for.
const ALONG: [(&str, (f64, f64)); 4] = [("+X", (S, 0.0)), ("-X", (-S, 0.0)), ("+Y", (0.0, S)), ("-Y", (0.0, -S))];

/// The 3-axis VMC file (the static door), with `spindle.orientation: true`
/// and `spindle.fine_bore_shift` stated as `dir` when given.
fn vmc(dir: Option<&str>) -> Value {
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    m["kinematics"]["static"]["head"]["spindle"]["orientation"] = json!(true);
    if let Some(dir) = dir {
        m["kinematics"]["static"]["head"]["spindle"]["fine_bore_shift"] = json!(dir);
    }
    m
}

fn run_on(m: &Value, stream: &str, opts: &Value) -> engine::PostOutput {
    engine::run_with(&read("assets/posts/fanuc.cps"), m, stream, opts).unwrap_or_else(|e| panic!("the engine runs: {e}"))
}

fn posted(m: &Value, stream: &str) -> String {
    let out = run_on(m, stream, &json!({}));
    assert!(out.warnings.is_empty(), "the gate counts warnings: {:?}", out.warnings);
    out.program
}

fn refused(m: &Value, stream: &str, opts: &Value, said: &str) {
    let out = run_on(m, stream, opts);
    assert!(out.warnings.iter().any(|w| w.contains(said)), "{said:?} missing: {:?}", out.warnings);
    assert!(!out.program.split_whitespace().any(|w| w == "G76"), "no G76 from a refused fine bore:\n{}", out.program);
}

fn g76_blocks(prog: &str) -> Vec<Vec<String>> {
    blocks(prog).into_iter().filter(|b| b.iter().any(|w| w == "G76")).collect()
}

#[test]
fn fanuc_writes_g76_with_q_along_the_direction_the_machine_states() {
    for (dir, shift) in ALONG {
        let prog = posted(&vmc(Some(dir)), &stream_of(&program(Some(shift), 0.5)));
        let g76 = g76_blocks(&prog);
        assert_eq!(g76.len(), HOLES.len(), "{dir}: each hole posts its own whole G76 block (the hop ends the group):\n{prog}");
        for (b, (x, _)) in g76.iter().zip(HOLES) {
            let has = |w: &str| b.iter().any(|v| v == w);
            assert!(has(&format!("X{x:.0}.")) && has("Y10.") && has("Z-12.") && has("R2."), "{dir}: hole, bottom and R: {b:?}");
            assert!(has("Q0.3"), "{dir}: Q is the length of the shift, positive: {b:?}");
            assert!(has("P500") && has("F60."), "{dir}: the 0.5 s dwell in ms and the cycle's feed: {b:?}");
            assert!(!b.iter().any(|w| w.starts_with('I') || w.starts_with('J')), "{dir}: the direction is the control's, never I J: {b:?}");
        }
        let bs = blocks(&prog);
        // The control makes the shift and the rapid out itself: the chain's
        // copies (at the shifted XY, or at the bottom) are not posted.
        let (sx, sy) = (format!("X{}", fmt(HOLES[0].0 + shift.0)), format!("Y{}", fmt(HOLES[0].1 + shift.1)));
        for b in bs.iter().filter(|b| !b.iter().any(|w| w == "G76")) {
            let on = |w: &str| b.iter().any(|v| v == w);
            assert!(!(on(&sx) && on(&sy)), "{dir}: a chain rapid at the shifted XY was posted: {b:?}\n{prog}");
            assert!(!on("Z-12."), "{dir}: a chain move to the bottom was posted: {b:?}\n{prog}");
        }
        assert!(bs.iter().any(|b| b == &["G80"]), "{dir}: the cycle is cancelled:\n{prog}");
    }
}

/// A length word as the Fanuc post writes it in mm (`10.3`, `10.`).
fn fmt(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0');
    s.to_string()
}

#[test]
fn fanuc_clears_the_dwell_word_when_no_dwell_is_asked() {
    let prog = posted(&vmc(Some("+X")), &stream_of(&program(Some((S, 0.0)), 0.0)));
    let g76 = g76_blocks(&prog);
    assert!(g76.iter().all(|b| b.iter().any(|w| w == "P0")), "P is modal in Fanuc canned cycles: P0 clears it:\n{prog}");
}

#[test]
fn fanuc_refuses_a_shift_the_control_does_not_make() {
    // Stated +X. The opposite sign, the other axis, and a slant all push
    // the tip somewhere the operation did not ask for.
    for shift in [(-S, 0.0), (0.0, S), (0.0, -S), SHIFT, (S, 0.001)] {
        let s = stream_of(&program(Some(shift), 0.0));
        refused(&vmc(Some("+X")), &s, &json!({}), "but this control shifts G76 along +X (spindle.fine_bore_shift)");
    }
}

#[test]
fn fanuc_refuses_a_fine_bore_when_the_machine_states_no_shift_direction() {
    let s = stream_of(&program(Some((S, 0.0)), 0.0));
    refused(&vmc(None), &s, &json!({}), "the machine file does not state spindle.fine_bore_shift");
    refused(&vmc(Some("X+")), &s, &json!({}), "the machine file does not state spindle.fine_bore_shift");
}

#[test]
fn fanuc_refuses_a_fine_bore_when_the_machine_does_not_state_an_oriented_stop() {
    // G76 stops the spindle at its orientation position: unstated or false
    // is not believed, even with the shift direction stated.
    let s = stream_of(&program(Some((S, 0.0)), 0.0));
    for word in [None, Some(false)] {
        let mut m = vmc(Some("+X"));
        m["kinematics"]["static"]["head"]["spindle"]["orientation"] = word.map_or(Value::Null, |b| json!(b));
        refused(&m, &s, &json!({}), "the machine file does not state spindle.orientation: true");
    }
}

/// One fine bore at the first hole, then a G83 deep-peck hole at `(50, 10)`
/// whose own peck depth is `peck` (0: none stated).
fn fine_then_deep(peck: f64) -> Toolpath {
    let (x, y) = HOLES[0];
    let mut b = PathBuilder::new(Point3::new(x, y, HOP));
    b.push(MoveKind::Rapid, Point3::new(x, y, R), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(x, y, BOTTOM), Some(FEED));
    b.push(MoveKind::Rapid, Point3::new(x + S, y, BOTTOM), None);
    b.push(MoveKind::Rapid, Point3::new(x + S, y, R), None);
    b.push(MoveKind::Rapid, Point3::new(x, y, R), None);
    let hole = |kind, at: f64, peck, first_move| Cycle {
        kind,
        xy: Point2::new(at, y),
        r_z: R,
        bottom_z: BOTTOM,
        entry_z: 0.0,
        peck,
        dwell: 0.0,
        first_move,
        deep: None,
    };
    b.push_cycle(hole(CycleKind::FineBore, x, 0.0, fm));
    b.push(MoveKind::Rapid, Point3::new(x, y, HOP), None);
    b.push(MoveKind::Rapid, Point3::new(50.0, y, HOP), None);
    b.push(MoveKind::Rapid, Point3::new(50.0, y, R), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(50.0, y, BOTTOM), Some(FEED));
    b.push(MoveKind::Rapid, Point3::new(50.0, y, R), None);
    b.push_cycle(hole(CycleKind::Deep, 50.0, peck, fm));
    b.push(MoveKind::Rapid, Point3::new(50.0, y, HOP), None);
    b.finish()
}

#[test]
fn fanuc_refuses_a_peck_with_no_q_after_a_fine_bore() {
    // Q is one modal word for G73, G76 and G83: a G83 that states no Q of
    // its own would peck at the fine bore's shift.
    let out = run_on(&vmc(Some("+X")), &stream_of(&fine_then_deep(0.0)), &json!({}));
    let said = "G83 has no peck depth Q after a G76 fine bore";
    assert!(out.warnings.iter().any(|w| w.contains(said)), "{:?}", out.warnings);
    assert!(!blocks(&out.program).iter().any(|b| b.iter().any(|w| w == "G83")), "no G83 posted:\n{}", out.program);
    // A peck that states its own Q posts it.
    let prog = posted(&vmc(Some("+X")), &stream_of(&fine_then_deep(2.0)));
    let g83: Vec<_> = blocks(&prog).into_iter().filter(|b| b.iter().any(|w| w == "G83")).collect();
    assert!(g83.len() == 1 && g83[0].iter().any(|w| w == "Q2."), "the G83 states its own Q:\n{prog}");
}

#[test]
fn fanuc_refuses_a_fine_bore_with_no_shift_in_its_chain() {
    let s = stream_of(&program(None, 0.0));
    refused(&vmc(Some("+X")), &s, &json!({}), "G76 (fine bore) has no shift");
}

#[test]
fn fanuc_refuses_a_shift_that_rounds_to_zero_in_inch_output() {
    let s = stream_of(&program(Some((0.001, 0.0)), 0.0));
    refused(&vmc(Some("+X")), &s, &json!({"Units": "inch"}), "G76 (fine bore) shift rounds to zero in the output unit");
    let prog = run_on(&vmc(Some("+X")), &s, &json!({"Units": "mm"}));
    assert!(prog.warnings.is_empty(), "a representable shift posts: {:?}", prog.warnings);
    assert!(g76_blocks(&prog.program).iter().all(|b| b.iter().any(|w| w == "Q0.001")), "{}", prog.program);
}

/// The fine-bore program under a control WCS rotation (G68) of 30 degrees.
fn rotated(t: &Toolpath) -> String {
    let d = Dump {
        op_name: "Fine bore",
        tool_number: 4,
        tool_name: "BORING BAR 20",
        tool_diameter: 20.0,
        rpm: 900.0,
        clearance_z: 10.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs_yaw: Some(30.0),
        wcs_rotation_control: true,
        ..Dump::default()
    };
    cnc::serialize(&dump(t, &d))
}

#[test]
fn fanuc_refuses_a_fine_bore_under_control_rotation() {
    let s = rotated(&program(Some((S, 0.0)), 0.0));
    assert!(s.contains("WcsRotationMode"), "the stream asks for control rotation:\n{s}");
    let mut m = vmc(Some("+X"));
    m["coordinateRotation"] = json!(true);
    refused(&m, &s, &json!({}), "G76 (fine bore) under G68 control rotation");
}

#[test]
fn the_shift_direction_is_read_through_each_machine_door() {
    let s = stream_of(&program(Some((0.0, -S)), 0.0));
    // The file form (kinematics parts), as the shipped Haas VF-2 file.
    let text = read("assets/machines/haas-vf2.mch");
    let key = r#""spindle": {"#;
    assert_eq!(text.matches(key).count(), 1, "one spindle in the VF-2 file");
    let file: Value =
        serde_json::from_str(&text.replace(key, &format!(r#"{key} "orientation": true, "fine_bore_shift": "-Y","#))).expect("json");
    assert!(g76_blocks(&posted(&file, &s)).iter().all(|b| b.iter().any(|w| w == "Q0.3")));
    // The app's mirror of a parsed file.
    let mirror = json!({ "name": "MIRROR", "spindle": { "orientation": true, "fine_bore_shift": "-Y" } });
    assert!(g76_blocks(&posted(&mirror, &s)).iter().all(|b| b.iter().any(|w| w == "Q0.3")));
    // A file that states another word is refused when it is read.
    let bad = text.replace(key, &format!(r#"{key} "fine_bore_shift": "-Z","#));
    let err = parse_mch(&bad).map(|_| ()).unwrap_err();
    assert!(err.contains("spindle.fine_bore_shift must be \"+X\", \"-X\", \"+Y\" or \"-Y\""), "{err}");
    let ok = parse_mch(&text.replace(key, &format!(r#"{key} "fine_bore_shift": "-Y","#))).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ok.fine_bore_shift.as_deref(), Some("-Y"));
}

#[test]
fn fanuc_posts_the_fine_bore_byte_exact() {
    let out = recorded::with_synthetic_marker("fanuc", &posted(&vmc(Some("+X")), &stream_of(&program(Some((S, 0.0)), 0.5))));
    let rel = "crates/post/tests/golden/fine_bore/fanuc.nc";
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(repo(rel), &out).unwrap_or_else(|e| panic!("{rel}: {e}"));
        return;
    }
    assert_eq!(out, read(rel), "{rel} is stale; regenerate with WRITE_GOLDEN=1");
}
