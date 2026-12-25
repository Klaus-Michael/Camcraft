//! #8617: the LinuxCNC pallet start note and the end-on-first-pallet check.
//! A program that changes pallets carries the note naming the pallet to load
//! at cycle start, and the post refuses by name a program that does not end
//! on its first pallet - under the M30 shuttle or under an M2 end. #8718: the
//! note cleans the pallet name (a parenthesis would end the comment early),
//! while the end check keeps the full raw name.
//! Provenance: issue #8617, the public LinuxCNC G-code reference (linuxcnc.org/docs)
//! for M60, the M30/M2 program ends and named parameters; no vendor materials
//! consulted. Original clean-room tests.
//! Gate map: covers assets/posts/linuxcnc.cps, camcraft_post::post::engine.

use super::linuxcnc_post::{LINUXCNC, m60_lines, pallet_sections, with_changer};
use camcraft_post::post::engine;
use serde_json::json;

#[test]
fn pallet_program_notes_the_pallet_to_load_at_cycle_start() {
    // #8617: the correct program of the issue - P1, P2, then the default M30
    // end. The M30 shuttle brings P1 back, so the program ends on its first
    // pallet: it posts, and it carries the note naming the pallet to load.
    let m_yes = with_changer(true);
    let two = pallet_sections(&[Some("\"P1\""), Some("\"P2\"")]);
    let out = engine::run_with(LINUXCNC, &m_yes, &two, &json!({ "retractMode": "g28" }))
        .expect("P1, P2 with the M30 end posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(m60_lines(&out.program), 1, "{}", out.program);
    assert!(
        out.program.contains("(LOAD PALLET P1 AT CYCLE START)"),
        "the program must carry the start note naming its first pallet:\n{}",
        out.program
    );

    // A program that names no pallet is unchanged: no note, no end check.
    let none = pallet_sections(&[None, None]);
    let none_out = engine::run_with(LINUXCNC, &m_yes, &none, &json!({ "retractMode": "g28" }))
        .expect("no pallet posts");
    assert!(!none_out.program.contains("LOAD PALLET"), "{}", none_out.program);
}

#[test]
fn pallet_program_refuses_an_m30_end_off_its_first_pallet() {
    // #8617: the wrong program 1 - P1, P2, P1 with the M30 end. Two M60 and
    // the M30 shuttle leave P2 in the machine, so the post refuses by name.
    let m_yes = with_changer(true);
    let three = pallet_sections(&[Some("\"P1\""), Some("\"P2\""), Some("\"P1\"")]);
    let err = engine::run_with(LINUXCNC, &m_yes, &three, &json!({ "retractMode": "g28" }))
        .expect_err("P1, P2, P1 with the M30 end must refuse");
    let why = err.to_string();
    assert!(why.contains("does not end on its first pallet"), "{why}");
    assert!(why.contains("P2"), "{why}");

    // One pallet name with the M30 end: the shuttle moves the pallet away
    // from it, so the program cannot end on its first pallet either.
    let same = pallet_sections(&[Some("\"P1\""), Some("\"P1\"")]);
    let err = engine::run_with(LINUXCNC, &m_yes, &same, &json!({ "retractMode": "g28" }))
        .expect_err("one pallet name with the M30 end must refuse");
    assert!(
        err.to_string().contains("does not end on its first pallet"),
        "{err}"
    );
}

#[test]
fn pallet_program_refuses_an_m2_end_off_its_first_pallet() {
    // #8617: the wrong program 2 - P1, P2 with an M2 end. M2 does not
    // shuttle, so the machine holds P2: refused by name too.
    let m_yes = with_changer(true);
    let two = pallet_sections(&[Some("\"P1\""), Some("\"P2\"")]);
    let err = engine::run_with(
        LINUXCNC,
        &m_yes,
        &two,
        &json!({ "retractMode": "g28", "programEnd": "M2" }),
    )
    .expect_err("P1, P2 with the M2 end must refuse");
    let why = err.to_string();
    assert!(why.contains("does not end on its first pallet"), "{why}");
    assert!(why.contains("P2"), "{why}");
}

#[test]
fn pallet_start_note_cleans_the_name_and_keeps_the_full_name_for_the_end_check() {
    // #8718 review (BLOCKER): a parenthesis in the pallet name ends the
    // comment early, so the rest of the name becomes program words. The note
    // cleans the name; the end comparison keeps the full name.
    let m_yes = with_changer(true);

    // One section on a parenthesized name, with the M2 end: the program
    // posts, and the note carries the cleaned name inside one comment.
    let one = pallet_sections(&[Some("\"A) G0 Z-50 (B\"")]);
    let out = engine::run_with(
        LINUXCNC,
        &m_yes,
        &one,
        &json!({ "retractMode": "g28", "programEnd": "M2" }),
    )
    .expect("a parenthesized pallet name posts with the M2 end");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("(LOAD PALLET A G0 Z-50 B AT CYCLE START)"),
        "the note must carry the cleaned name:\n{}",
        out.program
    );
    assert!(
        !out.program.contains("(LOAD PALLET A)"),
        "the raw name must not end the comment early:\n{}",
        out.program
    );

    // Two sections, the first on the parenthesized name, with the M2 end:
    // the refusal names the FULL raw first pallet, not the cleaned one.
    let two = pallet_sections(&[Some("\"A) G0 Z-50 (B\""), Some("\"P2\"")]);
    let err = engine::run_with(
        LINUXCNC,
        &m_yes,
        &two,
        &json!({ "retractMode": "g28", "programEnd": "M2" }),
    )
    .expect_err("the parenthesized first pallet then P2 with the M2 end must refuse");
    let why = err.to_string();
    assert!(why.contains("does not end on its first pallet"), "{why}");
    assert!(
        why.contains("A) G0 Z-50 (B"),
        "the refusal must name the full raw first pallet: {why}"
    );
}

#[test]
fn pallet_start_note_names_the_pallet_the_first_section_runs_on() {
    // #8718 review (SHOULD-FIX): two PARAM Pallet stated before the first
    // section. The section runs on the LAST stated name, so the note must
    // name that one, and the end check must compare against it too.
    let m_yes = with_changer(true);
    let two = pallet_sections(&[Some("\"P1\""), Some("\"P2\"")]);
    let probe = two.replacen(
        "\nPARAM Pallet \"P1\"\nSECTION\n",
        "\nPARAM Pallet \"P2\"\nPARAM Pallet \"P1\"\nSECTION\n",
        1,
    );
    assert_ne!(probe, two, "the probe stream must carry two stated names");

    // M30: the shuttle brings P1 back, so the program ends on its first
    // pallet and posts; its note names P1, the pallet the first section
    // runs on - not the first stated name (P2).
    let out = engine::run_with(LINUXCNC, &m_yes, &probe, &json!({ "retractMode": "g28" }))
        .expect("P2, P1 then P2 with the M30 end posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(m60_lines(&out.program), 1, "{}", out.program);
    assert!(
        out.program.contains("(LOAD PALLET P1 AT CYCLE START)"),
        "the note must name the pallet the first section runs on:\n{}",
        out.program
    );
    assert!(
        !out.program.contains("(LOAD PALLET P2 AT CYCLE START)"),
        "the note must not name the first stated name:\n{}",
        out.program
    );

    // M2: the machine holds P2 at the end, so the program is refused -
    // against P1, the pallet of its first section, not the stated P2.
    let err = engine::run_with(
        LINUXCNC,
        &m_yes,
        &probe,
        &json!({ "retractMode": "g28", "programEnd": "M2" }),
    )
    .expect_err("P2, P1 then P2 with the M2 end must refuse");
    let why = err.to_string();
    assert!(why.contains("does not end on its first pallet"), "{why}");
    assert!(
        why.contains("its first pallet is P1"),
        "the refusal must compare against the first section's pallet: {why}"
    );
}