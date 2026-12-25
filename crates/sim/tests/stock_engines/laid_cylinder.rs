//! Provenance: analytic circle sections and our own cylinder fixtures (#2758).
//! Gate map (M4.4): covers camcraft_sim::stock_sim::laid_cylinder, camcraft_sim::stock_sim::kernel, camcraft_sim::stock_sim::carry, camcraft_sim::stock_sim::tiles, camcraft_sim::stock_sim::carry_history.

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, SimOp, measure};

fn footprint() -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-200.0, -200.0), Point2::new(200.0, -200.0),
        Point2::new(200.0, 200.0), Point2::new(-200.0, 200.0),
    ]).expect("rectangle loop")]).expect("rectangle region")
}

#[test]
fn laid_cylinder_refuses_invalid_dimensions_by_name() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for (diameter, height) in [(bad, 20.3), (10.3, bad)] {
            for along_x in [false, true] {
                let error = Dexel::laid_cylinder(diameter, height, along_x, 0.7)
                    .expect_err("invalid cylinder dimensions");
                assert!(error.to_string().contains(
                    "laid cylinder stock needs finite positive diameter, height"
                ), "{error}");
            }
        }
    }
}

#[test]
fn laid_cylinder_padding_and_translation_keep_exact_material_sections() {
    let (diameter, length) = (10.3_f64, 20.3_f64);
    let radius = diameter * 0.5;
    let origin = Point3::new(13.0, -7.0, 11.0);
    for along_x in [false, true] {
        // The second cell size pads the grid beyond both the end and rim.
        for cell in [0.7, 0.9] {
            let mut dex = Dexel::laid_cylinder(diameter, length, along_x, cell)
                .expect("horizontal cylinder");
            let original = dex.clone();
            dex.translate_origin(origin.x, origin.y, origin.z);
            let body = Body::on_floor(dex.clone(), -1000.0);
            let mut volume = 0.0;
            let mut clipped = 0.0;
            let mut air = 0;
            let mut material = 0;
            // The bar's own bounding rectangle. #8289 clips every cell of
            // a body with history to the stock's blank, and the laid bar
            // now keeps its history (#8363): `Body::volume` counts a cell
            // only where it overlaps this rectangle. The grid measuring
            // (`measure`) knows no clip: it sees the full cells.
            let (bx0, bx1, by0, by1) = if along_x {
                (origin.x, origin.x + length, origin.y - radius, origin.y + radius)
            } else {
                (origin.x - radius, origin.x + radius, origin.y, origin.y + length)
            };
            for iy in 0..dex.ny {
                for ix in 0..dex.nx {
                    let k = ix + iy * dex.nx;
                    let q = dex.center(ix, iy);
                    let (long, cross) = if along_x {
                        (q.x - origin.x, q.y - origin.y)
                    } else {
                        (q.y - origin.y, q.x - origin.x)
                    };
                    let top = dex.top_at(k);
                    if (0.0..=length).contains(&long) && cross.abs() < radius {
                        let half = (radius * radius - cross * cross).sqrt();
                        assert!((top - origin.z - half).abs() < 1e-9, "top at {q:?}");
                        assert!((body.floor_at(k) - origin.z + half).abs() < 1e-9, "floor at {q:?}");
                        assert!((top - original.top_at(k) - origin.z).abs() < 1e-9);
                        volume += 2.0 * half * cell * cell;
                        let h = cell * 0.5;
                        let wx = (q.x + h).min(bx1) - (q.x - h).max(bx0);
                        let wy = (q.y + h).min(by1) - (q.y - h).max(by0);
                        clipped += 2.0 * half * wx * wy;
                        material += 1;
                    } else {
                        assert_eq!(top, f64::NEG_INFINITY, "padding at {q:?} is air");
                        assert_eq!(body.floor_at(k), f64::INFINITY);
                        air += 1;
                    }
                }
            }
            assert!(material > 0);
            if cell == 0.9 { assert!(air > 0, "the fixture exercises padded air columns"); }
            assert!((body.volume() - clipped).abs() < 1e-7);
            assert!((Body::on_floor(original.clone(), -1000.0).volume() - clipped).abs() < 1e-7);
            let part = vec![f64::NEG_INFINITY; dex.cells()];
            let region = footprint();
            assert!(measure(&dex, &part, &region, 0.01).removed_volume.abs() < 1e-9);
            let below = Point3::new(origin.x, origin.y, origin.z - 100.0);
            dex.cut_chord(below, below, 200.0);
            let removed = measure(&dex, &part, &region, 0.01).removed_volume;
            assert!((removed - volume).abs() < 1e-7, "removed {removed}, material {volume}");
            assert_eq!(Body::on_floor(dex.clone(), -1000.0).volume(), 0.0);
            // Keep the tool depth for gouge diagnostics after a through-cut.
            assert!(dex.tops().filter(|z| z.is_finite()).all(|z| z < origin.z - radius));
            assert!((Body::on_floor(original, -1000.0).volume() - clipped).abs() < 1e-7,
                "cutting the translated clone does not change the original stock");
        }
    }
}

/// #8363: the laid bar keeps its analytic section as continuous history,
/// so a later setup reads the exact round side and the exact chord,
/// not one grid cell.
#[test]
fn a_laid_bar_keeps_its_exact_section_as_continuous_history() {
    let (radius, length) = (5.0_f64, 20.0_f64);
    let mut dex = Dexel::laid_cylinder(2.0 * radius, length, true, 0.7).expect("bar");
    dex.translate_origin(3.0, -2.0, 1.0);
    let body = Body::on_floor(dex, -100.0);
    assert!(body.has_continuous_history());
    // On the axis: the whole diameter, exact. The axis stands at y -2, z 1.
    let spans = body.continuous_spans_at(10.0, -2.0).expect("exact read");
    assert!(spans.len() == 1 && (spans[0].0 + 4.0).abs() < 1e-9 && (spans[0].1 - 6.0).abs() < 1e-9, "{spans:?}");
    // Off the axis: the exact chord, half = sqrt(r*r - offset*offset).
    let half = (radius * radius - 3.0 * 3.0).sqrt();
    let spans = body.continuous_spans_at(10.0, 1.0).expect("exact read");
    assert!(spans.len() == 1 && (spans[0].0 - (1.0 - half)).abs() < 1e-9 && (spans[0].1 - (1.0 + half)).abs() < 1e-9, "{spans:?}");
    // The padded air columns and the space past the ends: empty.
    for (x, y) in [(10.0, 3.1), (24.0, -2.0), (2.0, -2.0)] {
        let spans = body.continuous_spans_at(x, y).expect("exact read");
        assert!(spans.is_empty(), "air at ({x}, {y}): {spans:?}");
    }
}

/// #8363: the flat milled on the lying bar is exact for the later setup,
/// as the round side stays exact.
#[test]
fn the_flat_milled_on_a_laid_bar_is_exact_and_the_round_stays() {
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::laid_cylinder(10.0, 20.0, true, 0.5).expect("bar"), 0.0));
    let line = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(800.0));
    // A 4 mm flat end mill faces the top to z 3; five passes cover the bar.
    let moves: Vec<Move> = [-4.0, -2.0, 0.0, 2.0, 4.0]
        .iter()
        .map(|&y| line(Point3::new(-1.0, y, 3.0), Point3::new(21.0, y, 3.0)))
        .collect();
    stock.simulate(&[SimOp { moves: &moves, radius: 2.0, ball: false, cone: None, corner: None }]).expect("face");
    let body = stock.into_body().expect("body");
    assert!(body.has_continuous_history());
    // Over the flat: the exact chord below, the exact plane above.
    let spans = body.continuous_spans_at(10.0, 0.0).expect("exact read");
    assert!(spans.len() == 1 && (spans[0].0 + 5.0).abs() < 1e-9 && (spans[0].1 - 3.0).abs() < 1e-9, "{spans:?}");
    // At y 3 the chord top is 4, above the plane: the flat cuts it to 3.
    let spans = body.continuous_spans_at(10.0, 3.0).expect("exact read");
    assert!(spans.len() == 1 && (spans[0].0 + 4.0).abs() < 1e-9 && (spans[0].1 - 3.0).abs() < 1e-9, "{spans:?}");
    // At y 4.5 the chord top is under the plane: the round side stays exact.
    let half = (25.0_f64 - 4.5 * 4.5).sqrt();
    let spans = body.continuous_spans_at(10.0, 4.5).expect("exact read");
    assert!(spans.len() == 1 && (spans[0].0 + half).abs() < 1e-9 && (spans[0].1 - half).abs() < 1e-9, "{spans:?}");
    // Past the end of the bar: empty.
    assert!(body.continuous_spans_at(24.0, 0.0).expect("exact read").is_empty());
}

/// #8363: a flip (180 degrees about X, a lattice turn) carries the laid
/// bar's exact section into the next setup, as the issue's Setup 2 does.
#[test]
fn a_flip_carries_the_laid_bar_with_its_exact_section() {
    let body = Body::on_floor(Dexel::laid_cylinder(10.0, 20.0, true, 0.5).expect("bar"), 0.0);
    let flip = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], [0.0; 3]).expect("flip");
    let turned = CarriedStock::Column(body).carry_through(&flip).expect("flip carry").into_body().expect("body");
    assert!(turned.has_continuous_history());
    // The bar stands symmetric about its axis: the chord at y is exact.
    let half = (25.0_f64 - 3.0 * 3.0).sqrt();
    for y in [3.0, -3.0] {
        let spans = turned.continuous_spans_at(10.0, y).expect("exact read");
        assert!(spans.len() == 1 && (spans[0].0 + half).abs() < 1e-9 && (spans[0].1 - half).abs() < 1e-9, "at y {y}: {spans:?}");
    }
    // Past the end of the bar: empty.
    assert!(turned.continuous_spans_at(24.0, 0.0).expect("exact read").is_empty());
}

/// #8559: because a laid bar keeps its history (#8363), the #8289 blank clip
/// applies to `Body::volume`, keeping the computed volume near the exact
/// cylinder volume and strictly below the unclipped cell volume.
#[test]
fn a_laid_bar_volume_clips_to_the_blank_near_exact_cylinder_volume() {
    let (diameter, length) = (10.3_f64, 20.3_f64);
    let radius = diameter * 0.5;
    let exact = std::f64::consts::PI * radius * radius * length;
    for along_x in [false, true] {
        // Cell sizes where `(length / cell).fract() > 0.5` leave material cells
        // straddling the bar's bounding rectangle, so the #8289 clip trims
        // their area strictly.
        for (cell, max_rel_err) in [(0.9_f64, 0.02), (0.5, 0.01), (0.3, 0.005)] {
            let dex = Dexel::laid_cylinder(diameter, length, along_x, cell).expect("bar");
            let body = Body::on_floor(dex.clone(), -1000.0);
            let (bx0, bx1, by0, by1) = if along_x {
                (0.0, length, -radius, radius)
            } else {
                (-radius, radius, 0.0, length)
            };
            let mut unclipped = 0.0;
            let mut clipped = 0.0;
            for iy in 0..dex.ny {
                for ix in 0..dex.nx {
                    let k = ix + iy * dex.nx;
                    if body.empty_at(k) {
                        continue;
                    }
                    let q = dex.center(ix, iy);
                    let height = dex.top_at(k) - body.floor_at(k);
                    let h = cell * 0.5;
                    let wx = (q.x + h).min(bx1) - (q.x - h).max(bx0);
                    let wy = (q.y + h).min(by1) - (q.y - h).max(by0);
                    unclipped += height * cell * cell;
                    clipped += height * wx * wy;
                }
            }
            let vol = body.volume();
            assert!((vol - clipped).abs() < 1e-7, "vol {vol} vs clipped {clipped}");
            assert!(vol < unclipped, "clipped {vol} must stay below unclipped {unclipped}");
            assert!(
                (vol - exact).abs() < (unclipped - exact).abs(),
                "clipped {vol} must be closer to exact {exact} than unclipped {unclipped}"
            );
            assert!(
                (vol - exact).abs() <= exact * max_rel_err,
                "cell {cell}: clipped {vol} vs exact {exact} (rel err {:.4})",
                (vol - exact).abs() / exact
            );
        }
    }
}

