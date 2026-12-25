//! #7471: what the radial stepdown is for, read by verify's own law.
//! One full-depth Rotary Guided pass over an oval in a round bar buries
//! the shank above a short flute (the issue's blocking `shank_hit`
//! findings, #7409); the ladder's levels, top first, cut the same part
//! with the shank clear of the stock each level leaves. Verify's radial
//! field law (`sim::verify::rotary_hits`) carves the stock move by move,
//! so each level is judged against what the levels before it left.
//!
//! Provenance: our own fixtures and the sim's own verify law; nothing
//! from vendor binaries.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_guided_leave, AxisControl};
use camcraft_sim::verify::{rotary_hits, Cutter, RotaryAxis, RotaryLaw, Warning};

use super::stepdown::{blank, guide, joined, oval, over, tool, BALL_R};
use super::parts::*;

/// A d4 ball with 2.5 mm of flute under a d4 shank: the shank's foot
/// stands 2.5 mm above the tip, as wide as the cut.
fn short_flute() -> Cutter {
    Cutter {
        radius: BALL_R,
        corner_r: BALL_R,
        tip_angle: 0.0,
        flute_len: 2.5,
        shank_radius: BALL_R,
        shank_len: 30.0,
        holder_radius: BALL_R,
        holder_len: 5.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None, outline: None,
    }
}

/// The moves verify flags for the shank or the holder.
pub fn shank_strikes(path: &Toolpath, stock: &[Triangle]) -> usize {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [0.0, 0.0, 1.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.05, rapid_allow: 0.1 };
    let w = rotary_hits(path, &ax, Some(stock), &oval(), &short_flute(), &law);
    w.iter().filter(|w| matches!(w, Warning::ShankHit { .. } | Warning::HolderHit { .. })).count()
}

/// Today's program (#7409): one pass at full depth, 4.5 mm of bar over
/// the oval's minor axis under 2.5 mm of flute.
pub fn full_depth() -> Toolpath {
    let (t, bar) = (tool(), blank());
    rotary_guided_leave(&[guide()], &oval(), &stated_axis(), &over(&t, &bar, 0.0), &AxisControl::default(), 0.0)
        .expect("the oval plans")
}

#[test]
fn one_full_depth_pass_buries_the_shank() {
    let full = shank_strikes(&full_depth(), &blank());
    assert!(full > 50, "one full-depth pass strikes the shank on {full} moves");
}

#[test]
fn the_levels_clear_the_shank_a_full_depth_pass_buries() {
    // Verify carves the bar move by move, so each level's shank is read
    // against what the levels before it left: 1 mm levels, top first,
    // never bury the 2.5 mm flute.
    let bar = blank();
    let full = shank_strikes(&full_depth(), &bar);
    let t = tool();
    let ladder = shank_strikes(&joined(&over(&t, &bar, 0.0)), &bar);
    assert_eq!(ladder, 0, "the levels strike the shank on {ladder} moves, against {full} for one full-depth pass");
}
