//! The radial field law of `Mode::Rotary` (M13): rest material read in
//! the frame a turned work offers the spindle. Every height-field law
//! of [`super::engine`] stands its columns on world Z, which is the
//! right reading for a tool that comes down from above and the wrong
//! one for a tool lying RADIAL beside a bar: the ball clears the
//! radial column outward from its tip, not the vertical one above it.
//! Here the material is a field over the developed surface - azimuth
//! `θ` and station `v` about the fitted axis - holding, per ray out of
//! the axis, the outermost radius `M(θ, v)` that still stands (the
//! stock's, the part's where no stock is stated) and the part's own
//! `P(θ, v)`, which no cut ever lowers. Material is read SOLID from the
//! axis out to `M` along each ray: a bored or off-axis stock is taken
//! fuller than it is (an over-report, never a hide).
//!
//! The path is replayed in order, each move sampled along its length
//! with the pose the machine holds there - the start on the pose held
//! coming in (the post keeps the tilt modal; a move stating nothing
//! keeps it), the end on the one it states, the letters between lerped
//! as the controller lerps them ([`crate::cl::pose`]). A cutting
//! sample first CARVES: on every ray its flute (the ball, the flute
//! cylinder above it) enters below `M` and leaves at or beyond it,
//! `M` drops to where the flute entered - never below `P`. A flute
//! buried along its ray (cut deeper than its length) carves nothing,
//! so the shank behind it meets what stands. Then the shank and
//! holder bands are checked: a band entering below `M` (less `allow`)
//! is a [`Warning::ShankHit`] - `part` when below `P` too, and the
//! finding names the spot on the standing material and the depth the
//! band's leading edge stands inside it (#6716) - and, on a
//! move that turns, the coordinated samples clean but a sample off
//! the diagonal of (path fraction x turn fraction) striking is the
//! [`Warning::SweepHit`] of law (c3): the head may arrive before or
//! after the table. A rapid carves nothing; any atom of the assembly
//! below `M` less `rapid_allow` (the op's own finish budget: a rapid
//! sliding along the skin its cuts left grazes the scallops, nothing
//! more) is a [`Warning::RapidInStock`]. One warning per move.
//!
//! Limits, stated: the field is sampled at cell centres (rays between
//! them unseen - the cell is the law's resolution), ray-mesh
//! intersection is exact, and the tool's tip shapes are read by their
//! enclosing solids when checking (a bull or point cone as its
//! cylinder) and their enclosed ones when carving (a bull's flat
//! core, a cone not at all) - both directions err toward a warning.
//!
//! The field itself (cells, carve, conviction and the spot each
//! conviction names) is [`super::rotary_field`].
//!
//! Provenance: the developed (unwrapped) surface of a turned work and
//! radial rest-material reading from public 4-axis / mill-turn CAM
//! literature; the ray geometry is [`super::rotary_geom`]'s (sources
//! cited there). Our own design; no vendor source consulted.

use crate::cl::{angles_to_axis, axis_to_angles, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::probe::Cutter;
use super::rotary_field::{Field, Hit};
use super::types::Warning;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};

/// The fitted axis of the work, in the path's own (part) frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryAxis {
    pub origin: Point3,
    pub dir: [f64; 3],
}

/// How the radial field law samples and what it excuses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryLaw {
    /// Field cell edge on the material's widest skin, mm.
    pub cell: f64,
    /// Sample spacing along a move, mm.
    pub step: f64,
    /// Penetration excused for the bands, mm (the gouge tolerance).
    pub allow: f64,
    /// Penetration excused for a rapid's flute, mm (the finish budget).
    pub rapid_allow: f64,
}

/// Turn fractions sampled on a move that changes pose (endpoints
/// included - the head may finish its arc before the table arrives).
const TURN_FRACS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// Path fractions the off-diagonal (turn) grid samples.
const GRID_PATH: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
/// Samples per move cap (a move longer than this many steps is sampled
/// coarser, never in an unbounded loop).
const MAX_SAMPLES: usize = 2048;

/// The radial field law over one path; ascending, one warning per move.
/// A degenerate axis, field or tool fails closed (#7156): an
/// [`Warning::EnvelopeUnjudged`] naming the refusal, never a pass.
pub fn rotary_hits(
    path: &Toolpath,
    ax: &RotaryAxis,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Vec<Warning> {
    let first_cut = path.moves.iter().position(|m| m.kind != MoveKind::Rapid);
    let atoms = cutter.atoms();
    let Some(mut f) = Field::build(ax, stock, part, law.cell) else {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::ScanRefused);
    };
    if atoms.is_empty() || !(law.step.is_finite() && law.step > 0.0) {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let fl = cutter.flute_len;
    let pilot = cutter.pilot_band();
    let mut out = Vec::new();
    let mut at = path.moves.first().map_or(Point3::ZERO, |m| m.from);
    // Letters; the first move starts on its own pose - the path holds
    // no record of the approach that brought the head there (the
    // post's own positioning before the first block), so no turn is
    // invented for it.
    let mut held = path.moves.first().and_then(|m| m.axis).map_or([0.0, 0.0, 0.0f64], axis_to_angles);
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let from_pose = held;
        let to_pose = m.axis.map_or(held, axis_to_angles);
        let from = if i == 0 { m.from } else { at };
        let turns = from_pose != to_pose;
        let len = dist(from, m.to);
        let dth = (to_pose[0] - from_pose[0]).abs().max((to_pose[1] - from_pose[1]).abs());
        let n = ((len / law.step).ceil() as usize).max((dth / 2.0).ceil() as usize).clamp(1, MAX_SAMPLES);
        let air = m.kind == MoveKind::Rapid;
        let allow = if air { law.rapid_allow } else { law.allow };
        let mut hit: Option<Hit> = None;
        let k0 = usize::from(i != 0);
        for k in k0..=n {
            let s = k as f64 / n as f64;
            let (tip, a) = (lerp(from, m.to, s), pose(from_pose, to_pose, s));
            if !air {
                f.carve(&atoms, tip, a, fl, pilot);
            }
            if let Some(h) = f.check(&atoms, tip, a, if air { 0.0 } else { fl }, pilot, allow) {
                hit = Some(hit.map_or(h, |prev| prev.join(h)));
            }
        }
        let mut swept: Option<bool> = None;
        if hit.is_none() && turns {
            for &s in &GRID_PATH {
                for &t in &TURN_FRACS {
                    let (tip, a) = (lerp(from, m.to, s), pose(from_pose, to_pose, t));
                    if let Some(h) = f.check(&atoms, tip, a, if air { 0.0 } else { fl }, pilot, allow) {
                        swept = Some(swept.unwrap_or(false) || h.part);
                    }
                }
            }
        }
        match (air, hit, swept) {
            (true, Some(_), _) | (true, None, Some(_)) => out.push(Warning::RapidInStock { at: i }),
            (false, Some(h), _) => {
                // #6716: the finding names the spot and the shortfall -
                // a cell below the part's own surface where the part was
                // touched, else the worst cell the scan read.
                let spot = h.named();
                out.push(Warning::ShankHit { at: i, part: h.part, point: Some(spot.point), short_mm: spot.short_mm })
            }
            (false, None, Some(part)) => out.push(Warning::SweepHit { at: i, part }),
            _ => {}
        }
        at = m.to;
        held = to_pose;
    }
    out
}

/// The axis the letters `deg` hold, lerped `s` of the way from `a` to
/// `b` - each letter on its own straight line, as the controller runs
/// them. Upright when the letters say nothing a vector can hold.
fn pose(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    let l = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s];
    angles_to_axis(l).unwrap_or([0.0, 0.0, 1.0])
}

fn lerp(a: Point3, b: Point3, s: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

#[cfg(test)]
#[path = "rotary_tests.rs"]
mod tests;
