//! The dense stations of a rotary stepdown (#7472): a run of ball
//! centres about the laid frame's axis (local x), split until no chord
//! turns about the axis by more than a cap. A level's hold
//! (`rotary_ladder::Air::hold`) moves stations only; between two held
//! stations a chord dips under the floor by its sagitta, so the cap is
//! what bounds the dip. The split reads the plan alone, never a level:
//! every level holds the same stations.
//!
//! Provenance: the sagitta of a chord of a circle, and the distance
//! from a segment to a line, are elementary geometry. Our own code.
//! No vendor material consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

/// The deepest a chord is halved: a chord that still turns past the cap
/// then passes within about a millionth of its length of the axis.
const DEPTH: u32 = 24;

/// `pts` with every chord split until it turns about local x by `cap`
/// radians at most. A chord that cannot be (it meets the axis line, or
/// is not finite) is refused in the words of `kind`.
pub(super) fn dense(kind: &str, pts: &[Point3], cap: f64) -> Result<Vec<Point3>, GenError> {
    let mut out: Vec<Point3> = pts.first().copied().into_iter().collect();
    for w in pts.windows(2) {
        split(kind, w[0], w[1], cap, DEPTH, &mut out)?;
    }
    Ok(out)
}

fn split(kind: &str, a: Point3, b: Point3, cap: f64, depth: u32, out: &mut Vec<Point3>) -> Result<(), GenError> {
    if turn(a, b).is_some_and(|t| t <= cap) {
        out.push(b);
        return Ok(());
    }
    if depth == 0 || !(a.is_finite() && b.is_finite() && cap > 0.0) {
        return Err(GenError::Invalid(format!(
            "{kind}: a pass meets the axis line near station {:.3} mm - a stepdown level cannot hold \
             the ball off the axis there (no radius to hold it along); leave the stepdown empty",
            0.5 * (a.x + b.x)
        )));
    }
    let m = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
    split(kind, a, m, cap, depth - 1, out)?;
    split(kind, m, b, cap, depth - 1, out)
}

/// The angle the chord `a..b` turns about local x; None where an end
/// stands on the axis line (no azimuth there).
fn turn(a: Point3, b: Point3) -> Option<f64> {
    let (la, lb) = (a.y.hypot(a.z), b.y.hypot(b.z));
    if !(la > 1e-9 && lb > 1e-9) {
        return None;
    }
    let (cross, dot) = (a.y * b.z - a.z * b.y, a.y * b.y + a.z * b.z);
    let t = cross.abs().atan2(dot);
    t.is_finite().then_some(t)
}

/// The least distance from the chord `a..b` to local x.
pub(super) fn near_axis(a: Point3, b: Point3) -> f64 {
    let (dy, dz) = (b.y - a.y, b.z - a.z);
    let dd = dy * dy + dz * dz;
    let t = if dd > 1e-30 { (-(a.y * dy + a.z * dz) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (a.y + dy * t).hypot(a.z + dz * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, rho: f64, deg: f64) -> Point3 {
        let (s, c) = deg.to_radians().sin_cos();
        Point3::new(x, rho * c, rho * s)
    }

    #[test]
    fn a_chord_that_turns_past_the_cap_is_split_and_one_inside_it_is_kept() {
        let cap = 2.0f64.to_radians();
        let straight = [at(0.0, 5.0, 30.0), at(4.0, 7.0, 30.0)];
        assert_eq!(dense("K", &straight, cap).expect("a meridian chord"), straight.to_vec(), "no turn, no split");
        let wide = [at(0.0, 5.0, 10.0), at(0.0, 5.0, 40.0)];
        let d = dense("K", &wide, cap).expect("a chord across 30 degrees");
        assert!(d.len() >= 16 && d.first() == wide.first() && d.last() == wide.last(), "{} stations", d.len());
        for w in d.windows(2) {
            assert!(turn(w[0], w[1]).expect("off the axis") <= cap);
        }
        // Every new station lies on the chord: the path is not moved.
        let (a, b) = (wide[0], wide[1]);
        for q in &d {
            let t = (*q - a).dot(b - a) / (b - a).dot(b - a);
            let on = Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
            assert!((*q - on).dot(*q - on) < 1e-20);
        }
    }

    #[test]
    fn a_chord_through_the_axis_line_is_refused_by_name() {
        let e = dense("Rotary Parallel", &[at(3.0, 2.0, 0.0), at(3.0, 2.0, 180.0)], 0.05).expect_err("through the axis");
        assert!(e.to_string().contains("Rotary Parallel: a pass meets the axis line near station 3.000 mm"), "{e}");
        let e = dense("K", &[at(0.0, 0.0, 0.0), at(1.0, 2.0, 0.0)], 0.05).expect_err("an end on the axis");
        assert!(e.to_string().contains("meets the axis line"), "{e}");
    }

    #[test]
    fn the_nearest_approach_of_a_chord_is_read_between_its_ends() {
        let d = near_axis(at(0.0, 5.0, 0.0), at(2.0, 5.0, 90.0));
        assert!((d - 5.0 * std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12, "{d}");
        assert_eq!(near_axis(at(0.0, 5.0, 30.0), at(4.0, 7.0, 30.0)), 5.0);
    }
}
