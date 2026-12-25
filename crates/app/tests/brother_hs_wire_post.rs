//! The Brother HS wire post (#7518): Wire Contour operations on the shipped
//! Brother HS-70A machine file, posted through `brother-hs-wire.cps` by the
//! app's own gate, to goldens; the registry and machine validation. Option
//! and refusal tests are in `brother_hs_wire_post_options.rs` (#7600);
//! shared fixtures are in `brother_hs_wire_support`.
//! Provenance: the words asserted here are the Brother words named in the
//! HS-70A operation manual (M02 / M30 end, start point workflow), the
//! HS-50A maintenance manual's alarm list (128 characters and one M code
//! in a block, G40 at the threading point, G210 U condition call) and the
//! HS-300 user's guide (G01 / G02 / G03 with I J from the arc start, M00
//! hold, M02 end), as `docs/decisions/7518-brother-hs-wire-post.md` lists
//! them; G92 and G21 / G20 are RS-274 / ISO 6983 words. Behaviour only. The
//! output was not run on a control.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test files_a_to_b brother_hs_wire`
//!
//! Gate map (#7518): covers app::posting (BUILTINS, MACHINES, WIRE_POSTS,
//! post_serves, post_script), the brother-hs-wire.cps script, the
//! brother-hs70a.mch machine file.

#[path = "brother_hs_wire_post/support.rs"]
mod brother_hs_wire_support;

use flecs_ecs::prelude::World;

use camcraft_app::machine::{parse_mch, Kind};
use camcraft_app::operation::{AfterOperation, WireSide, WireSkim};
use camcraft_app::post::cnc;
use camcraft_app::posting::{self, WIRE_POSTS};

use brother_hs_wire_support::{
    BROTHER, MACHINE, count, cps, cut, doc, lines, machine_text, opening, punch_doc, records,
    run_with, square,
};

const PUNCH_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/punch.nc";
const DIE_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/die.nc";
const CAVITIES_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/two_cavities.nc";
const SKIMS_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/punch_skim.nc";

/// The program that the app's gate writes for `world`, compared with (or,
/// with WRITE_GOLDEN, written to) `golden`.
fn posts_golden(world: &World, golden: &str, tag: &str) -> String {
    let out = std::env::temp_dir().join(format!("camcraft-brother-{tag}-{}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, cps()).expect("the wire program posts");
    let written = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    let text = posted.program;
    assert_eq!(written.ok().as_deref(), Some(text.as_str()), "the program is written");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        if let Some(dir) = std::path::Path::new(golden).parent() {
            std::fs::create_dir_all(dir).expect("golden dir");
        }
        std::fs::write(golden, &text).expect("write golden");
    }
    let want = std::fs::read_to_string(golden).expect("golden present");
    assert_eq!(text, want, "{golden} drifted");
    text
}

/// The block laws of the Brother control, on every line of a program.
fn obeys_block_laws(text: &str) {
    for l in text.lines() {
        assert!(l.len() <= 128, "more than 128 characters: {l}");
        let code = l.split('(').next().unwrap_or_default();
        let ms = code.split_whitespace().filter(|w| w.starts_with('M')).count();
        assert!(ms <= 1, "two M codes in one block: {l}");
        let words: Vec<&str> = code.split_whitespace().collect();
        for banned in ["G41", "G42", "M01", "M30", "G17"] {
            assert!(!words.contains(&banned), "{banned} in {l}");
        }
        assert!(!words.iter().any(|w| w.starts_with(['F', 'S', 'T', 'R', 'U', 'V', 'Z', 'N'])), "{l}");
        if l.contains('(') {
            assert!(l.ends_with(')') && l.matches('(').count() == l.matches(')').count(), "comment closes in its block: {l}");
        }
    }
}

/// Done means: a square punch posts its golden: `%`, the O line, G21 G90,
/// G92 at the start point, a stop to thread and load the condition, G40,
/// the cut, a stop to cut the wire, M02, `%`.
#[test]
fn brother_punch_posts_its_golden() {
    let text = posts_golden(&punch_doc(), PUNCH_GOLDEN, "punch");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let at = |w: &str| ls.iter().position(|l| *l == w).unwrap_or_else(|| panic!("no {w} in\n{text}"));
    assert_eq!(ls.first(), Some(&"%"), "{text}");
    assert_eq!(ls.last(), Some(&"%"), "{text}");
    assert_eq!(ls.get(1), Some(&"O0001"), "{text}");
    let (modes, g92, stop, g40, end) = (at("G21 G90"), at("G92 X-20. Y0."), at("M00"), at("G40"), at("M02"));
    assert!(modes < g92 && g92 < stop && stop < g40 && g40 < end, "{text}");
    assert_eq!(end, ls.len() - 2, "M02 ends the program:\n{text}");
    let first_cut = ls.iter().position(|l| l.starts_with("G1 ")).expect("a cut");
    assert!(g40 < first_cut, "G40 before the first cut:\n{text}");
    assert_eq!(count(&text, "G92"), 1, "{text}");
    assert_eq!(count(&text, "M00"), 2, "one stop to thread, one to cut:\n{text}");
    assert!(!text.contains("G0 "), "the wire stands on the start point - no G0:\n{text}");
    for said in [
        "(BEFORE START PUT THE WIRE ON X-20. Y0. - WIRE VERTICAL)",
        "(THREAD THE WIRE AT THE START HOLE)",
        "(LOAD CONDITION 1 AT THE CONTROL)",
        "(CUT THE WIRE - REMOVE THE SLUG)",
        "(BROTHER HS WIRE POST - NOT VERIFIED ON A CONTROL - CHECK BEFORE CUTTING)",
    ] {
        assert!(ls.contains(&said), "{said}:\n{text}");
    }
}

/// Done means: a die cut from its start hole inside the opening, with a
/// straight lead-in and lead-out, posts its golden.
#[test]
fn brother_die_posts_its_golden() {
    let world = doc(vec![("opening", opening(0.0, 0.0))], vec![cut("Die1", "opening", WireSide::Die, (0.0, 0.0))]);
    let text = posts_golden(&world, DIE_GOLDEN, "die");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let is_cut = |l: &&str| l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ");
    let g92 = ls.iter().position(|l| *l == "G92 X0. Y0.").unwrap_or_else(|| panic!("{text}"));
    let first = ls.iter().position(is_cut).expect("a cut");
    let last = ls.iter().rposition(is_cut).expect("a cut");
    assert!(g92 < first, "{text}");
    assert_eq!(ls[last], "G1 X0. Y0.", "the lead-out ends at the start hole:\n{text}");
}

/// An arc is G2 / G3 with I J measured from the arc's start (the Brother
/// rule), in both number formats.
#[test]
fn brother_arc_words_are_increments_from_the_start() {
    let mut recs = records();
    let mut made = false;
    for r in &mut recs {
        if let cnc::Record::Move(m) = r
            && m.kind == camcraft_app::cl::MoveKind::Feed
            && (m.x - 10.165).abs() < 1e-6
            && (m.y - 10.165).abs() < 1e-6
        {
            m.center = Some((10.165, 0.0));
            m.ccw = true;
            made = true;
        }
    }
    assert!(made, "the punch has its right side");
    let out = run_with(&recs, &serde_json::Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(lines(&out.program).contains(&"G3 X10.165 Y10.165 I0. J10.165"), "{}", out.program);
    let um = run_with(&recs, &serde_json::json!({ "numberFormat": "micron" }));
    assert!(um.warnings.is_empty(), "{:?}", um.warnings);
    assert!(lines(&um.program).contains(&"G3 X10165 Y10165 I0 J10165"), "{}", um.program);
}

/// Done means: two cavities in one program - the wire is cut after the
/// first and threaded again at the second start hole, with a stop for
/// each; the operator stop of the first operation is an M00.
#[test]
fn brother_two_cavities_stop_to_cut_and_thread() {
    let mut first = cut("Die1", "left", WireSide::Die, (-20.0, 0.0));
    first.after = AfterOperation::OptionalStop;
    let second = cut("Die2", "right", WireSide::Die, (20.0, 0.0));
    let world = doc(vec![("left", opening(-20.0, 0.0)), ("right", opening(20.0, 0.0))], vec![first, second]);
    let text = posts_golden(&world, CAVITIES_GOLDEN, "cavities");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let at = |w: &str| ls.iter().position(|l| *l == w).unwrap_or_else(|| panic!("no {w} in\n{text}"));
    let (g92, g0) = (at("G92 X-20. Y0."), at("G0 X20. Y0."));
    assert!(g92 < g0, "{text}");
    assert_eq!(count(&text, "G92"), 1, "one start point:\n{text}");
    assert_eq!(count(&text, "G40"), 2, "G40 at each threading point:\n{text}");
    // Thread + cut for each cavity, and the operator stop.
    assert_eq!(count(&text, "M00"), 5, "{text}");
    let cut_wire = ls.iter().position(|l| *l == "(CUT THE WIRE - REMOVE THE SLUG)").expect("cut the wire");
    let operator = at("(OPERATOR STOP)");
    let thread2 = ls.iter().rposition(|l| *l == "(THREAD THE WIRE AT THE START HOLE)").expect("thread again");
    assert!(cut_wire < operator && operator < g0 && g0 < thread2, "the wire is cut before the move to the second hole:\n{text}");
    let between = &ls[cut_wire..thread2];
    assert!(!between.iter().any(|l| l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ")), "no cut while the wire is out:\n{text}");
}

/// A skim keeps the wire threaded and stops for the skim's condition.
#[test]
fn brother_skim_stops_for_its_condition() {
    let mut c = cut("Punch1", "square", WireSide::Punch, (-20.0, 0.0));
    c.skims = vec![WireSkim { condition: "2".into(), reverse: false }];
    let world = doc(vec![("square", square())], vec![c]);
    let text = posts_golden(&world, SKIMS_GOLDEN, "skim");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let skim = ls.iter().position(|l| *l == "(SKIM 1)").expect("the skim note");
    let load = ls.iter().position(|l| *l == "(LOAD CONDITION 2 AT THE CONTROL)").expect("the skim condition");
    assert!(skim < load && ls[load + 1] == "M00" && ls[load + 2] == "G40", "{text}");
    assert_eq!(count(&text, "M00"), 3, "thread, skim condition, cut:\n{text}");
}

#[test]
fn brother_post_serves_wire_edms_only_and_is_never_the_default() {
    assert!(WIRE_POSTS.contains(&BROTHER));
    assert!(posting::post_serves(BROTHER, Kind::WireEdm));
    for k in [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::SinkerEdm] {
        assert!(!posting::post_serves(BROTHER, k), "{k:?}");
    }
    assert_eq!(WIRE_POSTS.first(), Some(&"Generic ISO Wire EDM"), "the generic post stays the default");
}

/// The shipped HS-70A: a wire EDM that names the Brother post, states no
/// travel that no manual gives, and marks its conditions EXAMPLE.
#[test]
fn the_brother_hs70a_machine_validates_and_states_no_invented_travel() {
    use camcraft_app::machine::{library, validate::validate_text};
    let entry = library::builtins().into_iter().find(|e| e.name == MACHINE).expect("the machine is in the library");
    assert_eq!(entry.kind, Some(Kind::WireEdm));
    let text = machine_text();
    assert_eq!(validate_text(text), vec![], "the machine file validates clean");
    let m = parse_mch(text).expect("parses");
    assert!(m.axes.iter().all(|a| a.travel.is_none() && a.rapid.is_none()), "no invented travel or rapid: {:?}", m.axes);
    assert_eq!(m.post.as_deref(), Some(BROTHER), "the machine names the Brother post");
    let edm = m.edm.as_ref().expect("an EDM section");
    assert_eq!(edm.awt, Some(false));
    assert_eq!(edm.max_taper_deg, None, "no taper limit invented");
    let raw: serde_json::Value = serde_json::from_str(text).expect("json");
    for c in raw["edm"]["conditions"].as_array().expect("conditions") {
        assert!(c["notes"].as_str().unwrap_or_default().starts_with("EXAMPLE"), "{c}");
    }
}
