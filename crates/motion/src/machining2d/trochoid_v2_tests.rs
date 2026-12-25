//! #4897: the V2 Trochoidal Slot read off its moves: the contact angle, the
//! walls, the floor and the returns; each setting that it does not plan is
//! refused by name.

use super::*;
use crate::quality::{QualitySpec, measure};

fn params(width: f64, step: f64) -> TrochoidParams {
    TrochoidParams {
        tool_diameter: 6.0,
        width,
        loop_width: None,
        step,
        max_engagement: 90.0,
        ret: TrochoidReturn::Microlift { height: 0.2 },
        smoothing: 0.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(5.0),
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        return_feed: 1200.0,
        plunge_feed: 200.0,
        climb: true,
        stock_top: None,
    }
}

const A: Point2 = Point2 { x: 5.0, y: 3.0 };
const B: Point2 = Point2 { x: 21.0, y: 15.0 };

fn text(r: Result<Toolpath, GenError>) -> String {
    match r {
        Ok(p) => panic!("refused by name, got {} moves", p.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The path clears its slot, stays in it and holds the limit: read here one
/// more time, with the readers of this module's judge.
fn proven(p: &TrochoidParams) -> Toolpath {
    let path = trochoid_v2(A, B, p).expect("plans");
    let s = Slot::new(A, B, 3.0, 0.5 * p.width - 3.0 - p.stock_to_leave).expect("slot");
    let wall = s.wall(64).expect("wall");
    let deg = check::load(&s, &wall, &path, (p.top_z, p.bottom_z), p.max_engagement).expect("load");
    assert!(deg > 20.0, "the tool cuts: {deg}");
    check::covers(&s, &path, p.bottom_z).expect("covers");
    path
}

#[test]
fn a_slot_is_cleared_to_its_walls_within_the_engagement_limit() {
    std::thread::scope(|s| {
        for (w, step) in [(9.0, 0.5), (12.0, 1.2), (16.0, 1.2), (24.0, 1.2)] {
            s.spawn(move || proven(&params(w, step)));
        }
    });
}

#[test]
fn a_coarse_step_is_cut_to_hold_the_limit_and_the_note_says_so() {
    let path = trochoid_v2(A, B, &params(12.0, 1.2)).expect("plans");
    assert!(path.notes.iter().any(|n| n.contains("the forward step was cut from 1.200 to")), "{:?}", path.notes);
    let fine = trochoid_v2(A, B, &params(12.0, 0.5)).expect("plans");
    assert!(fine.notes.iter().all(|n| !n.contains("was cut from") && !n.contains("smoothing")), "{:?}", fine.notes);
    // The seeded smoothing radius plans the same path, and a note says so.
    let round = trochoid_v2(A, B, &TrochoidParams { smoothing: 1.0, ..params(12.0, 0.5) }).expect("plans");
    assert_eq!(round.moves, fine.moves);
    assert!(round.notes.iter().any(|n| n.contains("the smoothing radius (1.000 mm) is not used")), "{:?}", round.notes);
}

#[test]
fn the_returns_are_lifted_by_the_user_setting() {
    let feeds_at = |p: &Toolpath, z: f64| p.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some() && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9).count();
    let mut p = params(12.0, 0.6);
    let lift = proven(&p);
    assert!(feeds_at(&lift, -1.8) > 10, "arcs at the lift height");
    p.ret = TrochoidReturn::Retract;
    let hop = proven(&p);
    assert_eq!(feeds_at(&hop, -1.8), 0);
    let hops = hop.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.from.z - 5.0).abs() < 1e-9 && (m.to.z - 5.0).abs() < 1e-9).count();
    assert!(hops > 10, "{hops} hops at the retract plane");
}

#[test]
fn each_level_is_cleared_and_stock_to_leave_stays_on_the_walls() {
    let p = TrochoidParams { stock_to_leave: 0.3, bottom_z: -4.0, ..params(12.0, 0.6) };
    let path = proven(&p);
    let s = Slot::new(A, B, 3.0, 2.7).expect("slot");
    check::covers(&s, &path, -2.0).expect("the first level is cleared too");
}

#[test]
fn a_missing_lap_and_a_move_past_the_wall_are_seen() {
    let p = params(12.0, 0.6);
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let wall = s.wall(64).expect("wall");
    let (whole, _) = level(&s, &p, -2.0, 0.0, 0.6).expect("level");
    let last_hop = whole.moves.iter().rposition(|m| m.kind == MoveKind::Rapid && m.to.z < 4.0).expect("the hop to the lap");
    let short = Toolpath::new(whole.moves[..last_hop].to_vec());
    let e = check::covers(&s, &short, -2.0).expect_err("the walls are not finished").to_string();
    assert!(e.contains("leave") && e.contains("of material"), "{e}");
    let narrow = Slot::new(A, B, 3.0, 2.9).expect("slot");
    let e = check::covers(&narrow, &whole, -2.0).expect_err("past the wall").to_string();
    assert!(e.contains("would cut into a wall"), "{e}");
    // A full-width pass along the centre line reads as a slot cut.
    let mut b = PathBuilder::new(Point3::new(A.x, A.y, -2.0));
    b.push(MoveKind::Feed, Point3::new(B.x, B.y, -2.0), Some(600.0));
    let mut st = check::stock(&s, &wall, 0.0, -2.0).expect("stock");
    let q = measure(&b.finish(), &mut st, &QualitySpec::new(6.0)).expect("measure");
    assert!(q.max_load() > 0.9, "{}", q.max_load());
}

#[test]
fn what_v2_does_not_plan_is_refused_by_name() {
    let ok = params(12.0, 0.6);
    let cases = [
        (TrochoidParams { climb: false, ..ok }, "conventional milling"),
        (TrochoidParams { loop_width: Some(4.0), ..ok }, "Loop width"),
        (TrochoidParams { width: 6.4, ..ok }, "no turn-back"),
        (TrochoidParams { max_engagement: 30.0, ..ok }, "above the limit 30.0 deg"),
    ];
    for (p, want) in cases {
        let e = text(trochoid_v2(A, B, &p));
        assert!(e.starts_with(V2_TROCHOIDAL_SLOT) || e.contains(V2_TROCHOIDAL_SLOT), "{e}");
        assert!(e.contains(want), "{want}: {e}");
    }
    assert!(text(trochoid_v2(A, A, &ok)).contains("two distinct"));
}

/// #8805 pre-read: a cut inside the circle of the helix counts too.
#[test]
fn a_deep_cut_inside_the_circle_of_the_helix_is_refused() {
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let wall = s.wall(64).expect("wall");
    let at = |along: f64, z: f64| {
        let q = s.place(along, 0.0);
        Point3::new(q.x, q.y, z)
    };
    // One turn down to the floor, no flat circle, then straight across it.
    let mut b = PathBuilder::new(at(2.9, 0.0));
    b.push_arc(MoveKind::Feed, at(-2.9, -1.0), Some(200.0), A, true);
    b.push_arc(MoveKind::Feed, at(2.9, -2.0), Some(200.0), A, true);
    b.push(MoveKind::Feed, at(-2.9, -2.0), Some(600.0));
    let path = b.finish();
    let q = measure(&path, &mut check::stock(&s, &wall, 0.0, -2.0).expect("stock"), &QualitySpec::new(6.0)).expect("measure");
    assert_eq!(q.max_deg, 0.0, "the meter itself counts the cut as entry");
    let e = check::load(&s, &wall, &path, (0.0, -2.0), 90.0).expect_err("over the limit").to_string();
    assert!(e.contains("above the limit 90.0 deg"), "{e}");
}

/// #8805 pre-read: a rapid on the floor clears nothing, and a plunge into
/// material is refused.
#[test]
fn a_rapid_on_the_floor_is_no_cut_and_a_plunge_needs_cleared_material() {
    let p = params(12.0, 0.6);
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let (whole, _) = level(&s, &p, -2.0, 0.0, 0.6).expect("level");
    check::covers(&s, &whole, -2.0).expect("the feeds clear the level");
    let mut rapid = whole.clone();
    for m in rapid.moves.iter_mut().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        m.kind = MoveKind::Rapid;
    }
    let e = check::covers(&s, &rapid, -2.0).expect_err("rapids").to_string();
    assert!(e.contains("material"), "{e}");
    let mut b = PathBuilder::new(Point3::new(B.x, B.y, 1.0));
    b.push(MoveKind::Feed, Point3::new(B.x, B.y, -2.0), Some(200.0));
    let e = check::covers(&s, &b.finish(), -2.0).expect_err("solid").to_string();
    assert!(e.contains("would go into material"), "{e}");
}

/// #8805 pre-read: the whole path of a slot with a short last level, on a
/// stock that this test builds itself: nothing stands in the slot at each
/// depth, and the material beside it, with the allowance, is not cut.
#[test]
fn a_stock_of_its_own_shows_the_slot_cleared_at_each_depth_and_the_walls_whole() {
    std::thread::scope(|t| {
        for leave in [0.0, 0.3] {
            t.spawn(move || {
                let p = TrochoidParams { stock_to_leave: leave, bottom_z: -5.0, ..params(12.0, 0.6) };
                let path = trochoid_v2(A, B, &p).expect("plans");
                let half = 6.0 - leave;
                let spec = QualitySpec::new(6.0);
                let grid = 1.5 * spec.cell;
                let line = [vec![A, B]];
                let slot = |w: f64| Region::sweep(&line, w).expect("slot");
                let block = slot(half + 2.0);
                let beside = block.difference(&slot(half + grid)).expect("beside");
                for floor in [-2.0, -4.0, -5.0] {
                    // The levels down to `floor` only.
                    let end = path.moves.iter().rposition(|m| (m.to.z - floor).abs() < 1e-9).expect("the level");
                    let part = Toolpath::new(path.moves[..=end].to_vec());
                    let mut st = crate::quality::stock_for(&block, 0.0, -5.0, 6.0, &spec).expect("stock");
                    measure(&part, &mut st, &spec).expect("cut");
                    let rest = crate::quality::rest_area(&st, &slot(half - grid), floor).expect("rest");
                    assert_eq!(rest, 0.0, "leave {leave}, Z{floor}: {rest} mm2 stand in the slot");
                    let whole = crate::quality::rest_area(&st, &beside, -1e-3 - 1e-6).expect("beside");
                    assert!((whole - beside.area()).abs() < 0.02 * beside.area(), "leave {leave}, Z{floor}: {whole} of {} mm2 beside the slot", beside.area());
                }
            });
        }
    });
}
