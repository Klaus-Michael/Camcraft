//! #8184: the turning-point blends of the V2 2D Contour. Each turn of the
//! lap rides an arc of the blend radius inside the cleared material and
//! never past the wall band; a blend that does not fit is refused by name.
//! The checks here are independent of the stage: each cut point is read
//! against the walls and against the discs of the passes that cleared the
//! stock. Provenance: our own design record
//! `docs/decisions/8184-v2-contour-blends.md`; plane geometry of a square,
//! a rectangle and a triangle pocket.

use super::*;

/// The cut points at `z`, each line move sampled along its chord.
pub(super) fn dense(path: &Toolpath, z: f64) -> Vec<Point2> {
    let mut pts = cut_points(path, z);
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9) {
        let n = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            pts.push(Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t));
        }
    }
    pts
}

fn seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

/// The distance from `p` to the nearest of `polys` (closed loops when `closed`).
pub(super) fn to_polys(p: Point2, polys: &[Vec<Point2>], closed: bool) -> f64 {
    let mut best = f64::INFINITY;
    for poly in polys {
        let n = poly.len();
        let edges = if closed { n } else { n.saturating_sub(1) };
        for i in 0..edges {
            best = best.min(seg(p, poly[i], poly[(i + 1) % n]));
        }
    }
    best
}

/// The tool-centre polylines of the cutting moves of `passes`, arcs flattened.
pub(super) fn pass_lines(passes: &[WallPass]) -> Vec<Vec<Point2>> {
    passes.iter().flat_map(|p| p.moves.iter()).filter(|m| m.kind != MoveKind::Rapid).map(|m| flattened(m).expect("xy")).collect()
}

/// The deepest point of the disc of radius `r` about `q` that no disc of
/// `cleared` covers (by `r` and a slack of 0.002): none when the disc is
/// covered. The disc is read on 5 circles of 48 points and its centre.
pub(super) fn uncovered(q: Point2, r: f64, cleared: &[Vec<Point2>]) -> Option<Point2> {
    let mut probes = vec![q];
    for ring in 1..=5 {
        let rr = r * f64::from(ring) / 5.0 - 0.002;
        probes.extend((0..48).map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 48.0;
            Point2::new(q.x + rr * a.cos(), q.y + rr * a.sin())
        }));
    }
    probes.into_iter().find(|p| to_polys(*p, cleared, false) > r + 0.002)
}

fn polygon(pts: &[(f64, f64)]) -> Region {
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("region")
}

/// A roughing of `walls` that leaves `leave`: at most `count` rings of the
/// cutter-centre area, at `leave` and inward `step` apart.
pub(super) fn region_roughing(walls: &Region, leave: f64, z: f64, (step, count): (f64, usize)) -> WallPass {
    let mut moves = Vec::new();
    let mut d = R_TOOL + leave;
    for _ in 0..count {
        let Ok(area) = walls.offset(-d) else { break };
        if area.loops().is_empty() {
            break;
        }
        for l in area.loops() {
            let mut pts = l.points().to_vec();
            pts.push(pts[0]);
            let at = |q: &Point2| Point3::new(q.x, q.y, z);
            let mut b = PathBuilder::new(at(&pts[0]));
            for q in &pts[1..] {
                b.push(MoveKind::Feed, at(q), Some(500.0));
            }
            moves.extend(b.finish().moves);
        }
        d += step;
    }
    WallPass { moves, leave }
}

/// Rings 2 mm apart until the area ends.
const ALL: (f64, usize) = (2.0, usize::MAX);

fn blended() -> ContourParams {
    ContourParams { blend_turns: true, ..params() }
}

#[test]
fn a_roughed_square_wall_blends_each_turn_inside_cleared_material_and_off_the_wall() {
    let passes = [square_roughing(0.2, -5.0)];
    let lap = 20.0 - R_TOOL;
    for (rho, climb) in [(None, true), (None, false), (Some(1.5), true), (Some(0.5), true)] {
        let cp = ContourParams { blend_radius: rho, climb, ..blended() };
        let path = contour_v2(&cp, inside(&square_walls(), &passes)).unwrap_or_else(|e| panic!("{rho:?}: {e}"));
        let rho = rho.unwrap_or(R_TOOL);
        // One arc of the radius about each corner centre: the four turns.
        let c = lap - rho;
        let turns = path
            .moves
            .iter()
            .filter_map(|m| m.arc.as_ref().map(|a| (m, a)))
            .filter(|(m, a)| {
                let r = (m.from.x - a.center.x).hypot(m.from.y - a.center.y);
                (r - rho).abs() < 1e-3 && (a.center.x.abs() - c).abs() < 1e-3 && (a.center.y.abs() - c).abs() < 1e-3
            })
            .count();
        assert_eq!(turns, 4, "{rho}: one blend arc at each turn");
        let pts = dense(&path, -5.0);
        // Never past the wall band: the wall is not cut.
        let far = pts.iter().map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max);
        // The sharp lap runs on the lap square: no blend arc bows past it.
        assert!(far <= lap + 1e-6, "{rho}: the tool centre reaches {far}");
        // Each corner keeps the rest of its blend: rho (sqrt 2 - 1) off the corner.
        let rest = rho * (std::f64::consts::SQRT_2 - 1.0);
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let near = pts.iter().map(|q| (q.x - sx * lap).hypot(q.y - sy * lap)).fold(f64::INFINITY, f64::min);
            assert!((near - rest).abs() < 0.01, "{rho}: the corner rest {near}, want {rest}");
        }
        // Each tool disc stays in the material that the roughing and the
        // sharp lap cleared.
        let mut cleared = pass_lines(&passes);
        let sq = vec![Point2::new(-lap, -lap), Point2::new(lap, -lap), Point2::new(lap, lap), Point2::new(-lap, lap), Point2::new(-lap, -lap)];
        cleared.push(sq);
        for q in &pts {
            assert!(uncovered(*q, R_TOOL, &cleared).is_none(), "{rho}: the disc at {q:?} leaves cleared material");
        }
    }
}

#[test]
fn a_round_wall_has_no_turn_and_plans_the_same_lap_with_blends() {
    let passes = [roughing(0.2, -5.0)];
    let plain = contour_v2(&params(), inside(&walls(), &passes)).expect("plain");
    let path = contour_v2(&blended(), inside(&walls(), &passes)).expect("blended");
    let lines = |p: &Toolpath| p.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z + 5.0).abs() < 1e-9).map(|m| flattened(m).expect("xy")).collect::<Vec<_>>();
    let a = lines(&plain);
    let worst = dense(&path, -5.0).iter().map(|q| to_polys(*q, &a, false)).fold(0.0_f64, f64::max);
    assert!(worst <= 0.01, "a round wall keeps its lap: {worst}");
}

#[test]
fn a_blend_that_does_not_fit_is_refused_by_name() {
    // A slot 11.5 mm wide: its lap is 5.5 mm wide, and two blends of 3 mm
    // need 6 mm across it.
    let slot = polygon(&[(-20.0, -5.75), (20.0, -5.75), (20.0, 5.75), (-20.0, 5.75)]);
    let rough = [region_roughing(&slot, 0.2, -5.0, ALL)];
    let text = match contour_v2(&blended(), inside(&slot, &rough)) {
        Ok(p) => panic!("must be refused, got {} moves", p.moves.len()),
        Err(e) => e.to_string(),
    };
    assert!(text.contains(camcraft_pathkernel::finish::BLEND_NO_FIT) && text.contains("DEBUGGING V2 PATHS"), "{text}");
    // A smaller radius fits.
    let cp = ContourParams { blend_radius: Some(2.5), ..blended() };
    contour_v2(&cp, inside(&slot, &rough)).unwrap_or_else(|e| panic!("2.5 fits: {e}"));
}

/// A square pocket of half-width 20 whose corners are rounds of `round`
/// (each a quarter of 16 chords).
fn rounded_square(round: f64) -> Region {
    let c = 20.0 - round;
    let mut pts = Vec::new();
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        for j in 0..=16 {
            let a = std::f64::consts::FRAC_PI_2 * (k as f64 - 1.0 + f64::from(j) / 16.0);
            pts.push((sx * c + round * a.cos(), sy * c + round * a.sin()));
        }
    }
    polygon(&pts)
}

#[test]
fn a_round_tighter_than_the_blend_rides_the_blend_inside_cleared_material() {
    // Rounds of 4 mm: the lap turns on a 1 mm round, which the blend of
    // 3 mm pulls in by 0.83 mm (`BLEND_UNCLEARED` is pinned by the kernel
    // laws: a clearing whose swept edge is on its cuts clears the blend).
    let walls = rounded_square(4.0);
    // Roughed all over, it plans, and each disc stays in cleared material.
    let full = [region_roughing(&walls, 0.2, -5.0, ALL)];
    let path = contour_v2(&blended(), inside(&walls, &full)).unwrap_or_else(|e| panic!("roughed: {e}"));
    let mut cleared = pass_lines(&full);
    cleared.extend(walls.offset(-R_TOOL).expect("lap").loops().iter().map(|l| l.points().iter().chain(l.points().first()).copied().collect::<Vec<_>>()));
    let pts = dense(&path, -5.0);
    for q in &pts {
        assert!(uncovered(*q, R_TOOL, &cleared).is_none(), "the disc at {q:?} leaves cleared material");
    }
    // The corner rest of the blend: (3 - 1) mm (sqrt 2 - 1) off the 1 mm round.
    let (c, rest) = (16.0, 2.0 * (std::f64::consts::SQRT_2 - 1.0));
    let apex = pts.iter().map(|q| (q.x - (c + std::f64::consts::FRAC_1_SQRT_2)).hypot(q.y - (c + std::f64::consts::FRAC_1_SQRT_2))).fold(f64::INFINITY, f64::min);
    assert!((apex - rest).abs() < 0.02, "the corner rest {apex}, want {rest}");
}

#[test]
fn a_blend_under_control_compensation_is_refused_by_name_as_on_the_old_planner() {
    use crate::approach::{Approach, Compensation};
    use crate::links::Links;
    let approach = Approach { compensation: Compensation::Control, ..Approach::DEFAULT };
    let cp = ContourParams { lead: Lead::Perpendicular { length: 4.0 }, links: Links { approach, ..Links::PLANAR }, ..blended() };
    let text = refusal(&cp, &[roughing(0.2, -5.0)]);
    assert!(text.contains("does not ride corner blends"), "{text}");
}

#[test]
fn a_blend_with_each_lead_keeps_the_seam_and_plans_without_a_wall_cut() {
    let passes = [square_roughing(0.2, -5.0)];
    for lead in [Lead::Perpendicular { length: 3.0 }, Lead::Tangential { radius: 3.0 }, Lead::Arc { radius: 3.0 }] {
        let cp = ContourParams { lead, ..blended() };
        let path = contour_v2(&cp, inside(&square_walls(), &passes)).unwrap_or_else(|e| panic!("{lead:?}: {e}"));
        let far = dense(&path, -5.0).iter().map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max);
        assert!(far <= 20.0 - R_TOOL + 0.005, "{lead:?}: {far}");
    }
}

#[test]
fn the_corner_rest_reaches_the_user_and_a_conventional_lap_blends_too() {
    let passes = [square_roughing(0.2, -5.0)];
    for climb in [true, false] {
        let path = contour_v2(&ContourParams { climb, ..blended() }, inside(&square_walls(), &passes)).unwrap_or_else(|e| panic!("climb {climb}: {e}"));
        // The words of the old planner (`fillet_tally`), one time for the levels.
        let said: Vec<_> = path.notes.iter().filter(|n| n.starts_with("turn blends: ")).collect();
        let head = "turn blends: 4 of 4 walked corner(s) rounded - up to ";
        let rest = said.first().and_then(|n| n.strip_prefix(head)).and_then(|t| t.split(' ').next()).and_then(|x| x.parse::<f64>().ok());
        let want = R_TOOL * (std::f64::consts::SQRT_2 - 1.0);
        assert!(said.len() == 1 && rest.is_some_and(|r| (r - want).abs() < 0.005), "climb {climb}: {:?}", path.notes);
        let far = dense(&path, -5.0).iter().map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max);
        assert!(far <= 20.0 - R_TOOL + 0.005, "climb {climb}: {far}");
    }
    // No blend asked, nothing said.
    let plain = contour_v2(&params(), inside(&square_walls(), &passes)).expect("plain");
    assert!(!plain.notes.iter().any(|n| n.starts_with("turn blends")), "{:?}", plain.notes);
}

#[test]
fn a_short_chamfer_between_two_blends_is_cut_no_nearer_the_wall_than_the_sharp_lap() {
    // A 3 mm chamfer at one corner: its lap is a 1.76 mm line between two
    // 1.5 mm blends, which one fitted arc could span, bowing past it.
    let walls = polygon(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 17.0), (17.0, 20.0), (-20.0, 20.0)]);
    let passes = [region_roughing(&walls, 0.2, -5.0, ALL)];
    let wall = [walls.loops()[0].points().to_vec()];
    for climb in [true, false] {
        let near = |rho: Option<f64>| {
            let cp = ContourParams { blend_turns: rho.is_some(), blend_radius: rho, climb, ..params() };
            let path = contour_v2(&cp, inside(&walls, &passes)).unwrap_or_else(|e| panic!("{rho:?}: {e}"));
            dense(&path, -5.0).iter().map(|q| to_polys(*q, &wall, true)).fold(f64::INFINITY, f64::min)
        };
        let (sharp, blended) = (near(None), near(Some(1.5)));
        assert!(blended >= sharp - 1e-9, "climb {climb}: the blended lap comes to {blended} of the wall, the sharp one to {sharp}");
    }
}

#[test]
fn an_overlap_that_ends_on_a_round_of_the_lap_plans_with_blends_no_nearer_the_wall() {
    use crate::approach::Approach;
    use crate::links::Links;
    // An L pocket: the lap rides a 3 mm round about the inside corner of the
    // wall (2, 2), and its seam is near that round. The opening flattens the
    // round with other chords than the sharp lap (up to 0.004 mm apart), so
    // the end of an overlap on it is on the blended loop within `ARC_TOL`;
    // it never needs a blend there (the nearest blend is over 10 mm away).
    let walls = polygon(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 2.0), (2.0, 2.0), (2.0, 20.0), (-20.0, 20.0)]);
    let passes = [region_roughing(&walls, 0.2, -5.0, ALL)];
    let wall = [walls.loops()[0].points().to_vec()];
    let mut cleared = pass_lines(&passes);
    cleared.extend(walls.offset(-R_TOOL).expect("lap").loops().iter().map(|l| l.points().iter().chain(l.points().first()).copied().collect::<Vec<_>>()));
    for climb in [true, false] {
        for overlap in [0.0, 0.1, 0.5, 1.0, 2.0, 3.0, 5.0, 8.0] {
            let near = |rho: Option<f64>| {
                let links = Links { approach: Approach { overlap, ..Approach::DEFAULT }, ..Links::PLANAR };
                let cp = ContourParams { blend_turns: rho.is_some(), blend_radius: rho, climb, lead: Lead::Arc { radius: 1.5 }, links, ..params() };
                let path = contour_v2(&cp, inside(&walls, &passes)).unwrap_or_else(|e| panic!("climb {climb}, overlap {overlap}, blend {rho:?}: {e}"));
                let pts = dense(&path, -5.0);
                // The corner rest of the blends reaches the user (the five
                // convex corners of the L are its turns).
                let said = path.notes.iter().any(|n| n.starts_with("turn blends: 5 of 5 walked corner(s) rounded - up to "));
                assert_eq!(said, rho.is_some(), "climb {climb}, overlap {overlap}, blend {rho:?}: {:?}", path.notes);
                if rho.is_some() {
                    for q in &pts {
                        assert!(uncovered(*q, R_TOOL, &cleared).is_none(), "climb {climb}, overlap {overlap}, blend {rho:?}: the disc at {q:?} leaves cleared material");
                    }
                }
                pts.iter().map(|q| to_polys(*q, &wall, true)).fold(f64::INFINITY, f64::min)
            };
            let sharp = near(None);
            for rho in [0.5, 3.0] {
                let blended = near(Some(rho));
                assert!(blended >= sharp - 1e-9, "climb {climb}, overlap {overlap}, blend {rho}: the blended lap comes to {blended} of the wall, the sharp one to {sharp}");
            }
        }
    }
}

/// The least distance of the cut moves at `z` to the closed `walls`, each
/// arc as emitted: about its centre (on the lattice), at the radius of its
/// start and at that of its end, the nearer (sampled at 20000 points per
/// arc, far under 1e-9 mm off the circle for these radii).
fn emitted_nearest(path: &Toolpath, z: f64, walls: &[Vec<Point2>]) -> f64 {
    let mut best = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9) {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let Some(arc) = m.arc.as_ref() else {
            for w in walls {
                let n = w.len();
                for i in 0..n {
                    let (c, d) = (w[i], w[(i + 1) % n]);
                    best = best.min(seg(a, c, d)).min(seg(b, c, d)).min(seg(c, a, b)).min(seg(d, a, b));
                }
            }
            continue;
        };
        let o = arc.center;
        let (a0, a1) = ((a.y - o.y).atan2(a.x - o.x), (b.y - o.y).atan2(b.x - o.x));
        let tau = std::f64::consts::TAU;
        let sw = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
        for r in [(a.x - o.x).hypot(a.y - o.y), (b.x - o.x).hypot(b.y - o.y)] {
            for k in 0..=20_000 {
                let t = a0 + sw * f64::from(k) / 20_000.0;
                best = best.min(to_polys(Point2::new(o.x + r * t.cos(), o.y + r * t.sin()), walls, true));
            }
        }
    }
    best
}

#[test]
fn a_blend_arc_as_emitted_is_never_nearer_the_wall_than_the_sharp_lap() {
    // The chamfer of the test above with a 0.5 mm blend: the fitted blend
    // arc is no nearer than the sharp lap, but its centre on the lattice put
    // it 2e-7 mm nearer at the radius of its start. The fit guard measures
    // the arcs as emitted: such a piece runs on its chords, or the blend is
    // refused by name; it is never cut nearer.
    let walls = polygon(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 17.0), (17.0, 20.0), (-20.0, 20.0)]);
    let passes = [region_roughing(&walls, 0.2, -5.0, ALL)];
    let wall = [walls.loops()[0].points().to_vec()];
    for climb in [true, false] {
        let plan = |rho: Option<f64>| contour_v2(&ContourParams { blend_turns: rho.is_some(), blend_radius: rho, climb, ..params() }, inside(&walls, &passes));
        let sharp = emitted_nearest(&plan(None).expect("sharp"), -5.0, &wall);
        for rho in [0.5, 1.5] {
            match plan(Some(rho)) {
                Ok(p) => {
                    let near = emitted_nearest(&p, -5.0, &wall);
                    // 1e-12: the round-off of this measure, a part split at another point.
                    assert!(near >= sharp - 1e-12, "climb {climb}, blend {rho}: the emitted lap comes to {near} of the wall, the sharp one to {sharp}");
                }
                Err(e) => {
                    let text = e.to_string();
                    assert!(rho == 0.5 && text.contains(camcraft_pathkernel::finish::BLEND_CUTS_WALL), "climb {climb}, blend {rho}: {text}");
                }
            }
        }
    }
}
