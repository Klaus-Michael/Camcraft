//! The plasma profile with no part silhouette (#4767): the part is read
//! from the picked rings by nesting parity, and each lead and each lit
//! move is judged against it, as with a given silhouette.
//!
//! Provenance: our own tests over our own fixtures.

use super::*;
use crate::cl::Toolpath;
use crate::path_picks::PathPick;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn params() -> PlasmaParams {
    PlasmaParams {
        kerf: 1.5,
        control_comp: false,
        reversed: false,
        lead_in: 12.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(2500.0),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        finish: Default::default(),
    }
}

/// Two 20 x 20 parts, `gap` mm apart along X.
fn pair(gap: f64) -> Vec<Loop> {
    vec![rect(0.0, 0.0, 20.0, 20.0), rect(20.0 + gap, 0.0, 40.0 + gap, 20.0)]
}

/// A start pick on the edge of the first part that faces the second.
fn facing() -> PathPicks {
    PathPicks { start: vec![PathPick::xy(Point2::new(20.0, 10.0))], exit: vec![], tabs: Vec::new() }
}

/// Each pierce and the end of each lit move: (contour, point).
fn lit_ends(path: &Toolpath) -> Vec<(u32, Point2)> {
    let rec = path.plasma.as_ref().unwrap();
    let mut out = Vec::new();
    for t in &rec.torches {
        let pierce = path.moves[t.on - 1].to;
        out.push((t.contour, Point2::new(pierce.x, pierce.y)));
        out.extend(path.moves[t.on..=t.off].iter().map(|m| (t.contour, Point2::new(m.to.x, m.to.y))));
    }
    out
}

#[test]
fn a_lead_in_keeps_off_a_neighbour_part_with_no_part_silhouette() {
    let loops = pair(5.0);
    let p = params();
    let path = plasma_profile_picked(&loops, &[], &Region::empty(), &p, &facing()).unwrap();
    // The band that the torch centre must not enter: the two parts,
    // grown by the kerf radius less the tolerance.
    let band = Region::new(loops.clone()).unwrap().offset(p.kerf * 0.5 - KERF_TOL).unwrap();
    for (c, q) in lit_ends(&path) {
        assert!(!band.contains(q), "contour C{c}: the torch is lit at X{:.3} Y{:.3}, on a part", q.x, q.y);
    }
    assert!(path.notes.iter().any(|n| n.contains("lead-in shortened")), "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("read from the picked contours by nesting")), "{:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.contains("kerf law not run")), "{:?}", path.notes);
    // The given silhouette of the same rings gives the same moves.
    let given = plasma_profile_picked(&loops, &[], &Region::new(loops.clone()).unwrap(), &p, &facing()).unwrap();
    assert_eq!(path.moves, given.moves);
}

#[test]
fn a_straight_lead_into_a_neighbour_part_is_refused_with_no_part_silhouette() {
    // Under control compensation the lead is straight and is not
    // shortened: 12 mm from X20.75 ends at X32.75, inside the neighbour.
    let p = PlasmaParams { control_comp: true, lead_out: 2.0, ..params() };
    let e = plasma_profile_picked(&pair(5.0), &[], &Region::empty(), &p, &facing()).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("lead-in") && e.contains("no room beside the part"), "{e}");
}

#[test]
fn a_kerf_that_reaches_a_neighbour_part_is_refused_with_no_part_silhouette() {
    // The parts stand 1 mm apart and the kerf is 1.5 mm wide: the cut of
    // one part removes 0.25 mm of the other.
    let p = PlasmaParams { lead_in: 0.0, lead_out: 0.0, ..params() };
    let e = plasma_profile(&pair(1.0), &[], &Region::empty(), &p).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("would carry the kerf into the part"), "{e}");
    let given = plasma_profile(&pair(1.0), &[], &Region::new(pair(1.0)).unwrap(), &p).err().map(|e| e.to_string());
    assert_eq!(Some(e), given);
}

#[test]
fn a_hole_and_an_island_are_read_by_parity_with_no_part_silhouette() {
    // A plate, a 40 x 40 hole in it, and a 10 x 10 island in the hole:
    // depth 0 and 2 are material, depth 1 is not.
    let loops = vec![rect(0.0, 0.0, 100.0, 100.0), rect(30.0, 30.0, 70.0, 70.0), rect(45.0, 45.0, 55.0, 55.0)];
    let p = PlasmaParams { lead_in: 4.0, ..params() };
    let path = plasma_profile(&loops, &[], &Region::empty(), &p).unwrap();
    let material = |q: Point2| {
        let inside = |l: &Loop| Region::new(vec![l.clone()]).unwrap().offset(p.kerf * 0.5 - KERF_TOL).unwrap().contains(q);
        let shrunk = Region::new(vec![rect(30.5, 30.5, 69.5, 69.5)]).unwrap().contains(q);
        (inside(&loops[0]) && !shrunk) || inside(&loops[2])
    };
    for (c, q) in lit_ends(&path) {
        assert!(!material(q), "contour C{c}: the torch is lit at X{:.3} Y{:.3}, on the plate or the island", q.x, q.y);
    }
    let given = plasma_profile(&loops, &[], &Region::new(loops.clone()).unwrap(), &p).unwrap();
    assert_eq!(path.moves, given.moves);
}

#[test]
fn open_runs_alone_have_no_part_to_read() {
    let run = vec![Point2::new(0.0, 0.0), Point2::new(30.0, 0.0)];
    let path = plasma_profile(&[], &[run], &Region::empty(), &params()).unwrap();
    assert!(path.notes.iter().any(|n| n.contains("no part silhouette to judge")), "{:?}", path.notes);
}

#[test]
fn a_kerf_that_reaches_a_neighbour_part_is_refused_with_per_contour_overrides() {
    // The two parts of `a_kerf_that_reaches_a_neighbour_part_...` (1 mm apart,
    // 1.5 mm kerf) plus a far 10 x 10 ring forced Inner: the forced role is not
    // its nesting role, so each contour is judged against its own material
    // (the per-contour map). The kerf of one part still reaches the other.
    let mut loops = pair(1.0);
    loops.push(rect(100.0, 0.0, 110.0, 10.0));
    let p = PlasmaParams { lead_in: 0.0, lead_out: 0.0, ..params() };
    let free = ContourOverride { role: None, reverse: false };
    let ov = [free, free, ContourOverride { role: Some(ContourRole::Inner), reverse: false }];
    let e = plasma_profile_with_overrides(&loops, &[], &ov, &Region::empty(), &p, &PathPicks::default(), None)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.contains("would carry the kerf into the part"), "{e}");
    // The control: 10 mm apart the same overrides cut, under the per-contour note.
    let mut apart = pair(10.0);
    apart.push(rect(100.0, 0.0, 110.0, 10.0));
    let path = plasma_profile_with_overrides(&apart, &[], &ov, &Region::empty(), &p, &PathPicks::default(), None).unwrap();
    assert!(path.notes.iter().any(|n| n.contains("each contour is judged against its assigned side")), "{:?}", path.notes);
}

#[test]
fn contour_overrides_control_standalone_inner_hole_and_direction() {
    // A 40 x 40 hole cut standalone (no outer plate selected) overridden to Inner:
    // kerf stands inside (inset), pierce lies inside the hole, and role is Inner.
    let hole = rect(0.0, 0.0, 40.0, 40.0);
    let p = PlasmaParams { lead_in: 4.0, lead_out: 2.0, ..params() };
    let ov = [ContourOverride { role: Some(ContourRole::Inner), reverse: false }];
    let path = plasma_profile_with_overrides(std::slice::from_ref(&hole), &[], &ov, &Region::empty(), &p, &PathPicks::default(), None).unwrap();
    let rec = path.plasma.as_ref().expect("plasma record");
    assert_eq!(rec.torches.len(), 1);
    assert_eq!(rec.torches[0].role, ContourRole::Inner);
    let inner_region = Region::new(vec![rect(0.5, 0.5, 39.5, 39.5)]).unwrap();
    for (_, q) in lit_ends(&path) {
        assert!(inner_region.contains(q), "inner hole kerf/lead move X{:.3} Y{:.3} must stay inside hole", q.x, q.y);
    }

    // Flip direction on that same hole with `reverse: true`: signed area of lit loop changes sign.
    let signed_area = |path: &Toolpath| -> f64 {
        let t = &path.plasma.as_ref().unwrap().torches[0];
        let mut pts = Vec::new();
        for m in &path.moves[t.on..=t.off] {
            for (_, b) in m.chords(0.05) {
                pts.push(b);
            }
        }
        pts.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum::<f64>()
    };
    let a_ccw = signed_area(&path);
    let ov_rev = [ContourOverride { role: Some(ContourRole::Inner), reverse: true }];
    let rev_path = plasma_profile_with_overrides(&[hole], &[], &ov_rev, &Region::empty(), &p, &PathPicks::default(), None).unwrap();
    let a_cw = signed_area(&rev_path);
    assert!(a_ccw > 0.0 && a_cw < 0.0, "expected CCW ({a_ccw}) then CW ({a_cw})");
}
