//! The brick work list of the f32 cut twin (#2626, GPU stock sim
//! S1): from a batch of moves, the bricks and cells that each move's
//! window touches, and the CPU run of the kernel over that list into
//! the dense lattice layout of `preview::pack_cut`.
//!
//! Provenance: the swept windows of `field_sweep::window_of` and the
//! brick-major walk of `field_batch::cut_batch`, clipped to the dense
//! lattice of `preview::pack`; nothing from vendor binaries.
//!
//! ## The laws here
//!
//! - **Same windows as the f64 walk.** A chord's window is the f64
//!   sweep's own (`Sweep::window`), clipped to the lattice box (the
//!   lattice lies inside the f64 cut region, `field_batch::region_of`
//!   pads further). The work list is integer data, so it is made in
//!   f64 on the CPU and only the cell kernel runs in f32.
//! - **Refuse by name, never cut another way.** Ball, flat, taper,
//!   drill, bull nose and shanked ball tools have a twin: upright on
//!   straight moves and XY arcs, tilted (#2628 S4) on straight moves.
//!   Any other tool, an XZ or YZ arc, an arc on a tilted tool, a
//!   degenerate arc, an axis that is not a finite nonzero direction,
//!   a zero-length move, a non-finite value or a non-positive tool size
//!   refuses before any output. Rapids touch nothing (RS-274 G0, the
//!   f64 law).
//! - **A tilted move is the f64 move (#2628 S4).** The axis is the
//!   move's pose stamp normalized as `field_cut` does; the ball's and
//!   the shanked ball's center rides `r` up that axis, and the window
//!   is the f64 sweep's own about it. The f64 engine cuts an arc on a
//!   tilted tool as its own chords, so the twin refuses that arc
//!   rather than cut different chords.
//! - **An XY arc is its chords, claimed short (#2628).** The arc is cut
//!   into the pieces of the f64 engine's circle and helix law
//!   (`field_arc::arc_twin_chords`) at [`ARC_TWIN_SAG_CELLS`] of a cell,
//!   and each piece is cut as its chord with the claim shrunk by the
//!   bound of `arc_twin_chords` (the sagitta plus `R (b - sin b)`). Every
//!   pose of the true arc lies within that of a chord pose, so the twin
//!   never removes more than the f64 cut of the arc, and lags it by at
//!   most twice that margin. The
//!   margin rides each chord to the kernel (`TileChord::margin`), so the
//!   GPU kernel needs no change.
//! - **Deterministic order.** Items are sorted brick-major, then by
//!   chord; the max law makes the result independent of that order.

use super::cut_twin::{cell_cut, from_ordered_bits, ordered_bits, TileChord, TwinChord, TwinTool, LATHE_HULL_MAX};
use super::field::{brick_of, BRICK};
use super::dexel_arc::ArcSweep;
use super::field_arc::arc_twin_chords;
use super::field_cut::{chord_sweep, chords as field_chords, SdfTool};
use super::field_solid::{tool_kind, ToolKind};
use super::kernel::StockError;
use super::preview::{pack::MAX_TEXELS, LatticeMeta};

use crate::cl::{Move, MoveKind};

/// Refusal ceiling of one chord's clipped window, in cells: the f64
/// walk's `MAX_CELLS_PER_MOVE`, the same value.
pub const TWIN_MAX_CELLS_PER_CHORD: u64 = 1 << 22;

/// The chord sagitta of an XY arc on the twin, in cells (#2628): each
/// chord's claim is shrunk by its sagitta (plus its Z change), so this
/// trades the chord count against the lag under the true arc.
pub const ARC_TWIN_SAG_CELLS: f64 = 0.1;

/// One unit of kernel work: chord `chord` against brick `brick`, on
/// the cells `lo..=hi` (world cell keys, inside the brick and the
/// lattice).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkItem {
    pub brick: [i32; 3],
    pub chord: u32,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
}

/// The chords of a batch and the brick work list over them.
#[derive(Clone, Debug, PartialEq)]
pub struct TwinWork {
    pub chords: Vec<TwinChord>,
    pub items: Vec<WorkItem>,
}

fn invalid(msg: String) -> StockError {
    StockError::Invalid(format!("f32 cut twin: {msg}"))
}

/// The tool's twin, or its refusal by name.
fn twin_tool(tool: &SdfTool) -> Result<TwinTool, StockError> {
    if let SdfTool::Lathe { profile, axis } = tool {
        // #2628: the field's footprint, refused by its own name; the
        // swept hull (both end copies) must fit the kernel item
        let n = profile.footprint()?.poly.len();
        if 2 * n > LATHE_HULL_MAX {
            return Err(invalid(format!(
                "a lathe footprint of {n} vertices sweeps a hull past the kernel's {LATHE_HULL_MAX}; the form crown stays on the field"
            )));
        }
        return Ok(TwinTool::Lathe { profile: *profile, axis: *axis });
    }
    // The f64 gate checks the sizes (positive, finite) by name.
    match tool_kind(tool)? {
        ToolKind::Ball(r) => Ok(TwinTool::Ball { r }),
        ToolKind::Flat { r, flank } => Ok(TwinTool::Flat { r, flank }),
        ToolKind::Shanked { r, shank } => Ok(TwinTool::Shanked { r, shank }),
        ToolKind::Taper { r, cot } => Ok(TwinTool::Taper { r, cot }),
        ToolKind::Drill { r, cot, flank } => Ok(TwinTool::Drill { r, cot, flank }),
        ToolKind::Bull { r, corner, flank } => Ok(TwinTool::Bull { r, corner, flank }),
        ToolKind::Dove { r, cot, corner, flank } => Ok(TwinTool::Dove { r, cot, corner, flank }),
        _ => Err(invalid("the tool has no f32 twin".into())),
    }
}

/// The lattice box `[lo, hi]` per axis, or a refusal of a bad meta.
fn lattice_box(meta: &LatticeMeta) -> Result<[(i32, i32); 3], StockError> {
    if !(meta.cell.is_finite() && meta.cell > 0.0 && meta.cap.is_finite() && meta.cap > 0.0) {
        return Err(invalid(format!(
            "the lattice cell {} and cap {} must be positive finite numbers",
            meta.cell, meta.cap
        )));
    }
    let n = (meta.dims[0] as usize)
        .checked_mul(meta.dims[1] as usize)
        .and_then(|n| n.checked_mul(meta.dims[2] as usize));
    if !n.is_some_and(|n| n > 0 && n <= MAX_TEXELS) {
        return Err(invalid(format!("the lattice dims {:?} are empty or over the texel budget", meta.dims)));
    }
    let mut out = [(0, 0); 3];
    for (a, o) in out.iter_mut().enumerate() {
        let hi = i64::from(meta.origin[a]) + i64::from(meta.dims[a]) - 1;
        let hi = i32::try_from(hi).map_err(|_| invalid(format!("the lattice axis {a} leaves the i32 range")))?;
        *o = (meta.origin[a], hi);
    }
    Ok(out)
}

/// Whether move `m` cuts on the twin (`false`: a rapid, which touches
/// nothing), or its refusal by name. A turning move's arc (`lathe`) is
/// cut as the field's own chords, in any plane (`field_cut::chords`).
fn twin_move(m: &Move, lathe: bool) -> Result<bool, StockError> {
    if !m.is_finite() {
        return Err(invalid("the move has a non-finite endpoint".into()));
    }
    if m.kind == MoveKind::Rapid {
        return Ok(false);
    }
    if let Some(arc) = m.arc.filter(|_| !lathe) {
        if !arc.plane.is_xy() {
            return Err(invalid("an XZ or YZ arc has no twin; only straight moves and XY arcs cut here".into()));
        }
        if ArcSweep::of(m, arc).is_none() {
            return Err(invalid("a degenerate arc (no radius or no sweep) has no twin".into()));
        }
    }
    let ax = move_axis(m)?;
    if m.arc.is_some() && ax != UP {
        return Err(invalid(format!("an arc on the tilted tool axis {ax:?} has no twin; only straight moves cut tilted")));
    }
    if m.from == m.to {
        return Err(invalid("a zero-length move has no swept solid".into()));
    }
    Ok(true)
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The unit tool axis of move `m` as `field_cut` reads it (`+Z` with no
/// pose stamp), or its refusal by name.
fn move_axis(m: &Move) -> Result<[f64; 3], StockError> {
    let Some(a) = m.axis else { return Ok(UP) };
    let nn = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if !a.iter().all(|v| v.is_finite()) || nn == 0.0 {
        return Err(invalid(format!("the tool axis {a:?} is not a finite nonzero direction")));
    }
    Ok([a[0] / nn, a[1] / nn, a[2] / nn])
}

/// The cheap precheck of a whole op (#2629, S3b): `Ok` when the tool and
/// every move have a twin, else the first refusal by name. It builds no
/// window; `twin_work` can still refuse a window over the cell ceiling.
pub fn twin_refusal(moves: &[Move], tool: &SdfTool) -> Result<(), StockError> {
    let lathe = matches!(twin_tool(tool)?, TwinTool::Lathe { .. });
    for m in moves {
        twin_move(m, lathe)?;
    }
    Ok(())
}

/// The chords of `moves` and the brick work list that their windows
/// touch inside `meta`'s lattice. Validates the whole batch first.
pub fn twin_work(moves: &[Move], tool: &SdfTool, meta: &LatticeMeta) -> Result<TwinWork, StockError> {
    let tt = twin_tool(tool)?;
    let bx = lattice_box(meta)?;
    let kind = tool_kind(tool)?;
    let mut chords = Vec::new();
    let mut items = Vec::new();
    // #2628: an XY arc is cut as the chords of its pieces at this
    // sagitta, each claim shrunk by its chord's bound (`extra`).
    let arc_tol = ARC_TWIN_SAG_CELLS * meta.cell;
    // #2628: a turning move is cut as the field's own chords at the
    // playback's chord tolerance (`simulate_lathe_profile`), so the twin
    // and the f64 cut sweep the same pieces
    let lathe = matches!(tt, TwinTool::Lathe { .. });
    let lathe_tol = (meta.cell * 0.25).max(1e-9);
    let mut pieces = Vec::new();
    for m in moves {
        if !twin_move(m, lathe)? {
            continue;
        }
        let up = move_axis(m)?;
        pieces.clear();
        match m.arc {
            _ if lathe => pieces.extend(field_chords(m, lathe_tol).into_iter().map(|(p, q)| (p, q, 0.0))),
            None => pieces.push((m.from, m.to, 0.0)),
            Some(arc) => pieces.extend(
                arc_twin_chords(m, arc, arc_tol)
                    .ok_or_else(|| invalid("a degenerate arc (no radius or no sweep) has no twin".into()))?,
            ),
        }
        for &(p, q, extra) in &pieces {
            let sw = chord_sweep(&kind, up, p, q)?;
            // the ball's and the shanked ball's chord is the CENTER path,
            // every other tool's the TIP path (as `chord_sweep`)
            let (a, b) = match tt {
                TwinTool::Ball { r } | TwinTool::Shanked { r, .. } => (
                    [p.x + r * up[0], p.y + r * up[1], p.z + r * up[2]],
                    [q.x + r * up[0], q.y + r * up[1], q.z + r * up[2]],
                ),
                _ => ([p.x, p.y, p.z], [q.x, q.y, q.z]),
            };
            let n = u32::try_from(chords.len()).map_err(|_| invalid("too many chords in one batch".into()))?;
            chords.push(TwinChord { a, b, tool: tt, extra, axis: up });
            let w = sw.window(meta.cell, meta.cap, up);
            let c: [(i32, i32); 3] = std::array::from_fn(|i| (w[i].0.max(bx[i].0), w[i].1.min(bx[i].1)));
            if c.iter().any(|s| s.0 > s.1) {
                continue; // the whole reach lies outside the lattice
            }
            let cells = c
                .iter()
                .fold(1u64, |acc, s| acc.saturating_mul((i64::from(s.1) - i64::from(s.0) + 1) as u64));
            if cells > TWIN_MAX_CELLS_PER_CHORD {
                return Err(invalid(format!(
                    "a chord's window spans more than {TWIN_MAX_CELLS_PER_CHORD} cells at cell size {}; segment the move",
                    meta.cell
                )));
            }
            let (blo, bhi) = (brick_of([c[0].0, c[1].0, c[2].0]), brick_of([c[0].1, c[1].1, c[2].1]));
            for kz in blo[2]..=bhi[2] {
                for ky in blo[1]..=bhi[1] {
                    for kx in blo[0]..=bhi[0] {
                        let bk = [kx, ky, kz];
                        let lo: [i32; 3] = std::array::from_fn(|i| bk[i].saturating_mul(BRICK).max(c[i].0));
                        let hi: [i32; 3] =
                            std::array::from_fn(|i| bk[i].saturating_mul(BRICK).saturating_add(BRICK - 1).min(c[i].1));
                        items.push(WorkItem { brick: bk, chord: n, lo, hi });
                    }
                }
            }
        }
    }
    items.sort_by_key(|w| (w.brick, w.chord));
    Ok(TwinWork { chords, items })
}

/// One work item as the kernel reads it (#2627): the chord seen from
/// its brick, the brick origin's lattice offset in cells, and the
/// brick-local cells `lo..=hi` to cut. Plain numbers, so a caller can
/// hand them to the GPU kernel of camcraft-gpu field by field.
#[derive(Clone, Copy, Debug)]
pub struct TwinItem {
    pub tile: TileChord,
    pub base: [i32; 3],
    pub lo: [u32; 3],
    pub hi: [u32; 3],
}

/// The kernel items of a work list over `meta`. Refuses an item that
/// names no chord or whose cells leave their brick or the lattice: a
/// hand-made list refuses, never writes a wrapped slot.
pub fn twin_items(work: &TwinWork, meta: &LatticeMeta) -> Result<Vec<TwinItem>, StockError> {
    let bx = lattice_box(meta)?;
    let mut out = Vec::new();
    out.try_reserve_exact(work.items.len())
        .map_err(|e| invalid(format!("no memory for {} work items: {e}", work.items.len())))?;
    for it in &work.items {
        let Some(ch) = work.chords.get(it.chord as usize) else {
            return Err(invalid(format!("work item names chord {} of {}", it.chord, work.chords.len())));
        };
        let outside = || invalid(format!("work item cells {:?}..={:?} lie outside their brick or the lattice", it.lo, it.hi));
        let b0: [i32; 3] = std::array::from_fn(|a| it.brick[a].saturating_mul(BRICK));
        let (mut base, mut lo, mut hi) = ([0i32; 3], [0u32; 3], [0u32; 3]);
        for a in 0..3 {
            let (l, h) = (i64::from(it.lo[a]) - i64::from(b0[a]), i64::from(it.hi[a]) - i64::from(b0[a]));
            let last = i64::from(bx[a].1);
            if !(0 <= l && l <= h && h < i64::from(BRICK)) || i64::from(it.lo[a]) < i64::from(bx[a].0) || i64::from(it.hi[a]) > last {
                return Err(outside());
            }
            base[a] = i32::try_from(i64::from(b0[a]) - i64::from(bx[a].0)).map_err(|_| outside())?;
            (lo[a], hi[a]) = (u32::try_from(l).map_err(|_| outside())?, u32::try_from(h).map_err(|_| outside())?);
        }
        let origin = b0.map(|v| f64::from(v) * meta.cell);
        out.push(TwinItem { tile: TileChord::of(ch, origin, meta.cell), base, lo, hi });
    }
    Ok(out)
}

/// Run the f32 kernel over a work list: the cut layer in the dense
/// layout of `pack_cut` over `meta` (z-major, then y, then x), with
/// the same `-4 cap` floor where no chord claims a cell.
pub fn run_twin(work: &TwinWork, meta: &LatticeMeta) -> Result<Vec<f32>, StockError> {
    let items = twin_items(work, meta)?;
    let dims = [meta.dims[0] as usize, meta.dims[1] as usize, meta.dims[2] as usize];
    let floor = ordered_bits((-4.0 * meta.cap) as f32);
    fold_items(&items, meta, vec![floor; dims[0] * dims[1] * dims[2]])
}

/// The incremental CPU law (#2629, S3b): the kernel items cut onto an
/// earlier layer `base` of the same lattice (a playback keyframe). The
/// max law makes it exact: the keyframe of A, then B onto it, is the
/// one-batch cut of A and B, bit for bit. A base of the wrong size or
/// with a non-finite value is refused by name.
pub fn run_twin_items_onto(items: &[TwinItem], meta: &LatticeMeta, base: &[f32]) -> Result<Vec<f32>, StockError> {
    let n = (meta.dims[0] as usize)
        .checked_mul(meta.dims[1] as usize)
        .and_then(|n| n.checked_mul(meta.dims[2] as usize))
        .ok_or_else(|| invalid(format!("the lattice dims {:?} overflow", meta.dims)))?;
    if base.len() != n {
        return Err(invalid(format!("the base layer has {} texels, the lattice {n}", base.len())));
    }
    if let Some(at) = base.iter().position(|v| !v.is_finite()) {
        return Err(invalid(format!("the base layer texel {at} is not finite")));
    }
    let mut keys = Vec::new();
    keys.try_reserve_exact(n).map_err(|e| invalid(format!("no memory for {n} texels: {e}")))?;
    keys.extend(base.iter().map(|v| ordered_bits(*v)));
    fold_items(items, meta, keys)
}

/// Fold the claims of `items` into `keys` with the max law and decode.
fn fold_items(items: &[TwinItem], meta: &LatticeMeta, mut keys: Vec<u32>) -> Result<Vec<f32>, StockError> {
    let dims = [meta.dims[0] as usize, meta.dims[1] as usize, meta.dims[2] as usize];
    let (cell32, cap32) = (meta.cell as f32, meta.cap as f32);
    for it in items {
        for k in it.lo[2]..=it.hi[2] {
            for j in it.lo[1]..=it.hi[1] {
                for i in it.lo[0]..=it.hi[0] {
                    let local = [i, j, k];
                    let q = local.map(|v| (v as f32 + 0.5) * cell32);
                    let Some(v) = cell_cut(&it.tile, q, cap32) else {
                        continue;
                    };
                    let at: [i64; 3] = std::array::from_fn(|a| i64::from(it.base[a]) + i64::from(local[a]));
                    let inside = (0..3).all(|a| at[a] >= 0 && at[a] < dims[a] as i64);
                    let slot = inside.then(|| (at[2] as usize * dims[1] + at[1] as usize) * dims[0] + at[0] as usize);
                    let Some(dst) = slot.and_then(|s| keys.get_mut(s)) else {
                        return Err(invalid(format!("work item cell {local:?} lies outside the lattice")));
                    };
                    *dst = (*dst).max(ordered_bits(v));
                }
            }
        }
    }
    Ok(keys.into_iter().map(from_ordered_bits).collect())
}

/// [`twin_work`] then [`run_twin`]: the f32 cut layer of a batch.
pub fn twin_cut(moves: &[Move], tool: &SdfTool, meta: &LatticeMeta) -> Result<Vec<f32>, StockError> {
    run_twin(&twin_work(moves, tool, meta)?, meta)
}
