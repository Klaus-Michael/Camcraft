//! Rotary Flow with a flat end mill or a bull nose (#7523, slice 2).
//!
//! The kind plans its flow passes as BALL CENTRES (the band's flow
//! lines, pushed out until the ball clears the mesh and proved by the
//! swept-ball guard, [`super::rotary_flow`]) and stands the tool on the
//! pose its own law gives each centre: the radial, or the normal of a
//! flat face of the part (#7380) and the blends beside it. Each pose is
//! square to the rotary axis. A flat or bull-nose cutter on that pose
//! does not touch where the ball touches: in a groove its rim rests on
//! the walls, on a taper on the high side, so the ball's tip would put
//! the face into the part. So every point the ball program states is
//! SEATED for the real cutter by Rotary Parallel's seat
//! ([`super::rotary_parallel_shaped`]): it stays on the line through its
//! ball centre along that pose and moves out along it until no part of
//! the cutter is inside the mesh; nothing moves in. Each move between
//! seated points is proved never to carry the cutter deeper than the
//! seat's depth into the part, split, cut as a step, or refused by name;
//! a rapid is proved wholly clear or refused.
//!
//! Over a flat the ball crosses in ONE chord under one held pose (Route
//! A of #7169). The seat reads such a chord in short pieces; where they
//! stand in one line under one pose they are joined again into one
//! chord, which is proved whole before it replaces them.
//!
//! What this slice does not prove for a flat or bull-nose tool is
//! refused by name before any planning: a stock to leave, a stepdown, a
//! pass lead, a lead or lag angle, a lateral shift, and the spiral link
//! styles.
//!
//! A turn whose pose passes the pole of the controller's letters is cut
//! there ([`super::rotary_flow_letters`]): the letters would otherwise
//! swing the axis off the circle the seat proved.
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition on this codebase's flow passes. No
//! vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::ToolKind;

use super::axis::Axis;
use super::rotary_flow::RotaryFlowParams;
use super::rotary_flow_frame::tool_axis;
use super::rotary_lead::RotaryLead;
use super::rotary_parallel_shaped::{proof_depth, Seat};
use super::rotary_parallel_shaped_refuse::{no_as, ShapedOptions};
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, p3, part_rho};
use super::tilt::AxisControl;
use super::RotaryLinkStyle;

pub(super) const KIND: &str = "Rotary Flow";
/// Two pieces of a chord whose joint stands this far off the line of
/// their ends, mm, or less, are one chord.
const IN_LINE: f64 = 1e-9;

/// [`super::rotary_flow`] cut with the flat or bull-nose `cut` (the
/// params' tool is its stand-in: the ball of its diameter plans the
/// passes): the ball program, every point seated for the real cutter.
/// The options this slice does not prove are refused by name first;
/// `o.wrap` has no meaning for this kind and is not read.
pub fn rotary_flow_shaped(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Toolpath, GenError> {
    if (cut.radius - p.tool.diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    refuse(cut, p, c, &o)?;
    // The ball of the cutter's diameter plans the passes (its spacing
    // law, push-out and guard); the rest of the tool is the cutter's.
    let mut ball = p.tool.clone();
    (ball.kind, ball.corner_r) = (ToolKind::BallNose, cut.radius);
    let q = RotaryFlowParams { tool: &ball, ..*p };
    let planned = super::rotary_flow(chains, facets, ax, &q, c)?;
    // The poses the kernel stood each centre under (the flat-face law
    // where it holds, the radial elsewhere): `Seat::end` refuses a cut
    // whose stated pose is not this law's.
    let basis = super::rotary_flow_flat::planned_basis(facets, ax, &q, cut.radius, c, true)?;
    let law = |w: Point3| tool_axis(ax, &basis, w);
    let budget = crate::machining2d::ARC_FIT_TOL.min(p.tolerance);
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let drop = ShapedDrop::new(facets, ax, cut)?;
    let seat = Seat { drop: &drop, ax, r: cut.radius, budget, cut, rho: part_rho(facets, ax), depth: proof_depth(cut, p.tolerance, budget), kind: KIND, law: Some(&law) };
    let mut out = seat.path(&planned)?;
    out.moves = join_held(&seat, out.moves)?;
    // A turn past the letters' pole is cut there, so the controller walks
    // the circle the seat proved (`rotary_flow_letters`).
    out.moves = super::rotary_flow_letters::walk_letters(KIND, out.moves)?;
    out.notes.push(format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball's flow passes is moved out along its \
         pose until the real cutter rests on the part; the rest it leaves is not measured yet, so the program cannot be posted",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    ));
    Ok(out)
}

/// The options this slice refuses for a flat or bull-nose cutter, each
/// by name.
fn refuse(cut: &ShapedCutter, p: &RotaryFlowParams<'_>, c: &AxisControl, o: &ShapedOptions) -> Result<(), GenError> {
    let no = |what: &str, fix: &str| Err(no_as(KIND, cut, what, fix));
    if o.leave != 0.0 {
        return no("a stock to leave (it plans a ball grown by the allowance)", "set it to 0 or use a ball-nose tool");
    }
    if o.avoid {
        return no("\"Do not touch\" items (their keep-out is built around a ball)", "clear them on this operation or use a ball-nose tool");
    }
    if o.stepdown {
        return no("a stepdown (its radial levels are laid and proved for a ball)", "leave the stepdown empty");
    }
    if o.pass_lead || p.pass_lead != RotaryLead::None {
        return no("a pass lead (its moves are planned and proved for a ball)", "set the pass lead to none");
    }
    if c.lead_deg != 0.0 || c.lag_deg != 0.0 {
        return no("a lead or lag angle (a leaning flat tool stands on its rim)", "set lead and lag to 0");
    }
    if p.lateral_shift != 0.0 {
        return no("a lateral shift (it stands the cutter beside the part's axis)", "set the lateral shift to 0");
    }
    if p.link_style != RotaryLinkStyle::Lift {
        return no("a spiral link style (its ramps and helix arcs are planned for a ball)", "use the Lift link style");
    }
    Ok(())
}

/// The pose a move ends under.
fn pose(m: &Move) -> Option<Point3> {
    m.axis.map(p3)
}

/// Joins each run of seated feeds that stand in one line under one held
/// pose (the pose before the run, and every move's in it, the same) into
/// one chord, proved whole by the seat's own move proof. A run whose
/// joined chord is not proved keeps its pieces.
fn join_held(seat: &Seat<'_>, moves: Vec<Move>) -> Result<Vec<Move>, GenError> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    for (i, m) in moves.into_iter().enumerate() {
        crate::cancel::check_every(i, 4095)?;
        let held = out.len().checked_sub(2).and_then(|k| pose(&out[k]));
        if let (Some(last), Some(a), Some(before)) = (out.last(), pose(&m), held)
            && m.kind == MoveKind::Feed
            && last.kind == MoveKind::Feed
            && m.arc.is_none()
            && last.arc.is_none()
            && last.feed == m.feed
            && pose(last) == Some(a)
            && before == a
            && in_line(last.from, last.to, m.to)
            && seat.march((last.from, a), (m.to, a), 0.0)?
        {
            let k = out.len() - 1;
            out[k].to = m.to;
            continue;
        }
        out.push(m);
    }
    Ok(out)
}

/// Does `b` stand on the segment `a..c`, within [`IN_LINE`], and short of
/// both ends?
fn in_line(a: Point3, b: Point3, c: Point3) -> bool {
    let (ab, ac) = (b - a, c - a);
    let l = ac.dot(ac);
    if l <= 0.0 || !l.is_finite() {
        return false;
    }
    let u = ab.dot(ac) / l;
    let off = Point3::new(ab.x - ac.x * u, ab.y - ac.y * u, ab.z - ac.z * u);
    u > 0.0 && u < 1.0 && off.dot(off).sqrt() <= IN_LINE && dist(a, b) > 0.0
}

#[cfg(test)]
#[path = "rotary_flow_shaped_tests.rs"]
mod tests;
