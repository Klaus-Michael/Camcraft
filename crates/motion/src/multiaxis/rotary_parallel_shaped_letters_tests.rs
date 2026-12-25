//! #8171: a Rotary Parallel program with a flat end mill or a bull nose
//! turns its pose on the great circle its seat proved, and the
//! controller's letters (`A = asin(-y)`, `B = atan2(x, z)`, each lerped)
//! walk that same circle. A turn through the letters' pole (the axis
//! along +-Y) flips `B` by 180 degrees; unless the turn is cut at the
//! pole, the lerp of that flip swings the axis off the proved circle.
//!
//! Provenance: our own fixture; the letter convention is this codebase's
//! ([`crate::cl::axis_to_angles`]).

use super::super::rotary_shaped_geom::slerp;
use super::*;
use crate::cl::{angles_to_axis, axis_to_angles};
use crate::finishing3d::{FinishPattern, GapLink};
use crate::multiaxis::rotary_shaped_drop::tests::turned_bar;

const R: f64 = 3.0;
/// The bound the issue states, rad.
const ON_CIRCLE: f64 = 1e-7;
/// Samples of each turn, denser than the law's own probes.
const SAMPLES: usize = 64;

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

fn params(climb: bool, tolerance: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 10.2,
        bottom_z: -10.2,
        feed: 500.0,
        plunge_feed: 100.0,
        climb,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

const OPEN: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

fn run(bar: &[Triangle], climb: bool, tolerance: f64, corner: f64) -> Toolpath {
    let level = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let cut = ShapedCutter { radius: R, corner, shank_radius: R, flute_len: 20.0 };
    rotary_parallel_shaped(bar, None, None, axis_x(), &params(climb, tolerance), &level, RadialHeights::NONE, (&cut, OPEN)).expect("the bar is cut")
}

fn angle(a: Point3, b: Point3) -> f64 {
    a.cross(b).dot(a.cross(b)).sqrt().atan2(a.dot(b))
}

/// The farthest the letters' walk from `a` to `b` stands off the great
/// circle at the same share, rad.
fn stray(a: Point3, b: Point3) -> f64 {
    let (la, lb) = (axis_to_angles([a.x, a.y, a.z]), axis_to_angles([b.x, b.y, b.z]));
    (1..SAMPLES)
        .map(|k| {
            let u = k as f64 / SAMPLES as f64;
            let l = [la[0] + (lb[0] - la[0]) * u, la[1] + (lb[1] - la[1]) * u, 0.0];
            angles_to_axis(l).map_or(f64::INFINITY, |w| angle(p3(w), slerp(a, b, u)))
        })
        .fold(0.0, f64::max)
}

/// Does the turn `a..b` pass the pole `+Y` or `-Y`?
fn through_pole(a: Point3, b: Point3) -> bool {
    let t = angle(a, b);
    t > 1e-9 && [Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, -1.0, 0.0)].iter().any(|&g| (angle(a, g) + angle(g, b) - t).abs() <= 1e-9)
}

/// Every move of the flat and bull-nose programs, rapids included, walks
/// its letters within 1e-7 rad of the circle it was proved on; the
/// programs do turn through the pole (the check is not empty).
#[test]
fn no_move_walks_its_letters_off_the_circle_the_seat_proved() {
    let bar = turned_bar(64);
    let mut through = 0usize;
    let mut off = Vec::new();
    for (corner, climb, tolerance) in [(0.0, true, 0.1), (0.0, false, 0.1), (1.0, true, 0.1), (1.0, false, 0.05)] {
        let path = run(&bar, climb, tolerance, corner);
        let mut held = path.moves.first().and_then(|m| m.axis).map(p3);
        for (i, m) in path.moves.iter().enumerate() {
            let to = m.axis.map(p3).or(held);
            if let (Some(a), Some(b)) = (held, to) {
                through += usize::from(through_pole(a, b));
                let s = stray(a, b);
                if s > ON_CIRCLE {
                    off.push((corner, climb, i, m.kind, s));
                }
            }
            held = to;
        }
    }
    assert!(through > 0, "no move of the programs turns through the A pole");
    assert!(off.is_empty(), "{} move(s) walk their letters off the proved circle: {:?}", off.len(), &off[..off.len().min(8)]);
}
