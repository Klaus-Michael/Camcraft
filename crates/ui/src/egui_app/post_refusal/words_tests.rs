//! Each place of the window that shows a refusal, over each form that the gate and
//! the engine give it: none has the words of the gate or the engine, and a text of a
//! post script keeps its mark.
//! Provenance: our own tests over our own refusal text.

use std::path::PathBuf;

use camcraft_app::post::engine::extension_of;
use camcraft_app::post_refusal_groups::warning_list;
use camcraft_app::posting::Refusal;

use camcraft_app::post::engine::SCRIPT_MESSAGE_PREFIX as MARK;

use super::shop_text;
use crate::egui_app::issues_card::rows;
use crate::egui_app::post_refusal::PostRefusal;
use crate::state::State;

const SAID: &str = "machine LinuxCNC 3-axis does not state its safe Z retract; set the post option Retract to G28, G30 or None";

/// (the raw text, the words that must stay, whether a script wrote a part of it).
fn forms() -> Vec<(String, Vec<&'static str>, bool)> {
    let mark = |s: &str| format!("[script message] {s}");
    let many: Vec<String> = (0..400).map(|i| mark(&format!("Drill{}: rapid move {i} travels through stock", i % 7))).collect();
    let script = "function refuse(why) {\n  throw new Error(why);\n}\nfunction check() {\n  refuse(\"one preset for each file\");\n}\ncheck();\n";
    let stack = extension_of(script).expect_err("the script refuses").shown();
    assert!(stack.contains("script message"), "the engine marks a script's text: {stack}");
    let grouped = warning_list(&many);
    assert!(grouped.contains(" group(s)"), "a long list is in groups: {grouped}");
    let own = "Contour1: the path is stale; Drill1: no path";
    vec![
        (format!("post blocked - {}", warning_list(&[mark(SAID)])), vec![SAID], true),
        (format!("post blocked - Setup2: {}", warning_list(&["Face1: a gouge".into(), mark(SAID)])), vec!["Setup2: Face1: a gouge; [script message] ", SAID], true),
        (format!("post blocked - {}", warning_list(&[mark("a"), mark("b")])), vec!["[script message] a; [script message] b"], true),
        (format!("post blocked - {grouped}"), vec!["Drill1: "], true),
        (format!("post engine: {stack}"), vec!["one preset for each file"], true),
        // Review of PR #8673: the operation that a script refuses, and a finding
        // beside a message that has the engine's words.
        (format!("Drill1: post engine: {stack}"), vec!["Drill1: [script message] one preset for each file"], true),
        (format!("post blocked - {}", warning_list(&["Face1: a gouge".into(), mark("read the post script: notes")])), vec!["Face1: a gouge; [script message] read the post script: notes"], true),
        (format!("post blocked - {own}"), vec![own], false),
        (format!("post blocked - {}", warning_list(&["Face1: a gouge".into(), "Face2: a gouge".into()])), vec!["Face1: a gouge; Face2: a gouge"], false),
        ("Agie Wire EDM post blocked - Punch1: wire slug: the tabs do not hold it".into(), vec!["Punch1: wire slug"], false),
        ("setup 'Setup1' has no machine".into(), vec!["setup 'Setup1' has no machine"], false),
    ]
}

fn clean(place: &str, raw: &str, shown: &str, keep: &[&str], script: bool) {
    assert_eq!(shown.contains(MARK), script, "{place}: whose words are these: {shown}\nraw: {raw}");
    for word in ["post blocked", "warning(s): ", "preview_post", ".cps:", "    at "] {
        assert!(!shown.contains(word), "{place} shows {word:?}: {shown}\nraw: {raw}");
    }
    for k in keep {
        assert!(shown.contains(k), "{place} lost {k:?}: {shown}\nraw: {raw}");
    }
}

#[test]
fn no_place_shows_the_words_of_the_gate_or_the_engine() {
    for (raw, keep, script) in forms() {
        clean("the function", &raw, &shop_text(&raw), &keep, script);
        let mut state = State::new();
        state.post_refusal = Some(PostRefusal::new(&state, PathBuf::from("part.nc"), Refusal::from(raw.clone())));
        let refusal = state.post_refusal.as_ref().expect("kept");
        assert_eq!(refusal.reason, raw, "the raw text is kept");
        clean("Details", &raw, &refusal.shown(), &keep, script);
        let toast = refusal.toast_text(state.doc_version);
        clean("the toast", &raw, &toast, &[], script);
        let row = rows::collect(&state).into_iter().find(|r| r.fix == rows::Fix::ShowRefusal).expect("the Issues row");
        clean("the Issues card", &raw, &row.cause, &keep, script);
        state.post_refusal = None;
        state.warn_post(&raw);
        let rows = rows::collect(&state);
        assert!(!rows.is_empty(), "a post warning is a row");
        let row = rows.iter().find(|r| keep.iter().any(|k| r.cause.contains(k))).expect("the row of the warning");
        clean("the row of a warning", &raw, &row.cause, &keep, script);
        clean("the status line", &raw, &state.status, &[], false);
    }
}

#[test]
fn a_number_in_front_of_other_words_stays() {
    for s in ["Setup2 has 3 warning(s)", "12 warnings", "and 3 more group(s) with 12 warning(s)"] {
        assert_eq!(shop_text(s), s);
    }
}

/// A script error as the engine shows it.
fn engine_error() -> String {
    extension_of("throw new Error(\"no tool 7\");\n").expect_err("the script refuses").shown()
}

/// Each source of a refusal in the app, in its own format, and the whole text that
/// the window shows. The texts are compared whole: nothing of CamCraft's own finding
/// is lost, and no word is added.
#[test]
fn each_source_keeps_its_findings_and_names() {
    let mark = |s: &str| format!("{MARK}{s}");
    let two = warning_list(&["Face1: the tool cuts into the finished part on move 12".into(), mark("check the clamp; then go on")]);
    let two_shown = "Face1: the tool cuts into the finished part on move 12; [script message] check the clamp; then go on";
    let swallowed = "onCommand swallowed 3 record(s): the program is incomplete and was not written";
    let error = engine_error();
    let table = [
        ("Refusal::by_warnings, one file", format!("post blocked - {two}"), two_shown.to_owned()),
        ("Refusal::by_warnings, a mount and a hint", format!("post blocked - Mill 2: Fanuc: {two} - pick another post"), format!("Mill 2: Fanuc: {two_shown} - pick another post")),
        ("block_swallowed", format!("post blocked - {swallowed}"), swallowed.to_owned()),
        ("block_swallowed, a mount and a list", format!("post blocked - Mill 2: {swallowed}; {two}"), format!("Mill 2: {swallowed}; {two_shown}")),
        ("run_refusing_swallowed", format!("Mill 2: post engine: {error}"), "Mill 2: [script message] no tool 7".to_owned()),
        ("posting_per_op, an operation", format!("Drill1: post engine: {error}"), "Drill1: [script message] no tool 7".to_owned()),
        ("posting_per_op and posting_mounts, the extension", format!("post engine: {error}"), "[script message] no tool 7".to_owned()),
        ("posting_mounts, the gate", "post blocked - A1: the path is stale; B1: the tool cuts into the finished part".to_owned(), "A1: the path is stale; B1: the tool cuts into the finished part".to_owned()),
        ("posting_agie, a record", "Agie Wire EDM post blocked - Punch1: the tabs do not hold it".to_owned(), "Punch1: the tabs do not hold it".to_owned()),
        ("PostError::shown, no script", "Drill1: post engine: the stream has no section".to_owned(), "Drill1: post engine: the stream has no section".to_owned()),
    ];
    for (source, raw, shown) in table {
        assert_eq!(shop_text(&raw), shown, "{source}: {raw}");
    }
}

/// The user names an operation, a setup and a mount as he likes, and a script writes
/// what it likes. No such words take a finding or a name away.
#[test]
fn words_of_the_gate_in_a_name_or_a_message_take_nothing_away() {
    let gouge = "the tool cuts into the finished part";
    let same = |s: &str| (format!("post blocked - {s}"), s.to_owned());
    let table = [
        // The engine's words in a name and in a message.
        same(&format!("post script: {gouge}")),
        same(&format!("post engine: post script: A: {gouge}")),
        same(&format!("A: {gouge}; [script message] post engine: post script: [script message] Error: b (x.cps:1:2) at c")),
        // The count's words in a name. Before, all up to the next colon went: here
        // "Setup2 Face1", the name of the operation with the gouge.
        (format!("post blocked - 1 warning(s): 5 warning(s) in Setup2 Face1: {gouge}"), format!("5 warning(s) in Setup2 Face1: {gouge}")),
        (format!("post blocked - 1 warning(s): Slot; 2 warning(s): A: {gouge}"), format!("Slot; 2 warning(s): A: {gouge}")),
        same(&format!("2 warning(s): A: {gouge}")),
        // Two places can be the count: both stay.
        same(&format!("3 warning(s): 1 warning(s): A: {gouge}; B: {gouge}; C: {gouge}")),
        // The head's words later in the text are not the head.
        same(&format!("post blocked - A: {gouge}")),
        // No head: no gate wrote it.
        (format!("1 warning(s): A: {gouge}"), format!("1 warning(s): A: {gouge}")),
    ];
    for (raw, shown) in table {
        assert_eq!(shop_text(&raw), shown, "{raw}");
        assert!(shop_text(&raw).contains(gouge), "a gouge is always shown: {raw}");
    }
}

/// #8732: the script's own reason keeps its end. Only the engine's place and call stack go:
/// the last brackets `(<file>.cps:<line>:<column>)` that the end of the text or a stack line follows.
#[test]
fn the_end_of_the_scripts_own_reason_stays() {
    let table = [
        ("tool 5 is not listed (see shop.cps: line 12) - use tool 6", "tool 5 is not listed (see shop.cps: line 12) - use tool 6"),
        ("tool 5 is not listed (see shop.cps: line 12) - use tool 6 (shop.cps:12:5)", "tool 5 is not listed (see shop.cps: line 12) - use tool 6"),
        ("set A    at least 3 mm - use tool 6", "set A    at least 3 mm - use tool 6"),
        ("set A    at least 3 mm - use tool 6 (shop.cps:7:9)    at onCommand (shop.cps:7:9)    at main (shop.cps:30:3)", "set A    at least 3 mm - use tool 6"),
        ("two (a.cps:1:2) words (b.cps:3:4)\n    at f (b.cps:3:4)", "two (a.cps:1:2) words"),
        // Brackets with a file name that are not the engine's place, at the end of the text and in front of the engine's own.
        ("tool 5 is not listed (see shop.cps: line 12)", "tool 5 is not listed (see shop.cps: line 12)"),
        ("tool 5 is not listed (see shop.cps: line 12) (shop.cps:7:9)    at f (shop.cps:7:9)", "tool 5 is not listed (see shop.cps: line 12)"),
        // A long text is cut at any place: in the stack, in the word "at", in the spaces, in the engine's own place.
        ("no safe Z (a.cps:1:2)    at f (a.cps:1:2)    at g (a.c...", "no safe Z"),
        ("no safe Z (a.cps:1:2)    at...", "no safe Z"),
        ("no safe Z (a.cps:1:2)    a...", "no safe Z"),
        ("no safe Z (a.cps:1:2)  ...", "no safe Z"),
        ("no safe Z (a.cps:1:2)...", "no safe Z"),
        ("no safe Z (a.cps:1...", "no safe Z"),
        ("no safe Z (a.cps...", "no safe Z"),
        // The script's own words with dots at the end stay.
        ("set A    at least 3 mm...", "set A    at least 3 mm..."),
        ("wait for the door (see the manual)...", "wait for the door (see the manual)..."),
        // "at" after fewer than four spaces is the script's word, not a stack line.
        ("see (a.cps:1:2) at work (b.cps:3:4)", "see (a.cps:1:2) at work"),
    ];
    for (raw, want) in table {
        let shown = shop_text(&format!("post engine: post script: {MARK}Error: {raw}"));
        assert_eq!(shown, format!("{MARK}{want}"), "{raw}");
    }
}

/// What the engine writes when a script throws `msg` at a call depth of `depth`.
fn thrown(msg: &str, depth: usize) -> String {
    let mut script = format!("function f0() {{ throw new Error({msg:?}); }}\n");
    for k in 1..=depth {
        script.push_str(&format!("function f{k}() {{ f{}(); }}\n", k - 1));
    }
    script.push_str(&format!("f{depth}();\n"));
    extension_of(&script).expect_err("the script refuses").shown()
}

/// A message of each length round the limit of the engine's text, so that the cut falls at each
/// place in turn: the window never shows the engine's place or stack.
#[test]
fn a_text_that_the_engine_cut_shows_no_place_and_no_stack() {
    let mut cuts = 0;
    for n in 400..=520 {
        let msg = "m".repeat(n);
        for depth in [0, 2] {
            let raw = thrown(&msg, depth);
            let shown = shop_text(&format!("post engine: {raw}"));
            cuts += usize::from(raw.ends_with("..."));
            assert!(shown.starts_with(&format!("{MARK}{}", &msg[..400])), "{n}, {depth}: {shown}");
            assert!(!shown.contains(".cps") && !shown.contains("    a"), "{n}, {depth}: {raw}");
        }
    }
    assert!(cuts > 100, "the cut falls in the text: {cuts}");
}

/// #8732, as a matrix against what the real engine writes (not against `script_reason`): a script
/// throws a known message at a call depth of 0 to 16 (from 8 on the engine's text is cut), and the window shows that message and
/// nothing of the engine's place or stack. The messages have brackets with a file name, "at" after
/// four spaces, and both.
#[test]
fn the_message_a_script_throws_is_what_the_window_shows_at_every_call_depth() {
    let messages = [
        "plain words",
        "tool 5 is not listed (see shop.cps: line 12) - use tool 6",
        "set A    at least 3 mm - use tool 6",
        "two (a.cps:1:2) places (b.cps: line 3) and    at least this",
    ];
    for msg in messages {
        for depth in [0, 1, 3, 8, 16] {
            let raw = thrown(msg, depth);
            assert!(raw.contains(".cps:") && (depth == 0 || raw.contains("    at ")), "the engine wrote its place: {raw}");
            assert_eq!(shop_text(&format!("post engine: {raw}")), format!("{MARK}{msg}"), "depth {depth}: {raw}");
        }
    }
}
