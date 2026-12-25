//! Implements the leads of the finish stage (#4895 step a6, design `docs/design/path-kernel-k0-rev3.md` 4.5; `docs/decisions/4895-finish-leads.md`): a tangent arc into the lap, or an S-lead (two tangent arcs of opposite turn), and a tangent arc out of the lap that rises by the lift (tangent circular arcs, as in machine-tool handbooks: Smid, CNC Programming Handbook, 2003, ch. 26 and 28).
//!
//! - The lap has its cleared side on the left (the interior of the
//!   cutter-centre area is on the left of each loop). Each lead arc turns
//!   left (counter-clockwise, G3) where it meets the lap, so that it lies on
//!   the cleared side. The first arc of an S-lead turns right. This is for
//!   climb; the other way for conventional (#7775).
//! - The points of an arc lie on the exact circle, at most [`MAX_TURN`]
//!   apart in angle, so that two neighbour moves break by at most that and
//!   the joint with the lap by half of it.

use crate::Point2;

/// The largest angle (rad) between two neighbour points of a lead arc (0.5 deg).
pub(super) const MAX_TURN: f64 = std::f64::consts::PI / 360.0;

/// The sweep (rad) of the lead out: 17.35 deg, the maintainer's measured
/// value of the control 1 program (`docs/decisions/4895-a6-leave-finish.md`,
/// number 2: a recommended value that the maintainer decides). The stage has
/// no default: a recipe passes it to [`super::LeadOut::new`].
pub const LEAD_OUT_SWEEP: f64 = 17.35 * std::f64::consts::PI / 180.0;

/// The kind of the lead into the lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeadKind {
    /// One tangent arc.
    Arc,
    /// Two tangent arcs of opposite turn; the second one meets the lap.
    S,
    /// One straight line square to the lap, from the cleared side, of the
    /// lead's length (the radius field); its lead out is a straight line
    /// too (#7779). Cutter compensation starts and cancels on a linear
    /// move (RS-274, ISO 6983): only a compensated pass asks for it.
    Line,
    /// One straight line along the lap's own direction, of the lead's
    /// length: in from behind the start, out ahead of the end (#8182, the
    /// Linear lead of 2D Contour).
    Along,
    /// One tangent half circle in and one out, of the lead's radius
    /// (#8182, the Tangential lead of 2D Contour).
    Half,
    /// No lead: the lap starts and ends at its own start and end (#8182).
    Plunge,
}

/// True for a lead of straight lines or of no line ([`LeadKind::Line`],
/// [`LeadKind::Along`], [`LeadKind::Plunge`]): no arc to fit.
pub const fn straight(kind: LeadKind) -> bool {
    matches!(kind, LeadKind::Line | LeadKind::Along | LeadKind::Plunge)
}

fn left(t: Point2) -> Point2 {
    Point2::new(-t.y, t.x)
}

/// The side of a lead with the signed `sweep`: the left of the travel for a
/// positive sweep (climb), its right for a negative one (conventional, #7775).
fn side(t: Point2, sweep: f64) -> Point2 {
    let n = left(t);
    if sweep < 0.0 { Point2::new(-n.x, -n.y) } else { n }
}

impl super::FinishInput {
    /// The same input for a conventional finish (#7775): each lap runs
    /// against its loop (the interior on its right), the leads on the right.
    #[must_use]
    pub fn conventional(self) -> Self {
        Self { conventional: true, ..self }
    }

    /// The sign of the lead sweeps: 1 for climb, -1 for conventional.
    pub(super) fn hand(&self) -> f64 {
        if self.conventional { -1.0 } else { 1.0 }
    }
}

fn dir(a: f64) -> Point2 {
    Point2::new(a.cos(), a.sin())
}

/// The points of the arc about `c` of radius `r` from the angle `a0`,
/// turning by `sweep` (positive: counter-clockwise), both ends included.
fn arc(c: Point2, r: f64, a0: f64, sweep: f64) -> Vec<Point2> {
    let n = (sweep.abs() / MAX_TURN).ceil().clamp(1.0, 1e6) as usize;
    (0..=n)
        .map(|j| {
            let a = a0 + sweep * (j as f64) / (n as f64);
            Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

/// The lead into the lap at `p`, where the lap leaves `p` in the unit
/// direction `t`: from its start to `p`, on the side of the signed `sweep`.
pub(super) fn lead_in(kind: LeadKind, r: f64, sweep: f64, p: Point2, t: Point2) -> Vec<Point2> {
    let n = side(t, sweep);
    let c = Point2::new(p.x + r * n.x, p.y + r * n.y);
    let ap = (p.y - c.y).atan2(p.x - c.x);
    let second = arc(c, r, ap - sweep, sweep);
    match kind {
        LeadKind::Arc | LeadKind::Half => second,
        LeadKind::Line => vec![Point2::new(p.x + r * n.x, p.y + r * n.y), p],
        LeadKind::Along => vec![Point2::new(p.x - r * t.x, p.y - r * t.y), p],
        LeadKind::Plunge => vec![p],
        LeadKind::S => {
            let q = second[0];
            // At q the motion runs in the direction t turned back by sweep;
            // the first arc turns right about the centre on its right side.
            let tq = dir((t.y).atan2(t.x) - sweep);
            let nq = side(tq, sweep);
            let c1 = Point2::new(q.x - r * nq.x, q.y - r * nq.y);
            let aq = (q.y - c1.y).atan2(q.x - c1.x);
            let mut out = arc(c1, r, aq + sweep, -sweep);
            out.pop();
            out.extend(second);
            out
        }
    }
}

/// The lead out of the lap at `p`, where the lap arrives at `p` in the unit
/// direction `t`: each point with its rise above the floor, from 0 at `p`
/// to `lift` at the end, in proportion to the angle (a straight one: a
/// line of length `r` square to the lap, to the cleared side, or along
/// `t`; none: `p` alone; on the side of the signed `sweep`).
pub(super) fn lead_out(kind: LeadKind, r: f64, sweep: f64, lift: f64, p: Point2, t: Point2) -> Vec<(Point2, f64)> {
    let n = side(t, sweep);
    let c = Point2::new(p.x + r * n.x, p.y + r * n.y);
    let ap = (p.y - c.y).atan2(p.x - c.x);
    let pts = match kind {
        LeadKind::Line => vec![p, Point2::new(p.x + r * n.x, p.y + r * n.y)],
        LeadKind::Along => vec![p, Point2::new(p.x + r * t.x, p.y + r * t.y)],
        LeadKind::Plunge => vec![p],
        LeadKind::Arc | LeadKind::S | LeadKind::Half => arc(c, r, ap, sweep),
    };
    let last = (pts.len() - 1).max(1) as f64;
    pts.into_iter().enumerate().map(|(j, q)| (q, lift * j as f64 / last)).collect()
}

impl super::LeadIn {
    /// The straight lead in of `length` along the lap ([`LeadKind::Along`]); refused as [`super::LeadIn::new`].
    pub fn along(length: f64) -> Result<Self, crate::verdict::Refusal> {
        Self::new(LeadKind::Along, length, std::f64::consts::FRAC_PI_2)
    }

    /// The tangent half circle in of `radius` ([`LeadKind::Half`]); refused as [`super::LeadIn::new`].
    pub fn half(radius: f64) -> Result<Self, crate::verdict::Refusal> {
        Self::new(LeadKind::Half, radius, std::f64::consts::PI)
    }

    /// No lead in ([`LeadKind::Plunge`]).
    pub const fn plunge() -> Self {
        Self { kind: LeadKind::Plunge, radius: 0.0, sweep: std::f64::consts::FRAC_PI_2 }
    }
}

impl super::LeadOut {
    /// The lead out that matches the lead in of `kind` (#8182): straight
    /// square, along the lap, a half circle or none, of `size`, rising by
    /// `lift`; an Arc or an S lead gets the tangent arc of `sweep`. Refused
    /// as [`super::LeadOut::new`]; no lead (Plunge) has no size and no lift.
    pub fn of(kind: LeadKind, size: f64, sweep: f64, lift: f64) -> Result<Self, crate::verdict::Refusal> {
        match kind {
            LeadKind::Plunge => Ok(Self { kind, radius: 0.0, sweep: std::f64::consts::FRAC_PI_2, lift: 0.0 }),
            LeadKind::Half => Self::new(size, std::f64::consts::PI, lift).map(|o| Self { kind, ..o }),
            LeadKind::Line | LeadKind::Along => Self::new(size, std::f64::consts::FRAC_PI_2, lift).map(|o| Self { kind, ..o }),
            LeadKind::Arc | LeadKind::S => Self::new(size, sweep, lift),
        }
    }
}
