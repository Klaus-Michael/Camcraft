//! The lateral drop of the rotary side cut (#7566, slice 1 of #7565):
//! at one station the ball-nose stands BESIDE the part with its axis on
//! the station radial, and comes in sideways until it first touches, so
//! the flute, not the ball's tip, lands on the part.
//!
//! ## The frame (#6037's lateral shift)
//!
//! About a STATED A line (origin `o`, unit `d`) the station angle gives
//! the radial `u` (the `radial_drop` basis, `det_trig` turned) and the
//! lateral `n = d x u`. The tool's axis is `u`: perpendicular to A, the
//! one flank pose a machine with A as its only rotary has. Its tip
//! stands at `o + s d + y n + tip u` - `s` the axial place, `tip` the
//! tip's radial place, `y` the lateral shift of `RadialDrop::with_shift`.
//! The drop comes in from `y = +inf` ([`Side::Plus`]) or `-inf`.
//!
//! ## The law
//!
//! The tool is the ball at the centre `c = tip + r` on `u` and the
//! column of radius `r` from the centre out along `u` to the shell's
//! exit - the column `stamp_flank::column_proved` proves. Moved along
//! `m = +-n` it touches a facet on one interval of the shift (a convex
//! tool against a convex facet), and the touch is the largest top over
//! all facets. A facet's top is the larger of two closed forms:
//!
//! - the ball: `radial_drop`'s face, edge and vertex law on the ray
//!   `c + t m`;
//! - the column: the facet clipped to `(p - base).u >= tip + r`, seen
//!   along `u`, is a polygon in `(a, w)` = (`m`, `d`) coordinates, and
//!   the column is the disc `|w| <= r` sliding along `a`. The top is the
//!   largest `a + sqrt(r^2 - w^2)` on the polygon: a concave function
//!   with no stationary point inside (its slope along `a` is 1), so it
//!   is on an edge - an end, a `|w| = r` crossing, or the tangent root
//!   `w = r A / hypot(A, B)` (sign of `A B`) of an edge of slope
//!   `(A, B)`.
//!
//! The ball and the column together are the whole tool, so at the top
//! every facet stands at least `r` off it: no gouge. The pose is then
//! PROVED, never trusted: `stamp_link::flank_clear` (the column proof
//! of #6021) at the plan's floor `r - tol`, and a move between two
//! stations by `stamp_between::sweep_proved` (#6232). Either failing
//! refuses by name.
//!
//! ## The contact
//!
//! Heights are measured from the tip along `u`. The touching facets
//! give their exact contact points, and the column is read every
//! `r / 32` (nearest-facet distance within a micron of `r`), so a flat
//! shows its whole line and a ridge its one point. One run of heights
//! is a [`SideContact::Point`] (no longer than two reads) or a
//! [`SideContact::Line`]; two runs or more are
//! [`SideContact::Bridged`], with the deepest the surface falls under
//! the flank between them (a ray along `-m` from the sampled column).
//! A contact past the flute, or one only on the ball below its
//! equator, refuses by name: the side cut lands the flute or nothing.
//!
//! The column above the flute is read at the ball's radius. The real
//! shank and holder (PR #7506's `rotary_lead::Body::of`) are not on
//! `main`: that is the join where they replace the plain column.
//!
//! Provenance: the drop-cutter construction of published CAM literature
//! (a convex cutter moved to first contact against face, edge and
//! vertex), restated for a sideways move; elementary geometry and our
//! own design notes. No vendor code, output or text consulted.

use std::fmt;

use super::axis::Axis;
use super::radial_drop::ball_top;
use super::rotary_side_column::{add, column_top, ray_hit, scale};
use super::rotary_flow_unwrap::basis;
use super::stamp_between::{facet_boxes, sweep_proved, Motion, Sweep};
use super::stamp_flank::nearest_capped;
use super::stamp_link::flank_clear;
use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};

/// Two facet tops closer than this (mm) touch at the same shift.
const TOUCH: f64 = 1e-7;
/// A column read this close past the radius (mm) is a contact.
const NEAR: f64 = 1e-6;
/// The most column reads one station spends.
const MAX_READS: usize = 8192;

/// The rotation line the drop turns about. Only a stated line (the
/// machine's A line, judged by the caller) is ridden: a fitted axis
/// is a reading of the mesh, and the side pose is not set from one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SideAxis {
    Stated(Axis),
    Fitted(Axis),
}

/// Which way the tool comes in along the lateral `n = d x u`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// From `+n`: the returned shift is the largest touch.
    Plus,
    /// From `-n`: the returned shift is the smallest touch.
    Minus,
}

/// One station: the angle about A (radians), the axial place along it
/// (mm from its origin), the tip's radial place on the station radial
/// (mm from the A line) and the side the tool comes in from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideStation {
    pub angle: f64,
    pub axial: f64,
    pub tip: f64,
    pub side: Side,
}

/// A ball-nose: its radius and its flute length from the tip (the ball
/// included), both mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideTool {
    pub radius: f64,
    pub flute_len: f64,
}

/// Where the flute touches, as heights from the tip along the tool.
#[derive(Clone, Debug, PartialEq)]
pub enum SideContact {
    /// One point: a convex section.
    Point { h: f64 },
    /// One line from `lo` to `hi`: a ruling across the flute (a flat).
    Line { lo: f64, hi: f64 },
    /// Two touches or more with the surface falling away between: the
    /// flank bridges a concave span of at least `gap_depth` mm at its
    /// deepest (a lower bound: the span is read every `r / 32` along the
    /// flank; infinite where the ray under the flank found no surface).
    Bridged { touches: Vec<(f64, f64)>, gap_depth: f64 },
}

/// The proved side pose of one station.
#[derive(Clone, Debug, PartialEq)]
pub struct SideDrop {
    /// The lateral shift along `n = d x u` (#6037's sign).
    pub offset: f64,
    /// The tool's tip.
    pub tip: Point3,
    /// The tool's unit axis, tip to holder (the station radial `u`).
    pub axis: Point3,
    pub contact: SideContact,
}

/// Why no side pose is given. Each names its cause; none is a pass.
#[derive(Clone, Debug, PartialEq)]
pub enum SideRefusal {
    /// An input that is not a finite number in its range, by name.
    BadInput(&'static str),
    /// No facets to touch.
    NoFacets,
    /// The axis is a fit of the mesh, not the stated A line.
    FittedAxis,
    /// The tool has no flute above the ball's equator.
    NoFlute { flute_len: f64, radius: f64 },
    /// No facet comes within the tool's reach at this station.
    NoContact,
    /// The first touch is on the ball below its equator, not the flute.
    BallOnly { h: f64 },
    /// The first touch is `h` mm up, past the flute: the shank would cut.
    AboveFlute { h: f64, flute_len: f64 },
    /// The column (or a move's sweep) could not be proved in air.
    Unproved,
    /// A move's swept column stands `depth` mm past the tolerance at
    /// time `t` of the move.
    InPart { depth: f64, t: f64 },
}

impl fmt::Display for SideRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadInput(what) => write!(f, "the side drop needs a finite {what} in range"),
            Self::NoFacets => write!(f, "the side drop has no facets to touch"),
            Self::FittedAxis => write!(f, "the side drop rides the stated A line only, never a fitted axis"),
            Self::NoFlute { flute_len, radius } => {
                write!(f, "the tool has no flute to cut with its side: flute {flute_len} mm on a {radius} mm ball")
            }
            Self::NoContact => write!(f, "no facet comes within the tool's reach at this station"),
            Self::BallOnly { h } => write!(f, "the first touch is on the ball at {h:.3} mm, below the flute"),
            Self::AboveFlute { h, flute_len } => {
                write!(f, "the first touch is {h:.3} mm up the tool, past its {flute_len} mm flute: the shank would cut")
            }
            Self::Unproved => write!(f, "the side pose's column is not proved in air"),
            Self::InPart { depth, t } => {
                write!(f, "the side move stands {depth:.4} mm in the part at {:.0} % of its length", t * 100.0)
            }
        }
    }
}

fn arr(a: Point3) -> [f64; 3] {
    [a.x, a.y, a.z]
}

/// The facets' boxes and the whole shell's box; refuses a corner that is
/// not finite.
fn shell(facets: &[Triangle]) -> Result<(Vec<[f64; 6]>, [f64; 6]), SideRefusal> {
    if facets.is_empty() {
        return Err(SideRefusal::NoFacets);
    }
    let boxes = facet_boxes(facets);
    let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for bx in &boxes {
        if bx.iter().any(|v| !v.is_finite()) {
            return Err(SideRefusal::BadInput("facet corner"));
        }
        for i in 0..3 {
            b[i] = b[i].min(bx[i]);
            b[i + 3] = b[i + 3].max(bx[i + 3]);
        }
    }
    Ok((boxes, b))
}

/// The smallest lateral shift at which the ball and the flute stand off
/// every facet, its proved pose and the contact on the flute (module
/// doc). Fails closed, by name, on a fitted axis, a non-finite input,
/// a tool with no flute, no contact, a touch off the flute and a column
/// not proved.
pub fn side_drop(
    facets: &[Triangle],
    axis: &SideAxis,
    st: &SideStation,
    tool: &SideTool,
    tol: f64,
) -> Result<SideDrop, SideRefusal> {
    use SideRefusal::{AboveFlute, BadInput, BallOnly, NoContact, NoFlute, Unproved};
    let SideAxis::Stated(ax) = axis else {
        return Err(SideRefusal::FittedAxis);
    };
    let r = tool.radius;
    let checks = [
        (ax.origin.is_finite(), "axis origin"),
        (st.angle.is_finite(), "station angle"),
        (st.axial.is_finite(), "axial place"),
        (st.tip.is_finite(), "tip place"),
        (r.is_finite() && r > 0.0, "tool radius"),
        (tool.flute_len.is_finite(), "flute length"),
        (tol.is_finite() && tol > 0.0, "tolerance"),
    ];
    if let Some((_, what)) = checks.iter().find(|(ok, _)| !ok) {
        return Err(BadInput(what));
    }
    if tool.flute_len <= r {
        return Err(NoFlute { flute_len: tool.flute_len, radius: r });
    }
    let dir = super::linalg::unit(ax.dir).ok_or(BadInput("axis direction"))?;
    let (boxes, bounds) = shell(facets)?;
    let frame = basis(&Axis { origin: ax.origin, dir }).map_err(|_| BadInput("axis direction"))?;
    let (sn, cs) = crate::det_trig::sin_cos(st.angle);
    let u = add(scale(frame.e1, cs), scale(frame.e2, sn));
    let sg = if st.side == Side::Plus { 1.0 } else { -1.0 };
    let m = scale(dir.cross(u), sg);
    let base = add(ax.origin, scale(dir, st.axial));
    let t0 = st.tip + r;
    let c0 = add(base, scale(u, t0));
    let tops: Vec<(f64, Point3)> = facets
        .iter()
        .filter_map(|f| {
            let v = [f.a, f.b, f.c];
            let ball = ball_top(v, c0, m, r).map(|t| (t, closest_pt_tri(add(c0, scale(m, t)), &v)));
            let col = column_top(v, base, u, m, dir, t0, r);
            match (ball, col) {
                (Some(b), Some(c)) => Some(if c.0 >= b.0 { c } else { b }),
                (b, c) => b.or(c),
            }
        })
        .collect();
    let best = tops.iter().map(|t| t.0).fold(f64::NEG_INFINITY, f64::max);
    if !best.is_finite() {
        return Err(NoContact);
    }
    let centre = add(c0, scale(m, best));
    if !flank_clear(centre, arr(u), r, tol, facets, &boxes, &bounds) {
        return Err(Unproved);
    }
    let mut heights: Vec<f64> =
        tops.iter().filter(|t| t.0 >= best - TOUCH).map(|t| (t.1 - base).dot(u) - st.tip).collect();
    // The column reads, from just above the centre to the shell's exit:
    // the centre's own read is the ball's, whose touch is already named.
    let exit = (0..3)
        .filter_map(|i| {
            let (p, a) = (arr(centre)[i], arr(u)[i]);
            (a.abs() > 1e-12).then(|| if a > 0.0 { (bounds[i + 3] + r - p) / a } else { (bounds[i] - r - p) / a })
        })
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let step = (r / 32.0).max(exit / MAX_READS as f64);
    let k = (exit / step).ceil() as usize;
    for j in 1..=k {
        let s = (j as f64 * step).min(exit);
        let p = add(centre, scale(u, s));
        let touch = nearest_capped(p, facets, &boxes, r + 1.0) <= r + NEAR;
        if touch {
            heights.push(r + s);
        }
    }
    heights.sort_by(f64::total_cmp);
    let (lo, hi) = (heights[0], heights[heights.len() - 1]);
    if hi > tool.flute_len + NEAR {
        return Err(AboveFlute { h: hi, flute_len: tool.flute_len });
    }
    if hi < r - NEAR {
        return Err(BallOnly { h: hi });
    }
    let mut touches: Vec<(f64, f64)> = vec![(lo, lo)];
    for &h in &heights[1..] {
        let last = touches.len() - 1;
        if h - touches[last].1 > 2.0 * step + TOUCH {
            touches.push((h, h));
        } else {
            touches[last].1 = h;
        }
    }
    let contact = if touches.len() > 1 {
        // The gap is read at its own heights, the ball's below the
        // equator too (#7857): the column reads start above the centre,
        // so a gap under it had none and folded to 0.0. Two touches are
        // more than `2 * step` apart, so a gap has at least two reads
        // inside it. No surface under a read is INFINITY. The reads are
        // at most `step` apart along the flank, so the value is a lower
        // bound of the deepest the surface falls.
        let gap = touches
            .windows(2)
            .flat_map(|w| {
                let (a, b) = (w[0].1, w[1].0);
                let n = ((b - a) / step).ceil() as usize;
                (1..n).map(move |i| a + (b - a) * i as f64 / n as f64)
            })
            .map(|h| {
                let rad = if h >= r { r } else { (r * r - (r - h) * (r - h)).max(0.0).sqrt() };
                ray_hit(add(centre, scale(u, h - r)), scale(m, -1.0), facets).map_or(f64::INFINITY, |d| d - rad)
            })
            .fold(0.0, f64::max);
        SideContact::Bridged { touches, gap_depth: gap }
    } else if hi - lo <= 2.0 * step {
        SideContact::Point { h: 0.5 * (lo + hi) }
    } else {
        SideContact::Line { lo, hi }
    };
    Ok(SideDrop { offset: sg * best, tip: add(base, add(scale(u, st.tip), scale(dir.cross(u), sg * best))), axis: u, contact })
}

/// Whether the straight move between two side poses is proved in air
/// to `tol` for its whole length (`stamp_between::sweep_proved`, #6232:
/// the tip on its line, the axis on its great circle). Refuses by name.
pub fn side_move(a: &SideDrop, b: &SideDrop, facets: &[Triangle], tool: &SideTool, tol: f64) -> Result<(), SideRefusal> {
    if !(tool.radius.is_finite() && tool.radius > 0.0) {
        return Err(SideRefusal::BadInput("tool radius"));
    }
    if !(tol.is_finite() && tol > 0.0) {
        return Err(SideRefusal::BadInput("tolerance"));
    }
    let (boxes, bounds) = shell(facets)?;
    let mv = Motion { tip0: a.tip, a0: arr(a.axis), tip1: b.tip, a1: arr(b.axis) };
    match sweep_proved(mv, tool.radius, tol, facets, &boxes, &bounds) {
        Sweep::Clear => Ok(()),
        Sweep::In { depth, t } => Err(SideRefusal::InPart { depth, t }),
        Sweep::Unproved => Err(SideRefusal::Unproved),
    }
}
