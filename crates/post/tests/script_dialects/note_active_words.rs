//! #8170: the comment guard of `note()` - the program comment, the header
//! notes and the operator comments - disables every word that a
//! LinuxCNC-based control may run from a comment, on each post that
//! guards its comments with the `ACTIVE` rule. The rule is one PRELUDE
//! regex (`ACTIVE_COMMENT`), so the posts and Explain G-code cannot
//! drift apart again: `RPY` and `pyreload` (and the keywords with spaces
//! between their letters) were disabled on linuxcnc only. The prefix words
//! (PY, RPY, LOGOPEN, LOGAPPEND, PROBEOPEN) take no word end, as in
//! #8096's start/end-line rule.
//! Provenance: our own fixtures; the keyword list is the one of #594,
//! #4152 and #7992 (only the words, as the safe side); no control's
//! source or manual text was read for this test.
//!
//! Gate map (#8170): covers post::post (the `ACTIVE_COMMENT` rule of the
//! PRELUDE, the note() of assets/posts/{linuxcnc, tormach, tormach-lathe,
//! tormach-plasma, grblhal, grbl, grbl-laser, fluidnc, mach3}.cps, and
//! Explain's `_EXPLAIN_ACTIVE`).
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::post::{engine, ProgramId};
use serde_json::{json, Value};
use std::path::Path;

const STREAM: &str = include_str!("../recorded/streams/empty_section.cnc");

/// The texts that a control may run, and the line each must post as.
const ARMED: &[(&str, &str)] = &[
    ("RPY 0 90 0", "(- RPY 0 90 0)"),
    ("rpy 0 90 0", "(- rpy 0 90 0)"),
    ("R P Y 0 90 0", "(- R P Y 0 90 0)"),
    ("pyreload", "(- pyreload)"),
    ("PYRELOAD now", "(- PYRELOAD now)"),
    ("P Y R E L O A D", "(- P Y R E L O A D)"),
    ("pyrun, x", "(- pyrun, x)"),
    ("P Y,x=1", "(- P Y,x=1)"),
    ("py, x", "(- py, x)"),
    ("M S G, hi", "(- M S G, hi)"),
    ("A B O R T, stop", "(- A B O R T, stop)"),
    ("L O G O P E N f.txt", "(- L O G O P E N f.txt)"),
    ("LOGAPPEND f.txt", "(- LOGAPPEND f.txt)"),
    ("P R O B E O P E N f.txt", "(- P R O B E O P E N f.txt)"),
    ("MSG, hi", "(- MSG, hi)"),
    // The prefix words take no word end (#8170 r2, #8096's start/end-line
    // prefixes): the control ignores the spaces, so `RPY0` is `RPY 0`.
    ("RPY0 90 0", "(- RPY0 90 0)"),
    ("R P Y0 90 0", "(- R P Y0 90 0)"),
    ("RPYX", "(- RPYX)"),
    ("PROBEOPENlog.txt", "(- PROBEOPENlog.txt)"),
    ("LOGOPENf.txt", "(- LOGOPENf.txt)"),
    ("LOGAPPENDf.txt", "(- LOGAPPENDf.txt)"),
    ("PYIMPORT x", "(- PYIMPORT x)"),
    ("pyreload_x", "(- pyreload_x)"),
    ("Python", "(- Python)"),
    // One text per word of the list, so no word can leave it unseen.
    ("DEBUG, x", "(- DEBUG, x)"),
    ("d e b u g, x", "(- d e b u g, x)"),
    ("PRINT, x", "(- PRINT, x)"),
    ("p r i n t, x", "(- p r i n t, x)"),
    ("LOG, x", "(- LOG, x)"),
    ("l o g, x", "(- l o g, x)"),
    ("LOGCLOSE", "(- LOGCLOSE)"),
    ("l o g c l o s e", "(- l o g c l o s e)"),
    ("PROBECLOSE", "(- PROBECLOSE)"),
    ("p r o b e c l o s e", "(- p r o b e c l o s e)"),
    ("ABORT, x", "(- ABORT, x)"),
    ("AXIS, x", "(- AXIS, x)"),
    ("a x i s, x", "(- a x i s, x)"),
    ("msg, hi", "(- msg, hi)"),
    // Leading whitespace does not hide a word (the posts trim the text
    // first; the rule itself is pinned by `the_rule_skips_leading_whitespace`).
    ("  RPY 0 90 0", "(- RPY 0 90 0)"),
    ("  MSG, hi", "(- MSG, hi)"),
];

/// Plain comments post as typed.
/// The word-end words keep their word end, so these near words stay plain.
const PLAIN: &[&str] = &["ROUGH POCKET", "T1 6MM END MILL", "Message", "LOGO", "PRINTER", "AXES"];

/// The posts of #8170's table, each with a machine it posts on.
const POSTS: &[(&str, &str)] = &[
    ("linuxcnc", "mill"),
    ("tormach", "mill"),
    ("tormach-lathe", "lathe"),
    ("tormach-plasma", "plasma"),
    ("grblhal", "mill"),
    ("grbl", "mill"),
    ("grbl-laser", "laser"),
    ("fluidnc", "mill"),
    ("mach3", "mill"),
];

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn machine(kind: &str) -> Value {
    json!({ "name": "Test", "kind": kind })
}

fn post(stem: &str, kind: &str, text: &str) -> String {
    let id = ProgramId { comment: text.into(), notes: vec![text.into()], ..Default::default() };
    let cps = read(&format!("assets/posts/{stem}.cps"));
    engine::run_program_with(&cps, &machine(kind), STREAM, &json!(null), &id)
        .unwrap_or_else(|e| panic!("{stem}: must post {text:?}: {e}"))
        .program
}

#[test]
fn note_disables_every_active_word_on_each_guarded_post() {
    let mut missed = Vec::new();
    for &(stem, kind) in POSTS {
        for &(text, want) in ARMED {
            let nc = post(stem, kind, text);
            if !nc.lines().any(|l| l == want) {
                missed.push(format!("{stem}: {text:?} not posted as {want:?}"));
            }
            // No line may carry the text as an armed comment.
            let armed = format!("({text})");
            if nc.lines().any(|l| l == armed) {
                missed.push(format!("{stem}: {text:?} posted armed"));
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn note_writes_plain_comments_as_typed_on_each_guarded_post() {
    for &(stem, kind) in POSTS {
        for &text in PLAIN {
            let nc = post(stem, kind, text);
            let want = format!("({text})");
            assert!(nc.lines().any(|l| l == want), "{stem}: {text:?} not posted as typed:\n{nc}");
            assert!(!nc.contains(&format!("(- {text})")), "{stem}: {text:?} disabled:\n{nc}");
        }
    }
}

/// Explain G-code leads its comment by the same rule: a post's own
/// meaning that opens with an active word is disabled, a plain one is not.
#[test]
fn explain_disables_an_active_word_by_the_same_rule() {
    let says = |meaning: &str| {
        let cps = format!(
            "explains = \"paren\";\nexplainWords = {{ G0: {} }};\nfunction onOpen() {{ writeln(\"[\" + explain([\"G0\"]) + \"]\"); }}\n",
            json!(meaning)
        );
        let out = engine::run_with(&cps, &Value::Null, "", &json!({ "Explain": true }))
            .unwrap_or_else(|e| panic!("{meaning:?}: the probe posts: {e}"));
        out.program.lines().find(|l| l.starts_with('[')).unwrap_or_default().to_owned()
    };
    assert_eq!(says("RPY 0 90 0"), "[(- RPY 0 90 0)]");
    assert_eq!(says("P Y R E L O A D"), "[(- P Y R E L O A D)]");
    assert_eq!(says("RPY0 90 0"), "[(- RPY0 90 0)]");
    assert_eq!(says("PYTHON SAYS"), "[(- PYTHON SAYS)]");
    assert_eq!(says("PRINTER SAYS"), "[(PRINTER SAYS)]");
}

/// The `;` form of Explain reads the same rule.
#[test]
fn explain_semi_form_disables_an_active_word_by_the_same_rule() {
    let says = |meaning: &str| {
        let cps = format!(
            "explains = \"semi\";\nexplainWords = {{ G0: {} }};\nfunction onOpen() {{ writeln(\"[\" + explain([\"G0\"]) + \"]\"); }}\n",
            json!(meaning)
        );
        let out = engine::run_with(&cps, &Value::Null, "", &json!({ "Explain": true }))
            .unwrap_or_else(|e| panic!("{meaning:?}: the probe posts: {e}"));
        out.program.lines().find(|l| l.starts_with('[')).unwrap_or_default().to_owned()
    };
    assert_eq!(says("RPY 0 90 0"), "[; - RPY 0 90 0]");
    assert_eq!(says("MSG, hi"), "[; - MSG, hi]");
    assert_eq!(says("PRINTER SAYS"), "[; PRINTER SAYS]");
}

/// A user post may call the PRELUDE rule on a text it has not trimmed:
/// leading whitespace must not hide a word there either.
#[test]
fn the_rule_skips_leading_whitespace() {
    for text in ["  RPY 0 90 0", "\tMSG, hi", " \t P Y,x=1", "   AXIS, x"] {
        let cps = format!(
            "function onOpen() {{ writeln(\"[\" + ACTIVE_COMMENT.test({}) + \"]\"); }}\n",
            json!(text)
        );
        let out = engine::run_with(&cps, &Value::Null, "", &json!(null))
            .unwrap_or_else(|e| panic!("{text:?}: the probe posts: {e}"));
        assert!(out.program.lines().any(|l| l == "[true]"), "{text:?} not caught:\n{}", out.program);
    }
}
