//! #4895 step b2, law `branch_order`: the branch order and the cut locus
//! ends of the edge-walking fronts (`docs/design/path-kernel-k0-rev3.md`
//! 4.2 "The branch split", 6.4, 7.3 row b2; `docs/decisions/4895-branch-order.md`).
//! Control 4: branch A is under the pin (the wider passage), branch B over
//! it, on each front; the two branches meet on the line from S through the
//! pin centre. The side of a branch is judged here from the geometry of the
//! pocket alone, not from the widths that the stage computes.

use super::boundary_field::{S4, STEP, TOL, control4, p, pocket, poly};
use super::distance_field::{RHO0, run};
use super::hairpin_kit::diamond_region;
use camcraft_pathkernel::Point2;
use camcraft_pathkernel::distance::DistanceField;
use camcraft_pathkernel::order::{BranchOrder, branch_order};
use std::f64::consts::TAU;
use std::sync::OnceLock;

const PIN: (f64, f64) = (0.0, 5.0);

fn field4() -> &'static DistanceField {
    static F: OnceLock<DistanceField> = OnceLock::new();
    F.get_or_init(|| run(&control4(), p(S4.0, S4.1), STEP, RHO0))
}

pub(super) fn order_of(f: &DistanceField) -> BranchOrder {
    let v = branch_order(f).unwrap();
    assert!(v.postable(), "the order is a done verdict");
    v.out().unwrap().clone()
}

fn order4() -> &'static BranchOrder {
    static O: OnceLock<BranchOrder> = OnceLock::new();
    O.get_or_init(|| order_of(field4()))
}

fn mid(f: &DistanceField, front: usize, branch: usize) -> Point2 {
    let b = &f.fronts()[front].branches()[branch];
    let (a, z) = (b.pieces().first().unwrap().point(0.0), b.pieces().last().unwrap().point(1.0));
    p((a.x + z.x) / 2.0, (a.y + z.y) / 2.0)
}

/// Which side of the line from S through the pin centre `q` is on: positive
/// is the side under the pin (the origin side, the 40 mm passage).
fn side(f: &DistanceField, q: Point2) -> f64 {
    let (s, c) = (f.at(), p(PIN.0, PIN.1));
    (c.x - s.x) * (q.y - s.y) - (c.y - s.y) * (q.x - s.x)
}

#[test]
fn branch_order_control_4_cuts_the_wider_passage_under_the_pin_first_on_every_front() {
    let (f, o) = (field4(), order4());
    assert_eq!(o.fronts().len(), f.fronts().len(), "one order for each front");
    // The passages of the pocket along the axis of the pin: under it R50 - (-5) - 15 = 40, over it 50 - 5 - 15 = 30 (design 6.4).
    let (under, over) = (50.0 + 5.0 - 15.0, 50.0 - 5.0 - 15.0);
    assert!(under > over);
    for (k, fo) in o.fronts().iter().enumerate() {
        assert!((fo.rho() - f.fronts()[k].rho()).abs() <= 1e-12);
        let r = fo.ranked();
        assert_eq!(r.len(), 2, "rho {}: branch A and branch B", fo.rho());
        assert_ne!(r[0].branch(), r[1].branch());
        assert!(r.iter().all(|x| x.branch() < 2));
        assert!(side(f, mid(f, k, r[0].branch())) > 0.0, "rho {}: branch A is not under the pin", fo.rho());
        assert!(side(f, mid(f, k, r[1].branch())) < 0.0, "rho {}: branch B is not over the pin", fo.rho());
        assert!(r[0].width() > r[1].width(), "rho {}: A is the wider passage", fo.rho());
    }
}

#[test]
fn branch_order_control_4_ends_the_two_branches_at_the_cut_locus_on_the_line_through_the_pin() {
    let (f, o) = (field4(), order4());
    let (s, c) = (f.at(), p(PIN.0, PIN.1));
    let d = (c.x - s.x).hypot(c.y - s.y);
    let u = p((c.x - s.x) / d, (c.y - s.y) / d);
    let cut_fronts = f
        .fronts()
        .iter()
        .filter(|fr| fr.branches().iter().any(|b| b.ends().is_some_and(|e| e.contains(&camcraft_pathkernel::distance::End::CutLocus))))
        .count();
    assert!(cut_fronts >= 5, "{cut_fronts} fronts reach the cut locus");
    assert_eq!(o.cut_ends().len(), cut_fronts, "one cut locus end for each front that reaches it");
    for e in o.cut_ends() {
        assert_eq!(e.ranks(), [0, 1], "branch A meets branch B");
        let off = ((e.at().x - c.x) * u.y - (e.at().y - c.y) * u.x).abs();
        assert!(off <= TOL && (e.at().x - c.x) * u.x + (e.at().y - c.y) * u.y > 15.0, "cut end {:?} off the line by {off}", e.at());
        assert!(e.front() < f.fronts().len());
    }
    // The ends are the cut points of the field, one for one.
    let pts = f.cut_points();
    assert_eq!(pts.len(), o.cut_ends().len());
    for e in o.cut_ends() {
        assert!(pts.iter().any(|q| (q.x - e.at().x).hypot(q.y - e.at().y) <= 1e-6), "{:?} is no cut point of the field", e.at());
    }
    let rho: Vec<f64> = o.cut_ends().iter().map(|e| o.fronts()[e.front()].rho()).collect();
    assert!(rho.windows(2).all(|w| w[0] < w[1]), "the ends go by rising rho");
}

#[test]
fn branch_order_is_pure() {
    assert_eq!(order_of(field4()), order_of(field4()));
}

#[test]
fn branch_order_without_an_island_is_one_closed_branch_and_no_cut_end() {
    let r = pocket(poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)]), vec![]);
    let f = run(&r, p(3.0, -2.0), STEP, 4.0);
    let o = order_of(&f);
    assert!(o.cut_ends().is_empty());
    assert_eq!(o.fronts().len(), f.fronts().len());
    for (k, fo) in o.fronts().iter().enumerate() {
        assert_eq!(fo.ranked().len(), f.fronts()[k].branches().len());
        assert!(fo.ranked().iter().enumerate().all(|(i, x)| x.branch() < fo.ranked().len() && fo.ranked()[..i].iter().all(|y| y.branch() != x.branch())));
    }
    // A closed circle has no chord: width 0.
    assert!(o.fronts()[0].ranked()[0].width().abs() <= 1e-9);
}

#[test]
fn branch_order_at_equal_passages_takes_the_nearer_start_then_the_lower_polar_angle() {
    // A square pocket with a square island on the axis of S: the two sides
    // are mirror images. The widths and the starts are equal within the
    // tolerance, so the lower polar angle about S decides: the side with the
    // greater x (angle near 0) is branch A, the same on each front.
    let r =
        pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![poly(&[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)])]);
    let f = run(&r, p(0.0, -30.0), STEP, 4.0);
    let o = order_of(&f);
    let mut two = 0;
    for (k, fo) in o.fronts().iter().enumerate() {
        if fo.ranked().len() == 2 {
            two += 1;
            let a = mid(&f, k, fo.ranked()[0].branch());
            let b = mid(&f, k, fo.ranked()[1].branch());
            assert!(a.x > 0.0 && b.x < 0.0, "rho {}: A at {a:?}, B at {b:?} {:?}", fo.rho(), fo.ranked());
        }
    }
    assert!(two >= 3, "{two} fronts with two branches");
}

/// The start and the middle of each branch of each front of the diamond pocket R25, in cut order, planned from `s` (step 1.6, first front 12).
fn diamond_order(s: Point2) -> Vec<Vec<[Point2; 2]>> {
    let f = run(&diamond_region(25.0), s, STEP, 12.0);
    let o = order_of(&f);
    o.fronts().iter().enumerate().map(|(k, fo)| fo.ranked().iter().map(|r| [r.start(), mid(&f, k, r.branch())]).collect()).collect()
}

/// #8100: the four branches of a diamond front have one width, and the two ends of each branch are at one distance from S. A move of S by 1e-12 mm gives the same starts and the same order.
#[test]
fn branch_order_of_a_symmetric_pocket_does_not_follow_the_rounding_of_s() {
    let base = diamond_order(p(0.0, 0.0));
    let four: Vec<_> = base.iter().filter(|f| f.len() == 4).collect();
    assert!(four.len() >= 4, "{} fronts with four branches", four.len());
    for front in four {
        // The corner on the +x axis has one end on each side of the angle 0: the start is the one above the axis.
        assert!(front[0][1].x > 0.0 && front[0][1].y.abs() <= 1e-6 && front[0][0].y > 0.0, "branch A is the corner at +x: {front:?}");
        let angles: Vec<f64> = front.iter().map(|b| b[0].y.atan2(b[0].x).rem_euclid(TAU)).collect();
        assert!(angles.windows(2).all(|w| w[0] < w[1]), "the starts go by rising polar angle: {angles:?}");
    }
    let e = 1e-12;
    for (dx, dy) in [(e, 0.0), (-e, 0.0), (0.0, e), (0.0, -e), (e, e), (-e, -e)] {
        let moved = diamond_order(p(dx, dy));
        assert_eq!(moved.len(), base.len());
        for (k, (a, b)) in moved.iter().zip(&base).enumerate() {
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
                assert!((x.x - y.x).hypot(x.y - y.y) <= 1e-6, "S moved by ({dx:e}, {dy:e}), front {k}: {a:?} in place of {b:?}");
            }
        }
    }
}
