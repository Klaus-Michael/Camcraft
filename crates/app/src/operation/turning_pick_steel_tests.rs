//! Unit pins of the turning pick-link and footprint steel laws (#8352).

use super::*;
use crate::cl::PathBuilder;
use crate::geometry::Point3;
use crate::operation::Height;
use crate::path_picks::{PathPick, PathPicks};

fn insert() -> Tool {
    crate::tools::catalog().into_iter().find(|(name, _)| *name == "TN-1600-0R8").unwrap().1
}

fn finish() -> OpParams {
    OpParams::ProfileFinish {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        top_z: Height::fixed(40.0),
        bottom_z: Height::fixed(0.0),
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    }
}

/// A jaw box radially `r0..r1` on the tool's side (`side` 1) or the
/// far side (-1), stations `s0..s1`, 5 mm either side of the plane.
fn jaw(f: &Frame, side: f64, r: (f64, f64), s: (f64, f64)) -> FixtureBox {
    slab(f, side, r, s, (-5.0, 5.0))
}

/// [`jaw`] spanning `w0..w1` across the tool's plane.
fn slab(f: &Frame, side: f64, (r0, r1): (f64, f64), (s0, s1): (f64, f64), (w0, w1): (f64, f64)) -> FixtureBox {
    let o = f.point(0.0, 0.0);
    let u = f.point(1.0, 0.0);
    let a = f.point(0.0, 1.0);
    let (u, a) = ([u.x - o.x, u.y - o.y, u.z - o.z], [a.x - o.x, a.y - o.y, a.z - o.z]);
    let n = [u[1] * a[2] - u[2] * a[1], u[2] * a[0] - u[0] * a[2], u[0] * a[1] - u[1] * a[0]];
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for k in 0..8 {
        let (r, s, w) = (if k & 1 == 0 { r0 } else { r1 }, if k & 2 == 0 { s0 } else { s1 }, if k & 4 == 0 { w0 } else { w1 });
        let p = f.point(side * r, s);
        let q = [p.x + n[0] * w, p.y + n[1] * w, p.z + n[2] * w];
        for j in 0..3 {
            lo[j] = lo[j].min(q[j]);
            hi[j] = hi[j].max(q[j]);
        }
    }
    FixtureBox { min: Point3::new(lo[0], lo[1], lo[2]), max: Point3::new(hi[0], hi[1], hi[2]) }
}

#[test]
fn the_footprint_reaches_a_nose_radius_below_the_path_and_revolves_turning_steel() {
    // #8352: a rapid down to the nose centre at station 5 (nose 0.8,
    // so its lowest point at 4.2), then a feed in.
    let part = crate::geometry::cylinder(40.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let path = down_and_in(&f);
    let (tool, p) = (insert(), finish());
    let run = |turning: &[FixtureBox], fixed: &[FixtureBox]| footprint_hits(&p, &path, &part.facets, &tool, (turning, fixed)).unwrap();
    // Both moves sweep the nose band: the rapid named as a rapid.
    let struck = vec![
        Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid },
        Warning::FixtureHit { at: 1, fixture_part: FixturePart::Flute },
    ];
    // Jaws r 22..34 ending at station 4.5: under the centre, inside the nose.
    let near = jaw(&f, 1.0, (22.0, 34.0), (-20.0, 4.5));
    assert_eq!(run(&[near], &[]), struck);
    // Ending at 4.1: clear of the nose's lowest point.
    assert!(run(&[jaw(&f, 1.0, (22.0, 34.0), (-20.0, 4.1))], &[]).is_empty());
    // The same jaws on the far side: struck while they turn with the
    // part, clear when they stand.
    let far = jaw(&f, -1.0, (22.0, 34.0), (-20.0, 4.5));
    assert_eq!(run(&[far], &[]), struck);
    assert!(run(&[], &[far]).is_empty());
    assert_eq!(run(&[], &[near]), struck);
    // A move off the turning plane is refused by name.
    let mut b = PathBuilder::new(f.point(26.6, 60.0));
    b.push(MoveKind::Rapid, Point3::new(f.point(26.6, 5.0).x + 3.0, f.point(26.6, 5.0).y + 3.0, f.point(26.6, 5.0).z), None);
    let off = b.finish();
    let e = footprint_hits(&p, &off, &part.facets, &tool, (&[near], &[])).unwrap_err();
    assert!(e.contains("move 0 leaves the turning plane"), "{e}");
}

/// The first test's path: a rapid down to the nose centre at station
/// 5, then a feed in.
fn down_and_in(f: &Frame) -> Toolpath {
    let mut b = PathBuilder::new(f.point(26.6, 60.0));
    b.push(MoveKind::Rapid, f.point(26.6, 5.0), None);
    b.push(MoveKind::Feed, f.point(20.5, 5.0), Some(150.0));
    b.finish()
}

#[test]
fn every_chord_of_an_arc_and_the_reach_across_the_plane_are_judged() {
    let part = crate::geometry::cylinder(40.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let (tool, p) = (insert(), finish());
    let run = |path: &Toolpath, turning: &[FixtureBox], fixed: &[FixtureBox]| footprint_hits(&p, path, &part.facets, &tool, (turning, fixed)).unwrap();
    // A quarter fillet from (r 20, s 10) down to (r 25, s 5) in the
    // tool's plane: only its last chords bring the nose (0.8) below
    // station 4.5.
    let (start, end, centre) = (f.point(20.0, 10.0), f.point(25.0, 5.0), f.point(20.0, 5.0));
    let mut b = PathBuilder::new(start);
    b.push_arc_in(MoveKind::Feed, end, Some(150.0), crate::geo2d::Point2::new(centre.y, centre.z), false, crate::cl::ArcPlane::Yz);
    let arc = b.finish();
    assert_eq!(arc.moves.len(), 1, "{:?}", arc.moves);
    assert!(arc.moves[0].arc.is_some(), "one arc move");
    let on_arc = vec![Warning::FixtureHit { at: 0, fixture_part: FixturePart::Flute }];
    assert_eq!(run(&arc, &[jaw(&f, 1.0, (22.0, 34.0), (-20.0, 4.5))], &[]), on_arc);
    assert!(run(&arc, &[jaw(&f, 1.0, (22.0, 34.0), (-20.0, 4.1))], &[]).is_empty());
    // Standing steel 3 to 6 mm across the plane, below the tip: inside
    // the nose band's lateral reach (half the insert's 16 mm), so struck;
    // 8.5 mm out it is clear.
    let path = down_and_in(&f);
    let struck = vec![
        Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid },
        Warning::FixtureHit { at: 1, fixture_part: FixturePart::Flute },
    ];
    assert_eq!(run(&path, &[], &[slab(&f, 1.0, (22.0, 34.0), (-20.0, 4.5), (3.0, 6.0))]), struck);
    assert!(run(&path, &[], &[slab(&f, 1.0, (22.0, 34.0), (-20.0, 4.5), (8.5, 12.0))]).is_empty());
}

#[test]
fn the_insert_and_the_shank_stand_up_from_the_nose_and_revolve() {
    // #8352: the insert (d 16, flute 8) and the shank (d 16, 60 long)
    // above the nose centre, as the upright tool law reads them. A feed
    // at station 5 from r 26.6 in to r 20.5: the insert reaches r 34.6
    // over stations 5..13, the shank over 13..73. The nose alone (r 27.4
    // at most) never reaches r 29.
    let part = crate::geometry::cylinder(40.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let (tool, p) = (insert(), finish());
    let mut b = PathBuilder::new(f.point(26.6, 5.0));
    b.push(MoveKind::Feed, f.point(20.5, 5.0), Some(150.0));
    let path = b.finish();
    let run = |turning: &[FixtureBox], fixed: &[FixtureBox]| footprint_hits(&p, &path, &part.facets, &tool, (turning, fixed)).unwrap();
    let on = |part| vec![Warning::FixtureHit { at: 0, fixture_part: part }];
    let (by_insert, by_shank) = ((7.0, 11.0), (20.0, 30.0));
    for (s, part) in [(by_insert, FixturePart::Flute), (by_shank, FixturePart::Shank)] {
        // Turning steel on the far side sweeps through the tool's plane.
        assert_eq!(run(&[jaw(&f, -1.0, (29.0, 40.0), s)], &[]), on(part), "turning, far side, stations {s:?}");
        // Standing, only on the tool's side.
        assert_eq!(run(&[], &[jaw(&f, 1.0, (29.0, 40.0), s)]), on(part), "fixed, tool's side, stations {s:?}");
        assert!(run(&[], &[jaw(&f, -1.0, (29.0, 40.0), s)]).is_empty(), "fixed, far side, stations {s:?}");
        // Out to r 34.6 in the plane: struck from r 33 while it turns.
        assert_eq!(run(&[jaw(&f, -1.0, (33.0, 40.0), s)], &[]), on(part), "turning, r 33, stations {s:?}");
        // Standing 3 to 6 mm across the plane, inside half the 16 mm
        // diameter: struck; 8.5 mm out: clear.
        assert_eq!(run(&[], &[slab(&f, 1.0, (29.0, 40.0), s, (3.0, 6.0))]), on(part), "fixed across, stations {s:?}");
        assert!(run(&[], &[slab(&f, 1.0, (29.0, 40.0), s, (8.5, 12.0))]).is_empty(), "fixed beyond across, stations {s:?}");
        // Beyond the insert's and the shank's reach (the band's box
        // corner, 8 mm across the plane, revolves to r 35.5).
        assert!(run(&[jaw(&f, -1.0, (36.0, 40.0), s)], &[]).is_empty(), "turning, r 36, stations {s:?}");
    }
}

#[test]
fn the_holder_cylinder_stands_above_the_shank_and_revolves() {
    // #8352 (SF-4): the holder cylinder (d 40, 30 long) above the insert
    // and the shank, as the upright tool law reads it: stations 68..98
    // above the nose centre. The feed of the first pin runs from r 26.6
    // in to r 20.5, so the holder reaches r 46.6 in the plane; the
    // insert and the shank reach r 34.6 only.
    let part = crate::geometry::cylinder(40.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let held = Tool { holder_d: 40.0, holder_len: 30.0, ..insert() };
    let p = finish();
    let mut b = PathBuilder::new(f.point(26.6, 5.0));
    b.push(MoveKind::Feed, f.point(20.5, 5.0), Some(150.0));
    let path = b.finish();
    let run = |tool: &Tool, turning: &[FixtureBox], fixed: &[FixtureBox]| footprint_hits(&p, &path, &part.facets, tool, (turning, fixed)).unwrap();
    let by_holder = (85.0, 95.0);
    let on_holder = vec![Warning::FixtureHit { at: 0, fixture_part: FixturePart::Holder }];
    // Turning steel on the far side sweeps through the holder.
    assert_eq!(run(&held, &[jaw(&f, -1.0, (40.0, 50.0), by_holder)], &[]), on_holder);
    // Standing, only on the tool's side.
    assert_eq!(run(&held, &[], &[jaw(&f, 1.0, (40.0, 50.0), by_holder)]), on_holder);
    assert!(run(&held, &[], &[jaw(&f, -1.0, (40.0, 50.0), by_holder)]).is_empty());
    // With no holder the same steel is clear of the insert and shank.
    assert!(run(&insert(), &[jaw(&f, -1.0, (40.0, 50.0), by_holder)], &[]).is_empty());
    // Below the holder's stations, and beyond its reach (the band's box
    // corner, 20 mm across the plane, revolves to r 50.7): clear.
    assert!(run(&held, &[jaw(&f, -1.0, (40.0, 50.0), (60.0, 72.0))], &[]).is_empty());
    assert!(run(&held, &[jaw(&f, -1.0, (52.0, 60.0), by_holder)], &[]).is_empty());
}

/// Threading on the catalog's 60 degree insert (`TD-1732-60`, d 16,
/// flute 8), the path's half-turns about the spindle at radius 10.
fn half_turns(f: &Frame) -> (Tool, OpParams, Toolpath) {
    let tool = crate::tools::catalog().into_iter().find(|(name, _)| *name == "TD-1732-60").unwrap().1;
    let params = OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(80.0),
        top_z: Height::fixed(52.0),
        bottom_z: Height::fixed(46.0),
        pitch: 1.0,
        depth: 0.6,
        infeed: 0.2,
        feed: 120.0,
        plunge_feed: 40.0,
        infeed_plan: Default::default(),
        hand: crate::cl::ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    };
    let axis = f.point(0.0, 50.0);
    let centre = crate::geo2d::Point2::new(axis.x, axis.y);
    let mut b = PathBuilder::new(f.point(10.0, 50.0));
    b.push_arc(MoveKind::Feed, f.point(-10.0, 49.5), Some(120.0), centre, false);
    b.push_arc(MoveKind::Feed, f.point(10.0, 49.0), Some(120.0), centre, false);
    (tool, params, b.finish())
}

#[test]
fn a_threads_half_turn_is_judged_at_its_own_radius() {
    // #8352 (SF-3): a half-turn about the spindle is the part turning,
    // not the tool: the insert stays on its side at r 10 the whole
    // move. Its band (r 2..18, stations 0..8 above the nose) meets
    // standing steel on the tool's side and turning steel anywhere; it
    // never reaches standing steel on the far side.
    let part = crate::geometry::cylinder(40.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let (tool, p, path) = half_turns(&f);
    assert_eq!(path.moves.len(), 2, "{:?}", path.moves);
    assert!(path.moves.iter().all(|m| m.arc.is_some()), "two half-turn arcs");
    let run = |turning: &[FixtureBox], fixed: &[FixtureBox]| footprint_hits(&p, &path, &part.facets, &tool, (turning, fixed)).unwrap();
    let both = vec![
        Warning::FixtureHit { at: 0, fixture_part: FixturePart::Flute },
        Warning::FixtureHit { at: 1, fixture_part: FixturePart::Flute },
    ];
    let by_insert = (52.0, 55.0);
    assert_eq!(run(&[], &[jaw(&f, 1.0, (12.0, 20.0), by_insert)]), both, "standing, tool's side");
    assert_eq!(run(&[jaw(&f, -1.0, (12.0, 20.0), by_insert)], &[]), both, "turning, far side");
    assert_eq!(run(&[jaw(&f, 1.0, (12.0, 20.0), by_insert)], &[]), both, "turning, tool's side");
    assert!(run(&[], &[jaw(&f, -1.0, (12.0, 20.0), by_insert)]).is_empty(), "standing, far side");
    // Beyond the band's reach, turning: clear.
    assert!(run(&[jaw(&f, -1.0, (22.0, 30.0), by_insert)], &[]).is_empty(), "turning, r 22");
}

#[test]
fn the_centred_boring_bar_clears_a_spinning_jaw_outside_its_circular_reach() {
    let part = crate::geometry::cylinder(20.0, 100.0, 32);
    let f = Frame::about(&part.facets).unwrap();
    let centre = 4.8;
    let at = |r, z| f.point(r, f.station_of(z));
    let mut b = PathBuilder::new(at(centre, 60.0));
    b.push(MoveKind::Rapid, at(centre, 20.0), None);
    b.push(MoveKind::Feed, at(centre, 0.0), Some(40.0));
    b.push(MoveKind::Feed, at(5.6, 0.0), Some(40.0));
    let path = b.finish();
    let start = PathPick {
        xy: crate::geo2d::Point2::new(centre, 0.0),
        z: Some(20.0),
    };
    let p = OpParams::BoringTurning {
        feed: 120.0,
        plunge_feed: 40.0,
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        bottom_z: Height::fixed(0.0),
        top_z: Height::fixed(40.0),
        picks: PathPicks {
            start: vec![start],
            exit: vec![], tabs: Vec::new(),
        },
    };
    let bar = crate::tools::catalog()
        .into_iter()
        .find(|(name, _)| *name == "BR-1000")
        .unwrap()
        .1;
    let jaw = |r| FixtureBox {
        min: Point3::new(r, -0.05, 5.0),
        max: Point3::new(r + 0.2, 0.05, 6.0),
    };
    assert!(
        hits(&p, &path, &part.facets, &bar, (&[jaw(5.6)], &[]))
            .unwrap()
            .is_empty()
    );
    assert!(
        !hits(&p, &path, &part.facets, &bar, (&[jaw(5.0)], &[]))
            .unwrap()
            .is_empty()
    );
}
