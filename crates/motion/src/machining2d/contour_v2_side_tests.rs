//! Pins for #7775: the V2 2D Contour of the outside of the picked walls,
//! and conventional milling.
//! Provenance: our own tests, over the helpers of the contour tests.

use super::*;

/// The least radius of the tool centre of the roughing round the part.
const CLEARED: f64 = R_WALL + R_TOOL + 0.2;

/// The round part, its square stock, and the rings that roughed round it.
fn round_part() -> (Region, Region, WallPass) {
    let square = [(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)].map(|(x, y)| Point2::new(x, y));
    let stock = Region::new(vec![Loop::new(square.to_vec()).expect("loop")]).expect("stock");
    let rough = WallPass { moves: [CLEARED, 28.0, 33.0, 38.0].iter().flat_map(|&r| ring(r, -5.0, N + 1)).collect(), leave: 0.2 };
    (walls(), stock, rough)
}

/// #7775: an outside contour of a round part in a square stock, roughed
/// by rings round it to the stock to leave: one clockwise lap (climb with
/// M3) on each level, at the tool radius from the wall all round.
#[test]
fn a_roughed_round_part_gets_a_clockwise_lap_round_it_on_each_level() {
    let cp = ContourParams { stepdown: 2.5, side: Side::Outside, ..params() };
    let (walls, stock, rough) = round_part();
    let path = contour_v2(&cp, ContourJob { walls: &walls, stock: Some(&stock), passes: &[rough] }).expect("roughed round");
    for z in [-2.5, -5.0] {
        let pts = cut_points(&path, z);
        let near = pts.iter().map(|p| p.x.hypot(p.y)).fold(f64::INFINITY, f64::min);
        assert!(near >= R_WALL + R_TOOL - 0.005, "no gouge: the tool centre comes to {near}");
        for k in 0..72 {
            let a = std::f64::consts::TAU * f64::from(k) / 72.0;
            let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
            let gap = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
            assert!(gap <= R_TOOL + 0.01, "rest at {k}: {gap}");
        }
        let lap: Vec<&Point2> = pts.iter().filter(|p| (p.x.hypot(p.y) - (R_WALL + R_TOOL)).abs() <= 0.01).collect();
        let turn: f64 = lap.windows(2).map(|w| w[0].x * w[1].y - w[0].y * w[1].x).sum();
        assert!(turn < 0.0, "clockwise round the part: {turn}");
    }
}

/// #7775: conventional milling laps the wall the other way round: inside
/// the pocket clockwise, round the part counter-clockwise; no gouge.
#[test]
fn a_conventional_contour_laps_each_wall_the_other_way_round() {
    let walls = walls();
    let turn_at = |path: &Toolpath, ring_r: f64| -> f64 {
        let pts = cut_points(path, -5.0);
        let lap: Vec<&Point2> = pts.iter().filter(|p| (p.x.hypot(p.y) - ring_r).abs() <= 0.01).collect();
        lap.windows(2).map(|w| w[0].x * w[1].y - w[0].y * w[1].x).sum()
    };
    let cp = ContourParams { climb: false, ..params() };
    let path = contour_v2(&cp, inside(&walls, &[roughing(0.2, -5.0)])).expect("conventional inside");
    assert!(cut_points(&path, -5.0).iter().all(|p| p.x.hypot(p.y) <= R_WALL - R_TOOL + 0.005), "no gouge");
    assert!(turn_at(&path, R_WALL - R_TOOL) < 0.0, "clockwise inside the pocket");

    let cp = ContourParams { climb: false, stepdown: 5.0, side: Side::Outside, ..params() };
    let stock = Region::new(vec![Loop::new([(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")]).expect("stock");
    let rough = WallPass { moves: [R_WALL + R_TOOL + 0.2, 28.0, 33.0, 38.0].iter().flat_map(|&r| ring(r, -5.0, N + 1)).collect(), leave: 0.2 };
    let path = contour_v2(&cp, ContourJob { walls: &walls, stock: Some(&stock), passes: &[rough] }).expect("conventional round");
    assert!(cut_points(&path, -5.0).iter().all(|p| p.x.hypot(p.y) >= R_WALL + R_TOOL - 0.005), "no gouge");
    assert!(turn_at(&path, R_WALL + R_TOOL) > 0.0, "counter-clockwise round the part");

    // The leads of #8182 and the entries of #8183 turn with the lap: each
    // one plans where climb plans, on the cleared side of its wall, and is
    // refused with the same text where climb is.
    let leads = [Lead::Perpendicular { length: 2.0 }, Lead::Tangential { radius: 1.0 }, Lead::Arc { radius: 1.0 }, Lead::Arc { radius: 3.0 }];
    let (part, stock, rough) = round_part();
    let (within, round) = ([roughing(0.2, -5.0)], [rough]);
    let mut planned = 0;
    for lead in leads {
        for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
            for side in [Side::Inside, Side::Outside] {
                let plan = |climb: bool| {
                    let cp = ContourParams { climb, lead, entry, side, ..params() };
                    let job = if side == Side::Inside { inside(&walls, &within) } else { ContourJob { walls: &part, stock: Some(&stock), passes: &round } };
                    contour_v2(&cp, job).map_err(|e| e.to_string())
                };
                let what = format!("{side:?} {lead:?} {entry:?}");
                match (plan(true), plan(false)) {
                    (Ok(_), Ok(path)) => {
                        planned += 1;
                        let pts = cut_points(&path, -5.0);
                        let (sign, ring_r) = if side == Side::Inside { (-1.0, R_WALL - R_TOOL) } else { (1.0, R_WALL + R_TOOL) };
                        assert!(pts.iter().all(|p| (p.x.hypot(p.y) - ring_r) * sign >= -0.005), "{what}: no gouge");
                        assert!(turn_at(&path, ring_r) * sign > 0.0, "{what}: the other way round");
                    }
                    (Err(a), Err(b)) => assert_eq!(a, b, "{what}: one refusal for the two directions"),
                    (a, b) => panic!("{what}: climb {:?}, conventional {:?}", a.err(), b.err()),
                }
            }
        }
    }
    assert!(planned >= 18, "most of the 24 cases plan: {planned}");
}

/// #7775 with the entries of #8183: a helix and a ramp into an outside
/// contour descend only in the rings that the roughing cleared round the
/// part, and nothing plunges below the top of the stock.
#[test]
fn a_helix_and_a_ramp_enter_an_outside_contour_in_the_cleared_rings() {
    let (walls, stock, rough) = round_part();
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        let cp = ContourParams { side: Side::Outside, entry, ..params() };
        let path = contour_v2(&cp, ContourJob { walls: &walls, stock: Some(&stock), passes: std::slice::from_ref(&rough) }).unwrap_or_else(|e| panic!("{entry:?}: {e}"));
        let down: Vec<&Move> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9).collect();
        assert!(down.iter().any(|m| (m.to.z + 5.0).abs() < 1e-9), "{entry:?}: a descent reaches the floor");
        for m in down {
            for q in [m.from, m.to] {
                let r = q.x.hypot(q.y);
                assert!((CLEARED - 0.01..=38.01).contains(&r), "{entry:?}: an entry move off the cleared rings at {r}: {m:?}");
            }
        }
        assert!(path.moves.iter().all(|m| !matches!(m.kind, MoveKind::Rapid | MoveKind::Plunge) || m.to.z >= cp.top_z - 1e-9), "{entry:?}: no plunge or rapid below the top");
    }
}

/// #8495: two round parts R10 nearer to each other than the D6 tool: the lap
/// goes round the pair, and one note (not one for each level) names the gap.
/// At 12 mm each part gets its lap and nothing is said.
#[test]
fn two_parts_nearer_than_the_tool_are_named_one_time() {
    for (gap, narrow) in [(1.0, true), (4.0, true), (5.9, true), (12.0, false)] {
        let half = 10.0 + 0.5 * gap;
        let round = |cx: f64| Loop::new(circle(10.0).iter().map(|q| Point2::new(q.x + cx, q.y)).collect()).expect("round");
        let walls = Region::new(vec![round(-half), round(half)]).expect("two parts");
        let square = [(-36.0, -20.0), (36.0, -20.0), (36.0, 20.0), (-36.0, 20.0)].map(|(x, y)| Point2::new(x, y));
        let stock = Region::new(vec![Loop::new(square.to_vec()).expect("loop")]).expect("stock");
        let area = stock.difference(&walls.offset(R_TOOL).expect("offset")).expect("area");
        let mut moves = Vec::new();
        for z in [-2.5, -5.0] {
            for d in std::iter::once(0.0001).chain((1..=8).map(|k| 2.0 * f64::from(k))) {
                let Ok(at) = area.offset(-d) else { continue };
                for l in at.loops() {
                    let q = |p: &Point2| Point3::new(p.x, p.y, z);
                    let mut b = PathBuilder::new(q(&l.points()[0]));
                    for p in l.points().iter().skip(1).chain(l.points().first()) {
                        b.push(MoveKind::Feed, q(p), Some(500.0));
                    }
                    moves.extend(b.finish().moves);
                }
            }
        }
        let cp = ContourParams { stepdown: 2.5, side: Side::Outside, lead: Lead::Perpendicular { length: 1.0 }, ..params() };
        let job = ContourJob { walls: &walls, stock: Some(&stock), passes: &[WallPass { moves, leave: 0.0 }] };
        let path = contour_v2(&cp, job).unwrap_or_else(|e| panic!("gap {gap}: {e}"));
        let notes: Vec<&String> = path.notes.iter().filter(|n| n.contains("stock stays between two parts")).collect();
        assert_eq!(notes.len(), usize::from(narrow), "gap {gap}: {:?}", path.notes);
        let place = format!("(0.000, 0.000), {gap:.3} mm wide");
        assert!(notes.iter().all(|n| n.contains(&place)), "gap {gap}: {notes:?}");
    }
}

/// #7775: only a cut between the part and the stock outline proves the wall
/// roughed: a pass inside the part and a pass past the stock do not count.
#[test]
fn a_pass_inside_the_part_or_past_the_stock_roughs_no_outside_wall() {
    let (walls, stock, _) = round_part();
    let cp = ContourParams { side: Side::Outside, ..params() };
    for r in [R_WALL - 5.0, 60.0] {
        let pass = WallPass { moves: ring(r, -5.0, N + 1).into_iter().collect(), leave: 0.2 };
        let e = contour_v2(&cp, ContourJob { walls: &walls, stock: Some(&stock), passes: &[pass] }).expect_err("not roughed").to_string();
        assert!(e.contains(V2_NOT_ROUGHED) && e.contains("no earlier operation"), "ring {r}: {e}");
        assert!(e.contains("DEBUGGING V2 PATHS"), "it names the switch: {e}");
    }
}

/// Audit of #8051: the part nearer to the stock edge than the tool radius
/// (3 mm), with passes right on the tool-centre area. It planned a lap along
/// the stock edge, up to 8.2 mm of wall uncut and no note; now it is refused
/// by name. The same passes at 8 mm from the edge plan.
#[test]
fn a_part_too_near_the_stock_edge_is_refused_by_name() {
    let walls = walls();
    for (gap, narrow) in [(1.5, true), (2.5, true), (8.0, false)] {
        for inset in [0.0001, 0.0002] {
            let low = -(R_WALL + gap);
            let square = [(low, -45.0), (45.0, -45.0), (45.0, 45.0), (low, 45.0)].map(|(x, y)| Point2::new(x, y));
            let stock = Region::new(vec![Loop::new(square.to_vec()).expect("loop")]).expect("stock");
            let area = stock.difference(&walls.offset(R_TOOL).expect("offset")).expect("area");
            let mut moves = Vec::new();
            for d in std::iter::once(inset).chain((1..=16).map(|k| 2.0 * f64::from(k))) {
                let Ok(at) = area.offset(-d) else { continue };
                for l in at.loops() {
                    let q = |p: &Point2| Point3::new(p.x, p.y, -5.0);
                    let mut b = PathBuilder::new(q(&l.points()[0]));
                    for p in l.points().iter().skip(1).chain(l.points().first()) {
                        b.push(MoveKind::Feed, q(p), Some(500.0));
                    }
                    moves.extend(b.finish().moves);
                }
            }
            let cp = ContourParams { side: Side::Outside, lead: Lead::Perpendicular { length: 1.0 }, ..params() };
            let got = contour_v2(&cp, ContourJob { walls: &walls, stock: Some(&stock), passes: &[WallPass { moves, leave: 0.0 }] });
            match got {
                Ok(path) => {
                    assert!(!narrow, "gap {gap} inset {inset}: planned {} moves", path.moves.len());
                    let pts = cut_points(&path, -5.0);
                    for w in circle(R_WALL) {
                        let d = pts.iter().map(|p| (p.x - w.x).hypot(p.y - w.y)).fold(f64::INFINITY, f64::min);
                        assert!(d <= R_TOOL + 0.05, "gap {gap}: wall uncut at {w:?}: {d}");
                    }
                }
                Err(e) => assert!(narrow && e.to_string().contains("too narrow for the tool to go round the part"), "gap {gap} inset {inset}: {e}"),
            }
        }
    }
}
