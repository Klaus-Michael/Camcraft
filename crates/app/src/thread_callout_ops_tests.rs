//! Pins of the callout clause (#6374, S6b) on hand-made cuts: what an
//! operation cuts, which thread a hole stands on, and what is no mismatch.

use super::*;
use crate::geo2d::Point2;
use crate::machining2d::ThreadPasses;
use crate::operation::Height;
use camcraft_tools::thread_table::ThreadSpec;

const M8: ThreadSpec = ThreadSpec { major_mm: 8.0, pitch_mm: 1.25, hand: ThreadHand::Right, name: None };

/// The M8x1.25 of a 5 mm plate at (26, 12).
fn m8() -> Placed {
    Placed {
        model: "part".to_owned(),
        callout: ThreadCallout { id: 0, spec: M8, tap_drill_mm: 6.8 },
        origin: Point3::new(26.0, 12.0, 0.0),
        dir: Point3::new(0.0, 0.0, 1.0),
        bottom: 0.0,
        top: 5.0,
    }
}

fn mill() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "TM-0600-P125").expect("a thread mill").1
}

fn thread(radius: f64, external: bool, starts: u8) -> OpParams {
    OpParams::Thread {
        break_through: None,
        clearance_z: Height::fixed(15.0),
        retract_z: None,
        top_z: Height::fixed(7.0),
        bottom_z: None,
        infeed: 0.25,
        feed: 300.0,
        plunge_feed: 150.0,
        climb: true,
        holes: vec![Hole { xy: Point2::new(26.0, 12.0), radius, entry_z: 5.0, floor_z: 0.0, through: true, stepped: false }],
        pitch: None,
        hand: crate::cl::ThreadHand::Right,
        external,
        passes: ThreadPasses { starts, ..ThreadPasses::default() },
        insert: None,
        picks: Default::default(),
    }
}

/// What the clause says of the one cut of `params` with `tool`.
fn said(tool: &Tool, params: &OpParams) -> Option<String> {
    let cuts = cuts(tool, params, &Toolpath::default());
    assert_eq!(cuts.len(), 1);
    mismatch("Mill", &cuts[0], &m8())
}

#[test]
fn two_starts_and_another_form_are_held_though_the_size_fits() {
    assert_eq!(said(&mill(), &thread(basic_minor(&M8) / 2.0, false, 1)), None);
    let two = said(&mill(), &thread(basic_minor(&M8) / 2.0, false, 2)).unwrap_or_default();
    assert!(two.contains("a multi-start thread") && two.contains("8x1.25"), "{two}");
    // The hole radius that gives the 55 degree mill the 8 mm major diameter.
    let whitworth = Tool { thread_form: ThreadForm::Whitworth55, ..mill() };
    let form = said(&whitworth, &thread(4.0 - ThreadForm::Whitworth55.depth(1.25, false), false, 1)).unwrap_or_default();
    assert!(form.contains("another thread form"), "{form}");
}

#[test]
fn an_external_thread_is_not_the_thread_of_a_hole() {
    let none = Toolpath::default();
    assert_eq!(cuts(&mill(), &thread(3.4, false, 1), &none).len(), 1);
    assert!(cuts(&mill(), &thread(3.4, true, 1), &none).is_empty());
}

#[test]
fn a_hole_stands_on_the_thread_only_where_they_share_a_length() {
    let holds = |x: f64, entry: f64, floor: f64| m8().holds(Point3::new(x, 12.0, entry), Point3::new(x, 12.0, floor));
    assert!(holds(26.0, 5.0, 0.0) && holds(26.0, 12.0, 4.0) && holds(26.0, 1.0, -6.0));
    assert!(!holds(26.0, 12.0, 5.0), "it ends where the thread starts");
    assert!(!holds(26.0, 0.0, -6.0), "it starts where the thread ends");
    assert!(!holds(26.2, 5.0, 0.0), "off the axis");
}

#[test]
fn a_bore_is_stated_only_where_every_callout_of_the_hole_agrees() {
    let h = Hole { xy: Point2::new(26.0, 12.0), radius: basic_minor(&M8) / 2.0, entry_z: 12.0, floor_z: 0.0, through: true, stepped: false };
    let second = |tap_drill_mm: f64, spec: ThreadSpec| Placed { bottom: 7.0, top: 12.0, callout: ThreadCallout { id: 1, spec, tap_drill_mm }, ..m8() };
    assert_eq!(stated_bore(&[m8()], &h), Some(3.4));
    assert_eq!(stated_bore(&[m8(), second(6.8, M8)], &h), Some(3.4));
    assert_eq!(stated_bore(&[m8(), second(6.9, M8)], &h), None, "two bores");
    assert_eq!(stated_bore(&[m8(), second(6.8, ThreadSpec { hand: ThreadHand::Left, ..M8 })], &h), None, "two threads");
    // A bore inside the minor circle of its thread is not stated.
    let narrow = Placed { callout: ThreadCallout { id: 0, spec: M8, tap_drill_mm: 6.6 }, ..m8() };
    assert_eq!(stated_bore(&[narrow], &h), None);
}

/// A tap path in the hole at (26, 12): down from `r` to `bottom` and back.
fn tapped(r: f64, bottom: f64) -> Toolpath {
    let p = |z: f64| Point3::new(26.0, 12.0, z);
    let over = Point3::new(60.0, 12.0, -40.0);
    Toolpath {
        moves: vec![
            Move::new(MoveKind::Rapid, p(90.0), p(r), None),
            Move::new(MoveKind::Feed, p(r), p(bottom), Some(500.0)),
            Move::new(MoveKind::Feed, p(bottom), p(r), Some(500.0)),
            Move::new(MoveKind::Feed, over, over, Some(500.0)), // another hole
        ],
        ..Toolpath::default()
    }
}

#[test]
fn a_cut_stands_where_the_path_drives_it_not_where_the_hole_was_stored() {
    let (a, b) = (Point3::new(26.0, 12.0, 7.0), Point3::new(26.0, 12.0, 6.0));
    let cut = |r: f64, bottom: f64, major: f64| Cut {
        a,
        b,
        driven: driven(&tapped(r, bottom), a, b, AXIS_MATCH_MM, None),
        major,
        pitch: 1.25,
        hand: ThreadHand::Right,
        odd: None,
    };
    let at = |c: &Cut| c.driven.map(|(t, f)| (t.z, f.z));
    assert_eq!(at(&cut(8.0, 0.0, 8.0)), Some((8.0, 0.0)));
    assert!(cut(8.0, 0.0, 8.0).meets(&m8()), "a stated bottom takes the tap through the thread below");
    assert!(!cut(8.0, 5.5, 8.0).meets(&m8()), "it stops over the thread");
    assert!(!cut(8.0, 0.0, 6.0).meets(&m8()), "an M6 tap goes through the bore of the M8 and cuts nothing");
    // In its own hole a thread that is too small is still another thread.
    assert!(Cut { a: Point3::new(26.0, 12.0, 5.0), b: Point3::new(26.0, 12.0, 0.0), ..cut(8.0, 0.0, 6.0) }.meets(&m8()));
    // No move of the path in the hole: the hole as stored.
    let none = driven(&Toolpath::default(), a, b, AXIS_MATCH_MM, None);
    assert!(none.is_none() && !Cut { driven: none, ..cut(8.0, 0.0, 8.0) }.meets(&m8()));
    let copy = cut(8.0, 0.0, 8.0).shifted([-16.0, 0.0, 0.0]);
    assert!(!copy.meets(&m8()) && copy.a.x == 10.0);
}

#[test]
fn a_thread_mill_cuts_over_its_arcs_and_its_teeth_not_over_its_approach() {
    let p = |x: f64, z: f64| Point3::new(26.0 + x, 12.0, z);
    let path = Toolpath {
        moves: vec![
            Move::new(MoveKind::Feed, p(0.0, 20.0), p(0.0, -1.0), Some(300.0)),
            Move::new(MoveKind::Feed, p(1.0, -1.0), p(1.0, 0.25), Some(300.0)).with_arc(Point2::new(26.0, 12.0), true),
        ],
        ..Toolpath::default()
    };
    let at = driven(&path, p(0.0, 5.0), p(0.0, 0.0), 4.0, Some(3.75)).map(|(t, f)| (t.z, f.z));
    assert_eq!(at, Some((4.0, -1.0)));
}
