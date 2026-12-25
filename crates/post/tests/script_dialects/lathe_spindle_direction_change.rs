//! #8549: a `SpindleDirection` record that changes the direction while a
//! section is open comes after the section's M03 or M04. No lathe post can
//! voice it there, so each one refuses it by name. The same record before
//! the section, or one that states the running direction again, posts.
//!
//! Provenance: our own stream contract (`crates/post/src/post/mod.rs`
//! writes the record before `SECTION`); no control manual text.
//!
//! Gate map (M4.4): covers assets/posts/fanuc-lathe.cps,
//! assets/posts/haas-lathe.cps, assets/posts/tormach-lathe.cps,
//! assets/posts/centroid-lathe.cps, assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine.
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::{MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{cnc, cnc_thread::ThreadRec, engine};
use serde_json::{Value, json};

/// One shipped lathe post: its name, script, forward word and reverse word.
type Post = (&'static str, &'static str, &'static str, &'static str);

const PUMA: Post = ("doosan-puma-lathe", include_str!("../../../../assets/posts/doosan-puma-lathe.cps"), "M03", "M04");
const FANUC: Post = ("fanuc-lathe", include_str!("../../../../assets/posts/fanuc-lathe.cps"), "M03", "M04");
const HAAS: Post = ("haas-lathe", include_str!("../../../../assets/posts/haas-lathe.cps"), "M03", "M04");
const TORMACH: Post = ("tormach-lathe", include_str!("../../../../assets/posts/tormach-lathe.cps"), "M3", "M4");
const CENTROID: Post = ("centroid-lathe", include_str!("../../../../assets/posts/centroid-lathe.cps"), "M03", "M04");
const POSTS: [Post; 5] = [FANUC, HAAS, TORMACH, CENTROID, PUMA];
const G76_POSTS: [Post; 4] = [FANUC, HAAS, TORMACH, PUMA];

const NAMED: &str = "spindle direction change";

fn run_opts(post: Post, records: &[cnc::Record], threading: Option<&str>) -> engine::PostOutput {
    let mch = camcraft_post::post::machine::mirror(&Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4500.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    });
    // The machine facts that the Puma post asks for; the others take their defaults.
    let opts = if post.0 == PUMA.0 {
        json!({
            "gcodeSystem": "A", "machineUnits": "mm", "dpiMode": "0", "leastInputIncrement": "0.001mm",
            "tWordDigits": "4", "spindlePWord": "none", "extendedOffsets": "48", "rigidTapOption": "enabled",
            "g76Format": "two-block", "g83PeckMode": "full-retract", "Threading": threading.unwrap_or("G32")
        })
    } else if let Some(mode) = threading {
        json!({ "Threading": mode })
    } else {
        Value::Null
    };
    engine::run_with(post.1, &mch, &cnc::serialize(records), &opts).expect("the script runs")
}

fn run(post: Post, records: &[cnc::Record]) -> engine::PostOutput {
    run_opts(post, records, None)
}

fn param(name: &str, value: Value) -> cnc::Record {
    cnc::Record::Param { name: name.into(), value }
}

fn direction(word: &str) -> cnc::Record {
    param("SpindleDirection", json!(word))
}

fn mv(kind: MoveKind, y: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec { kind, x: 0.0, y, z, feed, center: None, ccw: false, plane: Default::default(), abc: None })
}

/// One turning section: `before` stands ahead of it, `inside` between its moves.
fn section(before: Option<&str>, inside: Option<&str>) -> Vec<cnc::Record> {
    let mut r: Vec<_> = before.map(direction).into_iter().collect();
    r.extend([
        param("StockXYLeft", json!(-10.0)),
        param("StockXYRight", json!(10.0)),
        param("StockXYFront", json!(-10.0)),
        param("StockXYBack", json!(10.0)),
        param("StockZTop", json!(0.0)),
        param("SpindleSpeed", json!(1000.0)),
        param("WorkOffset", json!(1)),
        cnc::Record::Tool { number: 1, name: "OD".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 12.0, 5.0, None),
    ]);
    r.extend(inside.map(direction));
    r.extend([mv(MoveKind::Feed, 12.0, -5.0, Some(100.0)), cnc::Record::Section { begin: false }]);
    r
}

/// The warnings that name the change of direction.
fn named(out: &engine::PostOutput) -> Vec<&String> {
    out.warnings.iter().filter(|w| w.contains(NAMED)).collect()
}

#[test]
fn a_direction_change_inside_an_open_section_is_refused_by_name() {
    for post in POSTS {
        let (name, _, fwd, rev) = post;
        for (before, inside, runs, asked) in [(None, "reverse", fwd, rev), (Some("reverse"), "forward", rev, fwd)] {
            let out = run(post, &section(before, Some(inside)));
            let w = named(&out);
            assert_eq!(w.len(), 1, "{name}, {inside} inside: {:?}\n{}", out.warnings, out.program);
            assert!(w[0].contains(&format!("to {asked}")) && w[0].contains(&format!("runs {runs}")), "{name}: {}", w[0]);
        }
    }
}

#[test]
fn a_direction_before_the_section_or_stated_again_is_no_change() {
    for post in POSTS {
        let (name, _, fwd, rev) = post;
        for (before, inside, runs) in [
            (None, None, fwd),
            (None, Some("forward"), fwd),
            (Some("reverse"), None, rev),
            (Some("reverse"), Some("reverse"), rev),
        ] {
            let out = run(post, &section(before, inside));
            assert!(named(&out).is_empty(), "{name}, {before:?} {inside:?}: {:?}", out.warnings);
            assert!(out.program.contains(runs), "{name}, {before:?} {inside:?} runs {runs}:\n{}", out.program);
        }
    }
}

#[test]
fn a_section_after_the_reverse_one_states_its_own_direction() {
    // The end of a section forgets its direction: a forward section after a
    // reverse one is a new statement, not a change inside an open section.
    for post in POSTS {
        let mut r = section(Some("reverse"), None);
        r.extend(section(Some("forward"), None));
        let out = run(post, &r);
        assert!(named(&out).is_empty(), "{}: {:?}", post.0, out.warnings);
    }
}

#[test]
fn the_puma_reads_a_direction_stated_before_its_spindle_starts() {
    // The Puma post starts a spindle whose speed comes inside the section at
    // the next move. Until then no M03 is out, and the direction is not lost.
    let r = [
        cnc::Record::Param { name: "WorkOffset".into(), value: json!(1) },
        cnc::Record::Tool { number: 1, name: "OD".into() },
        cnc::Record::Section { begin: true },
        direction("reverse"),
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        mv(MoveKind::Rapid, 12.0, 5.0, None),
        mv(MoveKind::Feed, 12.0, -5.0, Some(100.0)),
        cnc::Record::Section { begin: false },
    ];
    let out = run(PUMA, &r);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G97 S1000 M04") && !out.program.contains("M03"), "{}", out.program);
}

fn left_hand_g76_section(before: Option<&str>, inside: Option<&str>) -> Vec<cnc::Record> {
    // Equal-rung radial depths satisfy every G76 post, LinuxCNC R1 included.
    let mut r = section(before, inside);
    let end = r.pop().expect("the section's end");
    r.extend([
        cnc::Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 4.0],
            end: [9.0, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.0,
            lead: 2.0,
            height: 1.0,
            first_depth: 0.25,
            min_depth: 0.25,
            finish_allowance: 0.25,
            infeed_angle: 0.0,
            spring_passes: 1,
            pull_out: 0.0,
            hand: ThreadHand::Left,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        })),
        cnc::Record::Thread(None),
        end,
    ]);
    r
}

fn ccw_thread_half_turn_section(before: Option<&str>, inside: Option<&str>) -> Vec<cnc::Record> {
    let arc_ccw = |y: f64, z: f64| {
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Feed,
            x: 0.0,
            y,
            z,
            feed: Some(100.0),
            center: Some((0.0, 0.0)),
            ccw: true,
            plane: Default::default(),
            abc: None,
        })
    };
    let mut r = section(before, inside);
    let end = r.pop().expect("the section's end");
    r.extend([
        mv(MoveKind::Rapid, 4.0, 10.0, None),
        mv(MoveKind::Plunge, 2.5, 10.0, Some(100.0)),
        arc_ccw(-2.5, 9.0),
        arc_ccw(2.5, 8.0),
        mv(MoveKind::Rapid, 4.0, 8.0, None),
        end,
    ]);
    r
}

#[test]
fn a_left_hand_thread_after_a_late_reverse_never_posts_clean() {
    // #8667: M03 runs, then `reverse`, then a left-hand G76 on every G76 post.
    let valid = left_hand_g76_section(Some("reverse"), None);
    let late = left_hand_g76_section(None, Some("reverse"));
    for post in G76_POSTS {
        let ok = run_opts(post, &valid, Some("G76"));
        assert!(ok.warnings.is_empty(), "{}: {:?}", post.0, ok.warnings);
        assert!(ok.program.contains("G76"), "{} must post a valid left-hand G76:\n{}", post.0, ok.program);

        let out = run_opts(post, &late, Some("G76"));
        assert_eq!(named(&out).len(), 1, "{}: {:?}\n{}", post.0, out.warnings, out.program);
        assert!(out.warnings.len() >= 2, "{}: expected thread refusal too: {:?}", post.0, out.warnings);
        assert!(!out.program.contains("G76"), "{}: no thread under the wrong direction:\n{}", post.0, out.program);
    }
}

#[test]
fn a_left_hand_thread_half_turn_after_a_late_reverse_never_posts_clean() {
    // #8667: M03 runs, then `reverse`, then a CCW G32/G33 half-turn on all 5 posts.
    let valid = ccw_thread_half_turn_section(Some("reverse"), None);
    let late = ccw_thread_half_turn_section(None, Some("reverse"));
    for post in POSTS {
        let code = if post.0 == TORMACH.0 { "G33" } else { "G32" };
        let ok = run_opts(post, &valid, None);
        assert!(ok.warnings.is_empty(), "{}: {:?}", post.0, ok.warnings);
        assert!(ok.program.contains(code), "{} must post a valid CCW {code}:\n{}", post.0, ok.program);

        let out = run_opts(post, &late, None);
        assert_eq!(named(&out).len(), 1, "{}: {:?}\n{}", post.0, out.warnings, out.program);
        assert!(out.warnings.len() >= 2, "{}: expected thread refusal too: {:?}", post.0, out.warnings);
        assert!(
            !out.program.contains("G32") && !out.program.contains("G33"),
            "{}: no thread under the wrong direction:\n{}",
            post.0,
            out.program
        );
    }
}
