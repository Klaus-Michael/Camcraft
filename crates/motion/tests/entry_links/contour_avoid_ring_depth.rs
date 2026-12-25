//! #8397: an outside 2D Contour beside a "Do not touch" box that starts
//! below the first level. The first level cuts the full ring. From the
//! second level the box clips the ring, and the dive to the lead-in and
//! the lead-out at the item cut two stepdowns into stock the level above
//! never opened.
//!
//! The pin measures the axial engagement of every move of that input,
//! the lead-out included, on a 0.4 mm height grid read 0.05 mm inside
//! the tool radius. The stock stands at Top Z.
//!
//! Gate map (#8397): covers camcraft_motion::machining2d (contour_avoid_piece,
//! contour_avoid_emit).
//! Provenance: the input of issue #8397, our own test; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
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
/// Half of the 100 mm stock, centred with the part.
const STOCK: f64 = 50.0;
const EPS: f64 = 1e-6;

fn part() -> Region {
    let h = 30.0;
    let points = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(points.to_vec()).unwrap()]).unwrap()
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

/// All faces of the box X33..36, Y10..16, Z20..30, clearance 1 mm.
fn avoid_box() -> AvoidSpec {
    avoid(box_facets([33.0, 10.0, 20.0], [36.0, 16.0, 30.0]))
}

/// The same box up to Z40, above the stock: it clips each level.
fn avoid_tall() -> AvoidSpec {
    avoid(box_facets([33.0, 10.0, 20.0], [36.0, 16.0, 40.0]))
}

/// The issue's second item: a triangle in the plane X33, Y10 to Y16 at
/// Z20 with its point at Y13 Z30, so the ring's ends move at each level.
fn avoid_triangle() -> AvoidSpec {
    let at = |y, z| Point3::new(33.0, y, z);
    avoid(vec![Triangle::new(at(10.0, 20.0), at(16.0, 20.0), at(13.0, 30.0))])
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

/// Deepest axial engagement of any move, and that move's index. The stock
/// of a move is what the moves before it left. A rapid in air adds nothing.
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
fn a_do_not_touch_beside_an_outside_ring_cuts_no_deeper_than_the_stepdown() {
    let p = params(Entry3D::Ramp, Lead::Perpendicular { length: 3.0 });
    let t = contour_avoid(&part(), &p, &avoid_box()).expect("the input of issue #8397");
    assert!(t.is_chained() && t.all_finite(), "the motion is kept");
    assert_within_step(&t, "Do not touch beside the ring");
}

#[test]
fn the_same_ring_without_the_item_stays_within_the_stepdown() {
    let p = params(Entry3D::Ramp, Lead::Perpendicular { length: 3.0 });
    let t = contour(&part(), &p).expect("the ring with no protected item");
    assert_within_step(&t, "no Do not touch");
}

#[test]
fn a_plunge_with_no_lead_beside_the_item_stays_within_the_stepdown() {
    let p = params(Entry3D::Plunge, Lead::None);
    let t = contour_avoid(&part(), &p, &avoid_box()).expect("plunge, no lead");
    assert_within_step(&t, "plunge, no lead");
}

const ENTRIES: [Entry3D; 4] = [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc];
const LEAD: Lead = Lead::Perpendicular { length: 3.0 };

/// The ends move by less than the tool radius from level to level: the
/// tool center is near an earlier cut, but its disc stands over stock
/// that no level cut (12.5 mm deep before the disc was read).
#[test]
fn ends_that_move_at_each_level_stay_within_the_stepdown() {
    for entry in ENTRIES {
        for level in [Link::KeepDown, Link::Clearance] {
            let mut p = params(entry, LEAD);
            p.links.level = level;
            let t = contour_avoid(&part(), &p, &avoid_triangle()).expect("the triangle of issue #8397");
            assert_within_step(&t, &format!("triangle, {entry:?}, {level:?}"));
        }
    }
}

#[test]
fn a_box_that_starts_inside_a_level_stays_within_the_stepdown() {
    for half in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0] {
        let item = avoid(box_facets([33.0, 13.0 - half, 20.0], [36.0, 13.0 + half, 31.5]));
        let t = contour_avoid(&part(), &params(Entry3D::Ramp, LEAD), &item).expect("a box with its top at Z 31.5");
        assert_within_step(&t, &format!("box top Z 31.5, half width {half}"));
    }
}

/// An item that gets wider downward moves the ends at each level.
#[test]
fn a_stepped_item_stays_within_the_stepdown() {
    for grow in [0.5, 1.0, 2.0, 2.5, 3.0, 4.0] {
        let tris = [30.0, 26.0, 22.0].iter().enumerate().flat_map(|(i, &top)| {
            let half = 3.0 + grow * i as f64;
            box_facets([33.0, 13.0 - half, 20.0], [36.0, 13.0 + half, top])
        });
        let t = contour_avoid(&part(), &params(Entry3D::Ramp, LEAD), &avoid(tris.collect())).expect("a stepped item");
        assert_within_step(&t, &format!("stepped item, {grow} mm for each step"));
    }
}

/// #8472: a level with tabs is cut in pieces between two tabs, and an item
/// trims those pieces. A piece that runs over standing stock steps down too.
#[test]
fn a_tabbed_ring_beside_the_item_stays_within_the_stepdown() {
    for item in [avoid_box(), avoid_tall(), avoid_triangle()] {
        for pass in [Link::KeepDown, Link::Retract] {
            for entry in ENTRIES {
                let mut p = ContourParams { tab_count: 3, tab_width: 4.0, tab_height: 6.0, ..params(entry, LEAD) };
                p.links.pass = pass;
                let t = contour_avoid(&part(), &p, &item).expect("tabs beside an item");
                assert_within_step(&t, &format!("3 tabs, {entry:?}, pass link {pass:?}"));
            }
        }
    }
}

#[test]
fn a_keep_down_pass_link_stays_within_the_stepdown() {
    for item in [avoid_box(), avoid_triangle()] {
        let mut p = params(Entry3D::Ramp, LEAD);
        p.links.pass = Link::KeepDown;
        let t = contour_avoid(&part(), &p, &item).expect("pass link Keep down");
        assert_within_step(&t, "pass link Keep down");
    }
}

/// The first piece's lead slopes from the lead height, so its start stays
/// higher than the level. The next level reads that, and a later piece
/// says that its own lead is flat.
#[test]
fn a_lead_height_stays_within_the_stepdown_and_is_named() {
    for item in [avoid_tall(), avoid_box(), avoid_triangle()] {
        let mut p = params(Entry3D::Ramp, LEAD);
        p.links.approach.lead_height = 1.0;
        let t = contour_avoid(&part(), &p, &item).expect("lead height 1 mm");
        assert_within_step(&t, "lead height 1 mm");
        let notes = format!("{:?}", t.notes);
        assert!(notes.contains("the lead height stands down"), "{notes}");
    }
}

/// Each level of an upright item starts on the cut of the level above:
/// no level is cut two times.
#[test]
fn an_item_through_all_levels_adds_no_pass() {
    let t = contour_avoid(&part(), &params(Entry3D::Ramp, LEAD), &avoid_tall()).expect("an upright item");
    let mut at_z = std::collections::BTreeMap::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        *at_z.entry((m.to.z * 1000.0).round() as i64).or_insert(0.0) += (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    }
    let lens: Vec<f64> = at_z.values().copied().collect();
    assert!(lens.len() >= 4, "{at_z:?}");
    assert!(lens.iter().all(|l| *l < 1.5 * lens[0]), "a level is cut two times: {at_z:?}");
    assert_within_step(&t, "an upright item");
}

/// Two bodies, each with a low item on its +Y side. From the second level
/// the first ring ends and the second ring starts beside its item, and the
/// straight line between them runs over stock that no level cut.
#[test]
fn a_keep_down_link_between_two_rings_does_not_plow_standing_stock() {
    let square = |x: f64| {
        let points = [(x - 10.0, -10.0), (x + 10.0, -10.0), (x + 10.0, 10.0), (x - 10.0, 10.0)];
        Loop::new(points.map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap()
    };
    let region = Region::new(vec![square(-20.0), square(20.0)]).unwrap();
    let mut tris = box_facets([-22.0, 13.0, 20.0], [-18.0, 16.0, 30.0]);
    tris.extend(box_facets([18.0, 13.0, 20.0], [22.0, 16.0, 30.0]));
    let mut p = params(Entry3D::Ramp, LEAD);
    p.climb = false;
    p.links.level = Link::Clearance;
    p.links.pass = Link::KeepDown;
    p.links.max_stay_down = 100.0;
    let t = contour_avoid(&region, &p, &avoid(tris)).expect("two bodies");
    assert_within_step(&t, "two bodies, pass link Keep down");
    let notes = format!("{:?}", t.notes);
    assert!(notes.contains("more than one stepdown deep"), "{notes}");
}
