//! #7217: PathPilot `recordVideo` / `photoAtEnd` (`M301` / `M303` / `M302`) and
//! generic `programStartLines` / `programEndLines` with tracked-state guard.
//! Provenance: Tormach PathPilot M-code reference (`M301`/`M302`/`M303`),
//! RS-274 tracked machine-state words (#7216/#7217).
//! Gate map: covers assets/posts/tormach.cps, assets/posts/linuxcnc.cps,
//! assets/posts/fanuc.cps, assets/posts/haas.cps, assets/posts/mach3.cps,
//! assets/posts/mach4.cps, assets/posts/grblhal.cps,
//! camcraft_post::post::options, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::options::{declared_options, OptionKind};
use camcraft_post::post::{engine, machine};
use serde_json::json;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const MACH3: &str = include_str!("../../../../assets/posts/mach3.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const GRBLHAL: &str = include_str!("../../../../assets/posts/grblhal.cps");

const TORMACH_MCH: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");
const VMC_MCH: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");

const STREAM: &str = "PARAM SpindleSpeed 3000\nTOOL 1 ENDMILL\nPARAM ClearancePlane 25.0\nPARAM RetractPlane 10.0\nSECTION\nRapid 0 0 10000\nENDSECTION\n";

#[test]
fn tormach_record_video_emits_m301_after_header_and_m303_m302_before_m30() {
    let mch = parse_mch(TORMACH_MCH).expect("machine");
    let m = machine::mirror(&mch);

    let baseline = engine::run(TORMACH, &m, STREAM).expect("baseline").program;
    // Off (even with photoAtEnd on): byte-identical to baseline.
    let off = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": false, "photoAtEnd": true }))
        .expect("off")
        .program;
    assert_eq!(off, baseline, "recordVideo off must stay byte-identical");

    // On without photoAtEnd: M301 after header (before first T1 M6), M302 right before M30.
    let video = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": true }))
        .expect("video")
        .program;
    let lines: Vec<_> = video.lines().collect();
    let m301 = lines.iter().position(|l| *l == "M301").expect("M301");
    let m6 = lines.iter().position(|l| *l == "T1 M6").expect("T1 M6");
    let g64 = lines.iter().position(|l| l.starts_with("G64")).expect("header G64");
    assert!(g64 < m301 && m301 < m6, "M301 must follow header and precede T1 M6:\n{video}");
    let m30 = lines.iter().position(|l| *l == "M30").expect("M30");
    assert_eq!(lines[m30 - 1], "M302", "M302 must immediately precede M30:\n{video}");
    assert!(!lines.contains(&"M303"), "M303 not emitted when photoAtEnd is off:\n{video}");

    // On with photoAtEnd: M303 then M302 right before M30.
    let photo = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": true, "photoAtEnd": true }))
        .expect("photo")
        .program;
    let plines: Vec<_> = photo.lines().collect();
    let pm30 = plines.iter().position(|l| *l == "M30").expect("M30");
    assert_eq!(plines[pm30 - 2], "M303", "M303 before M302:\n{photo}");
    assert_eq!(plines[pm30 - 1], "M302", "M302 before M30:\n{photo}");
}

#[test]
fn start_and_end_lines_emit_verbatim_across_posts_and_refuse_motion_words() {
    let vmc = machine::mirror(&parse_mch(VMC_MCH).expect("vmc"));
    let tormach_m = machine::mirror(&parse_mch(TORMACH_MCH).expect("tormach"));

    for (name, cps, m, extra) in [
        ("tormach", TORMACH, &tormach_m, json!({})),
        ("linuxcnc", LINUXCNC, &vmc, json!({ "retractMode": "g28" })),
        ("fanuc", FANUC, &vmc, json!({})),
        ("haas", HAAS, &vmc, json!({})),
        ("mach3", MACH3, &vmc, json!({})),
        ("mach4", MACH4, &vmc, json!({})),
        ("grblhal", GRBLHAL, &vmc, json!({})),
    ] {
        let schema = declared_options(cps).expect("declared options");
        for key in ["programStartLines", "programEndLines"] {
            let opt = schema.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("{name}: missing {key}"));
            assert_eq!(opt.kind, OptionKind::String, "{name}.{key}");
        }

        let mut opts = extra.as_object().expect("obj").clone();
        opts.insert("programStartLines".into(), json!("M301\n(COMMENT WITH G0 X10 INSIDE)"));
        opts.insert("programEndLines".into(), json!("M303\nM302"));
        let out = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(opts))
            .unwrap_or_else(|e| panic!("{name} valid lines failed: {e}"));
        let prog = out.program;
        assert!(prog.contains("M301\n(COMMENT WITH G0 X10 INSIDE)\n"), "{name}:\n{prog}");
        assert!(prog.contains("M303\nM302\nM30\n"), "{name}:\n{prog}");

        // Words that change no tracked state pass, also with a line number
        // and without spaces (coolant, dwell, a comment that names G0).
        let mut ok = extra.as_object().expect("obj").clone();
        ok.insert("programStartLines".into(), json!("N20M8\nG4 P0.5\nM7 (G0 X10 IN A COMMENT)"));
        let out = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(ok))
            .unwrap_or_else(|e| panic!("{name} harmless lines failed: {e}"));
        assert!(out.program.contains("N20M8\nG4 P0.5\nM7 (G0 X10 IN A COMMENT)\n"), "{name}:\n{}", out.program);

        // The allow-list passes a builder's own M code with its argument,
        // G04 with its time, a trailing ';' with nothing after it.
        let mut ok2 = extra.as_object().expect("obj").clone();
        ok2.insert("programStartLines".into(), json!("M310 P2\nG04 P1\nM9;"));
        let out = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(ok2))
            .unwrap_or_else(|e| panic!("{name} allowed lines failed: {e}"));
        assert!(out.program.contains("M310 P2\nG04 P1\nM9;\n"), "{name}:\n{}", out.program);

        // Windows line ends split the text into lines and are not written; a
        // tab passes. A refused character is named by its code, and the
        // refusal text does not repeat it.
        let mut crlf = extra.as_object().expect("obj").clone();
        crlf.insert("programStartLines".into(), json!("M8\r\n(A\tB)\r\nM9\r\n"));
        let out = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(crlf))
            .unwrap_or_else(|e| panic!("{name} CRLF lines failed: {e}"));
        assert!(out.program.contains("M8\n(A\tB)\nM9\n"), "{name}:\n{}", out.program);
        let mut cr = extra.as_object().expect("obj").clone();
        cr.insert("programStartLines".into(), json!("M8 (x\rG0 X0)"));
        let err = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(cr))
            .expect_err(&format!("{name}: a raw CR must refuse"))
            .to_string();
        assert!(err.contains("character U+000D") && !err.contains('\r'), "{name}: {err:?}");

        // Each line that is not made of allowed words is refused, read as
        // words: a line number, a missing space, a trailing point or lower
        // case does not hide one (review 6410635503). The guard is an
        // allow-list, so the unlisted G words and the sub-program calls of
        // review 6414333564 are refused too, and text after ';' is tested.
        for bad in [
            "G0 X10", "G1 Z-1", "X12.5", "G54", "G90", "G20", "G17", "G43 H1", "T2", "M6", "S1000", "M3", "M5",
            "N10G1X5", "N10 G1", "G1.", "G01X5", "g1 x5", "G28", "G30", "G53 G0", "G10 L2 P1", "G41 D1", "G40", "G80",
            "G81 R1", "G92.1", "G68 R45", "M0", "M1", "M2", "M30", "M98 P1", "M99", "G#1", "M[3]",
            // review 6414333564: each of its probe lines, and the next words of the class
            "G51 I2000 J2000 K2000 P2000", "G16", "G65 P9001", "G66 P9001", "M97 P100", "M198 P100",
            "M8 ; G0 X0", "M8;G0", "G51.1 X0", "G101 X0", "G15", "G50.1", "G68.2", "G7.1", "G12.1", "M96 P1",
            "M19", "M60", "M47",
            // change request 6418765391: M61 sets the current tool without a
            // change; M72/M73 restore the modal G state (both tracked state)
            "M61 Q1", "N5M61Q1", "M72", "M73",
            // review comment 7858320292: M13/M14 start the spindle with the
            // coolant, M29 is the rigid tap mode
            "M13", "M14", "M29", "N5M13",
            // review comment 7858320292: a character that a control can read
            // as the end of a block hides no words in a comment; only
            // printable ASCII and a tab may pass
            "M8 (x\rG0 X0)", "M8 (x\u{2028}G0 X0)", "M8 (x\u{2029}G0 X0)", "M8 (x\u{85}G0 X0)", "M8 (x\nG0 X0)",
            "(x\u{b}G0 X0)", "(x\u{c}G0 X0)", "(x\0y)", "(x\u{1a})", "(x\u{7f})", "(x\u{a0}y)", "M8\rM9",
            // not a word of the allow-list: arguments alone, other letters,
            // variables, block delete, an open comment, a stray number
            "P5", "F100", "H1", "D1", "R5", "O1000", "#100=1", "/M8", "%", "M8 (OPEN", "M8 1", "M8.5", "G4.1",
        ] {
            let mut bad_start = extra.as_object().expect("obj").clone();
            bad_start.insert("programStartLines".into(), json!(bad));
            let err = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(bad_start))
                .expect_err(&format!("{name}: start '{bad}' must refuse"));
            assert!(err.to_string().contains("Program start lines refuses"), "{name}/{bad}: {err}");

            let mut bad_end = extra.as_object().expect("obj").clone();
            bad_end.insert("programEndLines".into(), json!(bad));
            let err = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(bad_end))
                .expect_err(&format!("{name}: end '{bad}' must refuse"));
            assert!(err.to_string().contains("Program end lines refuses"), "{name}/{bad}: {err}");
        }
    }

    let tschema = declared_options(TORMACH).expect("tormach schema");
    assert!(tschema.iter().any(|o| o.key == "recordVideo" && o.kind == OptionKind::Boolean));
    assert!(tschema.iter().any(|o| o.key == "photoAtEnd" && o.kind == OptionKind::Boolean));
}

/// #7992 (review comment 4986169715 of #7217, and the pre-review of #8096):
/// a comment that a control runs is refused, in each post, as a start and as
/// an end line. LinuxCNC runs the Python text of a `py,` hot comment (remap
/// manual, "Executing Python statements from the interpreter"); each comment
/// that starts with `PY` is refused, so `pyrun,` and `pyreload` are too.
/// `(abort, <message>)` stops the program (LinuxCNC remap manual, "Error
/// handling"; grblHAL wiki "Expressions and flow control", error 253).
/// `RPY` sets the orientation of later moves on LinuxCNC. `LOGOPEN`,
/// `LOGAPPEND` and `PROBEOPEN` open a file at a path typed in the line
/// (LinuxCNC G-code overview). The guard removes a comment before it reads
/// the words and then writes the line as it is, so it must test the comment
/// text itself. `MSG`, `DEBUG`, `PRINT`, `LOG,`, `LOGCLOSE` and `PROBECLOSE`
/// still pass.
#[test]
fn start_and_end_lines_refuse_a_comment_that_linuxcnc_runs() {
    let vmc = machine::mirror(&parse_mch(VMC_MCH).expect("vmc"));
    let tormach_m = machine::mirror(&parse_mch(TORMACH_MCH).expect("tormach"));

    for (name, cps, m) in [
        ("tormach", TORMACH, &tormach_m),
        ("linuxcnc", LINUXCNC, &vmc),
        ("fanuc", FANUC, &vmc),
        ("haas", HAAS, &vmc),
        ("mach3", MACH3, &vmc),
        ("mach4", MACH4, &vmc),
        ("grblhal", GRBLHAL, &vmc),
    ] {
        for bad in [
            "(py,x=1)",
            "M8 (py,x=1)",
            "(PY,x=1)",
            "(  py,x=1)",
            "(\tPy ,x=1)",
            "N10 M8 (p y,x=1)",
            "M8 (A) (py,import os)",
            "(abort,stop here)",
            "M8 (ABORT, STOP)",
            "( Abort ,x)",
            // pre-review of #8096: the other Python words, the orientation
            // comment and the comments that open a file
            "(pyrun,x=1)",
            "( PyRun ,x)",
            "(pyreload)",
            "(PYRELOAD now)",
            "(PYTHON)",
            "(RPY 0 90 0)",
            "M8 ( rpy 0 0 0)",
            "(LOGOPEN,log.txt)",
            "(logappend,log.txt)",
            "(PROBEOPEN p.txt)",
            "M8 ( ProbeOpen p.txt)",
            "(LOG OPEN x)",
        ] {
            for (key, label) in [("programStartLines", "Program start lines"), ("programEndLines", "Program end lines")] {
                let err = engine::run_with(cps, m, STREAM, &json!({ key: bad }))
                    .expect_err(&format!("{name}: {key} '{bad}' must refuse"))
                    .to_string();
                assert!(err.contains(&format!("{label} refuses")), "{name}/{key}/{bad}: {err}");
                assert!(err.contains("comment that the control runs"), "{name}/{key}/{bad}: {err}");
            }
        }

        // Passive comments, and a comment that only names the words, pass.
        let ok = "(MSG, LOAD THE PART)\nM8 (DEBUG, START)\n(PRINT, A)\n(LOG,x)\n(LOGCLOSE)\n(PROBECLOSE)\n(COPY, PY, ABORT, RPY)\n(ABORTED)";
        for key in ["programStartLines", "programEndLines"] {
            let out = engine::run_with(cps, m, STREAM, &json!({ key: ok }))
                .unwrap_or_else(|e| panic!("{name}: {key} passive comments failed: {e}"));
            assert!(out.program.contains(&format!("{ok}\n")), "{name}/{key}:\n{}", out.program);
        }
    }
}
