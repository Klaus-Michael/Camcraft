//! #2587: the model of the window: the NC line that each finding jumps to,
//! the marks of the lines, and a check that never reads as passed when it
//! did not run or did not end.
//!
//! Gate map: covers camcraft-simview src/viewer.rs.
//!
//! Provenance: our own fixtures.

use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::check::judge;
use camcraft_simview::check::report::{Kind, Report};
use camcraft_simview::viewer::{load, load_with, Job, Mark, Model, State};

use super::{at, program, tmp, tree_mch, STOCK, TOOLS};

pub fn args(nc: &str, tools: &str) -> Args {
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,50"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    *a
}

pub fn finished(mut job: Job) -> State {
    while matches!(job.poll(), State::Running) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::mem::replace(job.poll(), State::Running)
}

/// Ten lines, `N1` to `N10`.
fn ten() -> String {
    (1..=10).map(|n| format!("N{n}\n")).collect()
}

#[test]
fn a_finding_of_a_failing_program_jumps_to_its_line() {
    // Line 12 lifts, line 13 rapids past the X stroke (exits.rs).
    for (name, text) in [
        ("view-lf.nc", program("G0 Z10.\nG0 X350.\n")),
        ("view-crlf.nc", program("G0 Z10.\nG0 X350.\n").replace('\n', "\r\n").trim_end().to_owned()),
    ] {
        let mut model = load(&args(&tmp(name, &text), TOOLS)).expect("the inputs are good");
        assert_eq!((model.exit_code(), model.verdict()), (2, "result: FAILED"), "{name}");
        let fail = model.findings().iter().position(|f| f.kind == Kind::Fail).expect("a failure");
        assert_eq!(model.select_finding(fail), Some(13), "{name}");
        assert_eq!((model.selected(), model.selected_line()), (Some(fail), Some(13)), "{name}");
        assert_eq!(model.lines()[12], "G0 X350.", "{name}");
        assert_eq!(model.lines().len(), text.lines().count(), "{name}");
        assert_eq!(model.mark(13), Some(Mark { kind: Kind::Fail, finding: fail }), "{name}");
        assert_eq!(model.mark(12), None, "{name}");
    }
}

#[test]
fn a_finding_with_no_line_or_past_the_end_selects_no_line() {
    let mut r = Report::default();
    r.fail("a", "line 4: x");
    r.not_judged("b", "no machine file");
    r.fail("c", "line 11: past the end");
    r.fail("d", "lines 40-50: past the end");
    r.fail("e", "lines 12, 2: the first is past the end");
    let mut model = Model::new(&ten(), &r);
    assert_eq!(model.select_finding(0), Some(4));
    for finding in 1..5 {
        assert_eq!(model.select_finding(0), Some(4));
        assert_eq!(model.select_finding(finding), None, "{finding}");
        assert_eq!((model.selected(), model.selected_line()), (Some(finding), None), "{finding}");
    }
    assert_eq!(model.select_finding(99), None);
    assert_eq!(model.selected(), Some(4), "no such finding changes nothing");
    assert_eq!(model.mark(11), None);
    assert_eq!(model.mark(10), None);
    assert!(model.mark(2).is_some(), "the line of the list that the program has");
}

#[test]
fn a_line_is_marked_with_its_worst_kind_and_selects_that_finding() {
    let mut r = Report::default();
    r.not_judged("indexed A", "lines 2-8: cut at A90");
    r.fail("stock", "line 5: the rapid");
    r.fail("holder law", "lines 5, 7: the holder");
    r.not_judged("reference moves", "lines 9, 10: a G28 move");
    let mut model = Model::new(&ten(), &r);
    let kinds: Vec<Option<Kind>> = (1..=10).map(|l| model.mark(l).map(|m| m.kind)).collect();
    let (f, n) = (Some(Kind::Fail), Some(Kind::NotJudged));
    assert_eq!(kinds, [None, n, n, n, f, n, f, n, n, n]);
    assert_eq!(model.select_line(5), Some(1), "the first of the two failures");
    assert_eq!((model.selected(), model.selected_line()), (Some(1), Some(5)));
    assert_eq!(model.select_line(7), Some(2));
    assert_eq!(model.selected_line(), Some(7), "the clicked line, not the first of the list");
    assert_eq!(model.select_line(1), None);
    assert_eq!(model.selected(), Some(2), "an unmarked line changes nothing");
    assert_eq!((model.fail_count(), model.not_judged_count()), (2, 2));
}

#[test]
fn the_withheld_failures_are_counted() {
    let mut r = Report::default();
    for line in 1..=45 {
        r.fail("stock", &format!("line {line}: x"));
    }
    let model = Model::new(&"G0\n".repeat(45), &r);
    assert_eq!(model.withheld(), [("stock".to_owned(), 5)]);
    assert_eq!(model.mark(41), None);
}

#[test]
fn a_check_that_did_not_run_is_not_a_pass() {
    // With no --start the first move sweep is not judged.
    let model = load(&args(&tmp("view-unjudged.nc", &program("")), TOOLS)).expect("the inputs are good");
    assert_eq!(model.exit_code(), 3);
    assert_eq!(model.verdict(), "result: NOT JUDGED (each check that did not run is named in the list)");
    assert_eq!(model.fail_count(), 0);
}

#[test]
fn each_result_line_of_the_report_is_the_verdict_with_no_word_of_above() {
    let report = |fail: bool, unjudged: bool| {
        let mut r = Report::default();
        r.pass("post", "agrees");
        if unjudged {
            r.not_judged("stock", "no stock");
        }
        if fail {
            r.fail("stock", "line 1: x");
        }
        r
    };
    for (fail, unjudged, want) in [
        (false, false, "result: ok (each check ran and passed)"),
        (false, true, "result: NOT JUDGED (each check that did not run is named in the list)"),
        (true, false, "result: FAILED"),
        (true, true, "result: FAILED"),
    ] {
        let r = report(fail, unjudged);
        let printed = r.text();
        let line = printed.lines().next_back().unwrap_or_default();
        assert_eq!(Model::new("G0\n", &r).verdict(), want);
        // The window changes one word of place, and nothing else of the line.
        assert_eq!(line.replace("named above", "named in the list"), want);
    }
}

#[test]
fn bad_input_is_a_failed_job_with_the_message_of_judge() {
    let a = args(&tmp("view-no-tool.nc", &program("")), "T2=10");
    let want = judge(&a).expect_err("T1 is not stated");
    let State::Failed(why) = finished(Job::spawn(move || load(&a))) else { panic!("failed") };
    assert_eq!(why, want);
    let mut missing = args("no-such.nc", TOOLS);
    missing.program = "no-such-dir/no-such.nc".to_owned();
    assert!(load(&missing).expect_err("no file").starts_with("cannot read no-such-dir/no-such.nc"));
}

#[test]
fn a_panic_of_the_worker_is_a_failed_job() {
    let State::Failed(why) = finished(Job::spawn(|| panic!("boom {}", 7))) else { panic!("failed") };
    assert_eq!(why, "the check stopped with an internal error: boom 7");
}

#[test]
fn a_program_that_changes_during_the_check_is_refused() {
    let nc = tmp("view-changed.nc", &program(""));
    let a = args(&nc, TOOLS);
    let why = load_with(&a, |a| {
        let report = judge(a);
        std::fs::write(&a.program, program("G0 X350.\n")).expect("write");
        report
    })
    .expect_err("the text shown would not be the text judged");
    assert!(why.contains("changed while it was checked"), "{why}");
}
