//! #6172 acceptance: a measure-only `linuxcnc.cps` probe program (no offset
//! to write) shows each axis's deviation in a `#<_task>`-guarded DEBUG line
//! before that axis's out-of-tolerance `M2`, and its closing MSG names no `#`
//! parameter (a MSG comment puts in no values). #6669: a bore also shows its
//! X and Y diameter error, each in its own guarded DEBUG line after the
//! tolerance tests. A child module of
//! `probe_g10_l20`: it uses that module's posting helpers and controller
//! model, and keeps each file under 400 lines.
//!
//! Provenance: LinuxCNC G-code reference (`#<_task>`, `DEBUG` and `MSG`
//! comments, `o-word if`); our own fixtures.
//!
//! Gate map (M4.4): covers `assets/posts/linuxcnc.cps`.

use super::*;

/// The measure-only probe programs of `linuxcnc.cps` (`set_wcs` none), with
/// the shape each one probes: a face at Z20 (one axis) and a bore of R10 at
/// (30, 30) (two axes, two sizes). The recorded tolerance is 0.5 mm.
fn measure_only() -> [(&'static str, Shape, usize, usize); 2] {
    [
        ("probe_t99_face_none.cnc", Shape::Solid(vec![([10.0, 5.0, 20.0], [0.0, 0.0, 1.0])]), 1, 0),
        ("probe_t99_bore_none.cnc", Shape::Bore([30.0, 30.0, 20.0], 10.0), 2, 2),
    ]
}

#[test]
fn linuxcnc_measure_only_probe_has_no_offset_write_or_offset_guard() {
    let opts = json!({ "retractMode": "g28" });
    for (input, _, axes, sizes) in measure_only() {
        let prog = post(LINUXCNC, &recorded::input(input), &opts);
        assert!(!prog.contains("G10"), "{input} writes no offset:\n{prog}");
        // #7106: in tolerance it runs on; no closing M0 by default.
        assert!(!prog.lines().any(|l| l == "M0"), "{input}:\n{prog}");
        // #6172: one #<_task> test for each axis's report and one in each
        // tolerance test, one for each size report (#6669); no guard of an
        // offset write. #7108: one more for the summary at the end.
        let task_ifs = prog.matches("#<_task> EQ 1").count();
        let out_of_tol = prog.matches("OUT OF TOLERANCE)").count();
        assert_eq!((out_of_tol, task_ifs), (axes, 2 * axes + sizes + 1), "{input}:\n{prog}");
    }
}

/// #6172 (text): in a measure-only program each axis's DEBUG line stands
/// alone in an `o<n> if [#<_task> EQ 1]` block, before the tolerance test
/// of that axis and its `M2`; the closing MSG names no `#` parameter, as a
/// MSG comment shows its text as written. Inch and mm alike.
#[test]
fn linuxcnc_measure_only_reports_each_axis_before_its_m2_inside_a_task_test() {
    for units in ["mm", "inch"] {
        let opts = with_units(&json!({ "retractMode": "g28" }), units);
        let unit = if units == "inch" { " IN)" } else { " MM)" };
        for (input, _, axes, sizes) in measure_only() {
            let prog = post(LINUXCNC, &recorded::input(input), &opts);
            let lines: Vec<&str> = prog.lines().collect();
            let is_size = |l: &str| l.contains(" DIA ERROR ");
            let debug: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG, PROBE ") && !is_size(l)).map(|(i, _)| i).collect();
            // #6669: each size has its own guarded line, after the last tolerance test.
            let size_lines: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG, PROBE ") && is_size(l)).map(|(i, _)| i).collect();
            assert_eq!(size_lines.len(), sizes, "{units} {input}:\n{prog}");
            for &d in &size_lines {
                assert!(lines[d].ends_with(unit) && lines[d - 1].ends_with(" if [#<_task> EQ 1]"), "{units} {input}:\n{prog}");
                assert!(debug.iter().all(|&e| e < d), "{units} {input}: the sizes follow the deviations:\n{prog}");
            }
            let tests: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.ends_with(" OUT OF TOLERANCE)")).map(|(i, _)| i).collect();
            assert_eq!((debug.len(), tests.len()), (axes, axes), "{units} {input}:\n{prog}");
            for (k, (&d, &t)) in debug.iter().zip(&tests).enumerate() {
                assert!(lines[d].ends_with(unit), "{units} {input}: unit word:\n{prog}");
                assert!(lines[d].contains(&format!(" ERROR #{} ", 190 + k)), "{units} {input}: axis {k} reads #19{k}:\n{prog}");
                let o = lines[d - 1].strip_suffix(" if [#<_task> EQ 1]").unwrap_or_else(|| panic!("{units} {input}: DEBUG at {d} has no task test:\n{prog}"));
                assert_eq!(lines[d + 1], format!("{o} endif"), "{units} {input}: the task test holds the DEBUG line only:\n{prog}");
                // The report comes after this axis's deviation is computed (and
                // kept for the #7108 summary) and before its own tolerance test
                // and M2.
                assert!(lines[d - 4].starts_with(&format!("#{}=[", 190 + k)), "{units} {input}:\n{prog}");
                assert_eq!(lines[d - 2], format!("#{}=#{}", 501 + 2 * k, 190 + k), "{units} {input}: kept:\n{prog}");
                assert!(lines[d + 2].contains(&format!("[ABS[#{}] GT ", 190 + k)), "{units} {input}: the tolerance test follows the report:\n{prog}");
                assert!(lines[d + 3..t].iter().all(|l| l.starts_with("(DEBUG, ")), "{units} {input}: only the summary before the MSG:\n{prog}");
                assert_eq!(lines[t + 1], "M2", "{units} {input}:\n{prog}");
            }
            let msg: Vec<&&str> = lines.iter().filter(|l| l.starts_with("(MSG,")).collect();
            assert!(msg.iter().all(|l| !l.contains('#')), "{units} {input}: a MSG puts in no parameter:\n{prog}");
        }
    }
}

/// #6172 (run): the measure-only programs run in the LinuxCNC model. Out of
/// tolerance, the program ends on `M2` with the deviation already shown; in
/// tolerance, it shows each axis and runs on (#7106, no `M0`); in the UI preview
/// (`#<_task>` = 0) it shows nothing. The old order (DEBUG after the `M2`)
/// shows nothing out of tolerance, and an unguarded DEBUG shows in preview.
#[test]
fn linuxcnc_measure_only_shows_the_deviation_before_an_out_of_tolerance_stop() {
    let opts = json!({ "retractMode": "g28" });
    for (input, shape, axes, sizes) in measure_only() {
        // 1 mm off on the first probed axis: past the 0.5 mm tolerance.
        let out: Pt = if axes == 1 { [0.0, 0.0, -1.0] } else { [1.0, 0.0, 0.0] };
        let prog = post(LINUXCNC, &recorded::input(input), &opts);

        let bad = eval(&prog, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!(bad.stop, Stop::M2, "{input}: out of tolerance ends the program:\n{prog}");
        assert_eq!(axis_reports(&bad.debug_lines), 1, "{input}: the first axis is shown before its M2: {:?}", bad.debug_lines);

        let good = eval(&prog, &shape, base_config(true, [0.0; 3]), SHIFT);
        assert!(!matches!(good.stop, Stop::Halt(_)), "{input}: #7106, in tolerance runs on: {:?}", good.stop);
        assert_eq!(axis_reports(&good.debug_lines), axes + sizes, "{input}: each axis and size is shown: {:?}", good.debug_lines);

        let preview = eval(&prog, &shape, base_config(false, [0.0; 3]), out);
        assert!(preview.debug_lines.is_empty(), "{input}: no unprobed value in preview: {:?}", preview.debug_lines);

        // Negative controls: the report moved after the M2 test, and the
        // report with no task test.
        let unguarded = prog.replace("if [#<_task> EQ 1]", "if [1 EQ 1]");
        let leaked = eval(&unguarded, &shape, base_config(false, [0.0; 3]), out);
        assert_eq!(axis_reports(&leaked.debug_lines), axes + sizes, "{input}: an unguarded report shows in preview");
        let late = report_after_tolerance_test(&prog);
        assert_ne!(late, prog, "{input}: the control moved a line");
        let hidden = eval(&late, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!((hidden.stop, axis_reports(&hidden.debug_lines)), (Stop::M2, 0), "{input}: the old order hides the value");
    }
}

/// The per-axis report lines, without the #7108 summary lines.
fn axis_reports(lines: &[String]) -> usize {
    lines.iter().filter(|l| l.starts_with("DEBUG, PROBE ")).count()
}

/// Moves each `o<n> if [#<_task> EQ 1]` / DEBUG / endif block to after the
/// tolerance test that follows it: the order before #6172.
fn report_after_tolerance_test(prog: &str) -> String {
    let mut lines: Vec<String> = prog.lines().map(str::to_owned).collect();
    let mut i = 0;
    while i + 4 <= lines.len() {
        let test = lines[i + 3].split_once(" if [[#<_task> EQ 1] AND [ABS[").map(|(o, _)| format!("{o} endif"));
        let end = test.and_then(|e| lines.iter().skip(i + 3).position(|l| *l == e).map(|p| p + i + 3));
        if let (true, Some(end)) = (lines[i].ends_with(" if [#<_task> EQ 1]") && lines[i + 1].starts_with("(DEBUG, PROBE "), end) {
            let report: Vec<String> = lines.drain(i..i + 3).collect();
            lines.splice(end - 2..end - 2, report);
            i = end + 1;
        } else {
            i += 1;
        }
    }
    lines.join("\n") + "\n"
}
