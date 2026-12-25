//! #8076 slice 4: on the machine model "FluidNC 4-axis" the FluidNC post writes the indexed and the
//! turning A of the Grbl 1.1 post, from the one law that both scripts call (`rotary_a.rs`). The two
//! are held in step here: the same stream through both gives the same program, line for line, and the
//! same refusals. Every other machine file keeps the 3-axis output and both of its refusals.
//!
//! Provenance: original record streams over our own machine files and posts; the pages of the public
//! FluidNC wiki named in docs/decisions/8076-fluidnc-a.md. No vendor material, no firmware source.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary fluidnc_a::`
//!
//! Gate map (M4.4): covers assets/posts/fluidnc.cps, assets/posts/grbl.cps,
//! assets/machines/fluidnc-4axis.mch, camcraft_post::post::rotary_a,
//! camcraft_post::post::upright_after_tilt, camcraft_post::post::engine.

mod refusals; // one pin per named refusal
mod upright; // the way back to A0, stated and not stated

use super::grbl_indexed_a::{face, mirrored, section, side, words, ORG, POST as GRBL};
use super::grbl_turning_a::{between, follows, inverse_times_hold, on, turning, TURNS};
use camcraft_post::cl::MoveKind::{Feed, Rapid};
use camcraft_post::post::{cnc, engine};
use serde_json::{json, Value};
use std::path::Path;

const POST: &str = include_str!("../../../../assets/posts/fluidnc.cps");
const FOUR: &str = include_str!("../../../../assets/machines/fluidnc-4axis.mch");
const TILT_3AXIS: &str = "tilted move - the FluidNC post is 3-axis and has no rotary or RTCP output";
const NOTES: [&str; 5] = [
    "(4TH AXIS OUTPUT NOT VERIFIED ON A MACHINE - AIR CUT FIRST)",
    "(NEEDS AN A AXIS IN THE FLUIDNC CONFIG, WITH ITS STEPS PER DEGREE)",
    "(HOME FIRST - A0 = PART UPRIGHT, +A TURNS ITS -Y FACE UP)",
    "(WORK ZERO: Y0 Z0 ON THE A CENTERLINE)",
    "(A TRAVEL CHECK ASSUMES A WORK OFFSET A0 - ELSE USE A SOFT LIMITS)",
];
const G93_NOTES: [&str; 2] =
    ["(A TURNS DURING A CUT: G93 INVERSE TIME, F ON EACH G1, THEN G94)", "(THE FLUIDNC VERSION MUST SUPPORT G93)"];

fn four() -> Value {
    mirrored(FOUR)
}

fn four_with(from: &str, to: &str) -> Value {
    assert!(FOUR.contains(from), "the machine file states {from:?}");
    mirrored(&FOUR.replace(from, to))
}

fn post_as(options: &Value, mch: &Value, records: &[cnc::Record]) -> engine::PostOutput {
    engine::run_with(POST, mch, &cnc::serialize(records), options).expect("the post runs")
}

fn post(mch: &Value, records: &[cnc::Record]) -> engine::PostOutput {
    post_as(&json!({}), mch, records)
}

/// The blocks of a program: every line that is no comment.
fn blocks(program: &str) -> Vec<&str> {
    program.lines().filter(|l| !l.starts_with('(')).collect()
}

/// Posts `records` through the FluidNC post on `mch`, and through the Grbl 1.1 post on the same
/// machine under its own model name. The blocks and the refusals must be the same.
fn in_step(options: &Value, mch: &Value, records: &[cnc::Record]) -> engine::PostOutput {
    text_in_step(options, mch, &cnc::serialize(records))
}

fn text_in_step(options: &Value, mch: &Value, stream: &str) -> engine::PostOutput {
    let fluid = engine::run_with(POST, mch, stream, options).expect("the post runs");
    let mut grbl = mch.clone();
    assert_eq!(grbl["name"], "FluidNC 4-axis");
    grbl["name"] = json!("Grbl 4-axis");
    let grbl = engine::run_with(GRBL, &grbl, stream, options).expect("the post runs");
    assert_eq!(blocks(&fluid.program), blocks(&grbl.program));
    let renamed: Vec<String> = grbl.warnings.iter().map(|w| w.replace("Grbl 1.1", "FluidNC")).collect();
    assert_eq!(fluid.warnings, renamed);
    fluid
}

fn golden(name: &str, text: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/script_rotary/fluidnc_a").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale", path.display());
}

fn sides() -> Vec<cnc::Record> {
    [face("Face"), side("Front", 90.0), side("Back", -90.0), face("Face again")].concat()
}

#[test]
fn a_tilted_operation_indexes_a_at_the_safe_z() {
    let out = in_step(&json!({}), &four(), &sides());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("indexed.nc", &out.program);
    assert_eq!(words(&out.program, 'A'), ["A0", "A90", "A-90", "A0"], "each section states its angle once");
    let lines = blocks(&out.program);
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.contains('A')) {
        // `G53` holds for its own line only (FluidNC wiki), so the A word is of the work offset.
        assert_eq!(lines[i - 1], "G53 G0 Z-1", "Z is at the safe height before {l}");
        assert_eq!(l.split_whitespace().count(), 2, "A is alone: {l}");
        assert!(lines[i + 1].starts_with("G0 X") && !lines[i + 1].contains('Z'), "X Y alone after {l}: {}", lines[i + 1]);
    }
    assert!(!out.program.contains("G93"), "an indexed cut stays in G94");
}

/// The posted X Y Z, turned back by the A that stands, is the point that the stream asked for.
#[test]
fn every_indexed_point_turns_back_onto_the_point_of_the_stream() {
    for a in [-150.0, -90.0, 0.5, 30.0, 90.0, 180.0] {
        let out = in_step(&json!({}), &four(), &side("Side", a));
        assert!(out.warnings.is_empty(), "A{a}: {:?}", out.warnings);
        let (s, c) = a.to_radians().sin_cos();
        let v = |l: &str, k: char| l.split_whitespace().find_map(|w| w.strip_prefix(k)?.parse::<f64>().ok());
        let got: Vec<[f64; 3]> = blocks(&out.program)
            .iter()
            .filter_map(|l| Some((v(l, 'X')?, v(l, 'Y')?, v(l, 'Z')?)))
            .map(|(x, y, z)| [x + ORG[0], y * c - z * s + ORG[1], y * s + z * c + ORG[2]])
            .collect();
        let want: Vec<[f64; 3]> =
            side("Side", a).iter().filter_map(|r| if let cnc::Record::Move(m) = r { Some([m.x, m.y, m.z]) } else { None }).collect();
        assert_eq!(got.len(), want.len(), "A{a}:\n{}", out.program);
        assert!(got.iter().zip(&want).all(|(g, w)| (0..3).all(|k| (g[k] - w[k]).abs() < 2e-3)), "A{a}: {got:?} is not {want:?}");
    }
}

#[test]
fn an_a_that_changes_only_between_passes_is_an_index_at_the_safe_height() {
    let out = in_step(&json!({}), &four(), &[between(), face("Face")].concat());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("between.nc", &out.program);
    assert!(!out.program.contains("G93"), "{}", out.program);
    assert_eq!(words(&out.program, 'A'), ["A170", "A175", "A180", "A-175", "A0"]);
    follows(&out.program, &between(), 2e-3);
}

/// FluidNC wiki, "Supported G-Codes": in `G93` "an F word must appear on every line which has a G1".
#[test]
fn an_a_that_turns_in_a_cut_is_g93_with_an_f_on_every_line_and_g94_after_it() {
    let out = in_step(&json!({}), &four(), &[turning(), face("Face")].concat());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("turning.nc", &out.program);
    assert!(inverse_times_hold(&out.program, 600.0) > 13, "{}", out.program);
    follows(&out.program, &turning(), 0.005 + 2e-3);
    let mut inverse = false;
    for l in blocks(&out.program).into_iter().skip_while(|l| !l.starts_with("G0 A")) {
        inverse = (inverse || l.starts_with("G93")) && l != "G94";
        assert_eq!(inverse, l.contains("G1 ") && l.contains('A'), "{l}\n{}", out.program);
        assert!(!l.contains("G1 ") || l.contains(" F"), "{l}\n{}", out.program);
    }
    assert!(!inverse, "{}", out.program);
}

/// A rapid that turned A leaves Z at the safe height. The next move, of each kind, starts from the
/// end of that rapid: X Y first, then Z.
#[test]
fn the_tool_goes_down_to_the_end_of_a_turning_rapid_before_the_next_move() {
    for (next, line) in [
        (on(Feed, 5.0, 30.0, 21.0), "G93 G1 X5 Y0 Z30 A21 F1145.915\n"),
        (on(Feed, 5.0, 20.0, 20.0), "G1 X5 Y0 Z20 F600\n"),
        (on(Rapid, 9.0, 30.0, 20.0), "G0 X9 Y0 Z30\n"),
    ] {
        let moves = vec![on(Rapid, 0.0, 30.0, 0.0), on(Feed, 0.0, 20.0, 0.0), on(Rapid, 5.0, 30.0, 20.0), next];
        let out = in_step(&json!({}), &four(), &section("Wrap", TURNS, moves));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let want = format!("G53 G0 Z-1\nG0 A20\nG0 X5 Y0\nG0 X5 Y0 Z30\n{line}");
        assert!(out.program.contains(&want), "want {want}{}", out.program);
    }
}

#[test]
fn a_cut_counts_a_past_180_inside_a_longer_travel() {
    let long = four_with(r#""min": -180.0, "max": 180.0"#, r#""min": -360.0, "max": 360.0"#);
    let mut moves = vec![on(Rapid, 0.0, 30.0, 170.0), on(Feed, 0.0, 20.0, 170.0)];
    moves.extend([175.0, 180.0, -175.0].map(|a| on(Feed, 1.0, 20.0, a)));
    let out = in_step(&json!({}), &long, &section("Lap", TURNS, moves));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(words(&out.program, 'A').last().map(String::as_str), Some("A185"), "{}", out.program);
    assert!(inverse_times_hold(&out.program, 600.0) >= 3, "{}", out.program);
}

/// A section can end on a rapid that turned A, with Z up. The way down to the end of that rapid ends
/// with its section: the next one goes from the safe height to its own start only.
#[test]
fn a_section_that_ends_on_a_turning_rapid_leaves_no_way_down_to_the_next_one() {
    let last = vec![on(Rapid, 0.0, 30.0, 0.0), on(Feed, 0.0, 20.0, 0.0), on(Rapid, 50.0, 30.0, 40.0)];
    let out = in_step(&json!({}), &four(), &[section("Wrap", TURNS, last), side("Side", 90.0)].concat());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G53 G0 Z-1\nG0 A90\nG0 X10 Y-4\nG0 X10 Y-4 Z30\n"), "{}", out.program);
    assert!(!out.program.contains("X50"), "{}", out.program);
}

/// The index of a section with no tool record of its own: the turned frame has its own X Y, so they
/// are stated alone at the safe height there too, never in one move down with Z.
#[test]
fn a_section_with_no_tool_change_states_x_y_alone_after_its_index() {
    let mut next = side("Side", 90.0);
    next.retain(|r| !matches!(r, cnc::Record::Tool { .. }));
    let out = in_step(&json!({}), &four(), &[face("Face"), next].concat());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G53 G0 Z-1\nG0 A90\nG0 X10 Y-4\nG0 X10 Y-4 Z30\n"), "{}", out.program);
}

/// FluidNC wiki, "Supported G-Codes": `G20` scales X, Y and Z; "ABC are rotational and not affected".
#[test]
fn an_inch_program_scales_the_lengths_and_not_the_angle() {
    let inch = json!({ "Units": "inch" });
    let out = in_step(&inch, &four(), &side("Side", 90.0));
    assert!(out.program.contains("G53 G0 Z-0.0394\nG0 A90\nG0 X0.3937 Y-0.1575\nG0 X0.3937 Y-0.1575 Z1.1811\n"), "{}", out.program);
    let ring = section("Ring", TURNS, vec![on(Rapid, 0.0, 25.4, 0.0), on(Feed, 0.0, 25.4, 1.0)]);
    let out = in_step(&inch, &four(), &ring);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    // The time of the move, 1/F minutes, does not depend on the unit.
    assert!(out.program.contains("G93 G1 X0 Y0 Z1 A1 F1353.443\nG94\n"), "{}", out.program);
    assert!(post(&four(), &ring).program.contains(" Z25.4 A1 F1353.443\n"));
}

/// The section `name` of tool `n`.
fn with_tool(mut records: Vec<cnc::Record>, n: u32) -> Vec<cnc::Record> {
    for r in &mut records {
        if let cnc::Record::Tool { number, .. } = r {
            *number = n;
        }
    }
    records
}

/// Both tool change modes: the change comes with Z up and out of G93, and the lift and the A of the
/// section come after it, wherever the operator, the manual ATC or a macro left the machine.
#[test]
fn a_tool_change_comes_before_the_lift_and_the_index_of_its_section() {
    let open = turning(); // ends off a turning cut
    let records = [with_tool(open, 3), with_tool(side("Side", 90.0), 4)].concat();
    for (mode, change) in [("m0", "M0"), ("m6", "T4 M6")] {
        let out = post_as(&json!({ "toolChange": mode }), &four(), &records);
        assert!(out.warnings.is_empty(), "{mode}: {:?}", out.warnings);
        let lines = blocks(&out.program);
        let at = lines.iter().position(|l| *l == change).unwrap_or_else(|| panic!("{change} in\n{}", out.program));
        assert_eq!(lines[at - 1], "G53 G0 Z-1", "{mode}\n{}", out.program);
        assert_eq!(lines[at + 1..at + 5], ["S6000 M3", "M8", "G53 G0 Z-1", "G0 A90"], "{mode}\n{}", out.program);
        let modal = lines[..at].iter().rev().find(|l| l.contains("G93") || **l == "G94");
        assert_eq!(modal, Some(&"G94"), "{mode}\n{}", out.program);
    }
}

/// The wiki names an error for a long line ("11: Line too long") and states no length, so the post
/// keeps Grbl 1.1's 79 characters. The longest words of a turning cut fit.
#[test]
fn a_turning_cut_at_the_far_end_of_the_travel_fits_the_line() {
    let far = |x: f64, a: f64| on(Feed, x, 199.123_4, a);
    let wide = four_with(r#""min": -180.0, "max": 180.0"#, r#""min": -3600.0, "max": 3600.0"#);
    let records = section("Far", TURNS, vec![on(Rapid, -299.123_4, 199.123_4, -170.123_4), far(-298.123_4, -170.623_4)]);
    let out = post_as(&json!({ "showSequenceNumbers": "every-block", "sequenceNumberStart": 100_000 }), &wide, &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.lines().any(|l| l.contains("G93 G1 X-29") && l.contains(" A-170.")), "{}", out.program);
    assert!(out.program.lines().all(|l| l.len() <= 79), "{}", out.program);
}

#[test]
fn the_header_says_what_the_fourth_axis_needs() {
    let heads = [(post(&four(), &sides()).program, false), (post(&four(), &turning()).program, true)];
    for (nc, turns) in &heads {
        let head: Vec<&str> = nc.lines().take_while(|l| !l.starts_with("G21")).collect();
        assert_eq!(head[1], "(FLUIDNC POST - NOT VERIFIED ON A MACHINE)", "{nc}");
        assert!(NOTES.iter().all(|n| head.contains(n) && n.len() < 80), "{nc}");
        assert!(G93_NOTES.iter().all(|n| head.contains(n) == *turns && n.len() < 80), "{nc}");
        assert!(!nc.to_uppercase().contains("GRBL"), "{nc}");
    }
}

#[test]
fn the_machine_file_says_what_the_configuration_must_have() {
    let v: Value = serde_json::from_str(FOUR).expect("JSON");
    let said = v["general"]["description"].as_str().expect("a description");
    for part in ["Keep the model name", "steps per DEGREE", "(G93)", "Home before each program", "run an air cut first", "assumes an A offset of 0", "set soft_limits to true for the a: axis", "keep idle_ms at 255", "across the +/-180 seam turns the long way", "not verified on a machine"] {
        assert!(said.contains(part), "{part:?} in {said}");
    }
}

/// Every other shipped machine, and the template under another name, a stated A included: the tilt is
/// refused as on main, the upright operation after it too, and an upright program has no A word.
#[test]
fn every_other_machine_keeps_the_3_axis_output_and_both_refusals() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let shipped = std::fs::read_dir(dir).expect("the machine folder").filter_map(Result::ok).map(|e| e.path());
    let mut files: Vec<(String, Value)> = shipped
        .filter(|p| p.extension().is_some_and(|x| x == "mch") && !p.ends_with("fluidnc-4axis.mch"))
        .map(|p| (p.display().to_string(), mirrored(&std::fs::read_to_string(&p).expect("the machine file"))))
        .collect();
    files.push(("renamed".into(), four_with(r#""model": "FluidNC 4-axis""#, r#""model": "My mill""#)));
    let mut judged = 0;
    for (name, mch) in &files {
        let run = |r: &[cnc::Record]| engine::run_with(POST, mch, &cnc::serialize(r), &json!({}));
        // Some shipped machines are refused by the engine before the script runs.
        let Ok(up) = run(&face("Face")) else { continue };
        assert!(words(&up.program, 'A').is_empty() && NOTES.iter().all(|n| !up.program.contains(n)), "{name}: {}", up.program);
        for tilted in [side("Side", 90.0), between(), turning()] {
            let Ok(out) = run(&[tilted, face("Face")].concat()) else { continue };
            // Beside them only a slow spindle is named.
            let said: Vec<&String> = out.warnings.iter().filter(|w| *w != "spindle rpm over machine maximum").collect();
            assert!(said.len() == 2 && said[0] == TILT_3AXIS, "{name}: {said:?}");
            assert!(said[1].contains("the post script does not declare uprightReturn"), "{name}: {said:?}");
            assert!(!out.program.contains("G93") && words(&out.program, 'A').is_empty(), "{name}: {}", out.program);
            judged += 1;
        }
    }
    assert!(judged > 150, "{judged}");
}
