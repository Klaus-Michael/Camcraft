//! Issue #5624, the part that #5650 left: a rest band under two cells
//! of the stock lattice is dropped by `mask_center` as the lattice's
//! own sampling of a wall. At a coarse load step the cell is large (half
//! the tiling step), so a band the tool reaches - the 2.5 wide stair on
//! a 45 degree wall, 1.25 cells of the 2.0 lattice - got no ring, and
//! nothing said so.
//!
//! Provenance: our own design (the #1749 residue law of the mask, read
//! against the level's own geometry); no vendor material consulted.
//!
//! Gate map (#5624): covers camcraft_motion::machining3d (ladder, rest, thin_rest).

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{
    Entry3D, MACHINED_AHEAD, Pocket3DParams, THIN_REST, masked_empty, pocket3d, pocket3d_prev, pocket3d_with_rest,
};
use camcraft_motion::stock_sim::{Columns, Dexel};

/// The coarse stepdown; the rest leg runs at half of it.
const STEP: f64 = 5.0;

/// The default load: a fine lattice, on which the stair is plain stock.
const FINE: f64 = camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A round pocket (no corner a disc cannot reach), 64 sides.
fn disc(cx: f64, cy: f64, r: f64) -> Region {
    let pts = (0..64).map(|k| {
        let a = std::f64::consts::TAU * k as f64 / 64.0;
        Point2::new(cx + r * a.cos(), cy + r * a.sin())
    });
    Region::new(vec![Loop::new(pts.collect()).unwrap()]).unwrap()
}

/// A made-up prism along Y whose cross-section in XZ is (-10, -20),
/// (20, -20), (20, -5), (5, -5): a flat top at Z-5 and a 45 degree wall
/// that falls to the floor at X-10.
fn slope_facets() -> Vec<Triangle> {
    let xs = [(-10.0, -20.0), (20.0, -20.0), (20.0, -5.0), (5.0, -5.0)];
    let v = |i: usize, y: f64| p(xs[i].0, y, xs[i].1);
    let mid = p(8.75, 0.0, -12.5);
    let mut t = Vec::new();
    let mut add = |a: Point3, b: Point3, c: Point3| {
        let n = (b - a).cross(c - a);
        let out = (a - mid).dot(n) > 0.0;
        t.push(if out { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    };
    for &y in &[-20.0, 20.0] {
        add(v(0, y), v(1, y), v(2, y));
        add(v(0, y), v(2, y), v(3, y));
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        add(v(i, -20.0), v(j, -20.0), v(j, 20.0));
        add(v(i, -20.0), v(j, 20.0), v(i, 20.0));
    }
    t
}

/// D8, offset rings. Offset rings step by the load (#1512), so `load`
/// (ae/D) sets the lattice of the rest leg: the cell is half of `load * D`.
fn params(load: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 8.0,
        stepover: 1.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -20.0,
        stepdown: STEP,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: load,
    }
}

/// Do the rest moves, each as (from Z, to Z, to X), ride the stair at
/// the rest plane `z`?
fn rides(rest: &[(f64, f64, f64)], z: f64) -> bool {
    rest.iter().any(|&(fz, tz, tx)| (tz - z).abs() < 1e-6 && (fz - z).abs() < 1e-6 && tx > z + 10.0 - 4.0 - 2.6)
}

/// The moves of `t` after its first `skip`, as `rides` reads them.
fn tail(t: &camcraft_motion::cl::Toolpath, skip: usize) -> Vec<(f64, f64, f64)> {
    t.moves[skip..].iter().map(|m| (m.from.z, m.to.z, m.to.x)).collect()
}

#[test]
fn a_rest_band_under_two_cells_is_named_not_dropped_in_silence() {
    let f = slope_facets();
    let region = disc(-5.0, 0.0, 22.0);
    // A load of 0.5 D: the step is 4.0, the lattice cell 2.0, and the 2.5
    // stair is 1.25 cells.
    let pp = params(0.5);
    let coarse = pocket3d(&f, &region, &pp).unwrap();
    let (t, rep) = pocket3d_with_rest(&f, &region, &pp).unwrap();
    let rest = tail(&t, coarse.moves.len());
    eprintln!("#5624 reading: rest moves {}, notes {:?}, report {rep:?}", rest.len(), t.notes);
    // The tool reaches the stair: the same job at the default load (cell
    // 0.59, the stair is over 4 cells) rides it at every rest plane.
    let fine = params(FINE);
    let fine_coarse = pocket3d(&f, &region, &fine).unwrap();
    let (ft, _) = pocket3d_with_rest(&f, &region, &fine).unwrap();
    for z in [-7.5, -12.5, -17.5] {
        assert!(rides(&tail(&ft, fine_coarse.moves.len()), z), "the fine run rides the stair at Z{z}");
    }
    // The coarse run does not ride it (the lattice cannot tell the band
    // from a wall's sampling), so the path must say so: before the fix
    // there was no such note, and the stairs stood 5 high in silence.
    let unridden: Vec<f64> = [-7.5, -12.5, -17.5].into_iter().filter(|&z| !rides(&rest, z)).collect();
    assert!(!unridden.is_empty(), "the fixture no longer drops the band: pick a coarser lattice");
    let note = t.notes.iter().find(|n| n.starts_with(THIN_REST));
    let note = note.unwrap_or_else(|| panic!("no note names the dropped band; notes: {:?}", t.notes));
    for z in &unridden {
        assert!(note.contains(&format!("Z{z}")), "the note names the level Z{z}: {note}");
    }
    assert!(note.contains("4 mm"), "the note gives the width the lattice cannot tell (two 2 mm cells): {note}");
    // The note is not a clean result: the report still shows the stock.
    assert!(rep.max_rest_height > 2.0, "{rep:?}");
    assert_eq!(rep.gouge_cells, 0, "{rep:?}");
}

#[test]
fn a_rest_leg_that_rides_every_band_says_nothing_of_thin_stock() {
    let f = slope_facets();
    let region = disc(-5.0, 0.0, 22.0);
    let (t, _) = pocket3d_with_rest(&f, &region, &params(FINE)).unwrap();
    assert!(!t.notes.iter().any(|n| n.starts_with(THIN_REST)), "{:?}", t.notes);
}

/// A made-up round pin: a 48-sided prism of radius 4 about the origin,
/// from the floor at Z-20 to Z0. Its wall crosses the lattice at each angle.
fn pin_facets() -> Vec<Triangle> {
    let n = 48;
    let at = |k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        p(4.0 * a.cos(), 4.0 * a.sin(), z)
    };
    let mid = p(0.0, 0.0, -10.0);
    let mut t = Vec::new();
    let mut add = |a: Point3, b: Point3, c: Point3| {
        let out = (a - mid).dot((b - a).cross(c - a)) > 0.0;
        t.push(if out { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    };
    for k in 0..n {
        add(at(k, -20.0), at(k + 1, -20.0), at(k + 1, 0.0));
        add(at(k, -20.0), at(k + 1, 0.0), at(k, 0.0));
        add(p(0.0, 0.0, 0.0), at(k, 0.0), at(k + 1, 0.0));
        add(p(0.0, 0.0, -20.0), at(k, -20.0), at(k + 1, -20.0));
    }
    t
}

#[test]
fn a_clean_upright_wall_gives_no_thin_stock_note() {
    // A pin with an upright round wall: the rest leg finds only the
    // lattice's reading of the wall, at the fine and at the coarse cell.
    // That is the #1749 residue, and the note must stay silent for it.
    let f = pin_facets();
    let region = disc(0.0, 0.0, 20.0);
    for load in [FINE, 0.3, 0.5] {
        let (t, rep) = pocket3d_with_rest(&f, &region, &params(load)).unwrap();
        assert!(!t.notes.iter().any(|n| n.starts_with(THIN_REST)), "load {load}: {:?}", t.notes);
        assert_eq!(rep.gouge_cells, 0, "{rep:?}");
    }
}

/// The program mask of a made-up job ahead: all machined to the floor
/// (Z-20) on a 1.0 lattice, but for a wall `cols` cells wide that stands
/// to Z0 in the open floor, from X-20 on, over Y-10..10.
fn sliver_mask(cols: usize) -> Dexel {
    let mut mask = Dexel::block(-30.0, -25.0, 20.0, 25.0, 0.0, 1.0).unwrap();
    for iy in 0..mask.ny {
        for ix in 0..mask.nx {
            let x = mask.x0 + (ix as f64 + 0.5) * mask.cell;
            let y = mask.y0 + (iy as f64 + 0.5) * mask.cell;
            let stands = x > -20.0 && x < -20.0 + cols as f64 && y.abs() < 10.0;
            if !stands {
                mask.set(iy * mask.nx + ix, -20.0);
            }
        }
    }
    mask
}

#[test]
fn a_masked_pocket_names_the_sliver_and_never_calls_it_machined() {
    let f = slope_facets();
    let region = disc(-5.0, 0.0, 22.0);
    let pp = params(FINE);
    // One cell wide (1.0 mm), 20 long, 20 tall, with open floor on both
    // sides: the D8 reaches it. The residue law drops it at each level,
    // so nothing is planned. Before the fix the refusal read
    // `MACHINED_AHEAD` - "already machined" - with the wall standing.
    let mask = sliver_mask(1);
    let e = pocket3d_prev(&f, &region, &pp, Some(&Columns::of_grid(&mask))).unwrap_err();
    let GenError::Empty(why) = masked_empty(e, true) else { panic!("the refusal is an Empty") };
    eprintln!("#5624 mask reading: {why}");
    assert_ne!(why, MACHINED_AHEAD, "a standing wall is not machined");
    assert!(why.contains(THIN_REST), "{why}");
    assert!(why.contains("under 2 mm wide"), "two 1.0 cells: {why}");
    assert!(why.contains("X-19.5"), "the place of the wall: {why}");
    // Three cells wide is stock by the residue law: it is cut, with no note.
    let mask = sliver_mask(3);
    let t = pocket3d_prev(&f, &region, &pp, Some(&Columns::of_grid(&mask))).unwrap();
    assert!(!t.notes.iter().any(|n| n.starts_with(THIN_REST)), "{:?}", t.notes);
    assert!(t.moves.iter().any(|m| m.to.z < -1.0 && m.to.x < -12.0), "the wide wall gets its passes");
    // A fully machined mask keeps its own sentence.
    let mask = Dexel::block(-30.0, -25.0, 20.0, 25.0, -20.0, 1.0).unwrap();
    let e = pocket3d_prev(&f, &region, &pp, Some(&Columns::of_grid(&mask))).unwrap_err();
    assert!(matches!(masked_empty(e, true), GenError::Empty(why) if why == MACHINED_AHEAD));
}

/// #8610: 30 mm cube (-15..15, Z 0..30) with R3.125 edges and open quadrant
/// (X>0, Y>0) 15 mm deep, height-field mesh (0.508 mm grid, 0.25 mm steps).
fn cube_with_open_quadrant() -> Vec<Triangle> {
    let step = 0.508_f64;
    let r = 3.125_f64;
    let nx = (30.0 / step).ceil() as usize;
    let h_at = |x: f64, y: f64| -> f64 {
        let mut h = if x > 0.0 && y > 0.0 { 15.0 } else { 30.0 };
        // Simple R3.125 rounding along the outer edges of the block.
        let dx = (x.abs() - (15.0 - r)).max(0.0);
        let dy = (y.abs() - (15.0 - r)).max(0.0);
        let d = dx.max(dy);
        if d > 0.0 && d <= r {
            let dz = r - (r * r - d * d).sqrt();
            h = (h - dz).max(15.0);
        }
        (h / 0.25).round() * 0.25
    };
    let mut tris = Vec::new();
    let xs = |i: usize| (-15.0 + i as f64 * step).min(15.0);
    let ys = |j: usize| (-15.0 + j as f64 * step).min(15.0);
    for j in 0..nx {
        for i in 0..nx {
            let (x0, x1) = (xs(i), xs(i + 1));
            let (y0, y1) = (ys(j), ys(j + 1));
            let p00 = p(x0, y0, h_at(x0, y0));
            let p10 = p(x1, y0, h_at(x1, y0));
            let p11 = p(x1, y1, h_at(x1, y1));
            let p01 = p(x0, y1, h_at(x0, y1));
            tris.push(Triangle::new(p00, p10, p11));
            tris.push(Triangle::new(p00, p11, p01));
        }
    }
    // Close bottom and sides so material_above slices cleanly.
    let q = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let (b00, b10, b11, b01) = (p(-15.0, -15.0, 0.0), p(15.0, -15.0, 0.0), p(15.0, 15.0, 0.0), p(-15.0, 15.0, 0.0));
    tris.extend(q(b00, b01, b11, b10));
    for i in 0..nx {
        let (x0, x1) = (xs(i), xs(i + 1));
        tris.extend(q(p(x0, -15.0, 0.0), p(x1, -15.0, 0.0), p(x1, -15.0, h_at(x1, -15.0)), p(x0, -15.0, h_at(x0, -15.0))));
        tris.extend(q(p(x1, 15.0, 0.0), p(x0, 15.0, 0.0), p(x0, 15.0, h_at(x0, 15.0)), p(x1, 15.0, h_at(x1, 15.0))));
    }
    for j in 0..nx {
        let (y0, y1) = (ys(j), ys(j + 1));
        tris.extend(q(p(-15.0, y1, 0.0), p(-15.0, y0, 0.0), p(-15.0, y0, h_at(-15.0, y0)), p(-15.0, y1, h_at(-15.0, y1))));
        tris.extend(q(p(15.0, y0, 0.0), p(15.0, y1, 0.0), p(15.0, y1, h_at(15.0, y1)), p(15.0, y0, h_at(15.0, y0))));
    }
    tris
}

#[test]
fn adaptive_rough_then_rest_pocket_does_not_rapid_or_plunge_deep_into_corner() {
    use camcraft_motion::cl::MoveKind;
    use camcraft_motion::machining3d::pocket3d_with_rest_prev;
    use camcraft_motion::stock_sim::{Backend, Stock};
    use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, acquit_plunge_by_prior, verify};

    let facets = cube_with_open_quadrant();
    let stock_box = Region::new(vec![Loop::new(vec![
        Point2::new(-18.0, -18.0),
        Point2::new(18.0, -18.0),
        Point2::new(18.0, 18.0),
        Point2::new(-18.0, 18.0),
    ]).unwrap()]).unwrap();

    let rough_p = Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 12.7,
        stepover: 3.81,
        stock_to_leave: 0.3,
        clearance_z: 45.0,
        top_z: 30.0,
        bottom_z: 12.0,
        stepdown: 4.5,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: 0.3,
    };
    let rough = pocket3d(&facets, &stock_box, &rough_p).expect("rough");
    let mut st = Stock::block(Backend::Column, -18.0, -18.0, 18.0, 18.0, 30.0, 0.5).unwrap();
    for m in &rough.moves {
        if m.kind != MoveKind::Rapid {
            st.subtract_flat(m, 6.35, 0.01).unwrap();
        }
    }
    let mask_cols = st.columns().unwrap();

    for (strat, load, step, entry) in [
        (PocketStrategy::OffsetRings, 0.2, 1.5, Entry3D::Helix),
        (PocketStrategy::OffsetRings, 0.2, 1.5, Entry3D::Arc),
        (PocketStrategy::OffsetRings, 0.2, 1.5, Entry3D::Ramp),
        (PocketStrategy::OffsetRings, 0.2, 1.5, Entry3D::Plunge),
        (PocketStrategy::Adaptive, 0.3, 1.0, Entry3D::Helix),
    ] {
        let rest_p = Pocket3DParams {
            pass_start: Default::default(),
            links: camcraft_motion::links::Links::ROUGH3D,
            tool_diameter: 6.35,
            stepover: 1.27,
            stock_to_leave: 0.15,
            clearance_z: 45.0,
            top_z: 30.0,
            bottom_z: 12.0,
            stepdown: step,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            strategy: strat,
            retract_z: None,
            entry,
            helix_radius: 1.0,
            optimal_load: load,
        };
        let (rest, _) = pocket3d_with_rest_prev(&facets, &stock_box, &rest_p, Some(&mask_cols)).expect("rest");
        let tool = ToolGeom {
            radius: 3.175,
            nose_radius: 0.0,
            flute_len: 30.0,
            shank_radius: 3.175,
            shank_len: 40.0,
            holder_radius: 20.0,
            holder_len: 60.0,
        };
        let mut combined_moves = rough.moves.clone();
        let rest_start = combined_moves.len();
        combined_moves.extend(rest.moves.iter().cloned());
        let combined = camcraft_motion::cl::Toolpath::new(combined_moves);
        let cx = VerifyContext {
            region: &stock_box,
            stock: Some(&stock_box),
            model: Some(&facets),
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: 30.0,
            clearance_z: 45.0,
            stock_to_leave: 0.15,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            plunge_stepdown: Some(step),
            ..Default::default()
        };
        // As the app does after `verify`: a plunge is read again on the grid
        // of the program ahead (#7281). The rough leaves cusps some 0.02 mm
        // wide between that grid's column centres; under the rim alone they
        // are below its resolution. The rapids get no such second reading.
        let mut warns = verify(&combined, &cx);
        acquit_plunge_by_prior(&combined, &mask_cols, tool.radius, cx.z_tol, &mut warns);
        let named = |hit: fn(&Warning) -> Option<usize>| -> Vec<_> {
            let bad = warns.iter().filter(|w| hit(w).is_some_and(|at| at >= rest_start));
            bad.map(|w| (w, hit(w).and_then(|at| combined.moves.get(at)))).collect()
        };
        let rapids = named(|w| if let Warning::RapidInStock { at } = w { Some(*at) } else { None });
        let plunges = named(|w| if let Warning::PlungeTooDeep { at, .. } = w { Some(*at) } else { None });
        let case = format!("strat={strat:?} step={step} entry={entry:?}");
        assert!(rapids.is_empty(), "{case}: rapid into standing rest stock: {rapids:?}");
        assert!(plunges.is_empty(), "{case}: a straight feed through more than one stepdown: {plunges:?}");
    }
}
