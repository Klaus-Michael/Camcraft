//! #8529: an inside 2D Contour with a "Do not touch" box in the pocket
//! that is lower than the first level. From the second level the box
//! takes the room of the lead-in, so the whole ring starts at a place
//! that the level above did not cut. The rapid went 3 mm into stock, and
//! the entry and the lead-in cut two stepdowns. The helix has the same
//! fault apart from the ring: its orbit stands in the core, and the box
//! can move it while the ring keeps its start.
//!
//! The pins measure the axial engagement of every move, the rapids and
//! the plunges included, on a height grid read 0.05 mm inside the tool
//! radius. The stock stands at Top Z (Z 0).
//!
//! Gate map (#8529): covers camcraft_motion::machining2d
//! (contour_avoid_start, contour_avoid_emit).
//! Provenance: the input of issue #8529, our own test; no vendor material.

use camcraft_motion::approach::{Compensation, refusal};
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const STEP: f64 = 4.0;
const R: f64 = 3.0;
const INSET: f64 = 0.05;
const CELL: f64 = 0.25;
/// Half of the grid: the 40 mm pocket and a margin.
const HALF: f64 = 25.0;
const EPS: f64 = 1e-6;
const LEAD: Lead = Lead::Arc { radius: 2.0 };
const ENTRIES: [Entry3D; 4] = [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Helix, Entry3D::Arc];

fn square(h: f64) -> Region {
    let points = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(points.to_vec()).unwrap()]).unwrap()
}

fn params(entry: Entry3D, lead: Lead, level: Link) -> ContourParams {
    let mut links = Links { level, ..Links::PLANAR };
    links.approach.center_cutting = true;
    links.approach.plunge_height = 1.0;
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: STEP,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

/// A 4 x 4 mm box at `(x, y)` (its low corner) from Z-30 up to `top`,
/// clearance 0.5 mm.
fn item(x: f64, y: f64, top: f64) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 40.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec {
        items: vec![AvoidItem {
            label: "item".into(),
            tris: box_facets([x, y, -30.0], [x + 4.0, y + 4.0, top]),
            edges: vec![],
        }],
        cutter,
        clearance: 0.5,
    }
}

/// The issue's box: X-8 to X-4, Y-13 to Y-9, top at Z-5.
fn issue_item() -> AvoidSpec {
    item(-8.0, -13.0, -5.0)
}

struct Grid {
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new() -> Self {
        let n = ((2.0 * HALF) / CELL) as usize;
        Self { n, h: vec![0.0; n * n] }
    }

    fn under(&self, x: f64, y: f64) -> Vec<usize> {
        let reach = R - INSET;
        let at = |i: usize| -HALF + (i as f64 + 0.5) * CELL;
        let span = |v: f64| {
            let lo = ((v - reach + HALF) / CELL).floor().max(0.0) as usize;
            let hi = ((v + reach + HALF) / CELL).ceil().max(0.0) as usize;
            lo..hi.min(self.n)
        };
        let mut cells = Vec::new();
        for j in span(y) {
            for i in span(x) {
                if (at(i) - x).hypot(at(j) - y) <= reach {
                    cells.push(j * self.n + i);
                }
            }
        }
        cells
    }
}

fn samples(m: &Move) -> Vec<Point3> {
    let mut out = Vec::new();
    for (a, b) in m.segments3(0.01) {
        let n = ((b.x - a.x).hypot(b.y - a.y) / CELL).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            out.push(Point3::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y), a.z + t * (b.z - a.z)));
        }
    }
    out
}

/// Deepest engagement of a cutting move and of a rapid, each with its
/// move index. The stock of a move is what the moves before it left.
fn deepest(t: &Toolpath) -> [(f64, usize); 2] {
    let mut grid = Grid::new();
    let mut worst = [(0.0_f64, 0usize); 2];
    for (k, m) in t.moves.iter().enumerate() {
        let w = &mut worst[usize::from(m.kind == MoveKind::Rapid)];
        let cuts: Vec<(Vec<usize>, f64)> =
            samples(m).iter().filter(|q| q.z < 0.0).map(|q| (grid.under(q.x, q.y), q.z)).collect();
        for (cells, z) in &cuts {
            for &c in cells {
                if grid.h[c] - z > w.0 {
                    *w = (grid.h[c] - z, k);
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

/// A rapid in stock, or a feed deeper than `limit`.
fn fault(t: &Toolpath, limit: f64) -> Option<String> {
    let [(feed, i), (rapid, j)] = deepest(t);
    let at = |k: usize| format!("move {k} ({:?}) {:?} -> {:?}", t.moves[k].kind, t.moves[k].from, t.moves[k].to);
    if rapid > EPS {
        return Some(format!("{} meets {rapid:.3} mm of stock", at(j)));
    }
    (feed > limit + EPS).then(|| format!("{} cuts {feed:.3} mm, over {limit:.3} mm", at(i)))
}

fn assert_safe(t: &Toolpath, limit: f64, what: &str) {
    assert!(t.is_chained() && t.all_finite(), "{what}: the motion is kept");
    if let Some(why) = fault(t, limit) {
        panic!("{what}: {why}");
    }
}

#[test]
fn a_ring_that_starts_at_a_new_place_meets_no_stock_in_a_rapid_and_one_stepdown_in_a_feed() {
    for entry in ENTRIES {
        for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
            let p = params(entry, LEAD, level);
            // The bore-side arc onto a lower level cuts 0.2 mm over the
            // stepdown with no item also: the item must not make it deeper.
            // (Keep down has no such arc until the item moves the start.)
            let limit = match entry {
                Entry3D::Arc => {
                    let free = contour(&square(20.0), &params(entry, LEAD, Link::Clearance)).expect("no item");
                    STEP.max(deepest(&free)[0].0)
                }
                _ => STEP,
            };
            let t = contour_avoid(&square(20.0), &p, &issue_item()).expect("the input of issue #8529");
            assert_safe(&t, limit, &format!("{entry:?}, {level:?}"));
        }
    }
}

/// With a straight lead the ring keeps its start, but the box moves the
/// orbit of the helix: the rapid went 3 mm into the core.
#[test]
fn a_helix_that_goes_down_at_a_new_place_is_stepped_down_there() {
    for lead_height in [0.0, 2.0] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
        p.links.approach.lead_height = lead_height;
        let t = contour_avoid(&square(20.0), &p, &item(-5.0, -13.0, -5.0)).expect("the helix with a straight lead");
        assert_safe(&t, STEP, &format!("lead height {lead_height}"));
        assert!(t.notes.iter().any(|n| n.contains("the helix onto Z -8.000")), "the note names the level: {:?}", t.notes);
    }
}

/// The box is lower than the second level: the third level starts over
/// stock of three stepdowns, so two extra passes are cut.
#[test]
fn a_start_over_three_stepdowns_of_stock_gets_each_pass() {
    for (entry, lead, x) in [
        (Entry3D::Ramp, LEAD, -8.0),
        (Entry3D::Helix, LEAD, -8.0),
        (Entry3D::Helix, Lead::Linear { length: 3.0 }, -5.0),
    ] {
        let mut p = params(entry, lead, Link::Clearance);
        p.bottom_z = -12.0;
        let t = contour_avoid(&square(20.0), &p, &item(x, -13.0, -9.0)).expect("three levels");
        assert_safe(&t, STEP, &format!("{entry:?}, {lead:?}"));
    }
}

/// With an overlap the ring's walk stays on its cuts, and the lead-in alone
/// stands over stock.
#[test]
fn a_lead_in_alone_over_stock_is_stepped_down_to() {
    let mut p = params(Entry3D::Ramp, LEAD, Link::Clearance);
    p.links.approach.overlap = 3.0;
    let t = contour_avoid(&square(20.0), &p, &issue_item()).expect("the ring with an overlap");
    assert_safe(&t, STEP, "overlap 3");
}

/// A compensated ring is one span from its lead-in to its lead-out: with
/// the box at any place it has no rapid in stock, or it is refused by name.
#[test]
fn a_compensated_ring_has_no_rapid_in_stock_or_is_refused_by_name() {
    let mut p = params(Entry3D::Plunge, Lead::Perpendicular { length: 5.0 }, Link::Clearance);
    p.links.approach.compensation = Compensation::Control;
    let (mut safe, mut refused) = (0, 0);
    for (x, y) in places() {
        match contour_avoid(&square(20.0), &p, &item(x, y, -5.0)) {
            Ok(t) => {
                assert_safe(&t, f64::INFINITY, &format!("({x}, {y})"));
                safe += 1;
            }
            Err(e) => {
                assert!(e.to_string().contains("control compensation"), "({x}, {y}): {e}");
                refused += 1;
            }
        }
    }
    assert!(safe > 0 && refused > 0, "{safe} safe, {refused} refused");
}

/// The same contour with no item, and with an item that stands through
/// each level: a level starts on the cut of the level above.
#[test]
fn a_ring_that_keeps_its_start_gets_no_extra_pass() {
    let feed_at = |t: &Toolpath, z: f64| -> f64 {
        t.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.from.z == z && m.to.z == z)
            .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
            .sum()
    };
    for entry in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Helix] {
        let p = params(entry, LEAD, Link::Clearance);
        let free = contour(&square(20.0), &p).expect("no item");
        let tall = contour_avoid(&square(20.0), &p, &item(-8.0, -13.0, 20.0)).expect("a tall item");
        for t in [&free, &tall] {
            assert_safe(t, STEP, &format!("{entry:?}, the start stays"));
            assert!(feed_at(t, -4.0) < 1.2 * feed_at(t, -8.0), "{entry:?}: Z-4 is cut two times");
        }
    }
}

/// 169 places of the box over the pocket, the issue's own among them.
fn places() -> impl Iterator<Item = (f64, f64)> {
    (0..169).map(|k| (-20.0 + 3.0 * f64::from(k / 13), -19.0 + 3.0 * f64::from(k % 13)))
}

/// The faults of `entry` with the box at each place.
fn sweep(entry: Entry3D, lead: Lead, level: Link, limit: f64) -> Vec<String> {
    let p = params(entry, lead, level);
    let run = |(x, y)| {
        let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
        fault(&t, limit).map(|why| format!("({x}, {y}): {why}"))
    };
    places().filter_map(run).collect()
}

fn assert_no_rapid_in_stock(lead: Lead) {
    let cases = [
        (Entry3D::Ramp, Link::Clearance, STEP),
        (Entry3D::Ramp, Link::KeepDown, STEP),
        (Entry3D::Helix, Link::Clearance, STEP),
        (Entry3D::Helix, Link::KeepDown, STEP),
        (Entry3D::Plunge, Link::Clearance, STEP),
    ];
    std::thread::scope(|s| {
        let runs = cases.map(|(entry, level, limit)| (entry, level, s.spawn(move || sweep(entry, lead, level, limit))));
        for (entry, level, run) in runs {
            let bad = run.join().expect("the sweep ran");
            assert!(bad.is_empty(), "{entry:?}, {lead:?}, {level:?}: {bad:?}");
        }
    });
}

#[test]
fn an_item_anywhere_in_the_pocket_never_puts_a_rapid_in_stock() {
    assert_no_rapid_in_stock(LEAD);
}

#[test]
fn an_item_anywhere_never_puts_a_rapid_in_stock_with_no_lead() {
    assert_no_rapid_in_stock(Lead::None);
}

#[test]
fn an_item_anywhere_never_puts_a_rapid_in_stock_with_a_linear_lead() {
    assert_no_rapid_in_stock(Lead::Linear { length: 3.0 });
}

#[test]
fn an_item_anywhere_never_puts_a_rapid_in_stock_with_a_perpendicular_lead() {
    assert_no_rapid_in_stock(Lead::Perpendicular { length: 3.0 });
}

/// #8399: the stand-in plunge of a ramp that does not fit, beside a box at any
/// place, with a perpendicular lead and an overlap. No entry here is refused.
#[test]
fn the_plunge_in_place_of_a_ramp_cuts_one_stepdown_beside_a_box_at_any_place() {
    let mut p = params(Entry3D::Ramp, Lead::Perpendicular { length: 5.0 }, Link::Clearance);
    p.links.approach.overlap = 3.0;
    let bad: Vec<String> = places()
        .chain([(-13.0, -13.0)])
        .filter_map(|(x, y)| {
            let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
            refusal(&t).or_else(|| fault(&t, STEP)).map(|why| format!("({x}, {y}): {why}"))
        })
        .collect();
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}
