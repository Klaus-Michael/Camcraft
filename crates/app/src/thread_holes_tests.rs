//! Pins of the thread-to-hole match (#6374, S4): same axis, overlapping
//! extent, an upright axis only. Hand-made threads and holes.

use super::*;
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::modeled_threads::ModeledThread;
use camcraft_geometry::thread_scan::{FoundThread, ScanHand};

fn thread(id: u32, xy: Option<[f64; 2]>, z: Option<[f64; 2]>) -> ThreadAt {
    ThreadAt { id, label: "M8x1.25".to_owned(), state: "not_replaceable", cause: String::new(), xy, z, major_mm: 8.17, minor_mm: 6.78, replaced: false }
}

fn hole(x: f64, y: f64, floor_z: f64, entry_z: f64) -> Hole {
    Hole { xy: Point2::new(x, y), radius: 3.39, entry_z, floor_z, through: true, stepped: false }
}

#[test]
fn a_hole_on_the_axis_with_an_overlapping_extent_holds_the_thread() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)), vec![0]);
    assert_eq!(held_by(&t, &hole(10.05, 20.0, 5.0, 15.0)), vec![0], "inside the axis tolerance");
}

#[test]
fn a_hole_off_the_axis_does_not_hold_the_thread() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert!(held_by(&t, &hole(10.2, 20.0, 0.0, 15.0)).is_empty());
    assert!(held_by(&t, &hole(10.0, 19.8, 0.0, 15.0)).is_empty());
}

#[test]
fn a_hole_above_or_below_the_thread_does_not_hold_it() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert!(held_by(&t, &hole(10.0, 20.0, 16.0, 30.0)).is_empty(), "wholly above");
    assert!(held_by(&t, &hole(10.0, 20.0, -30.0, -1.0)).is_empty(), "wholly below");
}

#[test]
fn a_thread_with_no_upright_axis_is_held_by_no_hole() {
    let t = [thread(0, None, None)];
    assert!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)).is_empty());
}

#[test]
fn two_threads_on_one_axis_are_both_named() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 6.0])), thread(1, Some([10.0, 20.0]), Some([8.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)), vec![0, 1]);
}

fn found(origin: [f64; 3], dir: [f64; 3]) -> ModeledThread {
    ModeledThread::new(
        0,
        FoundThread {
            solid: 0,
            axis_origin: origin,
            axis_dir: dir,
            major_mm: 8.17,
            minor_mm: 6.78,
            bottom: 0.0,
            top: 15.0,
            through: true,
            ends: ["open".to_owned(), "open".to_owned()],
            pitch_mm: Some(1.25),
            starts: 1,
            hand: Some(ScanHand::Right),
            flank_deg: Some(60.0),
            turns: Some(12.0),
            root_width_mm: Some(0.16),
            crest_width_mm: Some(0.3),
            causes: Vec::new(),
            not_replaceable: None,
            unverified: Vec::new(),
            thread_facets: Vec::new(),
            end_facets: Vec::new(),
        },
    )
}

const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

#[test]
fn an_upright_axis_gives_its_position_and_extent_in_the_pose_frame() {
    let t = at(&found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]), Point3::new(10.0, 20.0, 30.0), IDENTITY, false);
    assert_eq!(t.xy, Some([15.0, 26.0]));
    assert_eq!(t.z, Some([31.0, 46.0]));
    assert_eq!((t.label.as_str(), t.state), ("M8x1.25", "ready"));
}

#[test]
fn a_leaning_axis_gives_no_position() {
    let t = at(&found([5.0, 6.0, 1.0], [0.0, 0.5, 0.866]), Point3::ZERO, IDENTITY, false);
    assert_eq!((t.xy, t.z), (None, None));
}

#[test]
fn a_downward_axis_gives_the_same_extent() {
    let t = at(&found([5.0, 6.0, 15.0], [0.0, 0.0, -1.0]), Point3::ZERO, IDENTITY, false);
    assert_eq!(t.z, Some([0.0, 15.0]));
}

fn near(a: Option<[f64; 2]>, b: [f64; 2]) -> bool {
    a.is_some_and(|a| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9)
}

#[test]
fn the_axis_tolerance_is_a_tenth_of_a_millimetre() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.09, 20.0, 0.0, 15.0)), vec![0], "0.09 mm off holds");
    assert!(held_by(&t, &hole(10.11, 20.0, 0.0, 15.0)).is_empty(), "0.11 mm off does not");
    assert!(held_by(&t, &hole(10.0, 19.89, 0.0, 15.0)).is_empty(), "the same on Y");
}

#[test]
fn the_extent_slack_is_five_hundredths_of_a_millimetre() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.0, 20.0, 15.04, 30.0)), vec![0], "a hole that starts 0.04 mm above still touches");
    assert!(held_by(&t, &hole(10.0, 20.0, 15.06, 30.0)).is_empty(), "0.06 mm above does not");
    assert_eq!(held_by(&t, &hole(10.0, 20.0, -30.0, -0.04)), vec![0], "the same below");
    assert!(held_by(&t, &hole(10.0, 20.0, -30.0, -0.06)).is_empty());
}

#[test]
fn a_small_lean_is_not_upright_and_a_tiny_one_is() {
    let lean = |y: f64| at(&found([5.0, 6.0, 1.0], [0.0, y, 1.0]), Point3::ZERO, IDENTITY, false);
    assert_eq!(lean(0.05).xy, None, "about 3 degrees: no axial hole holds it");
    assert!(lean(0.0005).xy.is_some(), "a rounding lean stays upright");
}

#[test]
fn the_pose_rotation_turns_the_axis_position_and_the_extent() {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let turned = at(&found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]), Point3::ZERO, [0.0, 0.0, s, s], false);
    assert!(near(turned.xy, [-6.0, 5.0]), "a quarter turn about Z: {:?}", turned.xy);
    let flipped = at(&found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]), Point3::new(10.0, 20.0, 30.0), [1.0, 0.0, 0.0, 0.0], false);
    assert!(near(flipped.xy, [15.0, 14.0]), "{:?}", flipped.xy);
    let z = flipped.z.expect("upright");
    assert!((z[0] - 14.0).abs() < 1e-9 && (z[1] - 29.0).abs() < 1e-9, "turned upside down: {z:?}");
}

#[test]
fn an_incomplete_scan_makes_every_find_not_replaceable() {
    let m = found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]);
    assert_eq!(m.state_cause(true, None), ("ready", String::new()));
    let (state, cause) = m.state_cause(true, Some("a solid is over the face budget"));
    assert_eq!(state, "not_replaceable");
    assert_eq!(cause, "threads not checked: a solid is over the face budget");
    let (state, cause) = m.state_cause(false, None);
    assert_eq!((state, cause.as_str()), ("not_replaceable", "model changed since detection"), "list_threads says so for a void range");
    let mut own = found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]);
    own.found.not_replaceable = Some("cut by another feature".to_owned());
    let (_, cause) = own.state_cause(false, Some("a solid is over the face budget"));
    assert_eq!(cause, "cut by another feature", "the cause of the find itself comes first");
}

#[test]
fn a_find_without_profile_widths_or_in_a_fixture_is_not_replaceable_for_a_reason() {
    use crate::thread_callouts::replace_blocker;
    let t = found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]);
    assert_eq!(replace_blocker(&t, true, None, false), None);
    assert!(replace_blocker(&t, true, None, true).is_some_and(|w| w.contains("fixture")));
    // An older record has no profile: replace_threads would refuse it, so the readout says so.
    let edits: [fn(&mut FoundThread); 3] = [|f| f.root_width_mm = None, |f| f.crest_width_mm = None, |f| f.pitch_mm = None];
    for clear in edits {
        let mut old = found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]);
        clear(&mut old.found);
        let old = ModeledThread::new(old.id, old.found);
        assert!(replace_blocker(&old, true, None, false).is_some(), "{:?}", old.found);
    }
}
