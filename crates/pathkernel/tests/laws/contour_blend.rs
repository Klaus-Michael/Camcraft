//! #8184, the blend laws of the contour recipe (`docs/decisions/8184-v2-contour-blends.md`):
//! each turn of a finish lap that is sharper than the blend radius rides one arc of that radius;
//! the blended lap stays in the cutter-centre area within the plan tolerance and each tool disc on
//! it stays in the material that the clearing cuts and the sharp lap cleared; the leads and the
//! seams of the finish stay; a blend that does not fit is refused by name.
//!
//! The checks are independent of the stage: the area is read as plane geometry (the square
//! inset by the tool radius) and each disc is sampled against the cuts and the sharp lap.
//! The setup is the one of `contour_recipe`: tool D8 (R 4).

use super::boundary_field::{TOL, circle, p, poly};
use super::common::{square_region, tool};
use super::contour_recipe::{Setup, leads, recipe, setup, setup_at};
use super::finish_lap::{Clearing, center, lap_region, loops_of};
use camcraft_pathkernel::finish::{BAD_BLEND_INPUT, BLEND_AT_SEAM, BLEND_NO_FIT, BLEND_UNCLEARED, LeadIn, LeadKind, blend};
use camcraft_pathkernel::fit::FitPart;
use camcraft_pathkernel::order::Direction;
use camcraft_pathkernel::recipe_contour::{ContourLeads, ContourPlan, ContourRecipe, ContourRefusal, contour_recipe};
use camcraft_pathkernel::{Bounds, MaterialSide, Point2, Region, Stage, Verdict, WorkPlane, region};
use std::f64::consts::{FRAC_PI_2, SQRT_2};

const SQUARE: [(f64, f64); 4] = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
/// The half-width of the lap of [`SQUARE`]: the wall less the tool radius.
const LAP: f64 = 16.0;

fn with_blend<'a>(s: &'a Setup, c: &'a Clearing, rho: Option<f64>, overlap: f64) -> ContourRecipe<'a> {
    ContourRecipe { blend: rho, ..recipe(s, c, leads(LeadKind::Arc, FRAC_PI_2, overlap)) }
}

/// The plan and its notes: no fallback, and no note but the corner rest of the blends.
fn planned_with_notes(rc: &ContourRecipe<'_>) -> (ContourPlan, Vec<String>) {
    match contour_recipe(rc) {
        Ok(Verdict::Done { out, fallbacks, notes }) if fallbacks.is_empty() => {
            let notes: Vec<String> = notes.iter().map(|n| n.text().to_string()).collect();
            assert!(notes.iter().all(|n| n.starts_with("turn blends: ")), "no other note: {notes:?}");
            (out, notes)
        }
        Ok(v) => panic!("not a plain plan: {v:?}"),
        Err(e) => panic!("refused: {}", e.text()),
    }
}

fn planned(rc: &ContourRecipe<'_>) -> ContourPlan {
    planned_with_notes(rc).0
}

/// The farthest (max of |x| and |y|) that a fitted arc of the first lap reaches, 65 points an arc.
fn bow(plan: &ContourPlan) -> f64 {
    let pts = plan.arcs[0].lap.iter().filter_map(FitPart::arc).flat_map(|a| (0..=64).map(move |k| a.point(f64::from(k) / 64.0).0));
    pts.map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max)
}

fn refused(rc: &ContourRecipe<'_>) -> ContourRefusal {
    let Err(e) = contour_recipe(rc) else { panic!("the blend is refused") };
    e
}

fn seg(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

fn to_polys(q: Point2, polys: &[Vec<Point2>]) -> f64 {
    polys.iter().flat_map(|pl| pl.windows(2).map(|w| seg(q, w[0], w[1]))).fold(f64::INFINITY, f64::min)
}

/// True when the disc of radius `r` about `q` is covered by the discs about `cleared` (a slack of
/// 0.002): 4 circles of 36 points and the centre.
fn covered(q: Point2, r: f64, cleared: &[Vec<Point2>]) -> bool {
    let mut probes = vec![q];
    for ring in 1..=4 {
        let rr = r * f64::from(ring) / 4.0 - 0.002;
        probes.extend((0..36).map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 36.0;
            p(q.x + rr * a.cos(), q.y + rr * a.sin())
        }));
    }
    probes.iter().all(|x| to_polys(*x, cleared) <= r + 0.002)
}

#[test]
fn contour_blend_each_turn_of_a_square_rides_one_arc_in_the_area_and_in_cleared_material() {
    let s = setup_at(poly(&SQUARE), vec![], 0.0);
    for rho in [1.0, 2.5, 4.0] {
        for overlap in [0.0, 1.0] {
            let (sharp, none) = planned_with_notes(&with_blend(&s, &s.clearing, None, overlap));
            let (plan, notes) = planned_with_notes(&with_blend(&s, &s.clearing, Some(rho), overlap));
            let b = plan.blend.expect("the blend readings");
            assert_eq!(b.turns, 4, "{rho}: the four turns");
            assert!((b.rest - rho * (SQRT_2 - 1.0)).abs() < 0.005, "{rho}: the corner rest {}", b.rest);
            assert!(sharp.blend.is_none() && none.is_empty(), "no blend asked, none read, none said");
            // The corner rest reaches the user, in the words of the old planner.
            let said = format!("turn blends: 4 of 4 walked corner(s) rounded - up to {:.4} mm of corner rest left", b.rest);
            assert!(notes.len() == 1 && notes[0].starts_with(&said), "{rho}: {notes:?}");
            let (l, k) = (&plan.finish.laps[0], &sharp.finish.laps[0]);
            // The leads and the seams of the finish stay.
            assert_eq!((l.lead_in(), l.lead_out(), l.plunge()), (k.lead_in(), k.lead_out(), k.plunge()), "{rho}: the leads stay");
            assert_eq!((l.lap().first(), l.lap().last()), (k.lap().first(), k.lap().last()), "{rho}: the seams stay");
            // In the area: never past the lap square, so never into the wall.
            let far = l.lap().iter().map(|q| q.x.abs().max(q.y.abs())).fold(0.0_f64, f64::max);
            assert!(far <= LAP + 1e-6, "{rho}: the blended lap reaches {far}");
            // So are the moves: no fitted arc bows past the lap square (the sharp lap's lines).
            assert!(bow(&plan) <= LAP + 1e-6, "{rho}: a fitted arc reaches {}", bow(&plan));
            // Each turn is one arc of the radius about the corner centre.
            let c = LAP - rho;
            let arcs = plan.arcs[0].lap.iter().filter_map(FitPart::arc).filter(|a| (a.radius() - rho).abs() < 1e-3);
            let centred = arcs.filter(|a| (a.centre().x.abs() - c).abs() < 1e-3 && (a.centre().y.abs() - c).abs() < 1e-3).count();
            assert_eq!(centred, 4, "{rho}: one arc at each turn: {:?}", plan.arcs[0].lap);
            // Each tool disc stays in what the cuts and the sharp lap cleared.
            let mut cleared = s.clearing.cuts.clone();
            cleared.push(k.lap().to_vec());
            for w in l.lap().windows(2) {
                for t in [0.0, 0.5] {
                    let q = p(w[0].x + t * (w[1].x - w[0].x), w[0].y + t * (w[1].y - w[0].y));
                    assert!(covered(q, 4.0, &cleared), "{rho}: the disc at {q:?} leaves cleared material");
                }
            }
        }
    }
}

#[test]
fn contour_blend_a_round_wall_has_no_turn_and_keeps_its_lap() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let sharp = planned(&with_blend(&s, &s.clearing, None, 0.0));
    let plan = planned(&with_blend(&s, &s.clearing, Some(4.0), 0.0));
    assert_eq!(plan.blend.map(|b| b.turns), Some(0), "a round wall has no turn");
    // With no turn the blended lap is the sharp lap, point for point.
    assert_eq!(plan.finish.laps[0].lap(), sharp.finish.laps[0].lap(), "the lap stays");
}

/// A square of half-width 20 with rounds of `round` at its corners, 16 chords a quarter.
fn rounded(round: f64) -> Vec<Point2> {
    let c = 20.0 - round;
    let mut pts = Vec::new();
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        for j in 0..=16 {
            let a = FRAC_PI_2 * (k as f64 - 1.0 + f64::from(j) / 16.0);
            pts.push(p(sx * c + round * a.cos(), sy * c + round * a.sin()));
        }
    }
    pts
}

#[test]
fn contour_blend_out_of_cleared_material_is_refused_by_name() {
    // Rounds of 5: the lap turns on a round of 1, which the blend of 4 pulls in by 1.24. With the
    // clearing of the finish (the area at the leave swept) it plans, and the rounds are turns.
    let s = setup(rounded(5.0), vec![]);
    let plan = planned(&with_blend(&s, &s.clearing, Some(4.0), 0.0));
    let b = plan.blend.expect("readings");
    assert_eq!(b.turns, 4, "the four rounds are turns");
    assert!((b.rest - 3.0 * (SQRT_2 - 1.0)).abs() < 0.01, "the rest off the round: {}", b.rest);
    // The stage alone, given no clearing: it reads nothing as cleared but the band that the sharp
    // lap sweeps, no wider than the tool, which holds no tool disc of the lap; the stage names it.
    let sharp = planned(&with_blend(&s, &s.clearing, None, 0.0));
    let area = lap_region(rounded(5.0), vec![]);
    let Err(e) = blend(&area, sharp.finish, (&Region::empty(), &[]), 4.0, TOL) else { panic!("refused") };
    assert_eq!(e.reason(), BLEND_UNCLEARED, "{}", e.text());
    assert!(e.text().contains(" at X"), "the place is named: {}", e.text());
}

#[test]
fn contour_blend_that_does_not_fit_is_refused_by_name() {
    // A slot whose lap is 7 wide: two blends of 4 need 8 across it, so the opening loses the loop.
    let slot = setup_at(poly(&[(-20.0, -7.5), (20.0, -7.5), (20.0, 7.5), (-20.0, 7.5)]), vec![], 0.0);
    let e = refused(&with_blend(&slot, &slot.clearing, Some(4.0), 0.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, BLEND_NO_FIT), "{}", e.text());
    planned(&with_blend(&slot, &slot.clearing, Some(3.0), 0.0));
    // A spur 12 wide (its lap 4 wide) off the square: the opening cuts off the whole spur, a
    // half turn, not one turn.
    let spur = poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (6.0, 20.0), (6.0, 35.0), (-6.0, 35.0), (-6.0, 20.0), (-20.0, 20.0)]);
    let s = setup_at(spur, vec![], 0.0);
    let e = refused(&with_blend(&s, &s.clearing, Some(4.0), 0.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, BLEND_NO_FIT), "{}", e.text());
    planned(&with_blend(&s, &s.clearing, Some(1.5), 0.0));
}

#[test]
fn contour_blend_at_the_seam_is_refused_by_name() {
    // A chamfer of 3 on one corner: its lap edge is 0.93 long, and the lap starts at its middle,
    // nearest the last cut. The blend of 4 rounds the whole chamfer away, with the seam.
    let walls = poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 17.0), (17.0, 20.0), (-20.0, 20.0)]);
    let s = setup_at(walls, vec![], 0.0);
    let mut c = Clearing { cuts: s.clearing.cuts.clone(), swept: s.clearing.swept.clone(), places: vec![] };
    c.cuts.push(vec![p(10.0, 10.0), p(15.5, 15.5)]);
    // Leads of radius 1 fit at the chamfer.
    let small = ContourLeads { lead_in: LeadIn::new(LeadKind::Arc, 1.0, FRAC_PI_2).unwrap(), out_radius: 1.0, lift: 0.0, overlap: 0.0 };
    let at = |rho: Option<f64>| ContourRecipe { blend: rho, ..recipe(&s, &c, small) };
    let sharp = planned(&at(None));
    let start = sharp.finish.laps[0].lap()[0];
    assert!((start.x - start.y).abs() < 1e-6 && start.x > 15.0, "the lap starts on the chamfer: {start:?}");
    let e = refused(&at(Some(4.0)));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, BLEND_AT_SEAM), "{}", e.text());
    // A blend of 0.5 keeps the middle of the chamfer.
    planned(&at(Some(0.5)));
    // On the square the lap starts at an edge middle, 16 from each corner: an overlap of 10 ends
    // before the blend of 4 leaves the edge, an overlap of 14 ends in it.
    let sq = setup_at(poly(&SQUARE), vec![], 0.0);
    planned(&with_blend(&sq, &sq.clearing, Some(4.0), 10.0));
    let e = refused(&with_blend(&sq, &sq.clearing, Some(4.0), 14.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, BLEND_AT_SEAM), "{}", e.text());
}

#[test]
fn contour_blend_bad_radius_is_refused_by_name() {
    let s = setup_at(poly(&SQUARE), vec![], 0.0);
    for rho in [0.0, -1.0, f64::NAN, f64::INFINITY, 4.5, TOL / 2.0] {
        let e = refused(&with_blend(&s, &s.clearing, Some(rho), 0.0));
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, BAD_BLEND_INPUT), "{rho}: {}", e.text());
    }
}

/// The nearest that the finish laps of `plan` come to `wall` (closed polylines), each lap edge
/// read at 9 points.
fn nearest(plan: &ContourPlan, wall: &[Vec<Point2>]) -> f64 {
    plan.finish.laps.iter().flat_map(|l| l.lap().windows(2)).flat_map(|w| (0..=8).map(move |k| {
        let t = f64::from(k) / 8.0;
        p(w[0].x + t * (w[1].x - w[0].x), w[0].y + t * (w[1].y - w[0].y))
    })).map(|q| to_polys(q, wall)).fold(f64::INFINITY, f64::min)
}

#[test]
fn contour_blend_a_conventional_lap_walks_its_loop_the_other_way() {
    // Since #7775 a conventional lap runs against its loop; the blended lap walks it the same way.
    let s = setup_at(poly(&SQUARE), vec![], 0.0);
    for rho in [1.0, 4.0] {
        let rc = ContourRecipe { direction: Direction::Conventional, ..with_blend(&s, &s.clearing, Some(rho), 0.0) };
        let sharp = planned(&ContourRecipe { blend: None, ..rc });
        let plan = planned(&rc);
        assert_eq!(plan.blend.map(|b| b.turns), Some(4), "{rho}: the four turns");
        let (l, k) = (&plan.finish.laps[0], &sharp.finish.laps[0]);
        assert_eq!((l.lap().first(), l.lap().last()), (k.lap().first(), k.lap().last()), "{rho}: the seams stay");
        let parts = &plan.arcs[0].lap;
        assert!(parts.iter().filter_map(FitPart::arc).all(|a| !a.ccw()), "{rho}: clockwise, as the sharp lap: {parts:?}");
        let c = LAP - rho;
        let centred = parts.iter().filter_map(FitPart::arc).filter(|a| (a.radius() - rho).abs() < 1e-3 && (a.centre().x.abs() - c).abs() < 1e-3 && (a.centre().y.abs() - c).abs() < 1e-3);
        assert_eq!(centred.count(), 4, "{rho}: one arc at each turn");
        assert!(bow(&plan) <= LAP + 1e-6, "{rho}: a fitted arc reaches {}", bow(&plan));
    }
    // A round wall has no turn: the conventional lap plans and stays.
    let r = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let rc = ContourRecipe { direction: Direction::Conventional, ..with_blend(&r, &r.clearing, Some(4.0), 0.0) };
    assert_eq!(planned(&rc).blend.map(|b| b.turns), Some(0), "no turn on a round wall");
}

/// An outside contour round `part` in `stock`, the passes run on the loops of the outside area.
fn outside(part: Vec<Point2>, stock: Region) -> Setup {
    let mut s = setup_at(part, vec![], 0.0);
    s.bounds = Bounds::new(Some(stock), Region::empty(), 0.0, -10.0).unwrap();
    let rough = region(&s.sel, MaterialSide::Outside, &s.bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), 0.0).unwrap();
    s.clearing = Clearing { cuts: loops_of(center(&rough)), swept: center(&rough).clone(), places: vec![] };
    s
}

#[test]
fn contour_blend_an_outside_lap_reads_the_part_wall_and_never_the_stock_outline() {
    let stock = || square_region(-60.0, -60.0, 120.0);
    // A tongue 6 wide off the stock, 31 from the lap round the part.
    let tongue = || Region::new(vec![camcraft_pathkernel::Loop::new(poly(&[(-60.0, -60.0), (60.0, -60.0), (60.0, 60.0), (3.0, 60.0), (3.0, 80.0), (-3.0, 80.0), (-3.0, 60.0), (-60.0, 60.0)])).unwrap()]).unwrap();
    // A lobe 30 wide on a neck 6 wide: the opening of the whole area would part it off as a loop.
    let lobe = || {
        let xy = [(-60.0, -60.0), (60.0, -60.0), (60.0, 60.0), (3.0, 60.0), (3.0, 70.0), (15.0, 70.0), (15.0, 100.0), (-15.0, 100.0), (-15.0, 70.0), (-3.0, 70.0), (-3.0, 60.0), (-60.0, 60.0)];
        Region::new(vec![camcraft_pathkernel::Loop::new(poly(&xy)).unwrap()]).unwrap()
    };
    for st in [stock(), tongue(), lobe()] {
        let s = outside(circle(p(0.0, 0.0), 25.0), st);
        let rc = ContourRecipe { side: MaterialSide::Outside, ..with_blend(&s, &s.clearing, Some(4.0), 0.0) };
        let (plan, notes) = planned_with_notes(&rc);
        assert_eq!(plan.blend.map(|b| b.turns), Some(0), "the round part has no turn: no stock corner is one");
        assert!(notes.is_empty(), "no corner rest to say: {notes:?}");
    }
    // An L part: one turn, at its inside corner; none at the stock corners.
    let l = poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 0.0), (0.0, 0.0), (0.0, 20.0), (-20.0, 20.0)]);
    for st in [stock(), tongue(), lobe()] {
        let s = outside(l.clone(), st);
        for direction in [Direction::Climb, Direction::Conventional] {
            let rc = ContourRecipe { side: MaterialSide::Outside, direction, ..with_blend(&s, &s.clearing, Some(4.0), 0.0) };
            let sharp = planned(&ContourRecipe { blend: None, ..rc });
            let plan = planned(&rc);
            let b = plan.blend.expect("readings");
            assert_eq!(b.turns, 1, "{direction:?}: the inside corner only");
            let at = b.rest_at.expect("its place");
            assert!(at.x > 0.0 && at.y > 0.0 && at.x < 10.0 && at.y < 10.0, "{direction:?}: the rest at the inside corner: {at:?}");
            // Never nearer to the part than the sharp lap.
            let wall = vec![l.iter().chain(l.first()).copied().collect::<Vec<_>>()];
            let (near, sharp_near) = (nearest(&plan, &wall), nearest(&sharp, &wall));
            assert!(near >= sharp_near, "{direction:?}: off the part: {near} against {sharp_near}");
        }
    }
}

#[test]
fn contour_blend_a_long_overlap_whose_end_is_clear_of_the_blend_plans() {
    // 40 mm square, R4, blend 4: the blend of the corner covers X12 to X16 on the top wall. An
    // overlap of 25 or 30 ends at X7 or X2 on it, clear of the blend: the lap ends there.
    let sq = setup_at(poly(&SQUARE), vec![], 0.0);
    for overlap in [25.0, 30.0] {
        let sharp = planned(&with_blend(&sq, &sq.clearing, None, overlap));
        let plan = planned(&with_blend(&sq, &sq.clearing, Some(4.0), overlap));
        let (l, k) = (&plan.finish.laps[0], &sharp.finish.laps[0]);
        assert_eq!(l.lap().last(), k.lap().last(), "{overlap}: the end stays");
        assert_eq!((l.lead_out(), l.lead_in()), (k.lead_out(), k.lead_in()), "{overlap}: the leads stay");
        let end = *l.lap().last().unwrap();
        assert!((end.y - LAP).abs() < 1e-6 && end.x < 12.0, "{overlap}: on the top wall, clear of the blend: {end:?}");
        assert_eq!(plan.blend.map(|b| b.turns), Some(4), "{overlap}");
    }
    // An end in the blend is still refused by name.
    let e = refused(&with_blend(&sq, &sq.clearing, Some(4.0), 18.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, BLEND_AT_SEAM), "{}", e.text());
}

#[test]
fn contour_blend_round_an_l_island_keeps_off_the_island_as_the_sharp_lap() {
    // An L-shaped island in an 80 mm square pocket: four pocket turns and the inside corner of the
    // island; the blended laps come no nearer to the island than the sharp laps (3.995, tool R4):
    // off the turns they are the sharp laps.
    let island = poly(&[(-15.0, -15.0), (15.0, -15.0), (15.0, 0.0), (0.0, 0.0), (0.0, 15.0), (-15.0, 15.0)]);
    let pocket = poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]);
    let s = setup_at(pocket, vec![island.clone()], 0.0);
    let wall = vec![island.iter().chain(island.first()).copied().collect::<Vec<_>>()];
    for rho in [1.0, 2.5, 4.0] {
        for overlap in [0.0, 1.0] {
            let sharp = planned(&with_blend(&s, &s.clearing, None, overlap));
            let plan = planned(&with_blend(&s, &s.clearing, Some(rho), overlap));
            assert_eq!(plan.blend.map(|b| b.turns), Some(5), "{rho} {overlap}: four pocket turns and the island's inside corner");
            let arc = plan.arcs.iter().flat_map(|a| a.lap.iter().filter_map(FitPart::arc));
            let at_corner = arc.filter(|a| (a.radius() - rho).abs() < 1e-3 && a.centre().x > 0.0 && a.centre().y > 0.0 && a.centre().x < 10.0).count();
            assert_eq!(at_corner, 1, "{rho} {overlap}: one arc of the radius at the inside corner");
            let (near, sharp_near) = (nearest(&plan, &wall), nearest(&sharp, &wall));
            // 3.995: the rounds of the area are flattened within ARC_TOL (0.005).
            assert!(near >= sharp_near && near >= 4.0 - 0.005 - 1e-6, "{rho} {overlap}: {near} against {sharp_near}");
        }
    }
}
