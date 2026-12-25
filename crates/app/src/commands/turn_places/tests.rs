//! #8412: Operation places before and after a turn, from our setup frame rules.

use super::{carry_points, holes::Recognised};
use crate::drilling::{CrossHole, Hole};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::TypedHole;
use crate::operation::{
    CornerReliefChoice, CornerReliefOverride, EdgeFollow, JetTabsOp, OpParams, OpType,
    TabOverrideOp, Tilt, WireFourAxis, WireSyncPair, WireTabs, seed_params,
};
use crate::path_picks::PathPick;
use crate::schema::Location;

fn turn(angles: [f64; 3]) -> Location {
    Location {
        pos: Point3::new(10.0, -2.0, 5.0),
        rot: crate::setup_align::rotation_from_angles(angles).expect("finite angles"),
    }
}

fn quarter() -> Location {
    turn([0.0, 0.0, 90.0])
}

fn check(at: Point2, x: f64, y: f64) {
    assert!((at.x - x).hypot(at.y - y) < 1e-8, "{at:?} should be ({x}, {y})");
}

fn through() -> Hole {
    Hole { xy: Point2::new(3.0, 4.0), radius: 3.0, entry_z: 0.0, floor_z: -8.0, through: true, stepped: false }
}

#[test]
fn a_blind_floor_stepped_mouth_or_boss_cannot_turn_into_an_entry() {
    let flip = turn([180.0, 0.0, 0.0]);
    for (kind, source) in [
        (OpType::Drill, Hole { through: false, ..through() }),
        (OpType::Bore, Hole { stepped: true, ..through() }),
        (OpType::Thread, through()),
    ] {
        let mut p = seed_params(kind.ordinal());
        let listed = match &mut p {
            OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } => holes,
            OpParams::Thread { holes, external, .. } => {
                *external = true;
                holes
            }
            _ => panic!("a hole list"),
        };
        // Even a list marked through cannot override the source mouth.
        *listed = vec![through()];
        let found = Recognised(vec![source], vec![]);
        let before = p.clone();
        assert!(!found.carry(&mut p, flip), "{kind:?}");
        assert_eq!(p, before);
        assert!(found.carry(&mut p, quarter()), "same mouth remains accessible for {kind:?}");
    }
}

fn radial_drill() -> (OpParams, CrossHole) {
    let hole = CrossHole {
        origin: Point3::new(1.0, 3.0, 4.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -8.0,
        through: false,
    };
    let mut p = seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, cross, .. } = &mut p else { panic!("drill") };
    holes.clear();
    *cross = vec![hole];
    (p, hole)
}

#[test]
fn a_radial_drill_carries_the_mouth_and_plunge_direction() {
    let (mut p, hole) = radial_drill();
    assert!(Recognised(vec![], vec![hole]).carry(&mut p, quarter()));
    let OpParams::Drill { cross, .. } = p else { panic!("drill") };
    assert_eq!(cross.len(), 1);
    let moved = cross[0];
    check(Point2::new(moved.origin.x, moved.origin.y), 7.0, -1.0);
    assert!((moved.origin.z - 9.0).abs() < 1e-8);
    check(Point2::new(moved.dir.x, moved.dir.y), 0.0, -1.0);
    assert!(moved.dir.z.abs() < 1e-8);
    assert_eq!(moved, CrossHole { origin: moved.origin, dir: moved.dir, ..hole });
}

#[test]
fn a_radial_drill_needs_a_known_mouth_and_an_x_or_y_axis() {
    let (mut p, hole) = radial_drill();
    let found = Recognised(vec![], vec![hole]);
    assert!(!found.carry(&mut p.clone(), turn([0.0, 90.0, 0.0])));
    assert!(!found.carry(&mut p.clone(), turn([0.0, 0.0, 45.0])));
    let elsewhere = CrossHole { origin: Point3::new(1.0, 3.0, 8.0), ..hole };
    assert!(!Recognised(vec![], vec![elsewhere]).carry(&mut p, quarter()));
}

#[test]
fn a_sideways_turn_of_a_drill_with_a_2d_start_is_refused_by_name() {
    let mut op = super::Operation {
        tool: "DR-0600".into(),
        src: super::SrcRef::Stock,
        params: seed_params(OpType::Drill.ordinal()),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("drill") };
    *holes = vec![through()];
    op.params.path_picks_mut().expect("drill order").start.push(PathPick::xy(through().xy));
    let sideways = turn([90.0, 0.0, 0.0]);
    let before = op.clone();
    let found = Recognised(vec![through()], vec![]);
    let why = super::carry("Cut", &mut op, &mut Vec::new(), sideways, &found).expect_err("no height");
    assert!(why.to_string().contains("Cut"), "{why}");
    assert_eq!(op, before);
}

#[test]
fn start_and_exit_follow_the_part_and_keep_their_height_choice() {
    for kind in [OpType::Contour, OpType::Chamfer2D, OpType::Drill, OpType::Face, OpType::Offset2D] {
        let mut p = seed_params(kind.ordinal());
        let picks = p.path_picks_mut().expect("a path");
        picks.start.push(PathPick::xy(Point2::new(3.0, 4.0)));
        picks.exit.push(PathPick::xy(Point2::new(7.0, 6.0)));
        carry_points(&mut p, quarter()).expect("a turn in the plane");
        let picks = p.path_picks();
        check(picks.start[0].xy, 6.0, 1.0);
        check(picks.exit[0].xy, 4.0, 5.0);
        assert!(picks.start[0].z.is_none() && picks.exit[0].z.is_none());
    }
    let mut p = seed_params(OpType::Finish3D.ordinal());
    p.path_picks_mut().expect("3D path").start.push(PathPick { xy: Point2::new(3.0, 4.0), z: Some(-7.0) });
    carry_points(&mut p, quarter()).expect("a point with Z");
    let start = p.path_picks().start[0];
    check(start.xy, 6.0, 1.0);
    assert!((start.z.expect("Z follows") + 2.0).abs() < 1e-8);
}

#[test]
fn tabs_alone_follow_the_plane_and_refuse_a_sideways_plane() {
    let mut p = seed_params(OpType::Contour.ordinal());
    p.path_picks_mut().expect("contour").tabs.push(PathPick::xy(Point2::new(3.0, 4.0)));
    carry_points(&mut p, quarter()).expect("turn in plane");
    check(p.path_picks().tabs[0].xy, 6.0, 1.0);
    assert!(carry_points(&mut p, turn([90.0, 0.0, 0.0])).is_err());
}

#[test]
fn slot_ends_and_circular_centre_follow_a_quarter_turn() {
    for kind in [OpType::Slot, OpType::TrochoidalSlot] {
        let mut p = seed_params(kind.ordinal());
        let ends = |p: &OpParams| match p {
            OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => (*a, *b),
            _ => panic!("a slot"),
        };
        let (a, b) = ends(&p);
        carry_points(&mut p, quarter()).expect("slot in plane");
        let (first, last) = ends(&p);
        check(first, 10.0 - a.y, a.x - 2.0);
        check(last, 10.0 - b.y, b.x - 2.0);
    }
    let mut p = seed_params(OpType::Circular.ordinal());
    let OpParams::Circular { center, .. } = &mut p else { panic!("circular") };
    *center = Point2::new(3.0, 4.0);
    carry_points(&mut p, quarter()).expect("centre in plane");
    let OpParams::Circular { center, .. } = p else { panic!("circular") };
    check(center, 6.0, 1.0);
}

#[test]
fn a_probe_index_or_typed_entry_needs_a_new_choice() {
    let mut probe = seed_params(OpType::Probe.ordinal());
    assert!(carry_points(&mut probe, quarter()).is_err());
    let mut face = seed_params(OpType::Face.ordinal());
    *face.tilt_slot().expect("index") = Some(Tilt { basis_version: 1, a_deg: 30.0, b_deg: 0.0, origin: [1.0; 3] });
    assert!(carry_points(&mut face, quarter()).is_err());
    let mut p = seed_params(OpType::Pocket.ordinal());
    let approach = &mut p.links_mut().expect("pocket links").approach;
    approach.predrilled = true;
    approach.typed_hole = Some(TypedHole { x: 2.0, y: 3.0, diameter: 10.0, bottom_z: -10.0, exists: true });
    assert!(carry_points(&mut p, quarter()).is_err());
}

#[test]
fn a_specific_corner_or_kept_edge_cannot_stay_at_its_old_place() {
    let mut p = seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { corner_relief, .. } = &mut p else { panic!("pocket") };
    corner_relief.overrides.push(CornerReliefOverride { at: Point2::new(3.0, 4.0), choice: CornerReliefChoice::Dogbone });
    assert!(carry_points(&mut p, quarter()).is_err());
    let mut p = seed_params(OpType::Trace.ordinal());
    let OpParams::Trace { edge, .. } = &mut p else { panic!("trace") };
    *edge = Some(EdgeFollow { keep: Some([[1.0, 2.0], [3.0, 4.0]]), ..Default::default() });
    assert!(carry_points(&mut p, turn([180.0, 0.0, 0.0])).is_err());
}

#[test]
fn sheet_tabs_overrides_and_suppressions_need_new_choices() {
    for kind in [OpType::WaterjetProfile, OpType::LaserProfile, OpType::PlasmaProfile] {
        for t in [
            JetTabsOp { count: 1, width: 1.0, at: vec![[1.0, 3.0]], ..Default::default() },
            JetTabsOp { overrides: vec![TabOverrideOp { near: [1.0, 3.0], auto: None }], ..Default::default() },
            JetTabsOp { suppress: vec![[1.0, 3.0]], ..Default::default() },
        ] {
            let mut p = seed_params(kind.ordinal());
            match &mut p {
                OpParams::WaterjetProfile(o) => o.tabs = Some(t),
                OpParams::LaserProfile(o) => o.tabs = Some(t),
                OpParams::PlasmaProfile(o) => o.tabs = Some(t),
                _ => panic!("sheet profile"),
            }
            assert!(carry_points(&mut p, quarter()).is_err(), "{kind:?}");
        }
    }
}

#[test]
fn wire_exit_follows_a_turn_in_the_plane() {
    let mut p = seed_params(OpType::WireContour.ordinal());
    p.path_picks_mut().expect("wire path").exit.push(PathPick::xy(Point2::new(3.0, 4.0)));
    carry_points(&mut p, quarter()).expect("wire exit");
    check(p.path_picks().exit[0].xy, 6.0, 1.0);
}

#[test]
fn wire_tabs_and_sync_points_need_new_choices() {
    let mut p = seed_params(OpType::WireContour.ordinal());
    let OpParams::WireContour(w) = &mut p else { panic!("wire") };
    w.tabs = Some(WireTabs { at: vec![[1.0, 3.0]], ..Default::default() });
    assert!(carry_points(&mut p, quarter()).is_err());
    let OpParams::WireContour(w) = &mut p else { panic!("wire") };
    w.tabs = None;
    w.four_axis = Some(WireFourAxis {
        sync: vec![WireSyncPair { upper: Some([1.0, 3.0]), lower: Some([1.0, 4.0]) }],
        ..Default::default()
    });
    assert!(carry_points(&mut p, quarter()).is_err());
}

#[test]
fn an_undercut_arc_changes_hand_when_the_part_flips() {
    let mut p = seed_params(OpType::SlotUndercut.ordinal());
    let OpParams::SlotUndercut(s) = &mut p else { panic!("undercut") };
    s.a = Point2::new(1.0, 3.0);
    s.b = Point2::new(2.0, 4.0);
    s.bulge = 0.25;
    carry_points(&mut p, turn([180.0, 0.0, 0.0])).expect("a flip");
    let OpParams::SlotUndercut(s) = p else { panic!("undercut") };
    check(s.a, 11.0, -5.0);
    check(s.b, 12.0, -6.0);
    assert!((s.bulge + 0.25).abs() < 1e-8);
}

#[test]
fn a_sinker_needs_a_new_electrode_place() {
    for kind in [OpType::SinkerBurn, OpType::SinkerSideBurn] {
        let mut p = seed_params(kind.ordinal());
        assert!(carry_points(&mut p, quarter()).is_err());
    }
}

#[test]
fn a_turning_pick_keeps_its_radius_and_follows_an_axial_move() {
    let mut p = seed_params(OpType::Facing.ordinal());
    p.path_picks_mut().expect("lathe path").start.push(PathPick { xy: Point2::new(8.0, 0.0), z: Some(-7.0) });
    let delta = Location { pos: Point3::new(0.0, 0.0, 5.0), ..Default::default() };
    carry_points(&mut p, delta).expect("a move along Z");
    let start = p.path_picks().start[0];
    check(start.xy, 8.0, 0.0);
    assert!((start.z.expect("Z follows") + 2.0).abs() < 1e-8);
}

/// #8412: Moving the part without rotating it carries the origin of the
/// indexed face. Its tool direction and the coordinates in its plane stay.
#[test]
fn a_tilted_face_follows_a_translation_but_refuses_a_turn() {
    let mut p = seed_params(OpType::Face.ordinal());
    let tilt = Tilt { a_deg: -90.0, b_deg: 0.0, origin: [0.0, 0.0, 3.0], basis_version: 1 };
    *p.tilt_slot().expect("Face supports a tilted plane") = Some(tilt);
    let mut expected = p.clone();
    *expected.tilt_slot().expect("Face") = Some(Tilt { origin: [0.0, 6.0, 3.0], ..tilt });
    let shift = Location { pos: Point3::new(0.0, 6.0, 0.0), ..Default::default() };
    carry_points(&mut p, shift).expect("translation keeps the tool direction");
    assert_eq!(p, expected);
    assert!(carry_points(&mut p, quarter()).is_err());
    assert_eq!(p, expected, "the refused turn leaves the plane in place");
}

fn actions(p: &mut OpParams) -> &mut Vec<crate::sheet::rules::ActionPoint> {
    match p {
        OpParams::WaterjetProfile(o) => &mut o.rules.actions,
        OpParams::LaserProfile(o) => &mut o.rules.actions,
        OpParams::PlasmaProfile(o) => &mut o.rules.actions,
        _ => panic!("a sheet kind"),
    }
}

/// #8412: an action point of each sheet kind follows a turn in the plane
/// and refuses a flip by name.
#[test]
fn sheet_action_points_follow_a_turn_and_refuse_a_flip() {
    for kind in [OpType::WaterjetProfile, OpType::LaserProfile, OpType::PlasmaProfile] {
        let mut p = seed_params(kind.ordinal());
        actions(&mut p).push(crate::sheet::rules::ActionPoint { at: Point2::new(4.0, 2.0), length: 5.0, feed: 0.5, thc_lock: false, signal: None });
        assert!(carry_points(&mut p.clone(), turn([180.0, 0.0, 0.0])).is_err(), "{kind:?}");
        carry_points(&mut p, quarter()).expect("a turn in the plane");
        check(actions(&mut p)[0].at, 8.0, 2.0);
    }
}

/// #8412: the axial window of a Rotary Guided is two stations along the axis,
/// read from the work offset: a turn or a move would cut another stretch.
#[test]
fn an_axial_window_needs_setting_again_and_the_whole_length_does_not() {
    let shift = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Default::default() };
    for delta in [shift, quarter(), turn([0.0, 0.0, 180.0])] {
        let mut p = seed_params(OpType::RotaryGuided.ordinal());
        carry_points(&mut p, delta).expect("the whole length has no station");
        assert!(!super::stores_places(&p));
        let OpParams::RotaryGuided { axial_window, .. } = &mut p else { panic!("Rotary Guided") };
        *axial_window = Some([2.0, 12.0]);
        let why = carry_points(&mut p, delta).expect_err("the window");
        assert!(why.contains("axial window"), "{why}");
        assert!(super::stores_places(&p), "an older turned project waits for a review");
    }
}
