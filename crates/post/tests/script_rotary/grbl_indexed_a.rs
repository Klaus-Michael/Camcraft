//! #8076 slice 1: on the machine model "Grbl 4-axis" the Grbl 1.1 post
//! indexes its one A about +X for a tilted operation: Z to the machine's safe height, `G0 A..` alone on its
//! line, then the 3-axis moves in the turned frame. Every other machine
//! file, a stated A included, keeps the 3-axis output and refusal.
//!
//! Provenance: original record streams over our own machine files and
//! post; the documentation pages named in docs/decisions/8076-grbl-indexed-a.md.
//! No vendor material, no firmware source.
//!
//! Regenerate the golden after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary grbl_indexed_a::`
//!
//! Gate map (M4.4): covers assets/posts/grbl.cps,
//! assets/machines/grbl-4axis.mch, camcraft_post::post::engine.

mod refusals; // one pin per named refusal

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(super) const POST: &str = include_str!("../../../../assets/posts/grbl.cps");
pub(super) const FOUR: &str = include_str!("../../../../assets/machines/grbl-4axis.mch");
pub(super) const THREE: &str = include_str!("../../../../assets/machines/grbl-3axis.mch");
/// The work offset of the streams, a point of the A centerline (mm).
pub(super) const ORG: [f64; 3] = [5.0, 2.0, 7.0];
pub(super) const NOTES: [&str; 4] = [
    "(4TH AXIS OUTPUT NOT VERIFIED ON A MACHINE - AIR CUT FIRST)",
    "(NEEDS A GRBL BUILD WITH AN A AXIS - STOCK GRBL 1.1 HAS THREE)",
    "(HOME FIRST - A0 = PART UPRIGHT, +A TURNS ITS -Y FACE UP)",
    "(WORK ZERO: Y0 Z0 ON THE A CENTERLINE)",
];

pub(super) fn mirrored(text: &str) -> Value {
    machine::mirror(&parse_mch(text).expect("the machine file parses"))
}

pub(super) fn param(name: &str, value: Value) -> cnc::Record {
    cnc::Record::Param { name: name.into(), value }
}

pub(super) fn mv(kind: MoveKind, x: f64, y: f64, z: f64, abc: Option<[f64; 3]>) -> cnc::Record {
    let feed = (kind != MoveKind::Rapid).then_some(600.0);
    cnc::Record::Move(cnc::MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: Default::default(), abc })
}

/// The tip `r` out from the A centerline and `side` across it, under a
/// tool that stands at angle `a` (the tool axis (0, -sin a, cos a)).
pub(super) fn at(kind: MoveKind, x: f64, side: f64, r: f64, a: f64) -> cnc::Record {
    let (s, c) = a.to_radians().sin_cos();
    mv(kind, ORG[0] + x, ORG[1] + side * c - r * s, ORG[2] + side * s + r * c, Some([a, 0.0, 0.0]))
}

/// One section with its operation's parameters; `mode` is its SectionMode, "" for none.
pub(super) fn section(name: &str, mode: &str, moves: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut records = vec![
        param("OperationName", json!(name)),
        param("SpindleSpeed", json!(6000)),
        param("ClearancePlane", json!(40.0)),
        param("RetractPlane", json!(30.0)),
        param("WorkOffset", json!(1)),
        param("OriginX", json!(ORG[0])),
        param("OriginY", json!(ORG[1])),
        param("OriginZ", json!(ORG[2])),
        cnc::Record::Tool { number: 3, name: "EM 6".into() },
        cnc::Record::Section { begin: true },
    ];
    if !mode.is_empty() {
        records.insert(0, param("SectionMode", json!(mode)));
    }
    records.extend(moves);
    records.push(cnc::Record::Section { begin: false });
    records
}

/// A short cut on the side that angle `a` brings up.
pub(super) fn side(name: &str, a: f64) -> Vec<cnc::Record> {
    use MoveKind::{Feed, Rapid};
    section(
        name,
        "3+2 indexed",
        vec![at(Rapid, 10.0, -4.0, 30.0, a), at(Feed, 10.0, -4.0, 20.0, a), at(Feed, 40.0, 4.0, 20.0, a), at(Rapid, 40.0, 4.0, 30.0, a)],
    )
}

pub(super) fn face(name: &str) -> Vec<cnc::Record> {
    use MoveKind::{Feed, Rapid};
    let m = |k, x, y, z| mv(k, x, y, z, None);
    section(name, "3-axis", vec![m(Rapid, 5.0, 2.0, 32.0), m(Feed, 5.0, 2.0, 27.0), m(Feed, 35.0, 2.0, 27.0), m(Rapid, 35.0, 2.0, 40.0)])
}

pub(super) fn post_in(units: &str, mch: &Value, records: &[cnc::Record]) -> engine::PostOutput {
    engine::run_with(POST, mch, &cnc::serialize(records), &json!({ "Units": units })).expect("the post runs")
}

pub(super) fn post(mch: &Value, records: &[cnc::Record]) -> engine::PostOutput {
    post_in("mm", mch, records)
}

/// The words of `letter` outside the comments, in program order.
pub(super) fn words(program: &str, letter: char) -> Vec<String> {
    let blocks = program.lines().filter(|l| !l.starts_with('('));
    blocks.flat_map(str::split_whitespace).filter(|w| w.starts_with(letter)).map(str::to_owned).collect()
}

fn golden(name: &str, text: &str) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/script_rotary/grbl_indexed_a").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale", path.display());
}

#[test]
fn an_upright_face_then_two_sides_index_a_at_the_safe_z() {
    let records = [face("Face"), side("Front", 90.0), side("Back", -90.0), face("Face again")].concat();
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("indexed.nc", &out.program);
    assert_eq!(words(&out.program, 'A'), ["A0", "A90", "A-90", "A0"], "each section states its angle once");
    let lines: Vec<&str> = out.program.lines().collect();
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.starts_with("G0 A")) {
        assert_eq!(lines[i - 1], "G53 G0 Z0", "Z is at the safe height before {l}");
        let next = lines[i + 1];
        assert!(next.starts_with("G0 X") && next.contains(" Y") && !next.contains(" Z"), "X Y alone after {l}: {next}");
    }
    assert!(words(&out.program, 'G').iter().all(|g| g != "G93"), "an indexed cut stays in G94");
}

/// Reads the program back: every posted X Y Z, turned back by the A that
/// stands, is the point of the part that the stream asked for.
#[test]
fn every_posted_point_turns_back_onto_the_point_of_the_stream() {
    for a in [-150.0, -90.0, -30.0, 0.5, 30.0, 90.0, 135.0, 180.0] {
        let records = side("Side", a);
        let out = post(&mirrored(FOUR), &records);
        assert!(out.warnings.is_empty(), "A{a}: {:?}", out.warnings);
        let mut stands = f64::NAN;
        let mut got = Vec::new();
        for l in out.program.lines().filter(|l| !l.starts_with('(') && !l.contains("G53")) {
            let v = |k: char| l.split_whitespace().find_map(|w| w.strip_prefix(k)?.parse::<f64>().ok());
            stands = v('A').unwrap_or(stands);
            if let (Some(x), Some(y), Some(z)) = (v('X'), v('Y'), v('Z')) {
                let (s, c) = stands.to_radians().sin_cos();
                got.push([x + ORG[0], y * c - z * s + ORG[1], y * s + z * c + ORG[2]]);
            }
        }
        let want: Vec<[f64; 3]> = records.iter().filter_map(|r| if let cnc::Record::Move(m) = r { Some([m.x, m.y, m.z]) } else { None }).collect();
        assert_eq!(got.len(), want.len(), "A{a}:\n{}", out.program);
        for (g, w) in got.iter().zip(&want) {
            assert!((0..3).all(|k| (g[k] - w[k]).abs() < 2e-3), "A{a}: {g:?} is not {w:?}\n{}", out.program);
        }
    }
}

#[test]
fn a_tilt_that_names_the_underside_by_b_indexes_a_to_180() {
    let mut records = side("Under", 180.0);
    for r in &mut records {
        if let cnc::Record::Move(m) = r {
            m.abc = Some([0.0, 180.0, 0.0]);
        }
    }
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.program, post(&mirrored(FOUR), &side("Under", 180.0)).program);
    assert_eq!(words(&out.program, 'A'), ["A180"]);
}

#[test]
fn an_inch_program_scales_the_lengths_and_not_the_angle() {
    let out = post_in("inch", &mirrored(FOUR), &side("Side", 90.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G53 G0 Z0\nG0 A90\nG0 X0.3937 Y-0.1575\nG0 X0.3937 Y-0.1575 Z1.1811\n"), "{}", out.program);
}

/// A section that opens with a feed: down to its own stated start at the
/// cutting feed, never from a start that the engine kept from another frame.
#[test]
fn a_section_that_opens_with_a_feed_starts_from_its_own_stated_point() {
    let cut = || vec![at(MoveKind::Feed, 40.0, 4.0, 20.0, 90.0)];
    let start = [15.0, -20.0 + ORG[1], -4.0 + ORG[2]]; // x 10, side -4, r 20 at A90
    let mut records: Vec<cnc::Record> = ["StartX", "StartY", "StartZ"].iter().zip(start).map(|(n, v)| param(n, json!(v))).collect();
    records.extend(section("Side", "3+2 indexed", cut()));
    let out = post(&mirrored(FOUR), &records);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G0 A90\nG0 X10 Y-4\nG1 Z20 F600\nG1 X40 Y4 Z20 F600\n"), "{}", out.program);
}

#[test]
fn the_header_names_what_the_fourth_axis_needs_only_on_a_machine_with_an_a() {
    let four = post(&mirrored(FOUR), &face("Face"));
    let three = post(&mirrored(THREE), &face("Face"));
    assert!(four.warnings.is_empty() && three.warnings.is_empty());
    for n in NOTES {
        assert_eq!(four.program.lines().filter(|l| *l == n).count(), 1, "{n}\n{}", four.program);
        assert!(n.len() < 80, "Grbl's line buffer: {n}");
        assert!(!three.program.contains(n), "{}", three.program);
    }
    assert!(words(&three.program, 'A').is_empty(), "{}", three.program);
}

#[test]
fn the_machine_file_says_that_stock_grbl_has_no_a() {
    let v: Value = serde_json::from_str(FOUR).expect("JSON");
    let said = v["general"]["description"].as_str().expect("a description");
    for part in ["Keep the model name", "firmware build with an A axis", "stock Grbl 1.1 has three axes", "not verified on a machine"] {
        assert!(said.contains(part), "{part:?} in {said}");
    }
}
