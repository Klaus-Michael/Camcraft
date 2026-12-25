//! #7656, law `hairpin_t_room`: why the hairpin stage (b3) refuses control 3 (the T pocket, S X0 Y28, tool D8, leave 0.2, step 1.6) with `HAIRPIN_NO_ROOM` at X43.71 Y45.80
//! (`docs/decisions/7656-hairpin-t-room.md`). The cause is a true rule of the corner, not a gap of the stage: the far corner of the bar (the clearing corner X45.8 Y45.8) is
//! left by front 17 as a sliver 1.02 mm long, and the biarc of front 16 lands radially on that sliver from a return end that is nearer than the wall stop to the top wall.
//! Every number is computed here from the T, from S and from the fronts' ends, not from the stage.

use super::boundary_field::{STEP, TOL, p, pocket};
use super::branch_order::order_of;
use super::distance_field::{RHO0, run};
use super::finish_lap::t_pocket;
use camcraft_pathkernel::distance::DistanceField;
use camcraft_pathkernel::hairpin::{HAIRPIN_NO_ROOM, HairpinInput, hairpin};
use camcraft_pathkernel::{KernelRegion, Point2, Stage};

const S: (f64, f64) = (0.0, 28.0);
/// The far corner of the clearing region: the corner (50, 50) of the T, moved in by the tool radius 4 and the leave 0.2.
const WALL: f64 = 45.8;
const FRONT_16: usize = 16;
const FRONT_17: usize = 17;

fn setup() -> (KernelRegion, DistanceField) {
    let r = pocket(t_pocket(), vec![]);
    let f = run(&r, p(S.0, S.1), STEP, RHO0);
    (r, f)
}

/// The angle (rad, about S) of the point.
fn polar(q: Point2) -> f64 {
    (q.y - S.1).atan2(q.x - S.0)
}

/// The ends of the first branch of the front (the one in the far corner of the bar, right side): its start and end, in the direction of the climb cut (counter-clockwise about S).
fn ends(f: &DistanceField, front: usize) -> (Point2, Point2) {
    let b = &f.fronts()[front].branches()[0];
    (b.pieces().first().unwrap().point(0.0), b.pieces().last().unwrap().point(1.0))
}

/// The point of the front `radius` about S at the angle `a`.
fn at(radius: f64, a: f64) -> Point2 {
    p(S.0 + radius * a.cos(), S.1 + radius * a.sin())
}

/// The distance (mm) of a point of the corner to the nearer of the right wall and the top wall.
fn wall(q: Point2) -> f64 {
    (WALL - q.x).min(WALL - q.y)
}

/// The half circle of the turn-back of the diameter `d`, tangent to the front `rho` at the angle `a` (the centre on the side of S, the sweep counter-clockwise like the cut): its largest excess over the right and top walls (mm); above 0 it leaves the region.
fn turn_excess(rho: f64, d: f64, a: f64) -> f64 {
    let c = at(rho - d / 2.0, a);
    (0..=200)
        .map(|i| {
            let t = a + std::f64::consts::PI * f64::from(i) / 200.0;
            let q = p(c.x + d / 2.0 * t.cos(), c.y + d / 2.0 * t.sin());
            (q.x - WALL).max(q.y - WALL)
        })
        .fold(f64::MIN, f64::max)
}

#[test]
fn hairpin_t_room_the_refusal_is_at_the_end_of_the_front_16_branch_in_the_far_corner() {
    let (r, f) = setup();
    let e = hairpin(&r, &f, &order_of(&f), &HairpinInput::new(STEP, TOL).unwrap()).unwrap_err();
    assert_eq!((e.stage(), e.reason()), (Stage::Hairpin, HAIRPIN_NO_ROOM), "{e}");
    let (at, (_, end16)) = (e.place().expect("the refusal names its place"), ends(&f, FRONT_16));
    assert!((at.x - end16.x).hypot(at.y - end16.y) <= 1e-6, "the place {at:?} is the end of the front 16 branch {end16:?}");
    // The branch is the arc of front 16 (rho 47.2) from the right wall to the top wall: the corner is the place.
    let (start16, _) = ends(&f, FRONT_16);
    assert!((f.fronts()[FRONT_16].rho() - 47.2).abs() <= 1e-9 && (start16.x - WALL).abs() <= 1e-9 && (end16.y - WALL).abs() <= 1e-9);
}

#[test]
fn hairpin_t_room_the_biarc_of_front_16_lands_on_the_sliver_of_front_17_from_a_return_end_that_is_too_near_the_top_wall() {
    let (_, f) = setup();
    let stop = HairpinInput::new(STEP, TOL).unwrap().wall_stop();
    assert!((stop - 3.3).abs() <= 1e-12);
    let (rho16, rho17) = (f.fronts()[FRONT_16].rho(), f.fronts()[FRONT_17].rho());
    assert!((rho17 - rho16 - STEP).abs() <= 1e-9, "the next front is one step out");
    let (s17, e17) = ends(&f, FRONT_17);
    let (lo, hi) = (polar(s17), polar(e17));
    assert!(
        lo < hi && (s17.x - WALL).abs() <= 1e-9 && (e17.y - WALL).abs() <= 1e-9,
        "front 17 has only the sliver in the corner: from the right wall to the top wall"
    );
    // The biarc is the half circle of radius (d + step) / 2 from the return end: it ends on the front a step ahead of the return's front plus d, on the same ray from S.
    // So its return end is at the polar angle of the sliver, on the front d behind front 16: there it is nearer to the top wall than the wall stop, for each d that has a cut.
    for d in [4.0, 3.2, 2.4] {
        let worst = (0..=400).map(|i| wall(at(rho16 - d, lo + (hi - lo) * f64::from(i) / 400.0))).fold(f64::MIN, f64::max);
        assert!(worst < stop - 0.2, "d {d}: the return end is at most {worst:.3} from the walls, the wall stop is {stop}");
    }
    // d = 5: the turn-back leaves the region for each cut end at or after 5.0 mm along the branch, and the sliver starts 5.1 mm along it, so no return end can be on the sliver.
    let s16 = ends(&f, FRONT_16).0;
    let a0 = polar(s16);
    let to_sliver = (lo - a0) * rho16;
    assert!((to_sliver - 5.1).abs() <= 0.1, "the sliver starts {to_sliver:.3} mm along front 16");
    let a_cut = |s: f64| a0 + s / rho16;
    assert!(turn_excess(rho16, 5.0, a_cut(5.0)) > 0.0, "a cut end 5.0 mm along: the turn-back of 5.0 leaves");
    assert!(turn_excess(rho16, 5.0, a_cut(4.8)) <= 0.0, "a cut end 4.8 mm along: the turn-back of 5.0 fits, and its return ends before the sliver");
    assert!(a_cut(4.8) < lo, "the return of a cut that ends at 4.8 ends at or before it");
}

#[test]
fn hairpin_t_room_front_17_in_the_corner_is_a_sliver_that_no_hairpin_of_the_list_fits() {
    let (_, f) = setup();
    let stop = HairpinInput::new(STEP, TOL).unwrap().wall_stop();
    let rho17 = f.fronts()[FRONT_17].rho();
    let (s17, e17) = ends(&f, FRONT_17);
    let chord = (s17.x - e17.x).hypot(s17.y - e17.y);
    assert!(chord > 1.0 && chord < 1.1, "the sliver is {chord:.3} mm long");
    // The points at least the wall stop from both walls are the square below X42.5 Y42.5; the farthest of them from S is its corner.
    let apex = (WALL - stop, WALL - stop);
    let reach = (apex.0 - S.0).hypot(apex.1 - S.1);
    assert!((reach - 44.9).abs() <= 0.01, "the free square reaches {reach:.3} mm from S");
    // d = 3.2 and 2.4: the front d behind the sliver is farther from S than that: no return end is a wall stop from the walls.
    for d in [3.2, 2.4] {
        assert!(rho17 - d > reach + 0.5, "d {d}: the front behind is at {} from S", rho17 - d);
    }
    // d = 5.0 and 4.0: the front behind has room, but the half circle of the turn-back leaves for each cut end of the sliver.
    let (lo, hi) = (polar(s17), polar(e17));
    for d in [5.0, 4.0] {
        let cuts = (20..=100).map(|i| lo + (hi - lo) * f64::from(i) / 100.0);
        let fits = cuts.filter(|a| turn_excess(rho17, d, *a) <= 0.0).count();
        assert_eq!(fits, 0, "d {d}: no cut end of the sliver holds the turn-back");
    }
}
