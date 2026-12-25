//! The envelope verdict of a ball program that keeps a radial allowance
//! (#7409: Rotary Parallel, Rotary Flow, Rotary Guided) or one along the
//! normal (#8072: 3D Finish). A ball of radius
//! `r` on the part offset by `leave` is a ball of radius `r + leave` on
//! the part itself, so the scan rolls the grown ball on the bare mesh,
//! its centres the stream's tips lifted by the REAL `r` along each pose.
//! The gouge then reads the ball inside the allowance: the allowance
//! itself is no gouge.
//!
//! The rest is the REAL cut's (#7409 review): the grown ball picks the
//! surface points judged (the ridge pass's and the hidden pass's own
//! selection), and each is read on the grown skin - the point lifted
//! `leave` along its outward normal - against the real ball `r`. A
//! grown ball's cusp is shallower than the real ball's on the same
//! spacing, so reading the grown one would pass a real scallop, or an
//! uncut strip wider than the real ball, as clean.
//!
//! Provenance: the offset-surface / grown-ball equivalence of a ball end
//! mill from public CAM literature; our own composition over `scan`.

use super::kernel::StockError;
use super::scan::{envelope_scan_lift, EnvelopeReport};
use super::scan_hidden::ScanBudget;
use crate::cl::Move;
use crate::geo2d::Region;
use crate::geometry::{Point3, Triangle};
use crate::solid_rest::Claim;

/// `envelope_scan_with_stock` against the part grown by `leave` mm. A
/// non-finite or negative `leave` is refused; 0 is that scan, bit for bit.
pub fn envelope_scan_leave(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    moves: &[Move],
    r: f64,
    leave: f64,
    tol: f64,
) -> Result<EnvelopeReport, StockError> {
    envelope_scan_leave_scope(facets, stock, None, moves, (r, leave), tol, None)
}

/// [`envelope_scan_leave`] with the hidden rest read inside `scope` only,
/// as `envelope_scan_with_stock_scope` reads it (#8072: a ball 3D Finish
/// under area controls). `reach` is an upright ball's body length
/// (`scan_reach`): the tops it names beyond reach read apart here too. The
/// proof there holds for each point of the column between a hidden top and
/// its roof, so what stands over the allowance in that column is as far
/// out of the real ball's reach as the top itself.
pub fn envelope_scan_leave_scope(
    facets: &[Triangle], stock: Option<&[Triangle]>, scope: Option<&Region>, moves: &[Move], (r, leave): (f64, f64), tol: f64, reach: Option<f64>,
) -> Result<EnvelopeReport, StockError> {
    if !(leave.is_finite() && leave >= 0.0) {
        return Err(StockError::Invalid(format!("envelope allowance {leave} is not finite and 0 or more")));
    }
    if !(r.is_finite() && r > 0.0) {
        return Err(StockError::Invalid(format!("envelope ball radius {r} is not finite-positive")));
    }
    let reach = reach.filter(|len| *len > 0.0 && super::scan_reach::upright(moves));
    envelope_scan_lift(facets, moves, r + leave, tol, r, ScanBudget::SHIPPED, (None, 0.0, leave), stock, reach, scope)
}

/// `q` lifted `skin` mm along the unit of `n` (its upper side: a column
/// or a top faces up): the grown skin's point over a surface point.
/// `skin` 0, or no usable normal, keeps the point - the latter lifted
/// straight up, the column's own reading.
pub(super) fn lift(q: Point3, n: Point3, skin: f64) -> Point3 {
    if skin <= 0.0 {
        return q;
    }
    let l = n.dot(n).sqrt();
    let k = if l.is_finite() && l > 1e-12 { skin / l * if n.z < 0.0 { -1.0 } else { 1.0 } } else { 0.0 };
    if k == 0.0 {
        return Point3::new(q.x, q.y, q.z + skin);
    }
    Point3::new(q.x + n.x * k, q.y + n.y * k, q.z + n.z * k)
}

/// An occluded top `p` lifted onto the grown skin along the normal of
/// the facet whose claim on its column stands nearest its height.
pub(super) fn lift_top(p: Point3, bin: &[Claim], skin: f64) -> Point3 {
    if skin <= 0.0 {
        return p;
    }
    let n = bin.iter().min_by(|a, b| (a.z - p.z).abs().total_cmp(&(b.z - p.z).abs())).map_or(Point3::new(0.0, 0.0, 1.0), |c| c.n);
    lift(p, n, skin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;

    /// A flat plate at z 0 and one upright ball pass whose tip stands
    /// `h` over it (its centre `h + r`).
    fn pass(h: f64) -> (Vec<Triangle>, Vec<Move>) {
        let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
        let plate = vec![Triangle::new(p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0)), Triangle::new(p(-20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0))];
        let (a, b) = (Point3::new(-10.0, 0.0, h), Point3::new(10.0, 0.0, h));
        (plate, vec![Move::new(MoveKind::Feed, a, b, Some(500.0))])
    }

    #[test]
    fn a_ball_inside_the_allowance_is_a_gouge_of_the_op_and_not_of_the_bare_part() {
        let (plate, moves) = pass(0.2);
        let bare = crate::stock_sim::envelope_scan_with_stock(&plate, None, &moves, 3.0, 0.05).expect("bare scan");
        assert!(bare.gouge_mm <= 1e-9, "the bare part is clear: {}", bare.gouge_mm);
        let kept = envelope_scan_leave(&plate, None, &moves, 3.0, 0.5, 0.05).expect("leave scan");
        assert!((kept.gouge_mm - 0.3).abs() < 1e-6, "the ball stands 0.3 mm inside the 0.5 mm allowance: {}", kept.gouge_mm);
        let (plate, moves) = pass(0.5);
        let held = envelope_scan_leave(&plate, None, &moves, 3.0, 0.5, 0.05).expect("leave scan");
        assert!(held.gouge_mm <= 1e-9, "a ball on the offset skin is clear: {}", held.gouge_mm);
    }

    #[test]
    fn zero_is_the_bare_scan_and_a_negative_allowance_is_refused() {
        let (plate, moves) = pass(0.0);
        let bare = crate::stock_sim::envelope_scan_with_stock(&plate, None, &moves, 3.0, 0.05).expect("bare scan");
        let zero = envelope_scan_leave(&plate, None, &moves, 3.0, 0.0, 0.05).expect("zero scan");
        assert_eq!((bare.gouge_mm, bare.rest_mm), (zero.gouge_mm, zero.rest_mm));
        assert!(envelope_scan_leave(&plate, None, &moves, 3.0, -0.1, 0.05).is_err());
        assert!(envelope_scan_leave(&plate, None, &moves, 3.0, f64::NAN, 0.05).is_err());
    }

    /// A closed box, outward faces.
    fn cuboid(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let v = |i: usize| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        quads.iter().flat_map(|q| [Triangle::new(v(q[0]), v(q[1]), v(q[2])), Triangle::new(v(q[0]), v(q[2]), v(q[3]))]).collect()
    }

    /// Two upright passes along x, `w` apart about `y`, their tips on the
    /// skin `leave` over the plane z 0.
    fn two_passes(y: f64, w: f64, leave: f64) -> Vec<Move> {
        [y - w / 2.0, y + w / 2.0]
            .into_iter()
            .map(|y| Move::new(MoveKind::Feed, Point3::new(-10.0, y, leave), Point3::new(10.0, y, leave), Some(500.0)))
            .collect()
    }

    // The review's flat crown: a 6 mm ball, 3 mm allowance, passes 6.5
    // mm apart. The real ball's cusp on the skin over the midline is
    // sqrt(3.25^2 + 3^2) - 3 = 1.423 mm; the grown ball's on the bare
    // part only sqrt(3.25^2 + 6^2) - 6 = 0.824 mm, inside a 1.1 mm
    // tolerance.
    const REAL: f64 = 1.423;

    #[test]
    fn the_rest_is_the_real_balls_on_the_grown_skin() {
        let plate = cuboid(Point3::new(-20.0, -20.0, -1.0), Point3::new(20.0, 20.0, 0.0));
        let moves = two_passes(0.0, 6.5, 3.0);
        let real = envelope_scan_leave(&plate, None, &moves, 3.0, 3.0, 1.1).expect("leave scan");
        // The midline stands past the real ball's band from both passes:
        // the flank reads it, as at 0 for a spacing that wide.
        assert!((REAL - 0.17..=REAL + 0.01).contains(&real.scallop_mm), "the real cusp: {}", real.scallop_mm);
        assert!(real.gouge_mm <= 1e-9, "the balls ride the skin: {}", real.gouge_mm);
        // The grown ball alone reads the shallow cusp the review saw,
        // inside the tolerance.
        let grown = envelope_scan_lift(&plate, &moves, 6.0, 1.1, 3.0, ScanBudget::SHIPPED, (None, 0.0, 0.0), None, None, None).expect("grown");
        assert!(grown.rest_mm < 1.1 && grown.scallop_mm < 1.1, "{} {}", grown.rest_mm, grown.scallop_mm);
    }

    #[test]
    fn an_occluded_top_is_read_on_the_grown_skin_too() {
        // A base under a high shelf over the strip between the passes:
        // the passes run between them, so the strip's top is hidden
        // from above.
        let mut part = cuboid(Point3::new(-10.0, -40.0, -1.0), Point3::new(10.0, 0.0, 0.0));
        part.extend(cuboid(Point3::new(-10.0, -23.25, 20.0), Point3::new(10.0, -16.75, 21.0)));
        let moves = two_passes(-20.0, 6.5, 3.0);
        let real = envelope_scan_leave(&part, None, &moves, 3.0, 3.0, 1.1).expect("leave scan");
        assert!(matches!(real.hidden, super::super::scan_hidden::HiddenRest::Judged), "judged");
        assert!((REAL - 0.17..=REAL + 0.01).contains(&real.rest_mm), "the real cusp under the shelf: {}", real.rest_mm);
    }
}
