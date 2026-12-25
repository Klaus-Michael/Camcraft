//! Issue #4151: LinuxCNC post header clears G92 offsets and states G97.
//! Issue #4152: LinuxCNC active comment guard and probe tolerance preview check.
//!
//! Provenance: public LinuxCNC G-code reference (linuxcnc.org/docs)
//! for G92.1 (reset G92 offsets), G97 (constant spindle RPM mode),
//! active comment keywords and predefined named parameters (#<_task>);
//! no vendor materials consulted. Original clean-room tests.
//!
//! Gate map: covers assets/posts/linuxcnc.cps, camcraft_post::post::engine.

use crate::recorded;

use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::{dump, engine, Dump};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(super) const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const MACHINE_JSON: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn simple_stream() -> String {
    cnc::serialize(&[
        Record::Param {
            name: "OperationName".into(),
            value: json!("Face1"),
        },
        Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        Record::Param {
            name: "ClearancePlane".into(),
            value: json!(25.0),
        },
        Record::Param {
            name: "RetractPlane".into(),
            value: json!(10.0),
        },
        Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(3000.0),
        },
        Record::Tool {
            number: 1,
            name: "10mm Endmill".into(),
        },
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Rapid,
            x: 0.0,
            y: 0.0,
            z: 10.0,
            feed: None,
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Feed,
            x: 10.0,
            y: 0.0,
            z: -1.0,
            feed: Some(500.0),
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: None,
        }),
        Record::Section { begin: false },
    ])
}

fn post_stream(stream: &str) -> String {
    let out = engine::run_with(LINUXCNC, &Value::Null, stream, &json!({ "retractMode": "g28" }))
        .expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

#[test]
fn header_clears_g92_and_states_g97_by_default() {
    let cps = read("assets/posts/linuxcnc.cps");
    let mch = json!({ "name": "LinuxCNC Mill", "safeRetractZ": 50.0 });
    let stream = simple_stream();

    let out = engine::run(&cps, &mch, &stream).expect("post run");
    let nc = &out.program;

    // Must emit G92.1 and G97 in the header modal safety block
    let header_line = nc
        .lines()
        .find(|l| l.contains("G21") && l.contains("G17"))
        .expect("modal header block");

    assert!(
        header_line.contains("G92.1"),
        "header must clear G92 offsets: {header_line}"
    );
    assert!(
        header_line.contains("G97"),
        "header must state G97 constant RPM mode: {header_line}"
    );

    // G92.1 and G97 must appear before the first spindle start S3000 M3
    let s_pos = nc.find("S3000 M3").expect("spindle start block");
    let g92_pos = nc.find("G92.1").expect("G92.1 in nc");
    let g97_pos = nc.find("G97").expect("G97 in nc");

    assert!(g92_pos < s_pos, "G92.1 must precede spindle start");
    assert!(g97_pos < s_pos, "G97 must precede spindle start");
}

#[test]
fn header_omits_g92_1_when_clearg92_option_is_false() {
    let cps = read("assets/posts/linuxcnc.cps");
    let mch = json!({ "name": "LinuxCNC Mill", "safeRetractZ": 50.0 });
    let stream = simple_stream();
    let options = json!({ "clearG92": false });

    let out = engine::run_with(&cps, &mch, &stream, &options).expect("post run");
    let nc = &out.program;

    let header_line = nc
        .lines()
        .find(|l| l.contains("G21") && l.contains("G17"))
        .expect("modal header block");

    assert!(
        !header_line.contains("G92.1"),
        "G92.1 must be omitted when clearG92 is false: {header_line}"
    );
    assert!(
        header_line.contains("G97"),
        "G97 must still be emitted: {header_line}"
    );
}

#[test]
fn header_includes_g92_1_when_clearg92_option_is_true() {
    let cps = read("assets/posts/linuxcnc.cps");
    let mch = json!({ "name": "LinuxCNC Mill", "safeRetractZ": 50.0 });
    let stream = simple_stream();
    let options = json!({ "clearG92": true });

    let out = engine::run_with(&cps, &mch, &stream, &options).expect("post run");
    let nc = &out.program;

    let header_line = nc
        .lines()
        .find(|l| l.contains("G21") && l.contains("G17"))
        .expect("modal header block");

    assert!(
        header_line.contains("G92.1"),
        "G92.1 must be emitted when clearG92 is true: {header_line}"
    );
    assert!(
        header_line.contains("G97"),
        "G97 must be emitted: {header_line}"
    );
}

#[test]
fn probe_measure_check_guarded_by_task_parameter() {
    let prog = post_stream(&recorded::input("probe_t99_corner_g54.cnc"));
    assert!(
        prog.contains("o901 if [[#<_task> EQ 1] AND [ABS[#190] GT 0.5]]\n(MSG, PROBE X OUT OF TOLERANCE)\nM2\no901 endif"),
        "expected X measure check guarded by task in:\n{prog}"
    );
    assert!(
        prog.contains("o902 if [[#<_task> EQ 1] AND [ABS[#191] GT 0.5]]\n(MSG, PROBE Y OUT OF TOLERANCE)\nM2\no902 endif"),
        "expected Y measure check guarded by task in:\n{prog}"
    );
}

#[test]
fn active_comment_guard_catches_spaced_keywords_and_pyreload() {
    let p = |x, y, z| Point3 { x, y, z };
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(5.0, 5.0, 10.0), None),
        Move::new(MoveKind::Plunge, p(5.0, 5.0, 10.0), p(5.0, 5.0, -1.0), Some(200.0)),
        Move::new(MoveKind::Feed, p(5.0, 5.0, -1.0), p(25.0, 5.0, -1.0), Some(800.0)),
        Move::new(MoveKind::Rapid, p(25.0, 5.0, -1.0), p(25.0, 5.0, 10.0), None),
    ]);

    for (name, expected_note) in [
        ("M S G", "(- M S G)"),
        ("m s g", "(- m s g)"),
        ("M  S  G, Mill", "(- M S G, Mill)"),
        ("MSG, Mill", "(- MSG, Mill)"),
        ("PYRELOAD", "(- PYRELOAD)"),
        ("P Y R E L O A D", "(- P Y R E L O A D)"),
        ("p y r e l o a d", "(- p y r e l o a d)"),
        ("D E B U G, test", "(- D E B U G, test)"),
        ("PROBEOPEN log.txt", "(- PROBEOPEN log.txt)"),
        ("P R O B E O P E N log.txt", "(- P R O B E O P E N log.txt)"),
        ("Message", "(Message)"),
        // #8170 r2: PY is a prefix (no word end), as in #8096's
        // start/end-line rule; `Python` was plain under #4152.
        ("Python", "(- Python)"),
    ] {
        let mut m: Value = serde_json::from_str(MACHINE_JSON).expect("machine json");
        m["name"] = json!(name);

        let d = Dump {
            setup_name: "Setup1",
            op_name: "Contour",
            op_kind: "2D Contour",
            tool_number: 1,
            tool_name: "EM",
            tool_kind: "flat",
            tool_diameter: 6.0,
            rpm: 5000.0,
            clearance_z: 10.0,
            retract_z: 5.0,
            ..Default::default()
        };
        let stream = cnc::serialize(&dump(&path, &d));
        let out = engine::run_with(LINUXCNC, &m, &stream, &json!({ "retractMode": "g28" })).expect("post");
        assert!(
            out.program.lines().any(|l| l == expected_note),
            "expected line {expected_note:?} in program for name {name:?}:\n{}",
            out.program
        );
    }
}

/// `None` is a section that names no pallet. A token is the PARAM value as text (`"P1"` or `0`).
pub(super) fn pallet_sections(pallets: &[Option<&str>]) -> String {
    let base = simple_stream();
    pallets
        .iter()
        .map(|p| match p {
            Some(token) => base.replacen("\nSECTION\n", &format!("\nPARAM Pallet {token}\nSECTION\n"), 1),
            None => base.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn with_changer(yes: bool) -> Value {
    let mut m: Value = serde_json::from_str(MACHINE_JSON).expect("machine json");
    if yes {
        m["general"] = json!({ "pallet_changer": true });
    }
    m
}

pub(super) fn m60_lines(program: &str) -> usize {
    program.lines().filter(|l| l.trim() == "M60").count()
}

#[test]
fn pallet_change_emits_m60_after_retract_and_refuses_without_changer_or_retract() {
    let two_pallets = pallet_sections(&[Some("\"P1\""), Some("\"P2\"")]);

    // 1. general.pallet_changer true and retractMode g28 -> M60 after M5 and the retract.
    let m_yes = with_changer(true);
    let out = engine::run_with(LINUXCNC, &m_yes, &two_pallets, &json!({ "retractMode": "g28" }))
        .expect("pallet change posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let m5 = out.program.find("M5").expect("M5");
    let g28 = out.program[m5..].find("G28").expect("retract after M5");
    assert!(!out.program[m5..m5 + g28].contains("M60"), "M60 before the retract:\n{}", out.program);
    let m60 = out.program[m5 + g28..].find("M60").expect("M60 after retract");
    assert!(m60 > 0, "M60 must follow retract:\n{}", out.program);
    assert_eq!(m60_lines(&out.program), 1, "{}", out.program);

    // 2. With retractMode: none -> refuses by name.
    let err_none = engine::run_with(LINUXCNC, &m_yes, &two_pallets, &json!({ "retractMode": "none" }))
        .expect_err("none retract must refuse pallet change");
    assert!(err_none.to_string().contains("Retract is set to None"), "{err_none}");

    // 3. Without pallet_changer -> refuses by name.
    let m_no = with_changer(false);
    let err_no = engine::run_with(LINUXCNC, &m_no, &two_pallets, &json!({ "retractMode": "g28" }))
        .expect_err("missing pallet_changer must refuse");
    assert!(err_no.to_string().contains("has no pallet changer"), "{err_no}");

    // 4. g53 with a stated safe retract writes M60 after G53, not at cut depth.
    let g53 = engine::run_with(LINUXCNC, &m_yes, &two_pallets, &json!({ "retractMode": "g53" }))
        .expect("g53 pallet change posts");
    let m5g = g53.program.find("M5").expect("M5");
    let z = g53.program[m5g..].find("G53").expect("G53 after M5");
    assert!(!g53.program[m5g..m5g + z].contains("M60"), "{}", g53.program);
    assert!(g53.program[m5g + z..].contains("M60"), "{}", g53.program);

    // 5. g53 with no safe retract refuses and writes no M60.
    let bare = json!({ "name": "No retract", "general": { "pallet_changer": true } });
    let err_z = engine::run_with(LINUXCNC, &bare, &two_pallets, &json!({ "retractMode": "g53" }))
        .expect_err("unstated safe Z must refuse");
    let err_z = err_z.to_string();
    assert!(err_z.contains("no safe Z retract is stated"), "{err_z}");
    assert!(!err_z.contains("M60"), "{err_z}");

    // 6. A third pallet name is refused. P1 then P2 then P1 (the shuttle back) is one M60 each way.
    let third = pallet_sections(&[Some("\"P1\""), Some("\"P2\""), Some("\"P3\"")]);
    let err_third = engine::run_with(LINUXCNC, &m_yes, &third, &json!({ "retractMode": "g28" }))
        .expect_err("a third pallet must refuse");
    let err_third = err_third.to_string();
    assert!(err_third.contains("P3"), "{err_third}");
    assert!(err_third.contains("two-pallet shuttle"), "{err_third}");

    let back = pallet_sections(&[Some("\"P1\""), Some("\"P2\""), Some("\"P1\"")]);
    // #8617: the default M30 end shuttles back to P2, so this program is
    // refused there (pallet_program_refuses_an_m30_end_off_its_first_pallet).
    // Under M2 it ends on P1 and posts, with the two M60s of the shuttle trip.
    let back_out = engine::run_with(LINUXCNC, &m_yes, &back, &json!({ "retractMode": "g28", "programEnd": "M2" }))
        .expect("shuttle return posts under M2");
    assert_eq!(m60_lines(&back_out.program), 2, "{}", back_out.program);

    // 7. A program that names a pallet on only some sections is refused, either order.
    let dropped = pallet_sections(&[Some("\"P1\""), None]);
    let err_drop = engine::run_with(LINUXCNC, &m_yes, &dropped, &json!({ "retractMode": "g28" }))
        .expect_err("a missing pallet must refuse");
    assert!(err_drop.to_string().contains("only some sections name a pallet"), "{err_drop}");

    let late = pallet_sections(&[None, Some("\"P2\"")]);
    let err_late = engine::run_with(LINUXCNC, &m_yes, &late, &json!({ "retractMode": "g28" }))
        .expect_err("a late pallet must refuse");
    assert!(err_late.to_string().contains("only some sections name a pallet"), "{err_late}");

    // 8. Numeric 0 counts. The same name twice writes no M60. No pallet at all is unchanged.
    let zero = pallet_sections(&[Some("0"), Some("1")]);
    let zero_out = engine::run_with(LINUXCNC, &m_yes, &zero, &json!({ "retractMode": "g28" }))
        .expect("pallet 0 posts");
    assert!(zero_out.warnings.is_empty(), "{:?}", zero_out.warnings);
    assert_eq!(m60_lines(&zero_out.program), 1, "{}", zero_out.program);

    let same = pallet_sections(&[Some("\"P1\""), Some("\"P1\"")]);
    // #8617: under the default M30 end the shuttle moves the pallet away from
    // P1, so this program is refused there; under M2 it ends on P1 and posts.
    let same_out = engine::run_with(LINUXCNC, &m_yes, &same, &json!({ "retractMode": "g28", "programEnd": "M2" }))
        .expect("same pallet posts under M2");
    assert_eq!(m60_lines(&same_out.program), 0, "{}", same_out.program);

    let none = pallet_sections(&[None, None]);
    let none_out = engine::run_with(LINUXCNC, &m_yes, &none, &json!({ "retractMode": "g28" }))
        .expect("no pallet posts");
    assert!(none_out.warnings.is_empty(), "{:?}", none_out.warnings);
    assert_eq!(m60_lines(&none_out.program), 0, "{}", none_out.program);
}

#[test]
fn pallet_changer_is_one_boolean_key_through_parse_and_mirror() {
    let yes = camcraft_post::machine::parse_mch(r#"{"general":{"pallet_changer":true}}"#)
        .expect("true parses");
    assert!(yes.pallet_changer);
    let mirrored = camcraft_post::post::machine::mirror(&yes);
    assert_eq!(mirrored.pointer("/general/pallet_changer"), Some(&json!(true)));
    assert!(mirrored.get("pallet_changer").is_none(), "{mirrored}");

    let two = pallet_sections(&[Some("\"P1\""), Some("\"P2\"")]);
    let posted = engine::run_with(LINUXCNC, &mirrored, &two, &json!({ "retractMode": "g28" }))
        .expect("mirrored changer posts");
    assert_eq!(m60_lines(&posted.program), 1, "{}", posted.program);

    let no = camcraft_post::machine::parse_mch(r#"{"general":{"pallet_changer":false}}"#)
        .expect("false parses");
    assert!(!no.pallet_changer);
    let mirrored_no = camcraft_post::post::machine::mirror(&no);
    assert!(mirrored_no.pointer("/general/pallet_changer").is_none(), "{mirrored_no}");

    let bad = camcraft_post::machine::parse_mch(r#"{"general":{"pallet_changer":"yes"}}"#)
        .expect_err("a word is not a boolean");
    assert!(bad.contains("general.pallet_changer"), "{bad}");
    assert!(bad.contains("yes"), "{bad}");

    let top = camcraft_post::machine::parse_mch(r#"{"pallet_changer":true}"#).expect_err("top-level key");
    assert!(top.contains("general.pallet_changer"), "{top}");

    let both = camcraft_post::machine::parse_mch(
        r#"{"pallet_changer":true,"general":{"pallet_changer":false}}"#,
    )
    .expect_err("two keys");
    assert!(both.contains("general.pallet_changer"), "{both}");

    let props = camcraft_post::post::machine::script_props(&json!({"general":{"pallet_changer":true}}));
    assert_eq!(props["palletChanger"], json!(true), "{props}");
    let refused = camcraft_post::post::machine::script_props(&json!({"general":{"pallet_changer":1}}));
    let why = refused["error"].as_str().unwrap_or("");
    assert!(why.contains("true or false"), "{refused}");
}
