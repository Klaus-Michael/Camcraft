//! #6544: a turned or flipped setup states its part turn (`PARAM PartTurn`,
//! `PARAM PartShift`); the Klartext post no longer refuses it as an unknown
//! parameter. The stream's X Y Z are already in the turned frame and cycle
//! 247 names the setup's preset, so the coordinates are those of an upright
//! part and one comment tells the operator that the part is clamped turned.
//! An unreadable turn, a turn that is not a rotation and a lone half are
//! refused by name.
//!
//! Provenance: our own fixtures on the contour stream of the parent file;
//! a flip is a half turn about X (a rotation matrix, linear algebra).

use super::*;

/// A half turn about X (the part laid on its back) and its shift.
const FLIP: &str = "PARAM PartTurn 1 0 0 0 -1 0 0 0 -1\nPARAM PartShift 0 50 10\n";
const CLAMP_NOTE: &str = "PART TURNED IN THIS SETUP - CLAMP IT AS THE SETUP STATES";

fn turned(lines: &str) -> String {
    let out = STREAM.replacen("PARAM WorkOffset 2\n", &format!("PARAM WorkOffset 2\n{lines}"), 1);
    assert_ne!(out, STREAM, "the variant must change the stream");
    out
}

/// The program without its block numbers and without the clamp comment.
fn words(nc: &str) -> Vec<String> {
    nc.lines()
        .filter(|l| !l.contains(CLAMP_NOTE) && !l.starts_with("  Q"))
        .map(|l| l.split_once(' ').map_or(l, |(_, r)| r).to_string())
        .collect()
}

/// The flipped setup posts: the same coordinates and preset as the upright
/// one, plus the clamp comment before the operator's checks.
#[test]
fn a_flipped_setup_posts_with_the_upright_words_and_a_clamp_note() {
    let upright = post(MCH, STREAM, &Value::Null).expect("the upright setup posts");
    let nc = post(MCH, &turned(FLIP), &Value::Null).expect("a flipped setup posts");
    assert_eq!(words(&nc), words(&upright), "{nc}");
    assert!(nc.contains(&format!("; {CLAMP_NOTE}")), "{nc}");
    assert!(!upright.contains(CLAMP_NOTE), "an upright setup is as it was");
    let at = |needle: &str| nc.lines().position(|l| l.contains(needle)).expect(needle);
    assert!(at("BLK FORM 0.2") < at(CLAMP_NOTE) && at(CLAMP_NOTE) < at("CONFIRM XYZ MODE"), "{nc}");
    assert!(nc.contains("CYCL DEF 247 DATUM SETTING ~\n  Q339=+2"), "the setup's preset: {nc}");
    recorded::compare(SCRIPT, "picomax_turned", "nc", &nc);
}

/// A turn in a program that also holds an upright setup is a second setup
/// in one program, which this post refuses as before.
#[test]
fn a_turned_and_an_upright_setup_do_not_share_a_program() {
    let both = format!("{}{STREAM}", turned(FLIP));
    let why = post(MCH, &both, &Value::Null).expect_err("two setups in one program");
    assert!(why.contains("one program requires one setup"), "{why}");
}

#[test]
fn an_unreadable_or_non_rotation_turn_is_refused_by_name() {
    let cases = [
        ("PARAM PartTurn 1 0 0 0 -1 0 0 0\nPARAM PartShift 0 0 0\n", "PartTurn must be 9 finite numbers"),
        ("PARAM PartTurn 1 0 0 0 -1 0 0 0 abc\nPARAM PartShift 0 0 0\n", "PartTurn must be 9 finite numbers"),
        ("PARAM PartTurn 1 0 0 0 -1 0 0 0 -1\nPARAM PartShift 0 0\n", "PartShift must be 3 finite numbers"),
        // A scale, a shear and a reflection would move every posted point.
        ("PARAM PartTurn 2 0 0 0 1 0 0 0 1\nPARAM PartShift 0 0 0\n", "PartTurn must be a rotation"),
        ("PARAM PartTurn 1 1 0 0 1 0 0 0 1\nPARAM PartShift 0 0 0\n", "PartTurn must be a rotation"),
        ("PARAM PartTurn 1 0 0 0 1 0 0 0 -1\nPARAM PartShift 0 0 0\n", "PartTurn must be a rotation"),
        // One half of the pair.
        ("PARAM PartTurn 1 0 0 0 -1 0 0 0 -1\n", "PartTurn and PartShift together"),
        ("PARAM PartShift 0 0 0\n", "PartTurn and PartShift together"),
    ];
    for (lines, want) in cases {
        let why = post(MCH, &turned(lines), &Value::Null).expect_err(lines);
        assert!(why.contains(want), "{lines}: {why}");
    }
}

/// A part that the setup only moved is not turned: no clamp note, and the
/// program is that of the upright setup. The smallest turn that the stream
/// states has the note.
#[test]
fn a_part_that_is_moved_and_not_turned_gets_no_clamp_note() {
    let upright = post(MCH, STREAM, &Value::Null).expect("the upright setup posts");
    let moved = "PARAM PartTurn 1 0 0 0 1 0 0 0 1\nPARAM PartShift 5 0 0\n";
    let nc = post(MCH, &turned(moved), &Value::Null).expect("a moved setup posts");
    assert!(!nc.contains(CLAMP_NOTE), "{nc}");
    assert_eq!(words(&nc), words(&upright));
    let slight = "PARAM PartTurn 1 -0.000001745 0 0.000001745 1 0 0 0 1\nPARAM PartShift 0 0 0\n";
    let nc = post(MCH, &turned(slight), &Value::Null).expect("a slight turn posts");
    assert!(nc.contains(CLAMP_NOTE), "{nc}");
}
