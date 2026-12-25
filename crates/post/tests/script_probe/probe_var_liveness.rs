//! #8325 acceptance: every macro variable (`#100..#499` or `R50..R99`) read
//! by a probing result (`onProbeResult` / tolerance test / offset update / stop)
//! must be written by an earlier line of the same program after the touch that
//! measured it and before the result reads it. Doosan DNM `inspection-plus`
//! (`G65 P9811`) has no confirmed output variables in a cited manual for that
//! control, so any measured touch or `FOUND` result with `probingStyle` =
//! `"inspection-plus"` is refused by name and emits no result-variable read,
//! `#3000`/`#3006`, or `G10 L2`.
//!
//! Provenance: Fanuc custom macro B (`#100-#199` common variables, `#5061-#5063`
//! skip coordinates), LinuxCNC parameter conventions (`#5061-#5063`),
//! SINUMERIK 840D sl R parameters (`R50..`), and our own recorded streams.
//!
//! Gate map (M4.4): covers assets/posts (doosan-dnm.cps, fanuc.cps, haas.cps,
//! mazak.cps, mach4.cps, linuxcnc.cps, tormach.cps, sinumerik.cps),
//! post::probe_rec.

use crate::recorded;

use camcraft_post::post::engine;
use serde_json::{json, Value};
use std::collections::HashSet;

const DOOSAN: &str = include_str!("../../../../assets/posts/doosan-dnm.cps");
const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const SINUMERIK: &str = include_str!("../../../../assets/posts/sinumerik.cps");

const PROBE_INPUTS: [&str; 4] = [
    "probe_t7_face_g54.cnc",
    "probe_t7_edge_g55.cnc",
    "probe_t7_bore_g55.cnc",
    "probe_t7_bore_none.cnc",
];

fn extract_var_tokens(expr: &str, prefix: char, min_num: u32, max_num: u32) -> Vec<String> {
    let bytes = expr.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == prefix as u8 && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                if let Ok(n) = expr[start..end].parse::<u32>()
                    && (min_num..=max_num).contains(&n)
                {
                    out.push(format!("{prefix}{n}"));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn split_code_and_comment(line: &str, comment_delim: char) -> (&str, &str) {
    if let Some(idx) = line.find(comment_delim) {
        (&line[..idx], &line[idx..])
    } else {
        (line, "")
    }
}

/// Verify that every macro variable (`#100..#499` or `R50..R99`) read in a
/// program is written by an assignment after a touch line (`touch_marker`) and
/// before any read, and that the result block runs after the last touch.
fn assert_probe_vars_written_after_touch_and_before_read(
    label: &str,
    program: &str,
    prefix: char,
    min_num: u32,
    max_num: u32,
    touch_marker: &str,
    comment_delim: char,
) {
    let mut written: HashSet<String> = HashSet::new();
    let mut seen_touch = false;
    let mut last_touch_line = 0usize;
    let mut first_result_read_line: Option<usize> = None;
    let mut reads_checked = 0usize;

    for (idx, raw) in program.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.contains(touch_marker) {
            seen_touch = true;
            last_touch_line = line_no;
        }
        let (code, _comment) = split_code_and_comment(line, comment_delim);
        let code = code.trim();
        if code.is_empty() {
            continue;
        }

        // Assignment outside IF[...]THEN: `<var>=<rhs>`
        let stripped = code
            .strip_prefix('N')
            .map(|s| s.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start())
            .unwrap_or(code);

        if let Some((lhs, rhs)) = stripped.split_once('=') {
            let lhs = lhs.trim();
            if lhs.starts_with(prefix) && lhs[1..].chars().all(|c| c.is_ascii_digit()) {
                for tok in extract_var_tokens(rhs, prefix, min_num, max_num) {
                    reads_checked += 1;
                    assert!(
                        written.contains(&tok),
                        "{label}: line {line_no} reads unwritten {tok} in {line:?}\n{program}"
                    );
                    if first_result_read_line.is_none() {
                        first_result_read_line = Some(line_no);
                    }
                }
                if let Ok(n) = lhs[1..].parse::<u32>()
                    && (min_num..=max_num).contains(&n)
                {
                    assert!(
                        seen_touch,
                        "{label}: line {line_no} writes {lhs} before any touch {touch_marker:?}\n{program}"
                    );
                    written.insert(lhs.to_string());
                }
                continue;
            }
        }

        // Non-assignment or conditional / motion / G10 line: every variable token is a read.
        for tok in extract_var_tokens(code, prefix, min_num, max_num) {
            reads_checked += 1;
            assert!(
                written.contains(&tok),
                "{label}: line {line_no} reads unwritten {tok} in {line:?}\n{program}"
            );
            if first_result_read_line.is_none() {
                first_result_read_line = Some(line_no);
            }
        }
    }

    assert!(reads_checked > 0, "{label}: expected at least one result variable read\n{program}");
    let first_read = first_result_read_line.expect("checked > 0");
    assert!(
        first_read > last_touch_line,
        "{label}: result read at line {first_read} precedes last touch at line {last_touch_line}\n{program}"
    );
}

#[test]
fn every_macro_probing_post_writes_each_result_variable_after_touch_and_before_read() {
    let fanuc_posts = [
        ("doosan-dnm standard", DOOSAN, json!({ "probingStyle": "standard" }), "G31"),
        ("doosan-dnm g31", DOOSAN, json!({ "probingStyle": "g31" }), "G31"),
        ("fanuc", FANUC, Value::Null, "G31"),
        ("haas", HAAS, Value::Null, "G31"),
        ("mazak", MAZAK, Value::Null, "G31"),
        ("mach4", MACH4, Value::Null, "G31"),
        ("linuxcnc", LINUXCNC, json!({ "retractMode": "g28" }), "G38.2"),
        ("tormach", TORMACH, Value::Null, "G38.2"),
    ];

    for (name, cps, opts, touch_marker) in &fanuc_posts {
        for input in PROBE_INPUTS {
            let out = engine::run_with(cps, &Value::Null, &recorded::input(input), opts)
                .unwrap_or_else(|e| panic!("{name} {input}: {e}"));
            assert!(out.warnings.is_empty(), "{name} {input}: {:?}", out.warnings);
            assert_probe_vars_written_after_touch_and_before_read(
                &format!("{name} {input}"),
                &out.program,
                '#',
                100,
                499,
                touch_marker,
                '(',
            );
        }
    }

    for input in PROBE_INPUTS {
        let out = engine::run_with(SINUMERIK, &Value::Null, &recorded::input(input), &Value::Null)
            .unwrap_or_else(|e| panic!("sinumerik {input}: {e}"));
        assert!(out.warnings.is_empty(), "sinumerik {input}: {:?}", out.warnings);
        assert_probe_vars_written_after_touch_and_before_read(
            &format!("sinumerik {input}"),
            &out.program,
            'R',
            50,
            99,
            "MEAS=1",
            ';',
        );
    }
}

#[test]
fn doosan_inspection_plus_refuses_measured_probing_and_writes_no_unwritten_reads() {
    let opts = json!({ "probingStyle": "inspection-plus" });
    for input in PROBE_INPUTS {
        let out = engine::run_with(DOOSAN, &Value::Null, &recorded::input(input), &opts)
            .unwrap_or_else(|e| panic!("doosan inspection-plus {input}: {e}"));
        assert!(
            out.warnings.iter().any(|w| w.contains("inspection-plus") && w.contains("standard (G31)")),
            "{input}: expected named inspection-plus refusal, got {:?}",
            out.warnings
        );
        assert!(
            !out.program.contains("#190=") && !out.program.contains("G10 L2") && !out.program.contains("#3006"),
            "{input}: refused inspection-plus must write no result/offset/stop blocks:\n{}",
            out.program
        );
        for line in out.program.lines() {
            let (code, _) = split_code_and_comment(line, '(');
            assert!(
                extract_var_tokens(code, '#', 100, 499).is_empty(),
                "{input}: refused inspection-plus must not read/write #100..#499 in {line:?}\n{}",
                out.program
            );
        }
    }

    // Even a synthetic FOUND without a preceding measured touch is refused cleanly.
    let found_only = "; HSMW-CNC v1
PARAM OperationName ProbeOnlyResult
PARAM SpindleSpeed 0.000000
PARAM WorkOffset 1.000000
PARAM ClearancePlane 50.000000
PARAM RetractPlane 50.000000
TOOL 7 PROBE-4
SECTION
FOUND SET 0 TOL 500 AXIS Z 20000 0
ENDSECTION
";
    let out = engine::run_with(DOOSAN, &Value::Null, found_only, &opts).expect("runs engine");
    assert!(
        out.warnings.iter().any(|w| w.contains("inspection-plus") && w.contains("probe result")),
        "FOUND under inspection-plus must be refused by name: {:?}",
        out.warnings
    );
    assert!(!out.program.contains("#190=") && !out.program.contains("G10 L2") && !out.program.contains("#3006"));
}
