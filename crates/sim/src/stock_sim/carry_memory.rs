//! Material never comes back: what a carried body held before a turn
//! bounds what it holds after.
//!
//! A side-on or tilted turn past the exact read's budgets takes the
//! column hull (`carry_side`, `carry_tilt`), and the hull fills every
//! cavity that lies across the turned columns: a hole drilled before the
//! turn is solid in it, and stays solid when the part turns back. So each
//! such turn keeps the body as it stood before it, with the turns since.
//! When a later column read's frame is a lattice turn of a kept body's
//! (the part turned back, or end for end), no column stands outside what
//! that body held over the same ground. Cuts only take material away, so
//! the stock stands inside both, and the clip keeps all either holds.
//!
//! Provenance: our own design. No vendor material consulted.

use std::sync::Arc;

use super::carry::{Body, LatticeTurn};
use super::carry_exact::Frame;
use crate::geometry::Point3;

/// A body as it stood before a turn's read, and the turns since: its
/// frame to the current one.
#[derive(Clone, Debug)]
pub(super) struct Kept {
    body: Arc<Body>,
    since: Frame,
}

impl Body {
    /// What this body remembers once seen through `frame`: every body it
    /// keeps and, before a read along a new tool axis (`keep`), itself as
    /// it stands.
    pub(super) fn memory_through(&self, frame: Frame, keep: bool) -> Vec<Kept> {
        let mut out: Vec<Kept> =
            self.memory.iter().map(|k| Kept { body: Arc::clone(&k.body), since: k.since.then(frame) }).collect();
        if keep {
            let mut was = self.clone();
            was.memory = Default::default();
            was.dex.history = None;
            out.push(Kept { body: Arc::new(was), since: frame });
        }
        out
    }

    /// The steepest a face cut level or upright in a kept body's frame
    /// stands in this one's, as a slope: the tangent of the angle between
    /// the two frames' tool axes, or its cotangent, the shallower of the
    /// two. Zero for a body that never tilted: its faces stand level or
    /// upright, and the column hull's prisms hold them as they are. A
    /// tilted body's top runs on between its column centres, so past a rim
    /// or a ridge it can rise up to a cell times this over the last centre.
    #[must_use]
    pub fn lean(&self) -> f64 {
        self.memory
            .iter()
            .map(|k| {
                let cos = k.since.q[2][2].abs().min(1.0);
                let sin = (1.0 - cos * cos).sqrt();
                sin.min(cos) / sin.max(cos)
            })
            .filter(|v| v.is_finite())
            .fold(0.0, f64::max)
    }

    /// Take `memory` on. A column read (no retained cuts read exactly) is
    /// clipped under every kept body the turns have brought back onto a
    /// lattice turn of its own frame. It is first laid on the latest such
    /// body's own cells: the read centres its slabs on the material, so it
    /// can land part of a cell off the cells that cut a hole, and read
    /// there the cells round the hole's rim hold the columns over it full.
    /// Each kept column takes the highest top and the lowest floor of the
    /// read's columns its cell overlaps, not the read's column under its
    /// centre: that column's heights belong to its own centre, up to half a
    /// cell off, and next to a wall or a rim they stand lower than the
    /// stock over the kept centre. The wider read is the safe side.
    pub(super) fn remember(mut self, memory: Vec<Kept>) -> Body {
        if !self.dex.history.as_ref().is_some_and(|h| h.active) {
            let back: Vec<(&Kept, LatticeTurn)> = memory
                .iter()
                .filter_map(|k| {
                    let (q, t) = (k.since.q, k.since.t);
                    LatticeTurn::from_matrix(q, [t.x, t.y, t.z]).ok().map(|turn| (k, turn))
                })
                .collect();
            if let Some(Ok(mut home)) = back.last().map(|(k, turn)| k.body.carry(turn)) {
                home.clip_under_centres(&self);
                home.dex.history = self.dex.history.clone();
                if let Ok(body) = Body::from_parts(home.dex, home.floor, self.floor_judged()) {
                    self = body;
                }
            }
            for (k, turn) in &back {
                self.clip_under_kept(&k.body, turn);
            }
        }
        self.memory = Arc::new(memory);
        self
    }

    /// No column stands above the highest of `read`'s columns its cell
    /// overlaps (more than at an edge), nor below the lowest of their
    /// floors; a cell over no material column of `read` is air. Both
    /// bodies share the frame and the cell. A column of this body that
    /// holds no material is clipped too: its top is the last the store
    /// wrote there, and the checks read tops.
    pub(super) fn clip_under_centres(&mut self, read: &Body) {
        let r = &read.dex;
        let half = 0.5 * self.dex.cell;
        let eps = 1e-9 * r.cell;
        // `read`'s cells overlapping `c - half..c + half` along one axis.
        let cells = |c: f64, x0: f64, n: usize| {
            let a = ((c - half + eps - x0) / r.cell).floor().max(0.0);
            let b = (((c + half - eps - x0) / r.cell).ceil() - 1.0).min(n as f64 - 1.0);
            (a <= b).then_some((a as usize, b as usize))
        };
        for jy in 0..self.dex.ny {
            for jx in 0..self.dex.nx {
                let j = jx + jy * self.dex.nx;
                let c = self.dex.center(jx, jy);
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                if let (Some((x0, x1)), Some((y0, y1))) = (cells(c.x, r.x0, r.nx), cells(c.y, r.y0, r.ny)) {
                    for k in (y0..=y1).flat_map(|iy| (x0..=x1).map(move |ix| ix + iy * r.nx)) {
                        if !read.empty_at(k) {
                            lo = lo.min(read.floor_at(k));
                            hi = hi.max(r.top_at(k));
                        }
                    }
                }
                if lo <= hi {
                    self.dex.lower(j, hi);
                    self.floor[j] = self.floor[j].max(lo);
                }
                if lo > hi || self.empty_at(j) {
                    self.clear(j);
                }
            }
        }
    }

    /// No column stands outside what `was`, seen through `turn`, held
    /// over its cell: the span of `was`'s columns whose cells overlap it
    /// (more than at an edge), none where none of them holds material.
    fn clip_under_kept(&mut self, was: &Body, turn: &LatticeTurn) {
        let w = &was.dex;
        let half = 0.5 * self.dex.cell;
        let eps = 1e-9 * w.cell;
        // `was`'s cells overlapping `lo..hi` along one axis from `x0`.
        let cells = |lo: f64, hi: f64, x0: f64, n: usize| {
            let a = ((lo + eps - x0) / w.cell).floor().max(0.0);
            let b = (((hi - eps - x0) / w.cell).ceil() - 1.0).min(n as f64 - 1.0);
            (a <= b).then_some((a as usize, b as usize))
        };
        let z = |v: f64| turn.apply(Point3::new(0.0, 0.0, v)).z;
        for jy in 0..self.dex.ny {
            for jx in 0..self.dex.nx {
                let j = jx + jy * self.dex.nx;
                if self.empty_at(j) {
                    continue;
                }
                let c = self.dex.center(jx, jy);
                let p = turn.unapply(Point3::new(c.x - half, c.y - half, 0.0));
                let q = turn.unapply(Point3::new(c.x + half, c.y + half, 0.0));
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                let xs = cells(p.x.min(q.x), p.x.max(q.x), w.x0, w.nx);
                let ys = cells(p.y.min(q.y), p.y.max(q.y), w.y0, w.ny);
                if let (Some((x0, x1)), Some((y0, y1))) = (xs, ys) {
                    for k in (y0..=y1).flat_map(|iy| (x0..=x1).map(move |ix| ix + iy * w.nx)) {
                        if !was.empty_at(k) {
                            lo = lo.min(was.floor_at(k));
                            hi = hi.max(w.top_at(k));
                        }
                    }
                }
                if lo <= hi {
                    let (a, b) = (z(lo), z(hi));
                    self.dex.lower(j, a.max(b));
                    self.floor[j] = self.floor[j].max(a.min(b));
                }
                if lo > hi || self.empty_at(j) {
                    self.clear(j);
                }
            }
        }
    }

    /// Column `j` holds no material: air at both ends. A floor left
    /// under a cleared top would stand up as a top when the part is
    /// turned over (`Body::carry` swaps them), and the checks read tops.
    fn clear(&mut self, j: usize) {
        self.dex.lower(j, f64::NEG_INFINITY);
        self.floor[j] = f64::INFINITY;
    }
}
