//! #3580: dynamic discovery of `assets/posts/*.cps` for `uprightReturn = true`
//! and probe motion records (`Guard`, `Touch`, `Retreat`) opening an upright
//! section after a tilted section.
//!
//! Provenance: RS-274 modal rotary words; our own intermediate probe records
//! (`post::probe_rec`) and shipped post scripts in `assets/posts/*.cps`.

use super::{ac_trunnion_support, assert_returns, dump_of, p, read, run_undeclared, tilted_path, tilthead, upright_path};
use camcraft_post::cl::{CycleKind, Move, MoveKind, ProbeTouch, Toolpath};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::probe_rec::{GuardRec, ProbeResult, RetreatRec, TouchRec};
use camcraft_post::post::{self, cnc, engine, Dump};
use serde_json::{json, Value};
use std::path::Path;

fn parse_machine(rel: &str) -> Value {
    post::machine::mirror(&parse_mch(&read(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")))
}

fn tilted_a_path() -> Toolpath {
    let (s, c) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
    let lean = [0.0, -s, c];
    Toolpath::new(upright_path().moves.iter().map(|m| m.with_axis(lean)).collect())
}

fn accepts_tilted(cps: &str, mch: &Value, stream: &str, opts: &Value) -> bool {
    engine::run_with(cps, mch, stream, opts).is_ok_and(|out| out.warnings.is_empty() && !out.program.is_empty())
}

pub(super) fn assert_each_shipped_rotary_post_declares_upright_after_tilt() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension().and_then(|e| e.to_str()) == Some("cps"))
                .then(|| path.file_name().and_then(|n| n.to_str()).map(str::to_string))
                .flatten()
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "assets/posts/*.cps must not be empty");

    let b_stream = cnc::serialize(&dump_of(&tilted_path(), "LeanB", 1));
    let a_stream = cnc::serialize(&dump_of(&tilted_a_path(), "LeanA", 1));
    let brake = json!({ "rotaryBrake": true });
    let empty = json!({});

    let cases: Vec<(&str, Value, &str, &Value)> = vec![
        ("tilthead + brake", tilthead(), &b_stream, &brake),
        ("tilthead", tilthead(), &b_stream, &empty),
        ("ac-trunnion", ac_trunnion_support::review_trunnion(), &a_stream, &empty),
        ("tormach-4axis", parse_machine("assets/machines/tormach-770mx-microarc4.mch"), &a_stream, &empty),
        ("haas-4axis", parse_machine("assets/machines/haas-vf2-hrt210.mch"), &a_stream, &empty),
        ("grblhal-4axis", parse_machine("assets/machines/grblhal-4axis.mch"), &a_stream, &empty),
        ("grbl-4axis", parse_machine("assets/machines/grbl-4axis.mch"), &a_stream, &empty),
        ("fluidnc-4axis", parse_machine("assets/machines/fluidnc-4axis.mch"), &a_stream, &empty),
        ("doosan-4axis", parse_machine("assets/machines/doosan-dnm.mch"), &a_stream, &brake),
    ];

    let mut rotary_count = 0usize;
    for file in &files {
        let cps = read(&format!("assets/posts/{file}"));
        let declares = cps.lines().any(|l| l.trim_start().starts_with("uprightReturn = true;"));
        let accepted = cases.iter().any(|(_, m, s, o)| accepts_tilted(&cps, m, s, o));
        if accepted {
            rotary_count += 1;
            assert!(declares, "{file}: accepts a tilted record, so it must declare uprightReturn = true");
        }
        if declares {
            assert!(accepted, "{file}: declares uprightReturn = true, so at least one rotary fixture must post cleanly");
        }
    }
    assert!(rotary_count >= 8, "expected at least 8 shipped rotary posts, found {rotary_count}");
}

#[test]
fn grblhal_states_upright_after_an_indexed_section() {
    let m = parse_machine("assets/machines/grblhal-4axis.mch");
    let mut r = dump_of(&tilted_a_path(), "Lean1", 1);
    let mut flat = dump_of(&upright_path(), "Flat2", 1);
    post::set_section_mode(&mut flat, post::SectionMode::ThreeAxis);
    r.extend(flat);
    let out = engine::run(&read("assets/posts/grblhal.cps"), &m, &cnc::serialize(&r)).expect("grblhal posts");
    assert_returns("grblhal", &out, 'A', "tool 1");
}

/// #6743: the LinuxCNC post on its 4-axis machine file returns A to 0 at
/// the safe Z before an upright section's first X/Y traverse.
#[test]
fn linuxcnc_states_upright_after_an_indexed_section() {
    let m = parse_machine("assets/machines/linuxcnc-4axis.mch");
    let mut r = dump_of(&tilted_a_path(), "Lean1", 1);
    let mut flat = dump_of(&upright_path(), "Flat2", 1);
    post::set_section_mode(&mut flat, post::SectionMode::ThreeAxis);
    r.extend(flat);
    let out = engine::run(&read("assets/posts/linuxcnc.cps"), &m, &cnc::serialize(&r)).expect("linuxcnc posts");
    assert_returns("linuxcnc", &out, 'A', "tool 1");
}

/// #8076: the Grbl 1.1 and the FluidNC post, each on its 4-axis machine file, return A to 0 at
/// the safe Z before an upright section's first X/Y traverse.
#[test]
fn grbl_states_upright_after_an_indexed_section() {
    states_upright("grbl");
}

#[test]
fn fluidnc_states_upright_after_an_indexed_section() {
    states_upright("fluidnc");
}

fn states_upright(stem: &str) {
    let m = parse_machine(&format!("assets/machines/{stem}-4axis.mch"));
    let mut r = dump_of(&tilted_a_path(), "Lean1", 1);
    let mut flat = dump_of(&upright_path(), "Flat2", 1);
    post::set_section_mode(&mut flat, post::SectionMode::ThreeAxis);
    r.extend(flat);
    let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &m, &cnc::serialize(&r)).expect("it posts");
    assert_returns(stem, &out, 'A', "tool 1");
}

/// The upright section of `dump_of(&upright_path(), ..)` with its moves
/// replaced by a drill cycle (it states no rotary angle) and then `rest`.
/// `at` is the stream-global move index the cycle anchors at (the
/// engine seats each cycle in the section that owns that index).
fn cycle_section(op: &str, at: usize, rest: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let cycle = cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 10.0,
        y: 10.0,
        r_z: 2.0,
        bottom_z: -5.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: at,
        feed: Some(100.0),
    });
    let mut out = Vec::new();
    let mut placed = false;
    for r in dump_of(&upright_path(), op, 1) {
        if matches!(r, cnc::Record::Move(_)) {
            if !placed {
                out.push(cycle.clone());
                out.extend(rest.iter().cloned());
                placed = true;
            }
            continue;
        }
        out.push(r);
    }
    assert!(placed, "the upright section has moves to replace");
    out
}

/// #3501 review: a canned cycle is motion. A cycle-only section after a
/// tilt, and a cycle before a later move that states zero angles, both
/// open at the old lean.
#[test]
fn a_cycle_that_opens_an_upright_section_after_a_tilt_is_refused_by_name() {
    let zero = cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Rapid,
        x: 10.0,
        y: 10.0,
        z: 20.0,
        feed: None,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: Some([0.0; 3]),
    });
    for (case, rest) in [("cycle only", vec![]), ("cycle, then a stated zero", vec![zero])] {
        let lean = dump_of(&tilted_path(), "Lean1", 1);
        let at = lean.iter().filter(|r| matches!(r, cnc::Record::Move(_))).count();
        let r = [lean, cycle_section("FlatDrill", at, rest)].concat();
        let out = run_undeclared("fanuc", &r);
        assert!(
            out.warnings.iter().any(|w| w.contains("uprightReturn") && w.contains("\"FlatDrill\"") && w.contains("\"Lean1\"")),
            "{case}: the engine refuses the cycle section by name: {:?}",
            out.warnings
        );
    }
}

fn probe_section(op: &str, recs: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut out = vec![
        cnc::Record::Param { name: "OperationName".into(), value: json!(op) },
        cnc::Record::Param { name: "ToolKind".into(), value: json!("touch probe") },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(0.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!(1.0) },
        cnc::Record::Tool { number: 7, name: "PROBE-4".into() },
        cnc::Record::Section { begin: true },
    ];
    out.extend(recs);
    out.push(cnc::Record::Section { begin: false });
    out
}

/// A probe Toolpath whose first move is a positioning feed (dumped as
/// `GUARD` with no preceding `Move`) after a tilted section must be
/// refused on an undeclared post.
#[test]
fn a_probe_toolpath_opening_with_guard_after_a_tilt_is_refused_by_name() {
    let mut path = Toolpath::new(vec![
        Move::new(MoveKind::Feed, p(0.0, 0.0, 20.0), p(0.0, 0.0, 10.0), Some(300.0)),
        Move::new(MoveKind::Feed, p(0.0, 0.0, 10.0), p(0.0, 0.0, 0.0), Some(300.0)),
        Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(0.0, 0.0, 5.0), Some(300.0)),
    ]);
    path.probes.push(ProbeTouch { index: 1, measure: Some(0), target: p(0.0, 0.0, -2.0) });

    let d = Dump {
        op_name: "ProbeOpen",
        tool_number: 7,
        tool_name: "PROBE-4",
        tool_diameter: 4.0,
        tool_kind: "touch probe",
        rpm: 0.0,
        clearance_z: 20.0,
        retract_z: 20.0,
        wcs: 1,
        probe_result: Some(ProbeResult { set_wcs: Some(0), tol_mm: 0.5 }),
        ..Default::default()
    };
    let probe_recs = post::dump(&path, &d);
    assert!(matches!(
        probe_recs.iter().find(|r| matches!(r, cnc::Record::Move(_) | cnc::Record::Guard(_) | cnc::Record::Touch(_) | cnc::Record::Retreat(_))),
        Some(cnc::Record::Guard(_))
    ));

    let r = [dump_of(&tilted_path(), "Lean1", 1), probe_recs].concat();
    let out = run_undeclared("fanuc", &r);
    assert!(
        out.warnings.iter().any(|w| w.contains("uprightReturn") && w.contains("\"ProbeOpen\"") && w.contains("\"Lean1\"")),
        "the engine refuses the Guard-opening probe section by name: {:?}",
        out.warnings
    );
}

#[test]
fn probe_records_opening_an_upright_section_after_a_tilt_are_refused_by_name() {
    let zero = cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Rapid,
        x: 0.0,
        y: 0.0,
        z: 20.0,
        feed: None,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: Some([0.0; 3]),
    });
    let guard = cnc::Record::Guard(GuardRec { to: [0.0, 0.0, 10.0], feed: 300.0 });
    let touch = cnc::Record::Touch(TouchRec { target: [0.0, 0.0, -2.0], expect: [0.0, 0.0, 0.0], feed: 300.0, measure: Some(0) });
    let retreat = cnc::Record::Retreat(RetreatRec { delta: [0.0, 0.0, 5.0], expect: [0.0, 0.0, 5.0], feed: 300.0 });

    for (label, rec) in [("guard", guard), ("touch", touch), ("retreat", retreat)] {
        for (sub, tail) in [("only", vec![rec.clone()]), ("then zero", vec![rec, zero.clone()])] {
            let r = [dump_of(&tilted_path(), "Lean1", 1), probe_section("FlatProbe", tail)].concat();
            let out = run_undeclared("fanuc", &r);
            assert!(
                out.warnings.iter().any(|w| w.contains("uprightReturn") && w.contains("\"FlatProbe\"") && w.contains("\"Lean1\"")),
                "{label} ({sub}): refused by name: {:?}",
                out.warnings
            );
        }
    }
}
