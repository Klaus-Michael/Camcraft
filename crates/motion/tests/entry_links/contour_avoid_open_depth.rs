//! #8499: an open-chain 2D Contour beside a "Do not touch" item that starts
//! below the first level. The first level cuts the full open chain. From a
//! lower level the item trims the chain, and the dive to the lead-in and the
//! leads at the item cut two or more stepdowns deep into stock the levels
//! above never opened.
//!
//! The pin measures the axial engagement of every move of that input, the
//! dive and leads included, on a 0.4 mm height grid read 0.05 mm inside the
//! tool radius. The stock stands at Top Z.
//!
//! Gate map (#8499): covers camcraft_motion::machining2d (contour_avoid_open).
//! Provenance: the input of issue #8499, our own test; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{
    ContourParams, Lead, SectionAt, Side, contour_along_chain_avoid, contour_along_sided_chain,
    contour_along_sided_chain_avoid, contour_open_run_sided_avoid,
};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const TOP: f64 = 36.5;
const BOTTOM: f64 = 24.0;
const STEP: f64 = 4.0;
const R: f64 = 3.0;
/// The issue's probe: cells this far inside the cutter radius.
const INSET: f64 = 0.05;
const CELL: f64 = 0.4;
/// Half of the 100 mm stock, centred around the cut.
const STOCK: f64 = 50.0;
const EPS: f64 = 1e-6;

/// Open chain at X33 Y-25..Y25, side Outside (material on +X, air on -X), climb -> ride at X30 from Y-25 to Y25.
fn ride() -> Vec<Point2> {
    vec![Point2::new(30.0, -25.0), Point2::new(30.0, 25.0)]
}

fn params(entry: Entry3D, lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: STEP,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::KeepDown,
            ..Links::PLANAR
        },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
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
    let quad = |a, b, c, d| {
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
    };
    [
        quad(4, 5, 7, 6),
        quad(0, 2, 3, 1),
        quad(0, 1, 5, 4),
        quad(2, 6, 7, 3),
        quad(1, 3, 7, 5),
        quad(2, 0, 4, 6),
    ]
    .concat()
}

/// Box X33..36, Y10..16, Z20..30, clearance 1 mm.
fn avoid_box() -> AvoidSpec {
    avoid(box_facets([33.0, 10.0, 20.0], [36.0, 16.0, 30.0]))
}

/// Triangle in plane X33, Y10..Y16 at Z20, apex at Y13 Z30.
fn avoid_triangle() -> AvoidSpec {
    let at = |y, z| Point3::new(33.0, y, z);
    avoid(vec![Triangle::new(at(10.0, 20.0), at(16.0, 20.0), at(13.0, 30.0))])
}

/// Wide-gap control: box far outside the cut and leads (X60..63, Y10..16, Z20..30).
fn avoid_far() -> AvoidSpec {
    avoid(box_facets([60.0, 10.0, 20.0], [63.0, 16.0, 30.0]))
}

fn avoid(tris: Vec<Triangle>) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec {
        items: vec![AvoidItem {
            label: "item".into(),
            tris,
            edges: vec![],
        }],
        cutter,
        clearance: 1.0,
    }
}

struct Grid {
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new() -> Self {
        let n = ((2.0 * STOCK) / CELL) as usize;
        Self {
            n,
            h: vec![TOP; n * n],
        }
    }

    fn at(i: usize) -> f64 {
        -STOCK + (i as f64 + 0.5) * CELL
    }

    fn under(&self, x: f64, y: f64) -> Vec<usize> {
        let reach = R - INSET;
        let span = |v: f64| {
            let lo = ((v - reach + STOCK) / CELL).floor().max(0.0) as usize;
            let hi = ((v + reach + STOCK) / CELL).ceil().max(0.0) as usize;
            lo..hi.min(self.n)
        };
        let mut cells = Vec::new();
        for j in span(y) {
            for i in span(x) {
                if (Self::at(i) - x).hypot(Self::at(j) - y) <= reach {
                    cells.push(j * self.n + i);
                }
            }
        }
        cells
    }
}

fn samples(m: &camcraft_motion::cl::Move) -> Vec<Point3> {
    let mut out = Vec::new();
    for (a, b) in m.segments3(0.01) {
        let n = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.5))
            .ceil()
            .max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            out.push(Point3::new(
                a.x + t * (b.x - a.x),
                a.y + t * (b.y - a.y),
                a.z + t * (b.z - a.z),
            ));
        }
    }
    out
}

fn deepest(t: &Toolpath) -> (f64, usize) {
    let mut grid = Grid::new();
    let mut worst = (0.0_f64, 0usize);
    for (k, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let cuts: Vec<(Vec<usize>, f64)> = samples(m)
            .iter()
            .map(|q| (grid.under(q.x, q.y), q.z))
            .collect();
        for (cells, z) in &cuts {
            for &c in cells {
                let depth = grid.h[c] - z;
                if depth > worst.0 {
                    worst = (depth, k);
                }
            }
        }
        for (cells, z) in &cuts {
            for &c in cells {
                grid.h[c] = grid.h[c].min(*z);
            }
        }
    }
    worst
}

fn assert_within_step(t: &Toolpath, what: &str) {
    let (depth, at) = deepest(t);
    let m = &t.moves[at];
    assert!(
        depth <= STEP + EPS,
        "{what}: move {at} ({:?}) from ({:.3}, {:.3}, {:.3}) to ({:.3}, {:.3}, {:.3}) cuts {depth:.3} mm, over the {STEP} mm stepdown",
        m.kind,
        m.from.x,
        m.from.y,
        m.from.z,
        m.to.x,
        m.to.y,
        m.to.z
    );
}

#[test]
fn open_chain_with_box_item_cuts_no_deeper_than_the_stepdown() {
    let p = params(Entry3D::Plunge, Lead::Perpendicular { length: 3.0 });
    let t = contour_along_sided_chain_avoid(&ride(), None, &p, &avoid_box())
        .expect("open chain with box item (#8499)");
    assert!(t.is_chained() && t.all_finite(), "motion stays chained and finite");
    assert_within_step(&t, "open chain with box item");
}

#[test]
fn open_chain_with_triangle_item_cuts_no_deeper_than_the_stepdown() {
    let p = params(Entry3D::Plunge, Lead::Perpendicular { length: 3.0 });
    let t = contour_along_sided_chain_avoid(&ride(), None, &p, &avoid_triangle())
        .expect("open chain with triangle item (#8499)");
    assert!(t.is_chained() && t.all_finite(), "motion stays chained and finite");
    assert_within_step(&t, "open chain with triangle item");
}

#[test]
fn open_chain_with_far_item_matches_unprotected_open_chain() {
    let p = params(Entry3D::Plunge, Lead::Perpendicular { length: 3.0 });
    let plain = contour_along_sided_chain(&ride(), None, &p).expect("plain open chain");
    let t = contour_along_sided_chain_avoid(&ride(), None, &p, &avoid_far())
        .expect("open chain with far item");
    assert_within_step(&t, "open chain with far item");
    assert_eq!(t.moves.len(), plain.moves.len(), "far item adds no extra pass");
}

#[test]
fn centerline_and_open_run_with_items_stay_within_stepdown() {
    for lead in [
        Lead::None,
        Lead::Perpendicular { length: 3.0 },
        Lead::Tangential { radius: 2.0 },
        Lead::Arc { radius: 3.0 },
    ] {
        let mut p = params(Entry3D::Plunge, lead);
        p.side = Side::Auto;
        for (name, item) in [("box", avoid_box()), ("triangle", avoid_triangle())] {
            let t = contour_along_chain_avoid(&ride(), &p, &item)
                .unwrap_or_else(|e| panic!("centerline {name} {lead:?}: {e}"));
            assert!(t.is_chained() && t.all_finite(), "centerline {name} {lead:?}");
            assert_within_step(&t, &format!("centerline {name} {lead:?}"));
        }
    }

    let stock_rect = Region::new(vec![
        Loop::new(vec![
            Point2::new(33.0, -40.0),
            Point2::new(60.0, -40.0),
            Point2::new(60.0, 40.0),
            Point2::new(33.0, 40.0),
        ])
        .unwrap(),
    ])
    .unwrap();
    let stock: &SectionAt = &|z| Ok((z <= TOP + EPS).then(|| stock_rect.clone()));
    let no_part: &SectionAt = &|_| Ok(None);
    let chain = vec![Point2::new(33.0, -25.0), Point2::new(33.0, 25.0)];
    let p = params(Entry3D::Plunge, Lead::Perpendicular { length: 3.0 });
    for (name, item) in [("box", avoid_box()), ("triangle", avoid_triangle())] {
        let t = contour_open_run_sided_avoid(&chain, &p, Side::Outside, stock, no_part, &item)
            .unwrap_or_else(|e| panic!("open run {name}: {e}"));
        assert!(t.is_chained() && t.all_finite(), "open run {name}");
        assert_within_step(&t, &format!("open run {name}"));
    }
}

#[test]
fn upright_open_chain_item_adds_no_extra_pass() {
    let tall = avoid(box_facets([33.0, 10.0, 20.0], [36.0, 16.0, 40.0]));
    let p = params(Entry3D::Plunge, Lead::Perpendicular { length: 3.0 });
    let t = contour_along_sided_chain_avoid(&ride(), None, &p, &tall).expect("upright item");
    assert_within_step(&t, "upright item");
    let mut at_z = std::collections::BTreeMap::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        *at_z.entry((m.to.z * 1000.0).round() as i64).or_insert(0.0) +=
            (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    }
    let lens: Vec<f64> = at_z.values().copied().collect();
    assert!(lens.len() >= 4, "{at_z:?}");
    assert!(lens.iter().all(|l| *l < 1.5 * lens[0]), "extra pass on upright item: {at_z:?}");
}
