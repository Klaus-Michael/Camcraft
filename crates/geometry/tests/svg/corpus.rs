//! #5149 corpus for the SVG reader. This module is part of the `svg` directory
//! suite (`tests/svg.rs`).

use std::path::PathBuf;

use camcraft_geometry::drawing::{
    Entity2D as Primitive, ImportLimits as Limits, LayeredEntity as LayeredPrimitive, Unit, Units,
};
use camcraft_geometry::sketch_chains::{self, ChainOptions};
use camcraft_geometry::svg;

fn read_plate() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("testdata/drawings/inkscape_plate.svg");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

fn include(bounds: &mut Option<(f64, f64, f64, f64)>, x: f64, y: f64) {
    *bounds = Some(match *bounds {
        None => (x, y, x, y),
        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
    });
}

fn bbox(primitives: &[LayeredPrimitive]) -> (f64, f64, f64, f64) {
    let mut bounds = None;
    for item in primitives {
        match item.primitive {
            Primitive::Line { start, end } => {
                include(&mut bounds, start.x, start.y);
                include(&mut bounds, end.x, end.y);
            }
            Primitive::Circle { center, radius } => {
                include(&mut bounds, center.x - radius, center.y - radius);
                include(&mut bounds, center.x + radius, center.y + radius);
            }
            Primitive::Arc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                for step in 0..=64 {
                    let t = start_angle + sweep_angle * (step as f64) / 64.0;
                    include(
                        &mut bounds,
                        center.x + radius * t.cos(),
                        center.y + radius * t.sin(),
                    );
                }
            }
        }
    }
    bounds.unwrap_or((0.0, 0.0, 0.0, 0.0))
}

#[test]
fn svg_corpus_pins_units_counts_bounds_and_chains() {
    let bytes = read_plate();
    let doc = svg::parse(&bytes, None).expect("inkscape_plate.svg");
    let mut lines = 0;
    let mut arcs = 0;
    let mut circles = 0;
    for item in &doc.primitives {
        match item.primitive {
            Primitive::Line { .. } => lines += 1,
            Primitive::Arc { .. } => arcs += 1,
            Primitive::Circle { .. } => circles += 1,
        }
    }
    let bounds = bbox(&doc.primitives);
    let chains = sketch_chains::chain(
        &doc.primitives,
        ChainOptions {
            join_tolerance: 0.01,
        },
    )
    .expect("inkscape_plate.svg chain");
    let mut layers: Vec<&str> = doc
        .primitives
        .iter()
        .map(|item| item.layer.as_str())
        .collect();
    layers.sort_unstable();
    layers.dedup();
    assert_eq!(doc.units, Units::Known(Unit::Millimeters));
    assert_eq!((lines, arcs, circles), (86, 1, 1));
    assert!(
        (bounds.0 - 0.0).abs() < 1e-6
            && (bounds.1 - 0.0).abs() < 1e-6
            && (bounds.2 - 100.0).abs() < 1e-6
            && (bounds.3 - 80.0).abs() < 1e-6,
        "bbox {bounds:?}"
    );
    assert_eq!(
        (
            chains.closed.len(),
            chains.open.len(),
            chains.rejected.len()
        ),
        (2, 1, 0)
    );
    assert_eq!(layers, ["features", "outline"]);
}

fn mutate(base: &[u8], step: usize) -> Vec<u8> {
    let text = String::from_utf8_lossy(base);
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    if lines.len() < 4 {
        return base.to_vec();
    }
    let at = 1 + (step % (lines.len() - 2));
    match step % 3 {
        0 => {
            lines.remove(at);
        }
        1 => {
            let copy = lines[at].clone();
            lines.insert(at, copy);
        }
        _ => {
            for line in &mut lines {
                if let Some(start) = line.find(|c: char| c.is_ascii_digit()) {
                    let bytes = line.as_bytes();
                    let mut end = start;
                    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
                        end += 1;
                    }
                    if end > start {
                        line.replace_range(start..end, "0");
                        break;
                    }
                }
            }
        }
    }
    lines.concat().into_bytes()
}

#[test]
fn svg_corpus_mutations_are_real_and_tight_limits_refuse() {
    let base = read_plate();
    let tight = Limits {
        max_bytes: 32,
        max_entities: 1,
        ..Limits::default()
    };
    let refused = svg::parse_with_limits(&base, None, tight).expect_err("inkscape_plate.svg");
    let text = refused.to_string();
    assert!(
        text.contains("larger than the import budget") || text.contains("exceeds limit"),
        "refusal was {text}"
    );
    for step in 0..16 {
        let mutated = mutate(&base, step);
        assert_ne!(mutated, base, "step {step} was identical to the fixture");
        if let Ok(doc) = svg::parse_with_limits(&mutated, None, Limits::default()) {
            let _ = sketch_chains::chain(
                &doc.primitives,
                ChainOptions {
                    join_tolerance: 0.01,
                },
            );
        }
    }
}
