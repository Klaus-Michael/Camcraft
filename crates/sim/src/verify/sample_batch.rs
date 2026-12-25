//! Law (c), one cut plane of samples at a time (#5625) - the same uniform-grid range search as `sample_grid` (de Berg et al., "Computational Geometry"), inverted onto the path's discs so that plane can be dropped.

use super::band_read::{self, Slot};
use super::disc_index::{Disc, DiscIndex};
use super::laws::{boundary_samples, dist2_seg};
use super::reach::ReachStats;
use super::reach_points::{reach_cut, reach_points, reach_step};
use super::rest::Rest;
use super::slice_index::IndexedSlice;
use super::types::{VerifyContext, Warning};
use super::upright::is_upright;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;

/// One band's upright or leaning column, after the skip the law names.
pub(super) struct Column {
    pub(super) offx: f64,
    pub(super) offy: f64,
    pub(super) r_band: f64,
    pub(super) lo: f64,
    pub(super) dip: f64,
}

struct PlaneCtx<'a> {
    path: &'a Toolpath,
    groups: &'a [Vec<(f64, f64, f64)>; 2],
    grow: f64,
}

/// Sample-only hits of one move: one slot per band of the shank, then of
/// the holder.
#[derive(Clone)]
pub(super) struct MoveHits {
    pub(super) groups: [Vec<Slot>; 2],
}

/// Index every plane's own boundary samples, one plane at a time, and
/// report the same shank and sweep warnings as one pooled grid.
///
/// The verdict of a band is a max over samples (part outranks stock
/// outranks clean). A sample's plane is not an input. Order and a
/// repeated sample cannot move the max, so a grid that holds one plane
/// and is dropped before the next plane convicts exactly the moves the
/// single grid convicted. The sweep (c3) reads the same batches. Its
/// stock filter waits until every plane has reported, because a move
/// is skipped only when law (c) has already named the part.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    chord_tol: f64,
    acquit_ceiling: Option<f64>,
    warns: &mut Vec<Warning>,
    stats: &mut ReachStats,
) {
    let r = cx.tool.radius;
    let (kerf_tol, grow) = (cx.tightened(cx.gouge_tol), cx.band_growth());
    let (deepest_move, z_deepest) = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind != MoveKind::Rapid)
        .fold((0usize, f64::INFINITY), |(bi, bz), (i, m)| {
            let z = m.from.z.min(m.to.z);
            if z < bz { (i, z) } else { (bi, bz) }
        });
    let judged = super::Cutter::judged(cx.tool, cx.cutter);
    let groups = [judged.shank_bands(), judged.holder_bands()];
    let bands: Vec<(f64, f64, f64)> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let radii = bands.iter().filter(|b| b.1 > 0.0 && b.2 > 0.0).map(|b| b.1);
    let (narrow, wide) = radii.fold((f64::INFINITY, 0.0f64), |(n, w), b| (n.min(b), w.max(b)));
    // The width moves the cost only, never a verdict (the same cell the
    // single grid used).
    let cell = (narrow / 2.0).max(wide / 8.0) + grow + 1e-9;
    let step = reach_step(r, &bands, chord_tol);
    let deepest_island: Option<Option<std::rc::Rc<IndexedSlice>>> =
        z_deepest.is_finite().then(|| cx.model.map(|f| rest.island_slice(f, z_deepest, deepest_move))).flatten();
    if rest.law_failed() {
        return;
    }
    // #7121: each walked column asks the part test once. Both regions answer
    // through the exact edge index (`IndexedSlice::contains` is
    // `Region::contains`, bit for bit): a query reads the edges near its Y.
    let region = IndexedSlice::new(cx.region.clone());
    let part_at = |q: Point2| -> bool {
        !region.contains(q)
            || deepest_island
                .as_ref()
                .and_then(|o| o.as_ref())
                .is_some_and(|s| s.contains(q))
    };
    let in_stock = |q: Point2| -> bool { rest.in_stock(q) };
    let mut hits = vec![
        MoveHits {
            groups: [
                vec![Slot::Open; groups[0].len()],
                vec![Slot::Open; groups[1].len()]
            ]
        };
        path.moves.len()
    ];
    let mut sweep_hit = vec![None; path.moves.len()];
    let points: Vec<_> = path
        .moves
        .iter()
        .map(|m| {
            if m.kind == MoveKind::Rapid {
                Vec::new()
            } else {
                reach_points(m, chord_tol, step)
            }
        })
        .collect();
    let turns = super::sweep_batch::prepare_turns(path, &bands, r, grow, chord_tol);
    let mut reach = super::sweep_batch::ReachMemo::new();
    let mut discs = DiscIndex::new(
        build_discs(path, &points, &groups, r, kerf_tol, grow, cx.stock_top_z),
        cell,
    );
    // Plane counters land after the closure: it writes `sample_tests` on `stats`.
    let (slices, max_raw, raw_sum) = for_each_grid(cx, rest, &mut |samples| {
        if rest.law_failed() {
            return;
        }
        let law = PlaneCtx {
            path,
            groups: &groups,
            grow,
        };
        scan_plane(
            samples, &discs, rest, &in_stock, &part_at, &law, &mut hits, stats,
        );
        // #7104: a disc whose band, or a lower band of its move, reads the
        // part already is skipped by every later sample (part sticks). Such
        // discs leave the index in bulk, the rest in their order.
        let dead = discs.discs().iter().filter(|d| settled(&hits, d)).count();
        if dead > 0 && dead * 4 >= discs.discs().len() {
            discs.retain(|d| !settled(&hits, d));
            stats.discs_dropped += dead;
        }
        super::sweep_batch::fold_sweep_samples(
            &turns,
            r,
            kerf_tol,
            samples,
            &in_stock,
            &|q: Point2| rest.surface_steps(q),
            &part_at,
            &mut sweep_hit,
            &mut reach,
        );
    });
    // #7121: a scan that a stop cut short names no finding. Its caller
    // refuses the whole job (`crate::stop::cut_short`).
    if crate::stop::cut_short() || rest.law_failed() {
        return;
    }
    stats.slices += slices;
    stats.max_raw = stats.max_raw.max(max_raw);
    stats.raw_sum = stats.raw_sum.saturating_add(raw_sum);
    let mut shanked = Vec::new();
    let mut shanked_part = Vec::new();
    super::sample_close::close_moves(
        path,
        cx,
        rest,
        &groups,
        r,
        kerf_tol,
        grow,
        acquit_ceiling,
        &points,
        &hits,
        warns,
        &mut shanked,
        &mut shanked_part,
    );
    let columns = super::hidden_span::Columns::new(None);
    warns.extend(super::sweep_batch::finish_sweep_hits(
        path,
        &bands,
        r,
        (kerf_tol, grow),
        chord_tol,
        &shanked,
        &shanked_part,
        &sweep_hit,
        &in_stock,
        &|q: Point2| rest.surface_steps(q),
        &part_at,
        &|bx, h, probes, heights, upto| {
            rest.hidden_in_cover(bx, h, probes, heights, upto, &columns)
        },
    ));
}

/// Region and stock first, then each distinct cut plane on its own.
/// An empty plane still counts, as the old loop did.
fn for_each_grid(
    cx: &VerifyContext,
    rest: &Rest,
    each: &mut dyn FnMut(&[Point2]),
) -> (usize, usize, usize) {
    let mut max_raw = 0usize;
    let mut raw_sum = 0usize;
    let mut base = boundary_samples(cx.region);
    if let Some(s) = cx.stock {
        base.extend(boundary_samples(s));
    }
    emit(&base, &mut max_raw, &mut raw_sum, each);
    let Some(facets) = cx.model else {
        return (0, max_raw, raw_sum);
    };
    let mut zs: Vec<(u64, usize)> = rest.cut().iter().map(|c| (c.2.to_bits(), c.3)).collect();
    zs.sort_unstable();
    zs.dedup_by_key(|p| p.0);
    let mut slices = 0usize;
    for (k, at) in zs {
        // #7121: a stopped job ends here, one plane at most after its stop.
        if crate::stop::requested() || rest.law_failed() {
            break;
        }
        slices += 1;
        let z = f64::from_bits(k);
        if !z.is_finite() {
            continue;
        }
        let Some(s) = rest.reach_slice(facets, z, at) else {
            break;
        };
        let raw = boundary_samples(s.region());
        emit(&raw, &mut max_raw, &mut raw_sum, each);
    }
    (slices, max_raw, raw_sum)
}

fn emit(raw: &[Point2], max_raw: &mut usize, raw_sum: &mut usize, each: &mut dyn FnMut(&[Point2])) {
    if raw.is_empty() {
        return;
    }
    *max_raw = (*max_raw).max(raw.len());
    *raw_sum = raw_sum.saturating_add(raw.len());
    // The same first-seen bit dedup as one `SampleGrid`: a repeat cannot move a max.
    let mut seen = std::collections::HashSet::with_capacity(raw.len());
    let samples: Vec<Point2> = raw
        .iter()
        .copied()
        .filter(|q| seen.insert((q.x.to_bits(), q.y.to_bits())))
        .collect();
    each(&samples);
}

pub(super) fn band_column(
    lean: Option<[f64; 3]>,
    above: f64,
    band_r: f64,
    band_len: f64,
    tool_r: f64,
) -> Option<Column> {
    if band_len <= 0.0 || band_r <= 0.0 || (lean.is_none() && band_r <= tool_r) {
        return None;
    }
    let (offx, offy, r_band, lo, dip) = match lean {
        None => (0.0, 0.0, band_r, above, 0.0),
        Some(a) => {
            let col = super::tilt_band::lean(&a, above, band_r, band_len);
            (col.off.0, col.off.1, col.r, col.lo, col.dip)
        }
    };
    Some(Column {
        offx,
        offy,
        r_band,
        lo,
        dip,
    })
}

fn build_discs(
    path: &Toolpath,
    points: &[Vec<(Point2, f64)>],
    groups: &[Vec<(f64, f64, f64)>; 2],
    r: f64,
    kerf_tol: f64,
    grow: f64,
    stock_top: f64,
) -> Vec<Disc> {
    let mut discs = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let lean = m.axis.filter(|a| !is_upright(a));
        let kerf2 = (r + kerf_tol) * (r + kerf_tol);
        for (g, group) in groups.iter().enumerate() {
            for (slot, &(above, band_r, band_len)) in group.iter().enumerate() {
                let Some(col) = band_column(lean, above, band_r, band_len, r) else {
                    continue;
                };
                let rad = (col.r_band + grow + 1e-9).abs();
                let r2 = rad * rad;
                for &(p, z) in &points[i] {
                    let h0 = z + col.lo - col.dip;
                    if h0 >= stock_top {
                        continue;
                    }
                    let (upto, partial) = reach_cut(m, i, p, z);
                    discs.push(Disc {
                        pc: Point2::new(p.x + col.offx, p.y + col.offy),
                        rad,
                        r2,
                        tip: Point2::new(p.x, p.y),
                        kerf2,
                        h0,
                        mov: i,
                        group: g,
                        slot,
                        upto,
                        partial,
                    });
                }
            }
        }
    }
    discs
}

/// Whether `d`'s band, or a lower band of the same move and group, already
/// reads the part: [`scan_plane`] skips such a disc for every sample.
pub(super) fn settled(hits: &[MoveHits], d: &Disc) -> bool {
    hits.get(d.mov)
        .and_then(|h| h.groups.get(d.group))
        .is_some_and(|g| g.iter().take(d.slot + 1).any(|s| s.is_part()))
}

#[allow(clippy::too_many_arguments)] // one plane's flat scan: the samples, the index, the law and its outputs
fn scan_plane(
    samples: &[Point2],
    index: &DiscIndex,
    rest: &Rest,
    in_stock: &dyn Fn(Point2) -> bool,
    part_at: &dyn Fn(Point2) -> bool,
    law: &PlaneCtx<'_>,
    hits: &mut [MoveHits],
    stats: &mut ReachStats,
) {
    let mut near = Vec::new();
    // #7121: a narrow pocket stacks thousands of discs over one sample, and
    // the stock, the part and the cut history there are the same for them
    // all. So the sample's column is read once, at its first disc
    // (`Rest::surface_steps`, exact for every move index): `None` outside
    // the stock.
    let mut column = None;
    for &q in samples {
        // #7104: a bucket read is paid only by a sample some disc box holds.
        if index.cover(q, &mut near) {
            stats.bucket_reads += 1;
            stats.boxed_samples += usize::from(near.len() > index.unbounded());
        }
        for d in near.iter().filter_map(|&k| index.disc(k)) {
            if (0..d.slot).any(|s| hits[d.mov].groups[d.group][s].is_part()) {
                continue;
            }
            if hits[d.mov].groups[d.group][d.slot].is_part() {
                continue;
            }
            stats.sample_tests += 1;
            if dist2_seg(q, d.pc, d.pc) > d.r2 || dist2_seg(q, d.tip, d.tip) <= d.kerf2 {
                continue;
            }
            let Some((steps, part)) = column.get_or_insert_with(|| {
                stats.columns += 1;
                in_stock(q).then(|| (rest.surface_steps(q), part_at(q)))
            }) else {
                break; // no disc over q meets material
            };
            let surface = rest.less_partial(q, steps.before(d.upto), d.partial.as_ref().map(|c| &c[..]));
            let axis = law
                .path
                .moves
                .get(d.mov)
                .and_then(|m| m.axis)
                .filter(|a| !is_upright(a));
            let band = law.groups.get(d.group).and_then(|g| g.get(d.slot)).copied();
            let slot = &mut hits[d.mov].groups[d.group][d.slot];
            *slot = band_read::on_sample(
                *slot,
                axis,
                band,
                law.grow,
                q.x - d.tip.x,
                q.y - d.tip.y,
                d.h0,
                surface,
                *part,
            );
        }
        column = None;
    }
}
