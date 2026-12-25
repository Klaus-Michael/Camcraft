//! #7135 acceptance: the four Fanuc-family posts (fanuc, haas,
//! doosan-dnm, mazak) keep each measure-only probe result and end the
//! program with the #7108 summary - one comment line per result, in the
//! #7108 line format, before the end word `M30`:
//! - the default program keeps no result values: it writes no variable
//!   in #500-#999, and each summary line states its nominal and its
//!   limit with no verdict (#8272 BLOCKER 1 and 2);
//! - with the probeKeepVars option ("first,count") each result holds its
//!   measured trip and its deviation in the next pair, the header names
//!   the range, and the summary names the pairs and warns that a kept
//!   value can be old after a restart; a result past the count is
//!   dropped, and the summary says how many;
//! - run in the macro-B controller model (`macro_b`), with the
//!   measure-only stops (`#3006` / `M00`) removed as an operator resuming
//!   them: in tolerance the program ends at `M30` with every result kept
//!   and every deviation near zero; an out-of-tolerance part alarms
//!   (`#3000=1`, Mazak `#3000=21`) naming the axis, with the results
//!   before it kept and the results after it not;
//! - the summary ends with the statement that no results are written to a
//!   file: this family has no documented external-output word form
//!   (#7135, the record in `fanuc.cps`).
//!
//! #8272 (the rework of this PR): the kept range is the user's own
//! option and a malformed or unsafe range is refused by name at the
//! first lines of the program; haas refuses a kept range that touches
//! its reserved variables (#500-#599, manual H-2000-6222) and a kept
//! pair that lands on its own result or trip variables; an operation
//! name cannot break out of a summary comment.
//!
//! Provenance: our own fixtures (`recorded/inputs/probe_t99_*`), the
//! #7108 reference tests (`probe_g10_l20/summary.rs`) and the macro-B
//! controller model; the line format from the LinuxCNC G-code reference
//! via #7108.
//!
//! Gate map (M4.4): covers assets/posts/fanuc.cps, assets/posts/haas.cps,
//! assets/posts/doosan-dnm.cps, assets/posts/mazak.cps.

use crate::macro_b::{self, Stop};
use crate::recorded;

use camcraft_post::post::engine;
use serde_json::{json, Value};

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const DOOSAN: &str = include_str!("../../../../assets/posts/doosan-dnm.cps");
const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");

/// The stylus ball radius the macro-B model carries (as
/// `probe_g10_l20`): the tip is the ball centre less this in Z.
const BALL_R: f64 = 2.0;

/// Three measure-only operations, four results: a face (Z), a bore (X and
/// Y centre) and the face again. The bore's shape also holds the face at
/// Z20 at (10, 5). As in `probe_g10_l20/summary.rs`.
fn three_probes() -> String {
    let body = |file: &str, name: &str| -> String {
        recorded::input(file)
            .lines()
            .skip(1)
            .map(|l| if l.starts_with("PARAM OperationName ") { format!("PARAM OperationName {name}") } else { l.to_owned() })
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "; HSMW-CNC v1\n{}\n{}\n{}\n",
        body("probe_t99_face_none.cnc", "Top face"),
        body("probe_t99_bore_none.cnc", "Bore #1"),
        body("probe_t99_face_none.cnc", "Top face again")
    )
}

fn post(cps: &str) -> String {
    post_with(cps, Value::Null)
}

fn post_with(cps: &str, opts: Value) -> String {
    let out = engine::run_with(cps, &Value::Null, &three_probes(), &opts).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

/// Reads the golden `crates/post/tests/golden/probe_summary/<name>.nc`, or
/// writes it with WRITE_GOLDEN set. As in `probe_g10_l20/summary.rs`.
fn golden(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/probe_summary").join(format!("{name}.nc"));
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("golden dir")).expect("create the golden dir");
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden {}: {e}; create it with WRITE_GOLDEN=1", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale; regenerate with WRITE_GOLDEN=1", path.display());
}

/// The four posts, by name.
fn family() -> [(&'static str, &'static str); 4] {
    [("fanuc", FANUC), ("haas", HAAS), ("doosan", DOOSAN), ("mazak", MAZAK)]
}

#[test]
fn the_family_programs_post_to_their_goldens() {
    for (name, cps) in family() {
        golden(name, &post(cps));
    }
}

/// The summary with the default options: the #7108 title and one line per
/// result, each stating its nominal and its limit and no verdict, and the
/// no-file statement - all before the end word. #8272 (BLOCKER 1 and 2):
/// the default program keeps no values, so no line names a variable and
/// no line claims the result passed.
#[test]
fn the_summary_names_every_result_before_the_end_word() {
    for (name, cps) in family() {
        let prog = post(cps);
        let lines: Vec<&str> = prog.lines().collect();
        let title = lines
            .iter()
            .position(|l| *l == "(SUMMARY OF 4 PROBE RESULTS - MM)")
            .unwrap_or_else(|| panic!("{name}: no summary title:\n{prog}"));
        let want = [("Top face", "Z"), ("Bore 1", "X"), ("Bore 1", "Y"), ("Top face again", "Z")];
        for (r, (op, axis)) in want.iter().enumerate() {
            let line = lines[title + 1 + r];
            // Mazak writes every comment in upper case (#4531: its ISO tape
            // code table has upper case letters only), so the operation name
            // is compared case-blind.
            assert!(
                line.to_uppercase().starts_with(&format!("(R{} {} {} NOM ", r + 1, op.to_uppercase(), axis)),
                "{name}: {line:?}"
            );
            assert!(line.ends_with(" LIMIT 0.5)"), "{name}: {line:?}");
            assert!(!line.contains(" PASS"), "{name}: the program claims a result passed: {line:?}");
            assert!(!line.contains(" MEAS ") && !line.contains("DEV #"), "{name}: the default summary names a variable: {line:?}");
        }
        assert!(lines.contains(&"(RESULTS ARE NOT WRITTEN TO A FILE ON THIS CONTROL)"), "{name}: the summary does not say where the results go");
        let m30 = lines.iter().position(|l| *l == "M30").expect("M30");
        assert!(title + 1 + want.len() < m30, "{name}: the summary ends before M30");
    }
}

/// #8272 BLOCKER 1 (the review's directive test): a program with the
/// default options writes no variable in #500-#999. The fixed base of
/// the first version kept its results there with no option and no
/// warning; the usual Renishaw package keeps its calibration in
/// #500-#503 (data sheet 7849, TE415).
#[test]
fn the_default_program_writes_no_variable_in_500_to_999() {
    for (name, cps) in family() {
        let prog = post(cps);
        for l in prog.lines() {
            let l = l.trim_start();
            let Some(rest) = l.strip_prefix('#') else { continue };
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = &rest[digits.len()..];
            if !after.starts_with('=') {
                continue; // a read of a macro variable, not an assignment
            }
            let n: u64 = digits.parse().unwrap_or(0);
            assert!(
                !(500..=999).contains(&n),
                "{name}: the default program writes #{n}:\n{l}"
            );
        }
    }
}

/// #8272 BLOCKER 1: with the probeKeepVars option the kept range is the
/// user's own. The header names it, each summary line names its pair,
/// the pairs are written before the summary, and the summary warns that
/// a kept value can be old after a restart.
#[test]
fn with_a_kept_range_the_program_names_its_own_variables() {
    for (name, cps) in family() {
        let prog = post_with(cps, json!({ "probeKeepVars": "600,8" }));
        let lines: Vec<&str> = prog.lines().collect();
        let title = lines
            .iter()
            .position(|l| *l == "(SUMMARY OF 4 PROBE RESULTS - MM)")
            .unwrap_or_else(|| panic!("{name}: no summary title:\n{prog}"));
        assert!(
            lines[..title].contains(&"(KEPT PROBE RESULTS IN #600-#615)"),
            "{name}: the header does not name the kept range"
        );
        for r in 0..4 {
            let m = 600 + 2 * r;
            let line = lines[title + 1 + r];
            assert!(line.contains(&format!(" MEAS #{m} DEV #{} ", m + 1)), "{name}: {line:?}");
            // The kept pair is written before the summary names it.
            assert!(lines[..title].iter().any(|l| l.starts_with(&format!("#{m}="))), "{name}: #{m} is not kept");
            assert!(lines[..title].iter().any(|l| l.starts_with(&format!("#{}=#", m + 1))), "{name}: #{} does not copy the deviation", m + 1);
        }
        assert!(
            lines.contains(&"(A KEPT VALUE CAN BE OLD AFTER A RESTART)"),
            "{name}: the summary does not warn that a kept value can be old"
        );
    }
}

/// #8272 SHOULD-FIX 2 (the count): a result past the user's count is
/// dropped, the dropped results are counted, and no variable past the
/// count is written.
#[test]
fn a_result_past_the_kept_count_is_dropped_and_counted() {
    for (name, cps) in family() {
        let prog = post_with(cps, json!({ "probeKeepVars": "600,2" }));
        let lines: Vec<&str> = prog.lines().collect();
        assert!(
            lines.contains(&"(SUMMARY OF 2 PROBE RESULTS - MM)"),
            "{name}: the summary does not count the kept results:\n{prog}"
        );
        assert!(
            lines.contains(&"(SUMMARY HOLDS 2 RESULTS - 2 WERE NOT KEPT)"),
            "{name}: the summary does not count the dropped results"
        );
        assert!(lines.iter().any(|l| l.starts_with("#600=")) && lines.iter().any(|l| l.starts_with("#602=")), "{name}: the first two results are kept");
        assert!(!lines.iter().any(|l| l.starts_with("#604=")), "{name}: #604 is written past the count");
        assert!(!lines.iter().any(|l| l.starts_with("#606=")), "{name}: #606 is written past the count");
    }
}

/// #8272 SHOULD-FIX 2 (the unit title): the summary titles the program
/// unit. Units is a host key; the post reads it as it reads its own
/// options.
#[test]
fn the_summary_titles_the_program_unit() {
    for (name, cps) in family() {
        let out = engine::run_with(cps, &Value::Null, &three_probes(), &json!({ "Units": "inch" })).expect("post");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let prog = out.program;
        assert!(
            prog.lines().any(|l| l == "(SUMMARY OF 4 PROBE RESULTS - IN)"),
            "{name}: the summary does not title the unit:\n{prog}"
        );
    }
}

/// #8272 BLOCKER 1 (the directive): a kept range that does not fit is
/// refused by name at the first lines of the program, on every post:
/// the parse runs in onOpen, before any cut (validate early).
#[test]
fn a_malformed_or_unsafe_kept_range_is_refused_by_name() {
    let bad = [
        ("600", "not 'first,count'"),
        ("600,x", "not 'first,count'"),
        ("600,2.5", "not 'first,count'"),
        ("100,4", "trips and the deviations"),
        ("990,8", "past #999"),
        ("600,0", "the count is 1 or more"),
    ];
    for (name, cps) in family() {
        for (opt, why) in bad {
            let e = engine::run_with(cps, &Value::Null, &three_probes(), &json!({ "probeKeepVars": opt }))
                .expect_err(&format!("{name}: probeKeepVars '{opt}' posted"));
            let e = e.to_string();
            assert!(e.contains("probeKeepVars") && e.contains(why), "{name} '{opt}': {e}");
        }
    }
}

/// #8272 BLOCKER 1 (the directive): on haas the kept range stays clear
/// of #500-#599: the manual (H-2000-6222) reserves #500-#519, lists
/// #540-#555 as purchased device variables and gives #556-#599 to probe
/// use. A range that touches it is refused by name; a clear range posts.
#[test]
fn haas_refuses_a_kept_range_over_its_reserved_variables() {
    let e = engine::run_with(HAAS, &Value::Null, &three_probes(), &json!({ "probeKeepVars": "500,4" }))
        .expect_err("500,4 posted on haas");
    assert!(e.to_string().contains("#500-#599"), "{e}");
    let e = engine::run_with(HAAS, &Value::Null, &three_probes(), &json!({ "probeKeepVars": "596,4" }))
        .expect_err("596,4 posted on haas");
    assert!(e.to_string().contains("#500-#599"), "{e}");
    let prog = post_with(HAAS, json!({ "probeKeepVars": "600,4" }));
    assert!(prog.contains("(KEPT PROBE RESULTS IN #600-#607)"), "{prog}");
}

/// The measure-only stops removed, as an operator resuming each check:
/// the model halts on one (`#3006` / `M00`), and the run must reach the
/// results after it. As `resumed()` in `probe_g10_l20/summary.rs`, which
/// strips the model's `M0`.
fn resumed(prog: &str, mazak: bool) -> String {
    prog.lines()
        .filter(|l| if mazak { *l != "M00" } else { !l.starts_with("#3006=1(CHECK") })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The part of the fixtures: a bore, centre (30, 30), radius 8 (the
/// recorded walls at 22 / 38), top Z20, and the face at Z20 elsewhere;
/// the part sits at its model position moved by `shift` (the work
/// offsets are zero, so the physical tip is the program point).
fn material(shift: [f64; 3]) -> impl Fn([f64; 3]) -> bool {
    move |p: [f64; 3]| {
        let c = [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2] + BALL_R];
        let rho = ((c[0] - 30.0).powi(2) + (c[1] - 30.0).powi(2)).sqrt();
        rho > 10.0 - BALL_R && c[2] - 20.0 < BALL_R
    }
}

fn run(prog: &str, shift: [f64; 3]) -> macro_b::Run {
    macro_b::run(prog, [false; 3], [[0.0; 3]; 6], &material(shift)).unwrap_or_else(|e| panic!("{e}\n{prog}"))
}

/// In tolerance: the run reaches `M30` with all four results kept in the
/// user's range - each measured trip its nominal (the face at Z20, the
/// bore centre at 30) and each deviation near zero.
#[test]
fn in_tolerance_the_program_ends_with_its_results_kept() {
    for (name, cps) in family() {
        let prog = resumed(&post_with(cps, json!({ "probeKeepVars": "600,8" })), name == "mazak");
        let run = run(&prog, [0.0; 3]);
        assert_eq!(run.stop, Stop::End, "{name}:\n{prog}");
        let want = [20.0, 30.0, 30.0, 20.0];
        for (r, &nom) in want.iter().enumerate() {
            let (m, d) = (600 + 2 * r, 601 + 2 * r);
            let meas = *run.vars.get(&(m as u32)).unwrap_or_else(|| panic!("{name}: #{m} is not kept: {:?}", run.vars));
            let dev = *run.vars.get(&(d as u32)).unwrap_or_else(|| panic!("{name}: #{d} is not kept: {:?}", run.vars));
            assert!((meas - nom).abs() < 0.01, "{name} R{}: measured {meas}, wants {nom}", r + 1);
            assert!(dev.abs() < 0.01, "{name} R{}: deviation {dev}", r + 1);
        }
    }
}

/// Out of tolerance: the part stands 1 mm off in X. The bore's X result
/// alarms (`#3000=1`, Mazak `#3000=21`) naming the axis; the face result
/// and the failing deviation were kept before the stop, and the results
/// after it are not kept.
#[test]
fn out_of_tolerance_the_alarm_names_the_axis_and_the_earlier_results_are_kept() {
    for (name, cps) in family() {
        let prog = resumed(&post_with(cps, json!({ "probeKeepVars": "600,8" })), name == "mazak");
        let run = run(&prog, [1.0, 0.0, 0.0]);
        let alarm = if name == "mazak" { 21 } else { 1 };
        assert_eq!(
            run.stop,
            Stop::Alarm(alarm, "PROBE X OUT OF TOLERANCE".into()),
            "{name}:\n{prog}"
        );
        assert!((run.vars[&600] - 20.0).abs() < 0.01, "{name}: the face is kept: {}", run.vars[&600]);
        assert!(run.vars[&601].abs() < 0.01, "{name}: the face deviation: {}", run.vars[&601]);
        assert!((run.vars[&603] - 1.0).abs() < 0.01, "{name}: the failing deviation is kept: {}", run.vars[&603]);
        assert!(!run.vars.contains_key(&606), "{name}: the results after the stop are not kept");
    }
}

/// #8272: an operation name with comment punctuation cannot break out of
/// a summary comment. `Check ) M98 P9999 (` closes the `(` of the line
/// early; without `clean()` the stray `M98 P9999` is G-code to the
/// controller (the macro-B model refuses it: "M98 is not modelled"). The
/// name is sanitized inside the comment; the run still ends at M30.
#[test]
fn an_operation_name_cannot_break_out_of_a_summary_comment() {
    let body = recorded::input("probe_t99_face_none.cnc")
        .lines()
        .skip(1)
        .map(|l| if l.starts_with("PARAM OperationName ") { "PARAM OperationName Check ) M98 P9999 (".to_owned() } else { l.to_owned() })
        .collect::<Vec<_>>()
        .join("\n");
    let stream = format!("; HSMW-CNC v1\n{body}\n");
    for (name, cps) in family() {
        let out = engine::run_with(cps, &Value::Null, &stream, &Value::Null).expect("post");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let prog = out.program;
        let title = prog.lines().position(|l| l.starts_with("(SUMMARY OF")).unwrap_or_else(|| panic!("{name}: no summary:\n{prog}"));
        let line = prog.lines().nth(title + 1).expect("a summary line");
        // The name is cleaned inside the comment: it carries no delimiter
        // of its own, and the line still opens and closes as one comment.
        assert!(line.starts_with("(R1 ") && line.ends_with(')'), "{name}: {line:?}");
        assert!(line.contains("Check M98 P9999") || line.to_uppercase().contains("CHECK M98 P9999"), "{name}: {line:?}");
        // And the controller model runs the program to the end: the stray
        // M98 is gone with the sanitized name.
        let run = run(&resumed(&prog, name == "mazak"), [0.0; 3]);
        assert_eq!(run.stop, Stop::End, "{name}:\n{prog}");
    }
}

/// #8272 BLOCKER 1: on haas a kept pair must not land on the operation's
/// own result or trip variables. With the kept range #600-#607, a
/// `probeResultVar = 600` writes the first deviation to #600 while the
/// first kept result holds its trip there: the kept write replaces the
/// deviation before the tolerance test reads it (a false alarm or a
/// missed one). The post refuses by name instead; the same variables
/// clear of the kept range still post.
#[test]
fn haas_refuses_a_kept_pair_over_its_result_or_trip_variables() {
    let body = recorded::input("probe_t99_face_none.cnc").lines().skip(1).collect::<Vec<_>>().join("\n");
    let stream = format!("; HSMW-CNC v1\n{body}\n");
    let e = engine::run_with(HAAS, &Value::Null, &stream, &json!({ "probeKeepVars": "600,4", "probeResultVar": 600 })).expect_err("the kept pair over the deviation");
    assert!(e.to_string().contains("over the result variables #600-#600"), "{e}");
    let e = engine::run_with(HAAS, &Value::Null, &stream, &json!({ "probeKeepVars": "600,4", "probeTouchVar": 600 })).expect_err("the kept pair over the trip");
    assert!(e.to_string().contains("over the trip variables #600-#602"), "{e}");
    // The same probe variables clear of the kept range still post: the
    // check refuses an overlap only.
    let out = engine::run_with(HAAS, &Value::Null, &stream, &json!({ "probeKeepVars": "600,4", "probeTouchVar": 500, "probeResultVar": 190 })).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}