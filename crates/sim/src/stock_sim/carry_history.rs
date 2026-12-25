//! Retained swept solids for side-on stock carry (#1805).
//! Provenance: interval subtraction and the existing field sweep distance laws.

use std::sync::Arc;

use super::carry_exact::{Frame, box_span};
use super::carry_profile::Profile;
use super::carry_spans::{cylinder_span, intersect_with_span, joined, minus};
use super::cut::SimOp;
use super::cut_reach_index::ReachCache;
use super::dexel::Dexel;
use super::field_arc::arc_sweeps;
use super::field_cut::{SdfTool, chord_sweep, chords};
use super::field_solid::tool_kind;
use crate::cl::MoveKind;
use crate::fixture_mesh::FixtureMesh;
use crate::geometry::Point3;

/// One exact ray's refusal past its budget: the side-on carry falls back
/// to the column hull on it, as on [`super::carry_exact::READ_BUDGET`].
pub(super) const RAY_SPENT: &str = "exact side-on carry exhausted its ray budget";

pub(super) use super::carry_cut::{Cut, Shape};

/// A stock mesh is read along an axis only (`steel_on_axis_line`): a
/// slanted line is refused by name, and the tilted carry takes the
/// column hull (#5435).
pub(super) const SLANTED_MESH: &str = "exact carry reads a stock mesh along an axis only - not along a slanted line";

pub(super) type Span = (f64, f64);
const RAY_BUDGET: usize = 100_000;
const MESH_RAY_BUDGET: u64 = 1_000_000;

#[cfg(test)]
#[path = "carry_history_tests.rs"]
mod tests;

#[derive(Clone, Debug)]
pub(super) struct Clip {
    pub(super) frame: Frame,
    pub(super) grid: Dexel,
}

#[derive(Clone, Debug)]
pub(super) struct History {
    pub(super) frame: Frame,
    pub(super) lo: Point3,
    pub(super) hi: Point3,
    pub(super) cylinder: Option<(f64, f64, f64)>,
    /// A laid bar's analytic section, in stock coordinates (#8363): the
    /// round side of a lying bar stays exact for a later setup, as a
    /// standing bar's does. The frame carries any turn.
    pub(super) laid: Option<super::laid_cylinder::LaidCylinder>,
    pub(super) mesh: Option<Arc<FixtureMesh>>,
    pub(super) cell: f64,
    pub(super) cuts: Vec<Cut>,
    pub(super) clips: Vec<Clip>,
    pub(super) active: bool,
    // Side turn exceeded the whole-lattice budget. The conservative grid
    // remains available, but a fixture must still read exact local rays.
    pub(super) side_hull: bool,
    pub(super) entry: Option<Arc<History>>,
    /// XY reach index of `cuts`. Empty after a clone and after each change of `cuts`.
    pub(super) reach_cache: ReachCache,
    /// A same-setup prior keeps no cut records (#8212): its grid tiles carry
    /// the result of each cut. A history without records answers no exact
    /// read - it acts as no history, and the readers fall back to the column
    /// tops. `add_ops` still runs every refusal, but stores no cut.
    pub(super) record: bool,
}

impl History {
    pub(super) fn block(x0: f64, y0: f64, x1: f64, y1: f64, top: f64, cell: f64) -> Self {
        Self {
            frame: Frame::IDENTITY,
            lo: Point3::new(x0, y0, f64::NEG_INFINITY),
            hi: Point3::new(x1, y1, top),
            cylinder: None,
            laid: None,
            mesh: None,
            cell,
            cuts: Vec::new(),
            clips: Vec::new(),
            active: false,
            side_hull: false,
            entry: None,
            reach_cache: ReachCache::default(),
            record: true,
        }
    }

    pub(super) fn with_mesh(lo: Point3, hi: Point3, cell: f64, mesh: Arc<FixtureMesh>) -> Self {
        Self {
            frame: Frame::IDENTITY,
            lo,
            hi,
            cylinder: None,
            laid: None,
            mesh: Some(mesh),
            cell,
            cuts: Vec::new(),
            clips: Vec::new(),
            active: false,
            side_hull: false,
            entry: None,
            reach_cache: ReachCache::default(),
            record: true,
        }
    }

    pub(super) fn add_ops(&mut self, ops: &[SimOp]) -> Result<(), String> {
        let top = if self.lo.z.is_finite() { self.bounds().1.z } else { self.hi.z };
        let chord_tol = (self.cell * 0.25).max(1e-9);
        self.reach_cache.clear();
        for op in ops {
            let bottom = op.moves.iter().map(|m| m.from.z.min(m.to.z)).fold(top, f64::min);
            let flank = (top - bottom).max(0.0) + 2.0 * op.radius + 1.0;
            if !flank.is_finite() {
                return Err("exact side-on carry tool span is not finite".into());
            }
            let tool = match (op.cone, op.corner) {
                (Some(cot), _) => SdfTool::Taper { r: op.radius, cot },
                (None, Some(corner)) => SdfTool::BullNose { r: op.radius, corner, flank: flank.max(corner) },
                (None, None) if op.ball => SdfTool::Shanked { r: op.radius, shank: flank },
                _ => SdfTool::Flat { r: op.radius, flank },
            };
            let kind = tool_kind(&tool).map_err(|e| e.to_string())?;
            for m in op.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
                let length = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
                if !(op.radius * op.radius).is_finite() || !(length * length).is_finite() {
                    return Err("exact side-on carry tool coordinates exceed finite geometric arithmetic".into());
                }
                // A record-free prior (#8212) validates each move and stores
                // nothing: its tiles already carry the cut result.
                if !self.record {
                    continue;
                }
                let profile = Arc::new(Profile::new(op, *m, chord_tol));
                if let Some(cot) = op.cone {
                    self.cuts.push(Cut { frame: Frame::IDENTITY, shape: Shape::Cone(cot), profile });
                    continue;
                }
                let pieces = match m.arc {
                    Some(arc) if arc.plane.is_xy() => arc_sweeps(m, arc, &kind, chord_tol),
                    _ => None,
                };
                let pieces = match pieces {
                    Some(p) => p,
                    None => chords(m, chord_tol)
                        .into_iter()
                        .map(|(a, b)| chord_sweep(&kind, [0.0, 0.0, 1.0], a, b))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|e| e.to_string())?,
                };
                self.cuts.extend(pieces.into_iter().map(|s| Cut {
                    frame: Frame::IDENTITY,
                    shape: Shape::Sweep(Arc::new(s)),
                    profile: profile.clone(),
                }));
            }
        }
        Ok(())
    }

    /// Drop the cuts past the first `n`: a refused call leaves no cut.
    pub(super) fn truncate_cuts(&mut self, n: usize) {
        self.cuts.truncate(n);
        self.reach_cache.clear();
    }

    pub(super) fn clip(&mut self, grid: &Dexel) {
        let mut grid = grid.clone();
        grid.history = None;
        self.clips.push(Clip { frame: Frame::IDENTITY, grid });
    }

    pub(super) fn spans(&self, x: f64, y: f64) -> Result<Vec<Span>, String> {
        super::cut_reach_index::spans_reaching(self, x, y)
    }

    /// `spans` over `among` only: cut indices in their order, with every
    /// cut's reach ([`Cut::reach`]). A cut whose reach misses the column
    /// is skipped: it removes nothing from it.
    pub(super) fn spans_among(&self, x: f64, y: f64, among: Option<(&[usize], &[[f64; 4]])>) -> Result<Vec<Span>, String> {
        let Some((mut lo, mut hi)) = box_span(self.frame, self.lo, self.hi, x, y) else {
            return Ok(Vec::new());
        };
        if !(lo.is_finite() && hi.is_finite()) {
            return Err("exact side-on carry cannot read an unbounded stock ray".into());
        }
        if let Some((cx, cy, r)) = self.cylinder {
            let Some((cl, ch)) = cylinder_span(self.frame, cx, cy, r, x, y) else {
                return Ok(Vec::new());
            };
            lo = lo.max(cl);
            hi = hi.min(ch);
            if lo > hi {
                return Ok(Vec::new());
            }
        }
        if let Some(laid) = &self.laid {
            let Some((cl, ch)) = laid.ray_span(self.frame, x, y) else {
                return Ok(Vec::new());
            };
            lo = lo.max(cl);
            hi = hi.min(ch);
            if lo > hi {
                return Ok(Vec::new());
            }
        }
        let mut spans = if let Some(mesh) = &self.mesh {
            let (a, d) = self.frame.ray(x, y);
            if d.iter().filter(|v| **v != 0.0).count() != 1 {
                return Err(SLANTED_MESH.into());
            }
            let mut mesh_budget = MESH_RAY_BUDGET;
            let raw = mesh
                .steel_on_axis_line(a, d, &mut mesh_budget)
                .ok_or_else(|| "exact side-on carry exhausted its stock mesh ray budget".to_owned())?;
            intersect_with_span(&raw, (lo, hi))
        } else {
            vec![(lo, hi)]
        };
        let mut budget = RAY_BUDGET;
        let mut step = |cut: &Cut, spans: Vec<Span>| -> Result<Vec<Span>, String> {
            if budget == 0 {
                return Err(RAY_SPENT.into());
            }
            budget -= 1;
            let mut kept = Vec::new();
            for span in spans {
                cut.keep(x, y, span, &mut budget, &mut kept)?;
            }
            Ok(joined(kept))
        };
        match among {
            None => {
                for cut in &self.cuts {
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    spans = step(cut, spans)?;
                }
            }
            Some((ids, reach)) => {
                for &i in ids {
                    let b = reach[i];
                    if x < b[0] || x > b[1] || y < b[2] || y > b[3] {
                        continue;
                    }
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    spans = step(&self.cuts[i], spans)?;
                }
            }
        }
        for clip in &self.clips {
            let (p, direction) = clip.frame.ray(x, y);
            let cells = |v: f64, o: f64, n: usize, d: f64| {
                if d != 0.0 {
                    return 0..n;
                }
                let i = ((v - o) / clip.grid.cell).floor();
                if i >= 0.0 && i < n as f64 { i as usize..i as usize + 1 } else { 0..0 }
            };
            let xs = cells(p.x, clip.grid.x0, clip.grid.nx, direction[0]);
            let ys = cells(p.y, clip.grid.y0, clip.grid.ny, direction[1]);
            for iy in ys {
                for ix in xs.clone() {
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    if budget == 0 {
                        return Err(RAY_SPENT.into());
                    }
                    budget -= 1;
                    let top = clip.grid.top_at(ix + iy * clip.grid.nx);
                    if !top.is_finite() {
                        continue;
                    }
                    let (a, b) = (clip.grid.x0 + ix as f64 * clip.grid.cell, clip.grid.y0 + iy as f64 * clip.grid.cell);
                    let low = Point3::new(a, b, top);
                    let high = Point3::new(a + clip.grid.cell, b + clip.grid.cell, f64::INFINITY);
                    if let Some(remove) = box_span(clip.frame, low, high, x, y) {
                        spans = minus(spans, remove);
                    }
                }
            }
        }
        Ok(spans)
    }
}
