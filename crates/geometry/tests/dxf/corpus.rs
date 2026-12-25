//! #5149 corpus for the DXF reader. This module is part of the `dxf` directory
//! suite (`tests/dxf.rs`), so the fixtures are not a new top-level test binary.

use std::path::PathBuf;

use camcraft_geometry::drawing::{
    Entity2D as Primitive, ImportLimits as Limits, LayeredEntity as LayeredPrimitive, Unit, Units,
};
use camcraft_geometry::dxf;
use camcraft_geometry::sketch_chains::{self, ChainOptions};

fn drawings_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("testdata/drawings")
}

fn read_drawing(name: &str) -> Vec<u8> {
    std::fs::read(drawings_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

struct Expect {
    name: &'static str,
    units: Units,
    lines: usize,
    arcs: usize,
    circles: usize,
    bbox: (f64, f64, f64, f64),
    closed: usize,
    open: usize,
    layers: &'static [&'static str],
}

fn counts(primitives: &[LayeredPrimitive]) -> (usize, usize, usize) {
    let mut lines = 0;
    let mut arcs = 0;
    let mut circles = 0;
    for item in primitives {
        match item.primitive {
            Primitive::Line { .. } => lines += 1,
            Primitive::Arc { .. } => arcs += 1,
            Primitive::Circle { .. } => circles += 1,
        }
    }
    (lines, arcs, circles)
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

fn near(actual: (f64, f64, f64, f64), expected: (f64, f64, f64, f64)) -> bool {
    [actual.0, actual.1, actual.2, actual.3]
        .iter()
        .zip([expected.0, expected.1, expected.2, expected.3])
        .all(|(a, e)| (a - e).abs() < 1e-6)
}

fn pin(expect: Expect) {
    let bytes = read_drawing(expect.name);
    let doc = dxf::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", expect.name));
    let (lines, arcs, circles) = counts(&doc.primitives);
    let bounds = bbox(&doc.primitives);
    let chains = sketch_chains::chain(
        &doc.primitives,
        ChainOptions {
            join_tolerance: 0.01,
        },
    )
    .unwrap_or_else(|e| panic!("{} chain: {e}", expect.name));
    let layers: Vec<&str> = {
        let mut names: Vec<&str> = doc
            .primitives
            .iter()
            .map(|item| item.layer.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    };
    assert_eq!(doc.units, expect.units, "{}", expect.name);
    assert_eq!(
        (lines, arcs, circles),
        (expect.lines, expect.arcs, expect.circles),
        "{}",
        expect.name
    );
    assert!(
        near(bounds, expect.bbox),
        "{} bbox {bounds:?} != {:?}",
        expect.name,
        expect.bbox
    );
    assert_eq!(
        (
            chains.closed.len(),
            chains.open.len(),
            chains.rejected.len()
        ),
        (expect.closed, expect.open, 0),
        "{}",
        expect.name
    );
    assert_eq!(layers, expect.layers, "{}", expect.name);
}

#[test]
fn dxf_corpus_pins_units_counts_bounds_and_chains() {
    let mm = Units::Known(Unit::Millimeters);
    let files = [
        Expect {
            name: "acad_r12.dxf",
            units: Units::MissingOrUnitless,
            lines: 1,
            arcs: 1,
            circles: 1,
            bbox: (0.0, 0.0, 50.0, 19.0),
            closed: 1,
            open: 1,
            layers: &["0", "holes"],
        },
        Expect {
            name: "r2000_minimal.dxf",
            units: mm,
            lines: 4,
            arcs: 0,
            circles: 0,
            bbox: (0.0, 0.0, 60.0, 40.0),
            closed: 1,
            open: 0,
            layers: &["outline"],
        },
        Expect {
            name: "r2013_minimal.dxf",
            units: mm,
            lines: 4,
            arcs: 0,
            circles: 1,
            bbox: (0.0, 0.0, 80.0, 50.0),
            closed: 2,
            open: 0,
            layers: &["bores", "outer"],
        },
        Expect {
            name: "block_insert.dxf",
            units: mm,
            lines: 4,
            arcs: 0,
            circles: 0,
            bbox: (10.0, 15.0, 30.0, 25.0),
            closed: 1,
            open: 0,
            layers: &["parts"],
        },
        Expect {
            name: "group8_plate.dxf",
            units: mm,
            lines: 5,
            arcs: 1,
            circles: 1,
            bbox: (0.0, 0.0, 100.0, 60.0),
            closed: 2,
            open: 1,
            layers: &["frame", "holes", "slot"],
        },
    ];
    for expect in files {
        pin(expect);
    }
}

fn tight() -> Limits {
    // Below every fixture: the R12 file is under 256 bytes and has three entities,
    // so the review's example of 256 bytes and 3 entities does not refuse it.
    Limits {
        max_bytes: 32,
        max_entities: 1,
        ..Limits::default()
    }
}

/// A structural edit: drop a group pair, repeat one, or zero a number. Never the original bytes.
fn mutate(base: &[u8], step: usize) -> Vec<u8> {
    let text = String::from_utf8_lossy(base);
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    if lines.len() < 8 {
        return base.to_vec();
    }
    let span = lines.len() - 6;
    let at = 4 + (step % span);
    match step % 3 {
        0 => {
            lines.remove(at);
            if at < lines.len() {
                lines.remove(at);
            }
        }
        1 => {
            let first = lines[at].clone();
            let second = lines
                .get(at + 1)
                .cloned()
                .unwrap_or_else(|| "\n".to_string());
            lines.insert(at, second);
            lines.insert(at, first);
        }
        _ => {
            for line in &mut lines {
                let trimmed = line.trim();
                if trimmed.parse::<f64>().is_ok() && trimmed != "0" && trimmed != "0.0" {
                    *line = if line.ends_with('\n') {
                        "0\n".to_string()
                    } else {
                        "0".to_string()
                    };
                    break;
                }
            }
        }
    }
    lines.concat().into_bytes()
}

#[test]
fn dxf_corpus_mutations_are_real_and_tight_limits_refuse() {
    let names = [
        "acad_r12.dxf",
        "r2000_minimal.dxf",
        "r2013_minimal.dxf",
        "block_insert.dxf",
        "group8_plate.dxf",
    ];
    for name in names {
        let base = read_drawing(name);
        let refused = dxf::parse_with_limits(&base, tight()).expect_err(name);
        let text = refused.to_string();
        assert!(text.contains("exceeds limit"), "{name} refusal was {text}");
        for step in 0..16 {
            let mutated = mutate(&base, step);
            assert_ne!(
                mutated, base,
                "{name} step {step} was identical to the fixture"
            );
            if let Ok(doc) = dxf::parse_with_limits(&mutated, Limits::default()) {
                let _ = sketch_chains::chain(
                    &doc.primitives,
                    ChainOptions {
                        join_tolerance: 0.01,
                    },
                );
            }
        }
    }
}
