//! #7116 unit pins for the stand-in marks of a pass restart's last resort:
//! a named plunge into material on a ladder that is not start-side is
//! marked for the `stand_in_dive` warning (as Slot's dive is), the
//! start-side ladder keeps its own stand-in mark, and the cut-column
//! descent is a named stand-in entry but not a dive. Three more pins
//! guard the column entry itself: the island keeps the column off a
//! chord that crosses it, the disc proof keeps it off the mids of a
//! lattice-broken diagonal, and a prior arc cut moves it on to a clear
//! column.
//!
//! Provenance: our own fixtures.

use super::super::entry_warn::mark_stand_in;
use super::super::levels::Motion;
use super::super::{STAND_IN_DIVE_NOTE, entry_warnings, is_entry_stand_in, is_stand_in_dive};
use super::CUT_COLUMN_TAIL;
use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geometry::Point3;
use crate::verify::Warning;

const PLUNGED: &str = "entry: the pass start (1.000, 2.000) at Z -3.000 is in material and the helix would cross prior cuts, \
     and no ramp fits clear of prior cuts - plunged into material at the plunge feed";

fn column() -> String {
    format!("entry: the pass start (1.000, 2.000) at Z -3.000 is in material and the helix would cross prior cuts - down the cut column at (4.000, 2.000) {CUT_COLUMN_TAIL}")
}

/// The warnings of a path whose only note is `note`, pushed as the
/// ladder's `Descent::Named` push does it.
fn marked(note: &str, start_side: bool) -> (Vec<String>, Vec<Warning>) {
    let m = Motion::new(5.0, None, 500.0, 100.0).with_entry(Entry3D::Helix, 1.0).with_top(0.0).with_cleared_links(start_side);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
    b.note_once(note);
    mark_stand_in(&mut b, &m, Some(note));
    let t = b.finish();
    let w = entry_warnings(&t, false);
    (t.notes, w)
}

#[test]
fn a_named_plunge_into_material_is_a_stand_in_dive_warning() {
    assert!(is_stand_in_dive(PLUNGED), "the plunge note names a dive");
    let (notes, w) = marked(PLUNGED, false);
    assert!(notes.iter().any(|n| n == STAND_IN_DIVE_NOTE), "marked: {notes:?}");
    assert_eq!(w, vec![Warning::StandInDive { at: 0, dives: 1 }], "{notes:?}");
}

#[test]
fn a_start_side_plunge_keeps_its_entry_stand_in_mark() {
    let (notes, w) = marked(PLUNGED, true);
    assert!(!notes.iter().any(|n| n == STAND_IN_DIVE_NOTE), "{notes:?}");
    assert!(matches!(w.as_slice(), [Warning::EntryStandIn { entries: 1, .. }]), "{w:?}");
}

#[test]
fn the_cut_column_descent_is_a_stand_in_entry_not_a_dive() {
    let note = column();
    assert!(is_entry_stand_in(&note) && !is_stand_in_dive(&note), "{note}");
    let (notes, w) = marked(&note, false);
    assert_eq!(w, Vec::new(), "no dive into material: {notes:?}");
    let (_, w) = marked(&note, true);
    assert!(matches!(w.as_slice(), [Warning::EntryStandIn { entries: 1, .. }]), "{w:?}");
}

// ---- admission-guard pins for the column entry (#7199 review audit) ----
//
// Each fixture below calls `entry` on a hand-built path and pins the
// exact column it picks. Removing one guard moves the pick, so the pin
// goes red: `chord_ok` turns the island pin red (the pick becomes
// (-5, 5)); `disc_cleared` turns the diagonal pin red (the pick becomes
// (4.571429, 3.285714)) and the arc pin red (the pick becomes
// (5.736036, 0.449231)); `moves_clear` turns the arc pin red (the pick
// becomes (2, 3)). The audit's combos flip the same pins: M1
// (`disc_cleared` + `chord_ok`) and M2 (all three) turn every pin red.

use super::super::descent::{Descent, Lvl};
use super::super::levels::Cert;
use crate::cl::MoveKind;
use crate::geo2d::{Loop, Point2, Region};

/// Tool radius; the motion's arc radius is twice this.
const TOOL_R: f64 = 4.0;
/// The level's floor: every cut and the whole column live at this Z.
const FLOOR: f64 = 0.0;
/// The clearance plane above the material.
const PLANE: f64 = 30.0;
/// Material top, for the level record the guards read.
const MAT_TOP: f64 = 10.0;

/// A rectangular region 80 by 50, with one round island hole when asked.
fn pin_region(island: Option<(f64, f64, f64)>) -> Region {
    let outer = Loop::new(vec![
        Point2::new(-40.0, -25.0),
        Point2::new(40.0, -25.0),
        Point2::new(40.0, 25.0),
        Point2::new(-40.0, 25.0),
    ])
    .unwrap();
    let mut loops = vec![outer];
    if let Some((cx, cy, r)) = island {
        let hole: Vec<Point2> = (0..128)
            .rev()
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 128.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect();
        loops.push(Loop::new(hole).unwrap());
    }
    Region::new(loops).unwrap()
}

/// The motion every fixture uses: tool radius `TOOL_R`, planar links.
fn pin_motion() -> Motion {
    Motion::new(PLANE, None, 1200.0, 300.0)
        .with_entry(Entry3D::Helix, 1.0)
        .with_arc_radius(2.0 * TOOL_R)
        .with_links(crate::links::Links::PLANAR, 2.0)
        .with_cleared_links(true)
}

/// One cut at the floor, the reentry pattern: rapid over the start,
/// plunge, feed the cut, rapid back to the plane.
fn pin_cut(b: &mut PathBuilder, from: (f64, f64), to: (f64, f64)) {
    b.push(MoveKind::Rapid, Point3::new(from.0, from.1, PLANE), None);
    b.push(MoveKind::Plunge, Point3::new(from.0, from.1, FLOOR), Some(300.0));
    b.push(MoveKind::Feed, Point3::new(to.0, to.1, FLOOR), Some(1200.0));
    b.push(MoveKind::Rapid, Point3::new(to.0, to.1, PLANE), None);
}

/// One arc cut at the floor: the same pattern, the feed is a circular
/// arc about `center`, travelling `ccw`.
fn pin_arc_cut(b: &mut PathBuilder, from: (f64, f64), to: (f64, f64), center: (f64, f64), ccw: bool) {
    b.push(MoveKind::Rapid, Point3::new(from.0, from.1, PLANE), None);
    b.push(MoveKind::Plunge, Point3::new(from.0, from.1, FLOOR), Some(300.0));
    b.push_arc(
        MoveKind::Feed,
        Point3::new(to.0, to.1, FLOOR),
        Some(1200.0),
        Point2::new(center.0, center.1),
        ccw,
    );
    b.push(MoveKind::Rapid, Point3::new(to.0, to.1, PLANE), None);
}

/// The level record of one certified region and one pass start.
fn pin_lvl<'a>(cert: &'a Cert<'a>, passes: &'a [Vec<Point2>], pass: &'a [Point2]) -> Lvl<'a> {
    Lvl {
        cen: cert,
        passes,
        pass,
        walk: None,
        mat_top: MAT_TOP,
        lift_mat_top: MAT_TOP,
    }
}

/// The island blocks every chord from the north cut, so the column takes
/// the south cut's near end (-8, -15). Remove `chord_ok` and the north
/// cut's near end (-5, 5), whose chord crosses the island, is admitted
/// first, and this pin goes red.
#[test]
fn the_island_keeps_the_column_off_the_north_cut() {
    let region = pin_region(Some((0.0, 0.0, 6.0)));
    let cert = Cert::Region(&region);
    let e = Point2::new(12.0, 0.0);
    let passes = vec![vec![e]];
    let pass = vec![e];
    let l = pin_lvl(&cert, &passes, &pass);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, PLANE));
    pin_cut(&mut b, (-12.0, 5.0), (-5.0, 5.0));
    pin_cut(&mut b, (-20.0, -15.0), (-8.0, -15.0));
    let m = pin_motion();
    let Some(Descent::Named(_, note)) = super::entry(&b, &l, e, FLOOR, PLANE, &m, "the island pin") else {
        panic!("no column");
    };
    assert_eq!(
        note,
        format!("entry: the island pin - down the cut column at (-8.000, -15.000) {CUT_COLUMN_TAIL}")
    );
}

/// The diagonal cut (2, 2) to (8, 5) has mid samples whose lattice-
/// rounded offsets leave the exact line, so the disc proof rejects every
/// mid and the column takes the near end (2, 2). The pass start stands on
/// the cut's perpendicular bisector, so both ends are equidistant and the
/// stable sort keeps the first-pushed end. Remove `disc_cleared` and the
/// mid (4.571429, 3.285714), closer than either end, is admitted, and
/// this pin goes red.
#[test]
fn the_disc_proof_keeps_the_column_off_the_diagonal_mids() {
    let region = pin_region(None);
    let cert = Cert::Region(&region);
    let e = Point2::new(5.0 + 5.0 / 5.0_f64.sqrt(), 3.5 - 10.0 / 5.0_f64.sqrt());
    let passes = vec![vec![e]];
    let pass = vec![e];
    let l = pin_lvl(&cert, &passes, &pass);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, PLANE));
    pin_cut(&mut b, (2.0, 2.0), (8.0, 5.0));
    pin_cut(&mut b, (-8.0, -14.0), (8.0, -14.0));
    let m = pin_motion();
    let Some(Descent::Named(_, note)) = super::entry(&b, &l, e, FLOOR, PLANE, &m, "the diagonal pin") else {
        panic!("no column");
    };
    assert_eq!(
        note,
        format!("entry: the diagonal pin - down the cut column at (2.000, 2.000) {CUT_COLUMN_TAIL}")
    );
}

/// The arc cut (6, -3) to (8, 6) about centre (16, -0.5) crosses the
/// chord from the near end (2, 3) of the straight cut: that end passes
/// the disc proof, but with the descent its chord crosses the prior arc,
/// so the column moves on to (20, -8). Every sample of the arc itself
/// fails the disc proof, so the arc seeds no closer column. Remove
/// `moves_clear` and the blocked (2, 3) is taken, and this pin goes red.
#[test]
fn the_arc_cut_blocks_the_near_column_and_the_column_moves_on() {
    let region = pin_region(None);
    let cert = Cert::Region(&region);
    let e = Point2::new(12.0, 0.0);
    let passes = vec![vec![e]];
    let pass = vec![e];
    let l = pin_lvl(&cert, &passes, &pass);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, PLANE));
    pin_cut(&mut b, (-10.0, 3.0), (2.0, 3.0));
    pin_cut(&mut b, (20.0, -12.0), (20.0, -8.0));
    pin_arc_cut(&mut b, (6.0, -3.0), (8.0, 6.0), (16.0, -0.5), false);
    let m = pin_motion();
    let Some(Descent::Named(_, note)) = super::entry(&b, &l, e, FLOOR, PLANE, &m, "the arc pin") else {
        panic!("no column");
    };
    assert_eq!(
        note,
        format!("entry: the arc pin - down the cut column at (20.000, -8.000) {CUT_COLUMN_TAIL}")
    );
}