//! #7072: the 3D Finish generator gives each path note a kind. A note that
//! reports material left uncut (refused ring entries under a canopy, steep
//! flanks with waterlines off) is `NoteKind::LostCoverage` and rides the
//! path's `lost` list; a path without lost coverage has an empty list.
//! Provenance: our own synthetic box fixtures; the Prime Directive's
//! "mark it incomplete" law.
//!
//! Gate map (#7072): covers camcraft_motion::finishing3d (rings, raster),
//! camcraft_cl::cl (path notes kind).

use camcraft_motion::cl::NoteKind;
use camcraft_motion::finishing3d::{
    parallel, waterline, Finish3DParams, FinishPattern, GapLink, WATERLINES_OFF_NOTE,
};
use camcraft_motion::geometry::{cube, Point3, Triangle};

fn boxed(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1)).facets.to_vec()
}

fn params(pattern: FinishPattern, top_z: f64, bottom_z: f64, waterlines: bool) -> Finish3DParams {
    Finish3DParams {
        pattern,
        stepover: None,
        tool_diameter: 6.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 22.0,
        retract_z: None,
        gap_link: GapLink::Jump,
        top_z,
        bottom_z,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines,
    }
}

/// A pedestal with a bridge roof that overhangs it: rings under the roof
/// have no clear plunge column, so the waterline refuses their entries.
fn canopy() -> Vec<Triangle> {
    let mut facets = boxed(-8.0, -8.0, 0.0, 8.0, 8.0, 8.0);
    facets.extend(boxed(-2.0, 2.0, 8.0, 2.0, 8.0, 12.0));
    facets.extend(boxed(-2.0, -9.0, 12.0, 2.0, 8.0, 16.0));
    facets
}

#[test]
fn refused_ring_entries_are_a_lost_coverage_note() {
    let path = waterline(&canopy(), &params(FinishPattern::Waterline, 7.0, 3.0, true)).expect("path generates");
    assert_eq!(path.lost.len(), 1, "one lost-coverage note: {:?}", path.notes);
    let lost = &path.lost[0];
    assert!(lost.starts_with("rings: ") && lost.contains("ring entries refused"), "{lost}");
    assert!(path.notes.contains(lost), "the lost note is also a path note: {:?}", path.notes);
    assert_eq!(path.note_kind(lost), NoteKind::LostCoverage);
    assert!(path.lost_coverage());
    for n in path.notes.iter().filter(|n| *n != lost) {
        assert_eq!(path.note_kind(n), NoteKind::Info, "{n}");
    }
}

#[test]
fn steep_flanks_left_uncut_are_a_lost_coverage_note_and_a_whole_cut_has_none() {
    let block = boxed(-20.0, -20.0, 0.0, 20.0, 20.0, 10.0);
    let off = parallel(&block, &params(FinishPattern::Parallel, 10.0, 0.0, false)).expect("waterlines off");
    assert_eq!(off.lost.len(), 1, "{:?}", off.notes);
    assert!(off.lost[0].starts_with(WATERLINES_OFF_NOTE) && off.lost[0].contains("left uncut"), "{:?}", off.lost);
    assert_eq!(off.note_kind(&off.lost[0]), NoteKind::LostCoverage);

    // The same block with waterlines on cuts the flanks: nothing is lost.
    let on = parallel(&block, &params(FinishPattern::Parallel, 10.0, 0.0, true)).expect("waterlines on");
    assert!(on.lost.is_empty() && !on.lost_coverage(), "{:?}", on.notes);
    // The moves do not depend on the kind: a note never changes the path.
    let again = parallel(&block, &params(FinishPattern::Parallel, 10.0, 0.0, false)).expect("again");
    assert_eq!(again.moves, off.moves);
}
