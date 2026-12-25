//! Multi-stage thin-wall and open-bay aware adaptive roughing orchestrator.
//!
//! 1. Cheap O(V) complexity pre-screen before rasterization or boolean sweeps.
//! 2. Stage 0: exterior air-side spiral on rectangular open-bay blanks (`stage0`).
//! 3. Stage 1: conformal wall offsets (`conformal`, `morph`).
//! 4. Stage 2 + 2.5: trochoidal channel clearing (`channel`) and split-component zig-zag (`zigzag`).
//! 5. Stage 3–5: conformal finish expansion, prospective `WallMap` fallback + half-moon
//!    support caps, and rounded wall-cleanup laps (`fallback`).
//! 6. End-of-plan unbacked-thin gate (`has_unsafe_thin` -> named decline), Stage 6
//!    microlift joining with engagement-coupled feed scaling (`join`), and `cl::lattice` sync.
//!
//! Provenance: clean-room public computational geometry (Held 1991; Stori &
//! Wright 2000; Otkur & Lazoglu 2007; Held & Spielberger 2009) and our own
//! roughing rules ported from our earlier open-source prototype. No vendor
//! material consulted.

use crate::cl::lattice;
use crate::geo2d::{Loop, Point2, Region};
use crate::load::{deg_at_rim, load_at_rim};
use crate::machining2d::GenError;
use crate::machining2d::pocket_hsm::{HSM_REST_MAX, components};

use super::super::air_uncross::Kept;
use super::super::front::{densify, dist};
use super::super::raster::Raster;
use super::super::{AdaptivePlan, AdaptiveSpec, BITE_LOAD, GRID_PER_D, lift};
use super::channel::{detect_open_bays, find_open_mouth};
use super::features::detect_thin_features;
use super::join::{join_thin_passes, note_worst, pass_cut_scales};
use super::policy::ThinWallPolicy;
use super::stage0::{MIN_REM_CELLS, State, ThinOutcome, ThinPlan, run_stage0_air_spiral};
use super::wall_map::WallMap;

/// Prefix of the note emitted whenever `plan_thin_aware` produces an accepted plan.
pub(crate) const THIN_PLAN_NOTE_PREFIX: &str = "adaptive: thin-wall aware plan";

/// Pre-screen limits: slices exceeding the vertex cap decline before feature
/// detection; slices with detected thin features or open bays whose full
/// `D / GRID_PER_D` raster exceeds the cell budget decline by name before
/// allocating the planner raster (clean low-vertex slices get a 5M-cell cap,
/// denser faceted slices use a 2.5M-cell cap).
const MAX_PART_VERTS: usize = 1_200;
const MAX_EST_CELLS_SIMPLE: usize = 5_000_000;
const MAX_EST_CELLS_DENSE: usize = 2_500_000;
const SIMPLE_VERT_LIMIT: usize = 250;

/// Plan one planar open-side level with thin-wall, thin-island, and open-bay
/// protection.
pub(crate) fn plan_thin_aware(
    center: &Region,
    stock: &Region,
    s: &AdaptiveSpec,
    height_mm: f64,
    policy: ThinWallPolicy,
) -> Result<ThinOutcome, GenError> {
    if !(s.r > 0.0 && s.load > 0.0 && s.load < 1.0 && s.tol > -0.5) {
        return Err(GenError::Invalid("thin-wall adaptive plan needs positive radius and load".into()));
    }
    let r = s.r;
    let d = 2.0 * r;
    let w = d * s.load;
    let seg = (r / 4.0).clamp(0.2, 1.0);

    let reach = center.offset(r)?;
    let mat = reach.intersect(stock)?;
    if mat.is_empty() || center.difference(stock)?.area() <= r * r * 1e-3 {
        return Ok(ThinOutcome::NotApplicable);
    }

    let part = stock.difference(&reach)?;
    let part_verts: usize = part.loops().iter().map(|l| l.points().len()).sum();
    if part_verts > MAX_PART_VERTS {
        return Ok(ThinOutcome::Declined(format!(
            "slice exceeds thin-wall vertex budget ({part_verts} part vertices, limit {MAX_PART_VERTS})"
        )));
    }

    // Screen features on the bounded 250k-cell grid first so thick slices
    // return `NotApplicable` silently instead of emitting a spurious budget note.
    let scan_h = (d / 30.0).clamp(0.15, 0.5);
    let thin_feats = detect_thin_features(&part, height_mm, d, scan_h, &policy)?;
    let open_bays = detect_open_bays(&part, &mat, stock, r)?;
    if thin_feats.is_empty() && open_bays.is_empty() {
        return Ok(ThinOutcome::NotApplicable);
    }

    let est_cells = mat.bounds().map_or(0usize, |(lo, hi)| {
        let h = (d / GRID_PER_D).max(1e-6);
        let nx = (((hi.x - lo.x).abs() + 6.0 * r) / h).ceil().max(1.0) as usize;
        let ny = (((hi.y - lo.y).abs() + 6.0 * r) / h).ceil().max(1.0) as usize;
        nx.saturating_mul(ny)
    });
    let cell_cap = if part_verts <= SIMPLE_VERT_LIMIT { MAX_EST_CELLS_SIMPLE } else { MAX_EST_CELLS_DENSE };
    if est_cells > cell_cap {
        return Ok(ThinOutcome::Declined(format!(
            "slice exceeds thin-wall raster budget ({part_verts} part vertices, ~{est_cells} grid cells, limit {cell_cap})"
        )));
    }

    let first_front = stock.offset(r - w)?;
    let air_spiral_fits = first_front.loops().len() == 1
        && first_front
            .loops()
            .first()
            .is_some_and(|l| l.points().iter().all(|&p| center.contains(p)));
    let recommended_band_mm = thin_feats
        .iter()
        .filter_map(|f| f.recommended_band_mm)
        .fold(None, |acc: Option<f64>, b| Some(acc.map_or(b, |a| a.min(b))));

    let mut ras = Raster::from_region(&mat, d / GRID_PER_D, 3.0 * r)?;
    ras.open_air(&stock.offset(4.0 * r)?.difference(stock)?);
    let ras0 = ras.clone();
    let rim = crate::quality::rim_for(d, ras.h);
    let bound = deg_at_rim(s.load * (1.0 + s.tol.max(0.0)), d, rim);
    let bite = deg_at_rim(BITE_LOAD, d, rim);
    let read = (r, rim, r / 10.0);
    let wall_map = WallMap::from_raster(&ras0, height_mm, d, policy);
    let thr = policy.threshold(height_mm, d, None);
    let poly_weight = (part_verts / 60).clamp(1, 40);
    let (rx, ry) = ras0.dims();
    let cell_weight = (rx.saturating_mul(ry) / 250_000).clamp(1, 40);

    let mut st = State {
        center,
        part: &part,
        s: *s,
        height_mm,
        policy,
        thin_feats,
        wall_map,
        thr,
        w,
        seg,
        rim,
        bound,
        bite,
        read,
        ras,
        rem_mat: mat.clone(),
        kept: Kept::default(),
        passes: Vec::new(),
        pass_scales: Vec::new(),
        tail: None,
        worst: (0.0, s.start),
        reserved_caps: Vec::new(),
        half_moons: 0,
        balanced_rounds: 0,
        work_ops: 0,
        poly_weight,
        cell_weight,
    };

    let part_hull: Option<Region> = {
        let pts: Vec<Point2> = part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
        Loop::convex_hull(&pts).ok().flatten().and_then(|h| Region::new(vec![h]).ok())
    };
    let part_is_convex_top = part.loops().len() == 1
        && part_hull
            .as_ref()
            .is_some_and(|hull| (hull.area() - part.area()).abs() <= 1e-3 * hull.area().max(1.0));
    let hull_is_rect = part_hull.as_ref().is_some_and(|hull| {
        hull.bounds().is_some_and(|(lo, hi)| {
            let bb = ((hi.x - lo.x) * (hi.y - lo.y)).max(1e-9);
            hull.area() / bb >= 0.92
        })
    });

    if air_spiral_fits && !open_bays.is_empty() && hull_is_rect {
        run_stage0_air_spiral(&mut st, stock)?;
    }

    let reserve_backing = !open_bays.is_empty() && !air_spiral_fits;
    let stage1_stop = if reserve_backing { (1.8 * st.thr).max(2.0 * w) } else { 0.0 };

    if open_bays.is_empty()
        && !part_is_convex_top
        && let Some(ref hull) = part_hull
    {
        let hull_stop = (1.30 * st.thr).max(1.5 * w);
        let start_d = st.clear_wings_outside_inscribed(stock, hull)?;
        st.run_conformal_offsets_from(hull, center, hull_stop, 1.0, true, false, start_d)?;
        st.run_morph_hull_to_part_spiral(hull, center, hull_stop)?;
        // When a steep non-convex step (e.g. an attached thin peninsula) stops the
        // morph spiral before reaching the concave root, clear each remaining concave
        // pocket as one continuous zig-zag conformal pass instead of fragmented runs.
        if !st.over_work() && st.ras.standing() as f64 / ras0.standing().max(1) as f64 > 0.008 {
            let pinch_erode = (0.025 * r).clamp(0.05, 0.15);
            let pinch_expand = (0.04 * r).clamp(0.08, 0.22);
            let eroded = st.rem_mat.offset(-pinch_erode)?;
            let split_src = if eroded.is_empty() { &st.rem_mat } else { &eroded };
            let mut rem_pieces: Vec<Region> = components(split_src)?
                .into_iter()
                .filter(|p| p.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h)
                .collect();
            rem_pieces.sort_by(|a, b| b.area().total_cmp(&a.area()));
            for piece in &rem_pieces {
                if st.over_work() {
                    break;
                }
                let expanded = piece.offset(pinch_expand)?.intersect(&st.rem_mat)?;
                let use_piece = if expanded.is_empty() { piece } else { &expanded };
                st.clear_component_conformal_zigzag(&part, use_piece, center, 0.85, 0.0)?;
            }
        }
    } else if open_bays.is_empty() {
        let start_d = st.clear_wings_outside_inscribed(stock, &part)?;
        st.run_conformal_offsets_from(&part, center, 0.0, 1.0, true, false, start_d)?;
    } else if !air_spiral_fits {
        st.run_conformal_offsets(&part, center, stage1_stop, 1.0, true, false)?;
    } else if let Some(ref hull) = part_hull
        && !hull_is_rect
    {
        let start_d = st.clear_wings_outside_inscribed(stock, hull)?;
        st.run_conformal_offsets_from(hull, center, 0.0, 1.0, true, false, start_d)?;
    }

    let total_cells = ras0.standing().max(1) as f64;
    let rest_frac = |ras: &Raster| ras.standing() as f64 / total_cells;
    if open_bays.is_empty() && st.poly_weight >= 4 && rest_frac(&st.ras) > 0.75 {
        return Ok(ThinOutcome::Declined(format!(
            "complex slice cleared under 25% in stage 1 (rest {:.0}%)",
            rest_frac(&st.ras) * 100.0
        )));
    }

    if !st.over_work() && !open_bays.is_empty() {
        let (lo_st, hi_st) = stock.bounds().unwrap_or((Point2::new(0.0, 0.0), Point2::new(0.0, 0.0)));
        let stock_diag = dist(lo_st, hi_st).max(1.0);
        for _pass in 0..2 {
            if st.rem_mat.area() < MIN_REM_CELLS * st.ras.h * st.ras.h {
                break;
            }
            let mut did_any = 0usize;
            for piece in &components(&st.rem_mat)? {
                if piece.area() < MIN_REM_CELLS * st.ras.h * st.ras.h {
                    continue;
                }
                if let Some((n_in, mouth_pt, mouth_w, perp_span)) = find_open_mouth(piece, &part, center, &st.ras, r, stock_diag) {
                    let sc = pass_cut_scales(&[mouth_pt], &st.thin_feats, height_mm, d, &policy);
                    if mouth_w <= 2.3 * d {
                        did_any += st.clear_channel_trochoid(piece, n_in, mouth_pt, mouth_w, None, sc)?;
                    } else if perp_span > 2.2 * d {
                        did_any += st.clear_channel_trochoid(piece, n_in, mouth_pt, mouth_w, Some(2.2 * r), sc)?;
                    }
                }
            }
            if did_any == 0 {
                break;
            }
        }
        if !st.over_work() && air_spiral_fits && st.rem_mat.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h {
            let pinch_erode = (0.025 * r).clamp(0.05, 0.15);
            let pinch_expand = (0.04 * r).clamp(0.08, 0.22);
            let eroded = st.rem_mat.offset(-pinch_erode)?;
            let split_src = if eroded.is_empty() { &st.rem_mat } else { &eroded };
            let mut rem_pieces: Vec<Region> = components(split_src)?
                .into_iter()
                .filter(|p| p.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h)
                .collect();
            if rem_pieces.len() >= 2 {
                rem_pieces.sort_by(|a, b| b.area().total_cmp(&a.area()));
                for piece in &rem_pieces {
                    let expanded = piece.offset(pinch_expand)?.intersect(&st.rem_mat)?;
                    let use_piece = if expanded.is_empty() { piece } else { &expanded };
                    st.clear_component_conformal_zigzag(&part, use_piece, center, 0.72, 0.0)?;
                }
            }
        }
    }

    let has_unsafe_thin = |st: &State<'_>| {
        st.thr > st.ras.h && st.wall_map.describe_raster(&st.ras).1.iter().any(|p| p.thin && !p.backed)
    };

    if !st.over_work() && (rest_frac(&st.ras) > 0.015 || has_unsafe_thin(&st)) {
        st.run_conformal_offsets(&part, center, 0.0, 1.0, true, false)?;
        if !st.over_work() && (rest_frac(&st.ras) > 0.015 || has_unsafe_thin(&st)) {
            st.run_conformal_offsets(&part, center, 0.0, 0.65, false, false)?;
        }
    }
    if !st.over_work() && (rest_frac(&st.ras) > 0.015 || has_unsafe_thin(&st)) {
        let mut fb_rung = 0usize;
        let fb_cap = if part_verts > 80 { 10 } else { 24 };
        for _ in 0..fb_cap {
            crate::cancel::check_inner()?;
            if st.over_work() || (rest_frac(&st.ras) <= 0.012 && !has_unsafe_thin(&st)) {
                break;
            }
            if !st.step_fallback_front(center, &mut fb_rung)? {
                break;
            }
        }
    }
    for cap in std::mem::take(&mut st.reserved_caps) {
        let inside_pts: Vec<Point2> = densify(&cap.wrap_arc, seg, false).into_iter().filter(|&p| center.contains(p)).collect();
        if inside_pts.len() >= 2 {
            let _ = st.commit_piece(inside_pts, (0.7, 0.7), true, true)?;
        }
    }
    if !st.over_work() && (rest_frac(&st.ras) > 0.015 || has_unsafe_thin(&st)) {
        st.run_wall_laps(center)?;
    }

    if st.passes.is_empty() {
        return Ok(ThinOutcome::Declined("produced no valid passes".into()));
    }
    if st.over_work() && rest_frac(&st.ras) > HSM_REST_MAX {
        return Ok(ThinOutcome::Declined(format!(
            "exceeded planning work budget with {:.1}% stock remaining",
            rest_frac(&st.ras) * 100.0
        )));
    }
    if st.thr > st.ras.h {
        let (_, pcs) = st.wall_map.describe_raster(&st.ras);
        let bad: Vec<_> = pcs.iter().filter(|p| p.thin && !p.backed).collect();
        if let Some(worst_bad) = bad.iter().max_by(|a, b| a.area_mm2.total_cmp(&b.area_mm2)) {
            return Ok(ThinOutcome::Declined(format!(
                "unresolved unbacked thin remnant left standing ({} piece(s), area {:.2} mm^2, t={:.2} mm at ({:.1}, {:.1}))",
                bad.len(),
                worst_bad.area_mm2,
                worst_bad.thickness_mm,
                worst_bad.centroid.x,
                worst_bad.centroid.y
            )));
        }
    }

    let (mut joined_passes, joins, joined_scales, join_worst) =
        join_thin_passes(&ras0, &st.passes, &st.pass_scales, center, (r, rim, read.2, bite, bound), s.load, s.climb);
    note_worst(&mut st.worst, join_worst);

    for (k, pass) in joined_passes.iter_mut().enumerate() {
        if joins.get(k).is_some_and(Option::is_some)
            && let Some(&p0) = pass.first()
        {
            let p0_lat = Point2::new(lattice(p0.x), lattice(p0.y));
            if center.contains(p0_lat) {
                for v in pass.iter_mut() {
                    if dist(*v, p0) <= 1e-12 {
                        *v = p0_lat;
                    }
                }
            }
        }
    }

    let rest = st.ras.standing() as f64 * st.ras.h * st.ras.h;
    let total_area = ras0.standing().max(1) as f64 * ras0.h * ras0.h;
    if rest / total_area > HSM_REST_MAX || st.worst.0 > bound + 1e-6 {
        return Ok(ThinOutcome::Declined(format!(
            "rest {:.2}% (max {:.1}%), worst {:.1} deg (bound {:.1} deg)",
            100.0 * rest / total_area,
            100.0 * HSM_REST_MAX,
            st.worst.0,
            bound
        )));
    }

    let mut plan = AdaptivePlan {
        passes: joined_passes,
        joins,
        feed_scales: joined_scales,
        notes: Vec::new(),
        rest,
        travel: lift::Travel::default(),
        refused: None,
    };
    plan.travel = lift::travel(&ras0, &plan.passes, &plan.joins, (r, rim, read.2, bite));
    let worst_load = load_at_rim(st.worst.0, d, rim);
    plan.notes.push(format!(
        "{THIN_PLAN_NOTE_PREFIX} ({} thin feature(s), {} balanced round(s), {} half-moon cap(s), worst {:.1}% of D)",
        st.thin_feats.len(),
        st.balanced_rounds,
        st.half_moons,
        worst_load * 100.0
    ));
    if let Some(band) = recommended_band_mm {
        plan.notes.push(format!("adaptive: thin-wall cantilever stiffness recommends Z band height <= {band:.2} mm"));
    }

    Ok(ThinOutcome::Planned(Box::new(ThinPlan {
        plan,
        worst: (worst_load, st.worst.1),
        thin_features: st.thin_feats.len(),
        half_moons: st.half_moons,
        balanced_rounds: st.balanced_rounds,
        recommended_band_mm,
    })))
}
