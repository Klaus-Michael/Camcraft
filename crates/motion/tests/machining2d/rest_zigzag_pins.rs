//! Pins of the old 2D Pocket planner's rest rings and Zigzag closing rings (#3753, slice 1).
//! Provenance: golden CL text from this project's own fixtures. The three
//! Zigzag files that are not rest passes are the bytes recorded on
//! side/path-kernel 47e1bd173. The six rest files were recorded again on
//! main after #2032 moved the rest entry (docs/decisions/3753-rest-zigzag-pins.md).
//! Gate map (#3753): covers camcraft_motion::machining2d (rest_rings, pocket_zigzag, pocket_avoid_level, rest2d, pocket).
//!
//! The kernel slices of #3753 move rest machining and the Zigzag closing
//! rings onto the shared ring set. The old route must keep its output to
//! the byte. Each case writes one golden in `tests/golden/`. Record them
//! again only with `WRITE_GOLDEN=1 cargo test -p camcraft-motion --test
//! machining2d rest_zigzag_pins::`, and give old -> new and its cause in
//! the PR body.

use camcraft_motion::cl::{Toolpath, text::to_text};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{
    CornerRelief, PocketParams, PocketStrategy, RestParams, RestSource, pocket, pocket_avoid,
    rest_pocket, rest_pocket_avoid_with_relief,
};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .expect("a square loop")
}

/// A 70 x 50 pocket with sharp corners: a 20 mm tool leaves rest in each corner.
fn plate() -> Region {
    Region::new(vec![square(-35.0, -25.0, 35.0, 25.0)]).expect("the plate")
}

/// The plate with a 16 x 10 island in its middle.
fn plate_with_island() -> Region {
    Region::new(vec![
        square(-35.0, -25.0, 35.0, 25.0),
        square(-8.0, -5.0, 8.0, 5.0),
    ])
    .expect("the plate and island")
}

fn params(strategy: PocketStrategy, climb: bool) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 2.5,
        feed: 600.0,
        plunge_feed: 150.0,
        climb,
        strategy,
        retract_z: Some(2.0),
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn previous() -> RestParams {
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter: 20.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.5,
    }
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| {
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
    };
    let mut t = Vec::with_capacity(12);
    for q in [
        (4, 5, 7, 6),
        (0, 2, 3, 1),
        (0, 1, 5, 4),
        (2, 6, 7, 3),
        (1, 3, 7, 5),
        (2, 0, 4, 6),
    ] {
        t.extend(quad(q.0, q.1, q.2, q.3));
    }
    t
}

/// One protected block in the box `min`..`max`, for a 6 mm stepped cutter.
fn guard(label: &str, min: [f64; 3], max: [f64; 3]) -> AvoidSpec {
    AvoidSpec {
        items: vec![AvoidItem {
            label: label.into(),
            tris: box_facets(min, max),
            edges: vec![],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 8.0,
            shank_radius: 4.5,
            shank_len: 10.0,
            holder_radius: 12.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

fn golden(name: &str, path: &Toolpath) {
    let text = to_text(path).expect("the generated path has a valid CL text form");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&file, text).expect("cannot write the golden CL file");
        return;
    }
    let want = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", file.display()));
    assert_eq!(
        want.replace("\r\n", "\n"),
        text,
        "golden {} is stale: the old planner's output moved",
        file.display()
    );
}

/// Rest rings of the old planner (`rest_rings::rest_passes` and its chain
/// code), through both of its callers: the plain rest pocket and the rest
/// pocket with a "Do not touch" zone (the level plan).
#[test]
fn rest_rings_unchanged_by_the_shared_planner() {
    for (name, strategy, climb) in [
        ("waterline_climb", PocketStrategy::Waterline, true),
        ("waterline_conventional", PocketStrategy::Waterline, false),
        ("auto_climb", PocketStrategy::Auto, true),
        ("offset_rings_climb", PocketStrategy::OffsetRings, true),
    ] {
        let path = rest_pocket(&plate(), &params(strategy, climb), &previous())
            .unwrap_or_else(|e| panic!("{name}: the rest pocket cuts the corner rest: {e}"));
        golden(&format!("rest_rings_{name}.cl"), &path);
    }
    let spec = guard("ne corner guard", [22.0, 12.0, -10.0], [31.0, 21.0, 2.0]);
    let path = rest_pocket_avoid_with_relief(
        &plate(),
        &params(PocketStrategy::Waterline, true),
        &previous(),
        &spec,
        &CornerRelief::default(),
    )
    .expect("the rest pocket cuts the three free corners");
    golden("rest_rings_avoid_waterline_climb.cl", &path);
}

/// Zigzag rows and their closing rings (`pocket_zigzag::rest_passes`),
/// through each caller: the plain pocket, the rest pocket and the pocket
/// with a "Do not touch" zone.
#[test]
fn zigzag_closing_ring_unchanged() {
    for (name, climb) in [("climb", true), ("conventional", false)] {
        let path = pocket(&plate_with_island(), &params(PocketStrategy::Zigzag, climb))
            .unwrap_or_else(|e| panic!("{name}: the Zigzag pocket cuts: {e}"));
        golden(&format!("zigzag_closing_island_{name}.cl"), &path);
    }
    let path = rest_pocket(&plate(), &params(PocketStrategy::Zigzag, true), &previous())
        .expect("the Zigzag rest pocket cuts the corner rest");
    golden("zigzag_closing_rest_climb.cl", &path);
    let spec = guard("pin", [-3.0, -3.0, -10.0], [3.0, 3.0, 2.0]);
    let path = pocket_avoid(&plate(), &params(PocketStrategy::Zigzag, true), &spec)
        .expect("the Zigzag pocket cuts around the pin");
    golden("zigzag_closing_avoid_climb.cl", &path);
}
