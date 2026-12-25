//! #6181: the STAMP keeps the notes of the base plan it poses. Every
//! 5-axis operation (contour, parallel, flow, swarf, rough) reads its
//! base plan through `stamp_axes` or `stamp_axes_ruled`; a base note
//! (a fallback said on the status line) must reach the posed path.
//!
//! Provenance: project-internal invariant (cl `Toolpath::notes`); no
//! vendor material.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::stamp::{stamp_axes, stamp_axes_ruled};
use super::tilt::AxisControl;

const BASE_NOTE: &str = "base: a fallback the status line must say";

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A level floor at Z = 0 and a ball path on it (tips at Z = 0, the
/// tangent law holds at every station).
fn floor() -> Vec<Triangle> {
    vec![
        Triangle::new(
            p(-50.0, -50.0, 0.0),
            p(50.0, -50.0, 0.0),
            p(50.0, 50.0, 0.0),
        ),
        Triangle::new(
            p(-50.0, -50.0, 0.0),
            p(50.0, 50.0, 0.0),
            p(-50.0, 50.0, 0.0),
        ),
    ]
}

fn noted_base() -> Toolpath {
    let mut base = Toolpath::new(vec![
        Move::new(
            MoveKind::Rapid,
            p(-10.0, 0.0, 20.0),
            p(-10.0, 0.0, 0.0),
            None,
        ),
        Move::new(
            MoveKind::Feed,
            p(-10.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            Some(800.0),
        ),
    ]);
    base.notes = vec![BASE_NOTE.into(), "base: a second note".into()];
    // #7072: the first note reports lost coverage; the posed path keeps it so.
    base.lost = vec![BASE_NOTE.into()];
    base
}

fn control() -> AxisControl {
    AxisControl {
        lead_deg: 15.0,
        lag_deg: 0.0,
        max_tilt_deg: Some(60.0),
    }
}

#[test]
fn the_plane_stamp_keeps_the_base_plans_notes() {
    let base = noted_base();
    let posed = stamp_axes(&base, &floor(), 3.0, &control(), None).expect("a floor path poses");
    assert!(!posed.moves.is_empty());
    assert_eq!(
        posed.notes.get(..2),
        Some(&base.notes[..]),
        "the base notes lead the posed path's notes: {:?}",
        posed.notes
    );
    assert_eq!(posed.lost, vec![BASE_NOTE.to_owned()], "the lost mark rides the stamp (#7072)");
}

#[test]
fn the_swarf_stamp_keeps_the_base_plans_notes() {
    let base = noted_base();
    let posed = stamp_axes_ruled(
        &base,
        &floor(),
        3.0,
        &control(),
        p(1.0, 0.0, 0.0),
        &[false, false],
        0.05,
    )
    .expect("a floor path poses");
    assert!(!posed.moves.is_empty());
    assert_eq!(
        posed.notes.get(..2),
        Some(&base.notes[..]),
        "the base notes lead the posed path's notes: {:?}",
        posed.notes
    );
    assert_eq!(posed.lost, vec![BASE_NOTE.to_owned()], "the lost mark rides the stamp (#7072)");
}

#[test]
fn a_base_without_notes_stays_silent() {
    let mut base = noted_base();
    base.notes.clear();
    base.lost.clear();
    let posed = stamp_axes(&base, &floor(), 3.0, &control(), None).expect("a floor path poses");
    assert!(
        posed.notes.is_empty(),
        "the stamp adds no note of its own: {:?}",
        posed.notes
    );
}

/// #7072: every multi-axis pass that rebuilds a path from a base copies the
/// base notes with their kinds (`copy_notes_to`, `extend_notes_to`). A
/// plain copy of `notes` would drop the lost mark and read `ok`, so none is
/// left in `multiaxis/`.
#[test]
fn no_multiaxis_pass_copies_notes_without_their_kinds() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("read multiaxis sources").flatten() {
            let path = e.path();
            if path.is_dir() {
                files(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
                out.push(path);
            }
        }
    }
    let mut all = Vec::new();
    files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/multiaxis"), &mut all);
    assert!(all.len() > 20, "the scan reads the multiaxis sources: {}", all.len());
    // The generators that set the notes they wrote themselves: no 3D Finish
    // base, so no lost mark to carry.
    let own_notes = ["finish.rs"];
    let mut plain = Vec::new();
    for f in &all {
        let text = std::fs::read_to_string(f).expect("read source");
        let own = f.file_name().is_some_and(|n| own_notes.iter().any(|o| n == *o));
        for i in drops_kinds(&text, own) {
            plain.push(format!("{}:{}: {}", f.display(), i + 1, text.lines().nth(i).unwrap_or("").trim()));
        }
    }
    assert!(plain.is_empty(), "copy notes with copy_notes_to / extend_notes_to, or carry `lost` with take_lost: {plain:#?}");
}

/// The lines of a source that give a path the notes of another path and
/// leave the kinds behind. A copy or an extend from `.notes` on one line
/// always does. An assignment of any other value (a list built by hand)
/// does, unless `take_lost` follows within three lines; `own` permits
/// it for a generator that writes its own notes.
fn drops_kinds(text: &str, own: bool) -> Vec<usize> {
    let code: Vec<&str> = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect();
    // `.notes` the field; `.notes(` is a call that builds new notes (the
    // keep-out's stop notes, #7407), not a copy of another path's.
    let from_notes = |line: &str, call: &str| {
        line.split_once(call).is_some_and(|(_, r)| r.match_indices(".notes").any(|(i, m)| !r[i + m.len()..].starts_with('(')))
    };
    (0..code.len())
        .filter(|&i| {
            let carried = code[i + 1..].iter().take(3).any(|l| l.contains(".take_lost("));
            from_notes(code[i], ".notes = ")
                || from_notes(code[i], ".notes.extend(")
                || (code[i].contains(".notes = ") && !own && !carried)
        })
        .collect()
}

/// The scan sees the join that dropped the mark (#7072 review): a list
/// built from the notes of two paths, then assigned.
#[test]
fn the_notes_scan_sees_a_list_built_by_hand() {
    let join = "let mut notes = a.notes;\nnotes.extend(more);\npath.notes = notes;\n";
    assert_eq!(drops_kinds(join, false), [2]);
    assert!(drops_kinds(&format!("{join}path.take_lost(a.lost);\n"), false).is_empty());
    assert!(drops_kinds(join, true).is_empty(), "a generator's own notes");
    assert_eq!(drops_kinds("path.notes = base.notes.clone();\n", true), [0], "a plain copy is never permitted");
    assert_eq!(drops_kinds("out.notes.extend(base.notes);\n", true), [0]);
    // The keep-out writes its own stop notes (#7407): a call, not a copy.
    assert!(drops_kinds("out.notes.extend(k.notes(\"Rotary Parallel\", &|q| f.to_world(q)));\n", false).is_empty());
}
