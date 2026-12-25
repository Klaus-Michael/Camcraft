//! Rotary Guided with a flat end mill or a bull nose (#7523, slice 3).
//!
//! The kind plans its passes as BALL CENTRES: the guides' twist, the
//! pass family spaced on the pushed-out ball centres, the swept-ball
//! proof ([`super::rotary_guided`]). It is run here with a ball of the
//! cutter's own radius and the real shank and holder, and every point
//! it states is then SEATED for the real cutter by slice 1's contact
//! model ([`super::rotary_parallel_shaped::Seat`], #8010): each stays on
//! the radial through its ball centre, with the same pose, and moves out
//! along it until the face, the rim or the corner rests on the mesh.
//! Every move between seated points is proved never to carry the real
//! cutter (and a shank wider than it) deeper than the seat's depth into
//! the part, split where it is not, cut as a step where the seat jumps,
//! or refused by name; every rapid is proved clear. A run of seated cuts
//! that stays on one straight line at one pose (across a flat, the A
//! held) is joined back into one chord: the pieces it is made of were
//! each proved, and together they sweep the same cutter over the same
//! line.
//!
//! The seat proves each turning move on its pose's great circle; the
//! controller turns it by lerping the LETTERS of the two poses. The two
//! agree to a hair except where the canonical letters jump (B flips half
//! a turn where the axis crosses the A pole): there the letters swing the
//! axis off the great circle by up to the pole's distance. A move whose
//! letters stray from its great circle further than the cutter's reach
//! allows is split at points of its own proved motion ([`held_to_letters`])
//! until they do not, or refused by name.
//!
//! What this slice does not prove for a flat or bull-nose tool is refused
//! by name before any planning ([`refuse`]).
//!
//! The app offers the flat end mill and, since #8210, the bull nose (the
//! verifier reads its corner on a turning pass on its core, #8190); a bull
//! whose flute ends inside its corner is refused there by name.
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition of this codebase's guided ball
//! kernel and slice 1's seat. No vendor material consulted.

use crate::cl::{angles_to_axis, axis_to_angles, Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

use super::axis::Axis;
use super::rotary_guided::{guided, RotaryGuidedParams};
use super::rotary_guided_extent::span;
use super::rotary_guided_link::RotaryGuidedLinks;
use super::rotary_parallel_shaped::{proof_depth, Seat};
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, lerp, p3, part_rho, slerp};
use super::tilt::AxisControl;

const KIND: &str = "Rotary Guided";
/// The words slice 1's seat names its kind with.
const SEAT_KIND: &str = "Rotary Parallel";
/// How far, mm, the point two joined chords meet at may stand off the
/// joined chord: far under the seat's graze margin.
const ON_LINE: f64 = 1e-9;
/// The most halvings one move is split by to hold its letters near its
/// great circle.
const MAX_HALVINGS: u32 = 20;
/// Samples a piece's letters are read at against its great circle. The
/// read is a sampling, not a bound: a denser read can find the stray a
/// few tenths of a percent over the room between two samples (0.3% at 63
/// samples on the fuzz of the pre-review), which is a few nanometres at
/// the reach and no depth.
const LETTER_SAMPLES: usize = 16;

/// What the operation states besides the kernel's numbers: the stock to
/// leave, and whether "Do not touch" items or a radial stepdown are set.
#[derive(Clone, Copy, Debug, Default)]
pub struct GuidedShapedOptions {
    pub leave: f64,
    pub avoid: bool,
    pub stepdown: bool,
}

/// [`super::rotary_guided`] cut with the flat or bull-nose `cut` (the
/// params' tool is that cutter): the ball program, every point seated
/// for the real cutter. The options this slice does not prove are
/// refused by name first.
pub fn rotary_guided_shaped(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    (cut, o): (&ShapedCutter, GuidedShapedOptions),
) -> Result<Toolpath, GenError> {
    if (cut.radius - p.tool.diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    refuse(cut, facets, ax, p, o)?;
    let budget = 0.25 * p.tolerance;
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let ball_tool = ball_of(p.tool);
    let q = RotaryGuidedParams { tool: &ball_tool, ..*p };
    // The stock to leave is refused above, so it is 0 here; it is handed on
    // as stated all the same.
    let ball = guided(guides, (facets, ax), &q, (c, None), o.leave)?;
    let drop = ShapedDrop::new(facets, ax, cut)?;
    let seat = Seat { drop: &drop, ax, r: cut.radius, budget, cut, rho: part_rho(facets, ax), depth: proof_depth(cut, p.tolerance, budget), kind: SEAT_KIND, law: None };
    let mut out = seat.path(&ball).map_err(in_this_kind)?;
    out.moves = held_to_letters(joined(out.moves), cut.radius.hypot(cut.flute_len), 0.5 * budget)?;
    out.notes.push(format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball passes is moved out along its \
         radial until the real cutter rests on the part; the rest it leaves is not measured yet, so the program cannot be posted",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    ));
    Ok(out)
}

/// The ball the passes are planned with: the cutter's diameter, flute,
/// shank and holder, rounded to a full ball at its tip.
fn ball_of(tool: &Tool) -> Tool {
    Tool { kind: ToolKind::BallNose, corner_r: tool.diameter * 0.5, ..tool.clone() }
}

/// A refusal of slice 1's seat in this kind's name.
fn in_this_kind(e: GenError) -> GenError {
    match e {
        GenError::Invalid(m) if m.starts_with(SEAT_KIND) => GenError::Invalid(format!("{KIND}{}", &m[SEAT_KIND.len()..])),
        e => e,
    }
}

pub(super) fn no(cut: &ShapedCutter, what: &str, fix: &str) -> GenError {
    GenError::Invalid(format!("{KIND} with {}: {what} is not proved for a flat or bull-nose tool yet - {fix}", cut.name()))
}

/// The options this slice refuses for a flat or bull-nose cutter, each
/// by name.
fn refuse(cut: &ShapedCutter, facets: &[Triangle], ax: &Axis, p: &RotaryGuidedParams<'_>, o: GuidedShapedOptions) -> Result<(), GenError> {
    if p.lateral_shift != 0.0 {
        return Err(no(cut, "a lateral shift (the cutter is seated on the radial through each ball centre)", "set the lateral shift to 0"));
    }
    if o.leave != 0.0 {
        return Err(no(cut, "a stock to leave (it plans a ball grown by the allowance)", "set it to 0 or use a ball-nose tool"));
    }
    if o.avoid {
        return Err(no(cut, "\"Do not touch\" items (their keep-out is built around a ball)", "clear them on this operation or use a ball-nose tool"));
    }
    if o.stepdown {
        return Err(no(cut, "a stepdown (its radial levels are laid and proved for a ball)", "leave the stepdown empty"));
    }
    if p.pass_lead != super::rotary_lead::RotaryLead::None {
        return Err(no(cut, "a pass lead (its arc is read for a ball, not seated)", "set the pass lead to none"));
    }
    if p.links != RotaryGuidedLinks::default() || p.angular_band.is_some() || p.radial_band.is_some() {
        return Err(no(cut, "a link style or a band (the operation offers neither)", "use the one-way passes over the whole part"));
    }
    // Stock held past an end of the model: the passes run to the end the
    // window keeps, and the cutter reaches past it. The seat reads the part
    // only, never the stock held past it, so a pass that ends within the
    // cutter's reach (its diameter and the tolerance) of a held end is not
    // proved clear of that stock. The window must stop at least that reach
    // short of each held end.
    let r = cut.radius;
    if let (Some(stock), Some((m_lo, m_hi))) = (p.stock, span(ax, facets))
        && let Some((s_lo, s_hi)) = span(ax, stock)
    {
        let reach = 2.0 * r + p.tolerance;
        let (lo, hi) = p.window.map_or((m_lo, m_hi), |(a, b)| (m_lo.max(a), m_hi.min(b)));
        if (m_lo - s_lo > reach && lo < m_lo + reach) || (s_hi - m_hi > reach && hi > m_hi - reach) {
            return Err(no(
                cut,
                "stock that goes on past an end of the model (the seat does not read the held stock the cutter reaches there)",
                &format!("stop the axial window at least {reach:.3} mm short of that end"),
            ));
        }
    }
    Ok(())
}

/// The seated moves with every run of cuts on one line at one pose
/// joined into one chord.
fn joined(moves: Vec<Move>) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    for m in moves {
        if let Some(l) = out.last_mut()
            && continues(l, &m)
        {
            l.to = m.to;
            continue;
        }
        out.push(m);
    }
    out
}

/// Whether the cut `m` goes on along the cut `l` at its pose: the same
/// kind, feed and pose, no arc, and `l`'s end on the chord from `l`'s
/// start to `m`'s end, between them.
fn continues(l: &Move, m: &Move) -> bool {
    if l.kind == MoveKind::Rapid || m.kind != l.kind || m.feed != l.feed || m.axis != l.axis || l.arc.is_some() || m.arc.is_some() || l.rotary.is_some() || m.rotary.is_some() {
        return false;
    }
    if dist(l.to, m.from) > 0.0 {
        return false;
    }
    let (d, e) = (m.to - l.from, l.to - l.from);
    let len2 = d.dot(d);
    if len2.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return false;
    }
    let u = e.dot(d) / len2;
    let foot = Point3::new(l.from.x + d.x * u, l.from.y + d.y * u, l.from.z + d.z * u);
    (0.0..=1.0).contains(&u) && dist(foot, l.to) <= ON_LINE
}

/// The moves with every turning cut split, at points of its own proved
/// motion (the tip on its line, the pose on its great circle), until the
/// controller's letter lerp stands within `room / reach` radians of the
/// great circle at every sample of each piece: a cutter point `reach`
/// from the tip then strays no more than `room` from where it was
/// proved. The proof holds on the great circle (an X-only rotary turns
/// on it exactly); a controller that lerps A and B may carry the cutter
/// up to `room` off it by design. Refused by name when [`MAX_HALVINGS`] does not get there.
fn held_to_letters(moves: Vec<Move>, reach: f64, room: f64) -> Result<Vec<Move>, GenError> {
    let limit = room / reach;
    if !(limit.is_finite() && limit > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the pose room {room} over the reach {reach} is no angle")));
    }
    let mut out = Vec::with_capacity(moves.len());
    let mut held: Option<[f64; 3]> = moves.first().and_then(|m| m.axis);
    for m in moves {
        let to = m.axis.or(held);
        match (held, to) {
            (Some(a), Some(b)) if m.kind != MoveKind::Rapid && m.arc.is_none() && m.rotary.is_none() && a != b => {
                split(&m, (p3(a), p3(b)), limit, 0, &mut out)?;
            }
            _ => out.push(m),
        }
        held = to;
    }
    Ok(out)
}

/// The move `m` turning from pose `a` to `b`, pushed whole when its
/// letters keep within `limit` of its great circle, else as two halves.
fn split(m: &Move, (a, b): (Point3, Point3), limit: f64, depth: u32, out: &mut Vec<Move>) -> Result<(), GenError> {
    if letter_stray(a, b) <= limit {
        out.push(*m);
        return Ok(());
    }
    if depth >= MAX_HALVINGS {
        return Err(GenError::Invalid(format!(
            "{KIND}: the move to ({:.3}, {:.3}, {:.3}) turns where the machine's rotary letters cannot hold its pose \
             near the one proved - set the guides so the passes do not turn through the A pole",
            m.to.x, m.to.y, m.to.z
        )));
    }
    let (tip, pose) = (lerp(m.from, m.to, 0.5), slerp(a, b, 0.5));
    let mut first = *m;
    first.to = tip;
    first.axis = Some([pose.x, pose.y, pose.z]);
    let mut second = *m;
    second.from = tip;
    split(&first, (a, pose), limit, depth + 1, out)?;
    split(&second, (pose, b), limit, depth + 1, out)
}

/// The farthest the controller's pose (the letters of `a` and `b`
/// lerped) stands from the great circle's at the same fraction, radians,
/// read at [`LETTER_SAMPLES`] points.
fn letter_stray(a: Point3, b: Point3) -> f64 {
    let (la, lb) = (axis_to_angles([a.x, a.y, a.z]), axis_to_angles([b.x, b.y, b.z]));
    (1..LETTER_SAMPLES)
        .map(|k| {
            let u = k as f64 / LETTER_SAMPLES as f64;
            let l = [la[0] + (lb[0] - la[0]) * u, la[1] + (lb[1] - la[1]) * u, la[2] + (lb[2] - la[2]) * u];
            match angles_to_axis(l) {
                Some(c) => p3(c).dot(slerp(a, b, u)).clamp(-1.0, 1.0).acos(),
                None => f64::INFINITY,
            }
        })
        .fold(0.0, f64::max)
}

#[cfg(test)]
#[path = "rotary_guided_shaped_tests.rs"]
mod tests;
