//! Connector rapids between operations (#2902): up to three axis-separated
//! legs (Z lift to clearance/opening height, X/Y traverse, Z drop) carried
//! as one logical connector segment on [`super::Script`].
//! Provenance: our own replay timeline (`sim::Script`) following standard
//! CNC milling retract/traverse order; nothing from vendor binaries.

use super::{Seg, Traverse, delta, finite_sum, point_along};
use crate::geometry::Point3;

/// One axis-separated leg of an inter-operation connector rapid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectorLeg {
    pub from: Point3,
    pub to: Point3,
    pub secs: f64,
}

/// Modal rotary/pose state carried across an inter-operation connector.
pub(super) struct ConnectorPose {
    pub op: usize,
    pub held: [f64; 3],
    pub words: [f64; 3],
    pub words_ok: bool,
}

/// Route a connector rapid from `prev` (where the prior op ended, whose
/// cached opening Z was `prev_open_z`) to `path_start` (the next op's
/// opening point), lifting through `prev.z.max(path_start.z).max(prev_open_z)`
/// so X/Y motion never runs at cutting depth when an opening/clearance
/// height stands higher, and never combining X/Y and Z in one leg.
///
/// Returns `(seg, legs, next_cum)` as one logical `Seg`, or `None` when
/// summing the leg durations or adding to `cum` leaves finite time (#5675).
pub(super) fn build(
    prev: Point3,
    prev_open_z: f64,
    path_start: Point3,
    tr: &Traverse,
    cum: f64,
    pose: ConnectorPose,
) -> Option<(Seg, Vec<ConnectorLeg>, f64)> {
    let safe_z = prev.z.max(path_start.z).max(prev_open_z);
    let mut points = Vec::with_capacity(4);
    points.push(prev);
    let push_if_moved = |pts: &mut Vec<Point3>, next: Point3| {
        if pts.last().is_some_and(|&cur| cur != next) {
            pts.push(next);
        }
    };
    if safe_z > prev.z {
        push_if_moved(&mut points, Point3::new(prev.x, prev.y, safe_z));
    }
    if prev.x != path_start.x || prev.y != path_start.y {
        push_if_moved(&mut points, Point3::new(path_start.x, path_start.y, safe_z));
    }
    push_if_moved(&mut points, path_start);

    let mut legs = Vec::with_capacity(points.len().saturating_sub(1));
    let mut total_secs = 0.0f64;
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let secs = tr.rapid_secs(delta(from, to));
        total_secs = finite_sum(total_secs, secs)?;
        legs.push(ConnectorLeg { from, to, secs });
    }
    let next_cum = finite_sum(cum, total_secs)?;
    let seg = Seg {
        from: prev,
        to: path_start,
        arc: None,
        secs: total_secs,
        dwell: 0.0,
        feed: None,
        op: pose.op,
        abc: (pose.held, pose.held),
        pl: total_secs,
        rl: 0.0,
        rot: (tr.chain.has_pair() && pose.words_ok).then_some((pose.words, pose.words)),
        work: None,
    };
    Some((seg, legs, next_cum))
}

/// Tool position `local` seconds into a connector segment's legs.
pub(super) fn pos_at(legs: &[ConnectorLeg], local: f64) -> Point3 {
    let mut rem = local.max(0.0);
    let last_idx = legs.len().saturating_sub(1);
    for (idx, leg) in legs.iter().enumerate() {
        if leg.secs > 0.0 && (rem < leg.secs || idx == last_idx) {
            let f = (rem / leg.secs).clamp(0.0, 1.0);
            return point_along(leg.from, leg.to, None, f);
        }
        if idx < last_idx {
            rem -= leg.secs;
        }
    }
    legs.last().map_or(Point3::ZERO, |l| l.to)
}
