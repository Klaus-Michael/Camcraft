//! #7156: the fail-closed arms of the solid law and the rotary field
//! law read "not judged", never a false gouge. Before the fix, an
//! unreadable mesh, a tool the law has no atoms for, a degenerate
//! rotary axis or a step the sampler cannot run reported "move N cuts
//! past the finish surface" at the first cut - a gouge that nothing
//! measured. The verdict must still hold the post, and a measured
//! gouge must still read as one.
//!
//! Provenance: our own fixtures; the ray-parity solid read and the
//! radial field geometry are cited in the law modules they test.
//!
//! Gate map (#7156): covers camcraft_sim::verify (solid, rotary).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{
    Cutter, EnvelopeUnjudgedWhy, RotaryAxis, RotaryLaw, SolidLaw, ToolGeom, rotary_hits, solid_hits,
    Warning,
};

const R: f64 = 3.0;

/// The shape of a ball end mill: the square stack of it is never
/// smaller than the real cutter, so a verdict read with it over-reports.
fn tool() -> ToolGeom {
    ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 }
}

/// The readable stack.
fn stack() -> Cutter {
    Cutter::flat(&tool())
}

/// A tool whose radius the atom builder refuses: the law has no atoms
/// for it, so it can measure nothing.
fn cutterless() -> Cutter {
    Cutter { radius: 0.0, ..Cutter::flat(&tool()) }
}

/// A rapid down to Z 5, then two feeds along X at Z 5: move 1 is the
/// first cut. In air, clear of every fixture below.
fn path() -> Toolpath {
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 5.0), None),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(10.0, 0.0, 5.0), Some(1200.0)),
        Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 5.0), Point3::new(20.0, 0.0, 5.0), Some(1200.0)),
    ];
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

/// A rapid down beside the box, then one feed straight through it:
/// the cut enters the solid at move 1.
fn gouge_path() -> Toolpath {
    let moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(10.0, -20.0, 25.0), Point3::new(10.0, -20.0, 0.0), None),
        Move::new(MoveKind::Feed, Point3::new(10.0, -20.0, 0.0), Point3::new(10.0, 20.0, 0.0), Some(1200.0)),
    ];
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

/// A closed box `lo`..`hi` as 12 triangles: the ray-parity read takes
/// it solid whatever the winding.
fn box_mesh(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let p = |x, y, z| Point3::new(x, y, z);
    let c = [
        p(lo.x, lo.y, lo.z),
        p(hi.x, lo.y, lo.z),
        p(hi.x, hi.y, lo.z),
        p(lo.x, hi.y, lo.z),
        p(lo.x, lo.y, hi.z),
        p(hi.x, lo.y, hi.z),
        p(hi.x, hi.y, hi.z),
        p(lo.x, hi.y, hi.z),
    ];
    let mut f = Vec::with_capacity(12);
    for (a, b, d) in [(0, 2, 1), (0, 3, 2), (4, 5, 6), (4, 6, 7), (0, 1, 5), (0, 5, 4), (2, 3, 7), (2, 7, 6), (1, 2, 6), (1, 6, 5), (0, 4, 7), (0, 7, 3)] {
        f.push(Triangle::new(c[a], c[b], c[d]));
    }
    f
}

fn solid_law() -> SolidLaw {
    SolidLaw { step: 0.25, allow: 0.01, hole_walls: false }
}

fn rotary_law() -> RotaryLaw {
    RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.05 }
}

/// The fitted axis of a turned bar about world Z through the origin.
fn z_axis() -> RotaryAxis {
    RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [0.0, 0.0, 1.0] }
}

/// The one unjudged verdict in `warns`, its text checked: it names the
/// move, holds the post, and never reads as a measured finding.
fn unjudged(warns: &[Warning], at: usize) -> EnvelopeUnjudgedWhy {
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::RapidInPart { .. } | Warning::ShankHit { .. })),
        "nothing was measured, so nothing may read as a gouge, a rapid in the part or a band hit: {warns:?}"
    );
    let found: Vec<_> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::EnvelopeUnjudged { at: a, why } => Some((*a, *why, w)),
            _ => None,
        })
        .collect();
    let [(a, why, w)] = found[..] else {
        panic!("expected exactly one unjudged verdict: {warns:?}");
    };
    assert_eq!(a, at, "reported at the first move that could not be judged");
    assert!(w.blocks_post(), "an unjudged path holds the post");
    let text = w.to_string();
    assert!(text.starts_with(&format!("finish envelope NOT JUDGED from move {at}: ")), "{text}");
    why
}

// --- The solid law's fail-closed arm (crates/sim/src/verify/solid.rs) ---

#[test]
fn solid_unreadable_mesh_reads_not_judged_not_a_gouge() {
    // One facet with a non-finite corner: the solid index refuses it.
    let mut facets = box_mesh(Point3::new(5.0, -5.0, -5.0), Point3::new(15.0, 5.0, 5.0));
    facets[0] = Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0));
    let warns = solid_hits(&path(), &facets, &stack(), &solid_law());
    assert_eq!(unjudged(&warns, 1), EnvelopeUnjudgedWhy::ScanRefused);
}

#[test]
fn solid_cutterless_tool_reads_not_judged_not_a_gouge() {
    let facets = box_mesh(Point3::new(5.0, -5.0, -5.0), Point3::new(15.0, 5.0, 5.0));
    let warns = solid_hits(&path(), &facets, &cutterless(), &solid_law());
    assert_eq!(unjudged(&warns, 1), EnvelopeUnjudgedWhy::Unjudgeable);
}

#[test]
fn solid_measured_gouge_still_reads_as_a_gouge() {
    // Hostile: the feed runs straight through the box; the solid is
    // measured, and the finding is the gouge it measured.
    let facets = box_mesh(Point3::new(5.0, -5.0, -5.0), Point3::new(15.0, 5.0, 5.0));
    let warns = solid_hits(&gouge_path(), &facets, &stack(), &solid_law());
    assert!(warns.iter().any(|w| matches!(w, Warning::Gouge { .. })), "the measured gouge reads as one: {warns:?}");
    assert!(!warns.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })), "{warns:?}");
}

// --- The rotary field law's fail-closed arm (crates/sim/src/verify/rotary.rs) ---

/// The bar the rotary fixtures turn: stations 200 to 210 about world
/// Z, above the whole tool stack of every path below (the tallest
/// reaches Z 115), so a judged path meets nothing.
fn bar() -> Vec<Triangle> {
    box_mesh(Point3::new(-5.0, -5.0, 200.0), Point3::new(5.0, 5.0, 210.0))
}

#[test]
fn rotary_degenerate_axis_reads_not_judged_not_a_gouge() {
    // A zero-length direction: the field cannot be fitted.
    let ax = RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [0.0, 0.0, 0.0] };
    let warns = rotary_hits(&path(), &ax, None, &bar(), &stack(), &rotary_law());
    assert_eq!(unjudged(&warns, 1), EnvelopeUnjudgedWhy::ScanRefused);
}

#[test]
fn rotary_cutterless_tool_reads_not_judged_not_a_gouge() {
    let warns = rotary_hits(&path(), &z_axis(), None, &bar(), &cutterless(), &rotary_law());
    assert_eq!(unjudged(&warns, 1), EnvelopeUnjudgedWhy::Unjudgeable);
}

#[test]
fn rotary_bad_step_reads_not_judged_not_a_gouge() {
    // A step the sampler cannot run: the law measures nothing.
    let law = RotaryLaw { step: 0.0, ..rotary_law() };
    let warns = rotary_hits(&path(), &z_axis(), None, &bar(), &stack(), &law);
    assert_eq!(unjudged(&warns, 1), EnvelopeUnjudgedWhy::Unjudgeable);
}

#[test]
fn rotary_judged_path_that_meets_nothing_reads_clean() {
    // The bar stands far above the path's stations: the field judges
    // the moves and meets nothing, and reads nothing.
    let warns = rotary_hits(&path(), &z_axis(), None, &bar(), &stack(), &rotary_law());
    assert!(warns.is_empty(), "a path the field judges clear reads nothing: {warns:?}");
}