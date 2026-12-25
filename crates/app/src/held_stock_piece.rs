//! The piece of the taken-over stock that a setup holds (#8305). A contour
//! through the block cuts the part free from its frame: only the piece with
//! the part goes into the next vise. A frame that is joined by tabs is one
//! piece with the part.
//! Provenance: plain connected-component labelling of the column body.

use std::sync::Arc;

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;
use rayon::prelude::*;

use super::{ALL, Held, Kept, Plan, Range, TOL, Uncut};
use crate::fixture_carried::MESH_VISIT_BUDGET;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::Body;
use crate::{model, setup_align};

type Spans = Vec<(f64, f64)>;

impl Held {
    /// How much height of the material within `z` stands outside the range `side`
    /// across `plan`, on the lines within `along`.
    pub(crate) fn height_outside(&self, plan: &Plan, z: Range, along: Range, side: Range) -> f64 {
        let mut most = 0.0_f64;
        self.over(plan, (along, ALL), |x, y, spans| {
            let c = plan.local(x, y).1;
            if c < side.0 || c > side.1 {
                most = spans.iter().map(|s| s.1.min(z.1) - s.0.max(z.0)).fold(most, f64::max);
            }
        });
        most
    }

    /// Is the point in the material of the held piece? `false` when that cannot be
    /// read, or when `reads`, the exact reads that are left, are spent.
    pub(crate) fn stands_at(&self, p: Point3, reads: &mut usize) -> bool {
        let d = &self.kept.body.dex;
        let Some(k) = d.col(Point2::new(p.x, p.y)) else { return false };
        // The columns round the point say which piece, and spare the exact read.
        let (ix, iy) = (k % d.nx, k / d.nx);
        let round = (iy.saturating_sub(1)..=(iy + 1).min(d.ny.saturating_sub(1)))
            .flat_map(|y| (ix.saturating_sub(1)..=(ix + 1).min(d.nx.saturating_sub(1))).map(move |x| x + y * d.nx));
        let held: Vec<Range> = round.filter_map(|k| self.kept.columns.get(k)).flatten().copied().collect();
        if held.is_empty() || *reads == 0 {
            return false;
        }
        *reads -= 1;
        let Ok(spans) = self.kept.body.continuous_spans_at(p.x, p.y) else { return false };
        spans.iter().any(|s| s.1 - s.0 > TOL && s.0 <= p.z && p.z <= s.1 && held.iter().any(|h| h.1.min(s.1) - h.0.max(s.0) > TOL))
    }
}

/// A piece with less material than this is a crumb, mm3: it is not counted.
const CRUMB: f64 = 1.0;
/// How many columns a part is looked up in.
const SAMPLES: usize = 4096;

/// `body` with the piece of it that has the part, to keep. `uncut`: no operation
/// cut it, and its own surface where that is known.
///
/// # Errors
/// As [`of_the_part`]: the inner one, which needs no other words.
pub(super) fn keep(world: &World, name: &str, from: &str, body: Body, uncut: Option<Option<Uncut>>) -> Result<Read, String> {
    Ok(of_the_part(world, name, from, &body).map(|(columns, pieces)| {
        let cut = uncut.is_none();
        let whole = uncut.flatten().filter(|_| pieces == 1); // of more pieces, only one is held
        Arc::new(Kept { body, columns, pieces, cut, whole })
    }))
}

/// What was read: a refusal in its own words is kept too.
pub(super) type Read = Result<Arc<Kept>, String>;

/// The material of each column of the piece with the part, and in how many
/// pieces the stock is.
///
/// # Errors
/// It is in pieces and the one with the part cannot be told: by name.
fn of_the_part(world: &World, name: &str, from: &str, body: &Body) -> Result<(Vec<Spans>, usize), String> {
    let d = &body.dex;
    let mut columns = read_columns(body);
    let labels = label(&columns, d.nx);
    let mut size = std::collections::BTreeMap::<usize, f64>::new();
    for (spans, ids) in columns.iter().zip(&labels) {
        for (s, id) in spans.iter().zip(ids) {
            *size.entry(*id).or_default() += (s.1 - s.0) * d.cell * d.cell;
        }
    }
    let pieces = size.values().filter(|v| **v > CRUMB).count();
    if size.len() < 2 {
        return Ok((columns, pieces.max(1)));
    }
    let keep = if pieces < 2 {
        size.iter().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(id, _)| *id)
    } else {
        with_the_part(world, name, body, &columns, &labels).map_err(|why| {
            format!(
                "what '{from}' leaves for '{name}' is in {pieces} pieces, and {why} - give '{name}' its own stock: the piece that you clamp"
            )
        })?
    };
    for (spans, ids) in columns.iter_mut().zip(&labels) {
        let mut ids = ids.iter();
        spans.retain(|_| ids.next() == Some(&keep));
    }
    Ok((columns, pieces))
}

/// Into how many blocks the columns go at most, for a grid of each size.
///
/// A worker that waits for a block takes the next one on top of its own stack, so
/// the number of blocks is the bound on that stack. With no bound, a debug build ran
/// out of the 2 MB of a worker.
const BLOCKS: usize = 64;

/// The numbers below `n`, in at most [`BLOCKS`] blocks.
fn in_blocks(n: usize) -> impl IndexedParallelIterator<Item = usize> {
    (0..n).into_par_iter().with_min_len(n.div_ceil(BLOCKS).max(1))
}

/// The material of each column, in the order of the grid.
fn read_columns(body: &Body) -> Vec<Spans> {
    in_blocks(body.dex.nx.saturating_mul(body.dex.ny)).map(|k| material(body, k)).collect()
}

/// The material of column `k`, without films. A column whose exact read
/// fails keeps its whole height: more material, never less.
fn material(body: &Body, k: usize) -> Spans {
    let c = body.dex.center(k % body.dex.nx, k / body.dex.nx);
    let read = if body.needs_continuous_column(k) { body.continuous_spans_at(c.x, c.y) } else { body.material_spans_at(k) };
    let mut spans = read.unwrap_or_else(|_| vec![(body.floor_at(k), body.dex.top_at(k))]);
    spans.retain(|(lo, hi)| lo.is_finite() && hi.is_finite() && hi - lo > TOL);
    spans
}

/// A piece number for each span: spans of neighbour columns that overlap in
/// Z are one piece.
fn label(columns: &[Spans], nx: usize) -> Vec<Vec<usize>> {
    let mut first = Vec::with_capacity(columns.len());
    let mut n = 0_usize;
    for c in columns {
        first.push(n);
        n += c.len();
    }
    let mut up: Vec<usize> = (0..n).collect();
    let mut join = |a: usize, b: usize| {
        let (a, b) = (root(&mut up, a), root(&mut up, b));
        if let Some(r) = up.get_mut(a.max(b)) {
            *r = a.min(b);
        }
    };
    for (k, here) in columns.iter().enumerate() {
        let right = ((k + 1) % nx.max(1) != 0).then_some(k + 1);
        for o in right.into_iter().chain([k + nx]) {
            let (Some(there), Some(at)) = (columns.get(o), first.get(o)) else { continue };
            for (i, a) in here.iter().enumerate() {
                for (j, b) in there.iter().enumerate() {
                    if a.1.min(b.1) - a.0.max(b.0) > TOL {
                        join(first[k] + i, at + j);
                    }
                }
            }
        }
    }
    columns.iter().zip(&first).map(|(c, f)| (0..c.len()).map(|i| root(&mut up, f + i)).collect()).collect()
}

fn root(up: &mut [usize], mut i: usize) -> usize {
    while let Some(&p) = up.get(i).filter(|p| **p != i) {
        let g = up.get(p).copied().unwrap_or(p);
        if let Some(slot) = up.get_mut(i) {
            *slot = g;
        }
        i = g;
    }
    i
}

/// The one piece that every part of the document stands in.
fn with_the_part(world: &World, name: &str, body: &Body, columns: &[Spans], labels: &[Vec<usize>]) -> Result<usize, String> {
    let d = &body.dex;
    let mut held: Option<(usize, String)> = None;
    for (part, e) in model::model_entities(world) {
        if !setup_align::is_part(world, &e) {
            continue;
        }
        let Some(tris) = setup_align::facets_in(world, &e, Some(name)).filter(|t| !t.is_empty()) else { continue };
        let mesh = FixtureMesh::build(&tris).map_err(|why| format!("the model '{part}' does not say which one is the part ({why})"))?;
        let mut budget = MESH_VISIT_BUDGET;
        let mut found = std::collections::BTreeMap::<usize, f64>::new();
        let full: Vec<usize> = (0..columns.len()).filter(|k| columns.get(*k).is_some_and(|c| !c.is_empty())).collect();
        for k in full.iter().copied().step_by(full.len().div_ceil(SAMPLES).max(1)) {
            let c = d.center(k % d.nx, k / d.nx);
            let Some(solid) = mesh.steel_on_line(c.x, c.y, &mut budget) else { continue };
            for (s, id) in columns[k].iter().zip(&labels[k]) {
                let both: f64 = solid.iter().map(|p| (p.1.min(s.1) - p.0.max(s.0)).max(0.0)).sum();
                *found.entry(*id).or_default() += both;
            }
        }
        let total: f64 = found.values().sum();
        let Some((id, most)) = found.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, v)| *v > 0.0) else { continue };
        // The rim columns of a wall can read a hair of the other side.
        if total - most > 0.01 * total {
            return Err(format!("the part '{part}' stands in more than one of them"));
        }
        match &held {
            Some((other, first)) if *other != id => {
                return Err(format!("the parts '{first}' and '{part}' stand in different ones"));
            }
            _ => held = Some((id, part)),
        }
    }
    held.map(|(id, _)| id).ok_or_else(|| "no part model stands in one of them".to_owned())
}

#[cfg(test)]
#[path = "held_stock_piece_tests.rs"]
mod tests;
