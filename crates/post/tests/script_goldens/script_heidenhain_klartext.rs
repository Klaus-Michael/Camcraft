//! Exercise the standalone post on one control release. The independent coordinates below
//! follow the iTNC 530 Klartext manual for NC software 34049x-03 (533 190-22).
//! Gate map: covers assets/posts/heidenhain-klartext.cps, post::machine, post::engine,
//! post::heidenhain_dialect.

use crate::recorded;

use camcraft_post::{
    machine::parse_mch,
    post::{engine, machine},
};
use serde_json::Value;

const SCRIPT: &str = "heidenhain-klartext.cps";
const STREAM: &str = include_str!("../klartext/contour.cnc");
const MCH: &str = include_str!("../../../../assets/machines/fehlmann-picomax55.mch");

post_suite!("heidenhain-klartext.cps");

#[test]
fn drill_full_diameter_on_a_machine_posts_the_full_diameter_depth() {
    let stream = std::fs::read_to_string(recorded::stream_path("drill_full_diameter"))
        .expect("read the recorded drilling stream");
    // Supply the Picomax55 setup without changing the shared peck stream.
    let stream = stream
        .replace("PARAM SpindleSpeed", "PARAM ToolKind drill\nPARAM SpindleSpeed")
        .replace("PARAM StockXYRight 0.000000", "PARAM StockXYRight 40.000000")
        .replace("PARAM StockXYBack 0.000000", "PARAM StockXYBack 20.000000")
        .replace("PARAM StockZTop 0.000000", "PARAM StockZTop 0.000000\nPARAM StockZBottom -10.000000");
    let input = tempfile::NamedTempFile::new().expect("create the Klartext drilling stream");
    std::fs::write(input.path(), stream).expect("write the Klartext drilling stream");
    let mch = recorded::repo().join("assets/machines/fehlmann-picomax55.mch");
    let case = "drill_full_diameter_on_machine";
    let (verdict, nc) = recorded::verdict_on(SCRIPT, case, input.path(), Some(&mch));
    assert_eq!(verdict, "nc", "{nc}");
    // Klartext emits the checked peck chain as linear moves.
    assert!(
        nc.lines().any(|line| line.split_once(' ').is_some_and(|(_, block)| {
            block.starts_with("L ") && block.ends_with(" Z-12.803 R0 F60")
        })),
        "the peck must feed to Z-12.803:\n{nc}"
    );
    recorded::compare(SCRIPT, case, verdict, &nc);
}

fn post(mch: &str, stream: &str, options: &Value) -> Result<String, String> {
    let parsed = parse_mch(mch).map_err(|e| e.to_string())?;
    let script =
        std::fs::read_to_string(recorded::repo().join("assets/posts").join(SCRIPT)).unwrap();
    let out = engine::run_with(&script, &machine::mirror(&parsed), stream, options)
        .map_err(|e| e.to_string())?;
    if out.warnings.is_empty() {
        Ok(out.program)
    } else {
        Err(out.warnings.join("\n"))
    }
}

/// Read one signed axis value from the emitted text. The origin is (100,25,5)
/// in the fixture; all of these expected values are in the selected preset.
fn axis(block: &str, letter: char) -> f64 {
    block
        .split_whitespace()
        .find_map(|w| w.strip_prefix(letter)?.parse().ok())
        .unwrap_or_else(|| panic!("no {letter} in {block}"))
}

#[test]
fn qualified_cli_program_has_correct_blank_arcs_feed_and_tool_change_order() {
    let input = recorded::repo().join("crates/post/tests/klartext/contour.cnc");
    let machine = recorded::repo().join("assets/machines/fehlmann-picomax55.mch");
    let (verdict, nc) = recorded::verdict_on(SCRIPT, "picomax", &input, Some(&machine));
    assert_eq!(verdict, "nc", "{nc}");
    let blocks: Vec<&str> = nc
        .lines()
        .map(|line| line.split_once(' ').unwrap().1)
        .collect();
    assert!(blocks[0].starts_with("BEGIN PGM "), "{nc}");
    assert_eq!(
        blocks.last().unwrap().strip_prefix("END PGM "),
        blocks[0].strip_prefix("BEGIN PGM ")
    );
    let find = |prefix: &str| {
        *blocks
            .iter()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("{prefix}: {nc}"))
    };
    let lo = find("BLK FORM 0.1");
    let hi = find("BLK FORM 0.2");
    assert_eq!(
        [axis(lo, 'X'), axis(lo, 'Y'), axis(lo, 'Z')],
        [-20., -15., -2.]
    );
    assert_eq!(
        [axis(hi, 'X'), axis(hi, 'Y'), axis(hi, 'Z')],
        [20., 15., 5.]
    );
    assert!(
        nc.contains("CYCL DEF 247") && (nc.contains("Q339=+2") || nc.contains("Q339=2")),
        "{nc}"
    );
    let arcs: Vec<_> = blocks
        .iter()
        .filter(|s| s.starts_with("C "))
        .copied()
        .collect();
    assert_eq!(arcs.len(), 2, "{nc}");
    for (block, end, direction) in [(arcs[0], [0., 10.], "DR+"), (arcs[1], [10., 0.], "DR-")] {
        assert_eq!([axis(block, 'X'), axis(block, 'Y')], end);
        assert!(block.split_whitespace().any(|w| w == direction), "{block}");
    }
    let centre = find("CC ");
    assert_eq!([axis(centre, 'X'), axis(centre, 'Y')], [0., 0.]);
    assert!(
        blocks
            .iter()
            .any(|b| b.starts_with("L ") && b.contains("F220") && axis(b, 'X') == 15.),
        "{nc}"
    );
    let start_stop = blocks
        .iter()
        .position(|b| b.split_whitespace().any(|w| w == "M0"))
        .expect("setup stop");
    let retract = blocks
        .iter()
        .position(|b| b.contains("M140 MB MAX"))
        .expect("full retract");
    let tool = blocks
        .iter()
        .position(|b| b.starts_with("TOOL CALL 2 "))
        .expect("tool call");
    let first_xy = blocks
        .iter()
        .position(|b| b.starts_with("L ") && b.split_whitespace().any(|w| w.starts_with('X')))
        .expect("first traverse");
    assert!(
        start_stop < tool && tool < retract && retract < first_xy,
        "{nc}"
    );
    assert!(
        blocks[tool + 1..first_xy]
            .iter()
            .any(|b| b.contains("M140 MB MAX")),
        "retract established with current tool: {nc}"
    );
    assert!(
        blocks[tool + 1..first_xy]
            .iter()
            .all(|b| !b.starts_with("L Z")),
        "descent at unverified XY: {nc}"
    );
    assert!(
        blocks[start_stop + 1..tool]
            .iter()
            .any(|b| b.split_whitespace().any(|w| w == "M0")),
        "tool load stop: {nc}"
    );
    assert!(
        blocks[retract + 1..first_xy]
            .iter()
            .any(|b| b.split_whitespace().any(|w| w == "M0")),
        "confirm the reached height before traversing: {nc}"
    );
    recorded::compare(SCRIPT, "picomax", "nc", &nc);
}

#[test]
fn each_tool_swap_gets_its_own_stop_and_retract() {
    let second = STREAM
        .replace("TOOL 2 FLAT-6", "TOOL 3 FLAT-6")
        .replace("Arc contour", "Second contour");
    let nc = post(MCH, &format!("{STREAM}{second}"), &Value::Null).expect("two operations");
    let (_, after_first) = nc.split_once("TOOL CALL 2 ").expect("initial tool");
    let (before_second, _) = after_first
        .split_once("TOOL CALL 3 ")
        .expect("replacement tool");
    let (_, after_retract) = before_second
        .rsplit_once("M140 MB MAX")
        .expect("second change retract");
    assert!(after_retract.split_whitespace().any(|w| w == "M0"), "{nc}");
}

#[test]
fn precision_notes_preserve_the_full_bound_as_klartext_comments() {
    let machine = machine::mirror(&parse_mch(MCH).unwrap());
    let script = std::fs::read_to_string(recorded::repo().join("assets/posts").join(SCRIPT)).unwrap();
    let id = camcraft_post::post::ProgramId {
        notes: vec!["Reduced accuracy: model Test;\nM2 ~ was checked to 0.024 mm, not 0.010 mm".into()],
        ..Default::default()
    };
    let out = engine::run_program_with(&script, &machine, STREAM, &Value::Null, &id).unwrap();
    let text = out.program.lines().skip(1)
        .take_while(|line| line.split_once(' ').is_some_and(|(_, body)| body.starts_with("; ")))
        .map(|line| line.split_once("; ").unwrap().1)
        .collect::<Vec<_>>().join(" ");
    assert_eq!(text, "Reduced accuracy: model Test M2 was checked to 0.024 mm, not 0.010 mm");
}

#[test]
fn raw_and_mirrored_machine_inputs_release_the_same_program() {
    let machine: Value = serde_json::from_str(MCH).unwrap();
    let script =
        std::fs::read_to_string(recorded::repo().join("assets/posts").join(SCRIPT)).unwrap();
    let raw = engine::run(&script, &machine, STREAM).expect("Camcraft .mch");
    assert!(raw.warnings.is_empty(), "{:?}", raw.warnings);
    assert_eq!(
        raw.program,
        post(MCH, STREAM, &Value::Null).expect("parsed and mirrored machine")
    );
}

#[test]
fn successive_sections_with_the_same_tool_write_one_exchange_and_one_tip_height_stop() {
    // #6547: the tool is in the spindle already: the second section writes no
    // TOOL CALL, no stop, no spindle or coolant toggle; only the retract stays.
    let nc = post(MCH, &format!("{STREAM}{STREAM}"), &Value::Null).unwrap();
    assert_eq!(nc.matches("INSTALL TOOL 2").count(), 1, "{nc}");
    assert_eq!(nc.matches("TOOL CALL 2 ").count(), 1, "{nc}");
    let (_, call) = nc.split_once("TOOL CALL 2 ").unwrap();
    let (_, transfer) = call.split_once("M140 MB MAX").expect("post-call retract");
    let (stationary, _) = transfer.split_once("L X").expect("first XY traverse");
    assert!(stationary.split_whitespace().any(|w| w == "M0"), "{nc}");
    let (_, second) = nc.rsplit_once("; OPERATION").expect("the second section");
    let words: Vec<&str> = second.lines().skip(1).map(|l| l.split_once(' ').map_or("", |(_, w)| w)).collect();
    assert_eq!(words[0], "L M140 MB MAX", "{nc}");
    assert!(!words.iter().take_while(|w| !w.starts_with("L X")).any(|w| *w == "M0" || *w == "M3" || *w == "M5"), "{nc}");
}

/// #5769: the manifest declares `traverseAtAxisTop`, and each section
/// writes that order: the retract to the top of the tool axis, the stop,
/// the X/Y traverse with no Z word, then the descent. A script that
/// declares nothing reads as the strict order.
#[test]
fn the_manifest_declares_the_axis_top_traverse_that_each_section_writes() {
    use camcraft_post::post::dialect::traverses_at_axis_top;
    let posts = recorded::repo().join("assets/posts");
    let script = std::fs::read_to_string(posts.join(SCRIPT)).unwrap();
    assert_eq!(traverses_at_axis_top(&script).map_err(|e| e.to_string()), Ok(true));
    let undeclared = script.replace("traverseAtAxisTop = true;", "");
    assert_eq!(traverses_at_axis_top(&undeclared).map_err(|e| e.to_string()), Ok(false));
    let fanuc = std::fs::read_to_string(posts.join("fanuc.cps")).unwrap();
    assert_eq!(traverses_at_axis_top(&fanuc).map_err(|e| e.to_string()), Ok(false));

    // Two tools (#6547: a call of the tool that runs again writes no tool call).
    let second = STREAM.replacen("TOOL 2 ", "TOOL 3 ", 1);
    assert_ne!(second, STREAM);
    let nc = post(MCH, &format!("{STREAM}{second}"), &Value::Null).unwrap();
    let sections: Vec<_> = nc.split("TOOL CALL ").skip(1).collect();
    assert_eq!(sections.len(), 2, "{nc}");
    for section in sections {
        let words: Vec<&str> = section.lines().skip(1).map(|l| l.split_once(' ').map_or("", |(_, w)| w)).filter(|w| !w.starts_with(';')).collect();
        let xy = words.iter().position(|w| w.starts_with("L X")).expect("the first X/Y traverse");
        assert_eq!(words[0], "L M140 MB MAX", "{nc}");
        assert_eq!(words[1], "M0", "{nc}");
        assert!(!words[..=xy].iter().any(|w| w.starts_with("L Z") || w.contains(" Z")), "no Z word up to the first X/Y traverse:\n{nc}");
        assert!(words[xy + 1].starts_with("L Z"), "then the descent:\n{nc}");
    }
}

#[path = "../klartext/arc_tests.rs"]
mod arc_tests;

#[path = "../klartext/cycle_tests.rs"]
mod cycle_tests;

#[path = "../klartext/deep_chain_tests.rs"]
mod deep_chain_tests;

#[path = "../klartext/dialect_tests.rs"]
mod dialect_tests;

#[path = "../klartext/helix_tests.rs"]
mod helix_tests;

#[path = "../klartext/manual_change_tests.rs"]
mod manual_change_tests;

#[path = "../klartext/plate_review_tests.rs"]
mod plate_review_tests;

#[path = "../klartext/program_name_tests.rs"]
mod program_name_tests;

#[path = "../klartext/refusal_tests.rs"]
mod refusal_tests;

#[path = "../klartext/setup_change_tests.rs"]
mod setup_change_tests;

#[path = "../klartext/smoothing_tests.rs"]
mod smoothing_tests;

#[path = "../klartext/tnc640_tests.rs"]
mod tnc640_tests;

#[path = "../klartext/turned_setup_tests.rs"]
mod turned_setup_tests;
