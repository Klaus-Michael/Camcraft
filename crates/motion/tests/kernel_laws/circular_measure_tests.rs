//! #4888: the measure of a Circular path goes red on a broken path. One good
//! path of two levels in a bore of 50 mm with a flat mill of 10 mm, and one
//! change at a time: each must be named by the measure, and the good path is
//! clean. The readings of the old planner are recorded beside it.
//!
//! Gate map (#4888): covers the test helper `kernel_laws/circular_measure`,
//! and reads camcraft_motion::machining2d::circular (the old planner).
//! Provenance: our own tests.

use super::circular_measure::{Job, Patch, Report, measure};
use camcraft_cl::cl::{ArcMove, ArcPlane, Move, MoveKind};
use camcraft_cl::geo2d::Point2;
use camcraft_cl::geometry::Point3;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const CLEAR: f64 = 20.0;
const C: [f64; 2] = [7.0, -3.0];

fn job() -> Job {
    Job {
        c: C,
        bore: 25.0,
        leave: 0.0,
        r: 5.0,
        stock: [-43.0, -53.0, 57.0, 47.0],
        top: 10.0,
        bottom: 0.0,
        patches: Vec::new(),
        floor: 0.0,
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        clearance: CLEAR,
        climb: true,
        plunge_r: 2.0,
        helix_deg: 3.0,
        slot_mm: 3.0,
        contact: 125.0,
        wall_stock: 0.2,
        jaws: Vec::new(),
        bands: vec![(0.0, 22.0, 5.0), (22.0, 62.0, 5.0), (62.0, 100.0, 22.0)],
    }
}

/// A hand-made path: the pen stands relative to the centre of the bore.
struct Hand {
    at: [f64; 3],
    out: Vec<Move>,
}

impl Hand {
    fn new() -> Self {
        Self { at: [0.0, 0.0, CLEAR], out: Vec::new() }
    }
    fn go(&mut self, kind: MoveKind, to: [f64; 3], feed: Option<f64>, arc: Option<([f64; 2], bool)>) {
        let p = |q: [f64; 3]| Point3::new(q[0] + C[0], q[1] + C[1], q[2]);
        let arc = arc.map(|(c, ccw)| ArcMove { center: Point2::new(c[0] + C[0], c[1] + C[1]), ccw, plane: ArcPlane::Xy });
        self.out.push(Move { arc, ..Move::new(kind, p(self.at), p(to), feed) });
        self.at = to;
    }
    fn rapid(&mut self, to: [f64; 3]) {
        self.go(MoveKind::Rapid, to, None, None);
    }
    fn down(&mut self, z: f64) {
        self.go(MoveKind::Plunge, [self.at[0], self.at[1], z], Some(200.0), None);
    }
    /// Half circles from X to X, each about the middle of its ends, counter-clockwise.
    fn halves(&mut self, xs: &[f64]) {
        for x in xs {
            let c = [0.5 * (self.at[0] + x), 0.0];
            self.go(MoveKind::Feed, [*x, 0.0, self.at[2]], Some(800.0), Some((c, true)));
        }
    }
    fn up(&mut self) {
        self.rapid([self.at[0], self.at[1], CLEAR]);
    }
}

/// The places on the X axis of one good level: 7 turns from 1.0 to 19.8, the ring, the wall circle, the way off it.
fn stations() -> Vec<f64> {
    let d = 18.8 / 14.0;
    let mut xs: Vec<f64> = (1..=14).map(|k| (1.0 + f64::from(k) * d) * if k % 2 == 0 { 1.0 } else { -1.0 }).collect();
    xs.extend([-19.8, 19.8, -20.0, 20.0, -20.0, -10.0]);
    xs
}

fn path(levels: &[f64], x0: f64, xs: &[f64]) -> Vec<Move> {
    let mut h = Hand::new();
    for z in levels {
        h.rapid([x0, 0.0, CLEAR]);
        h.down(*z);
        h.halves(xs);
        h.up();
    }
    h.out
}

fn good() -> Vec<Move> {
    path(&[5.0, 0.0], 1.0, &stations())
}

fn red(why: &str, moves: &[Move], j: &Job, name: &str) -> Report {
    let r = measure(moves, j);
    assert!(r.problems(j).contains(&name), "{why}: '{name}' was not named: {:?} {}", r.problems(j), r.line());
    r
}

#[test]
fn the_good_path_is_clean() {
    let j = job();
    let r = measure(&good(), &j);
    eprintln!("{}", r.line());
    assert_eq!(r.problems(&j), Vec::<&str>::new(), "{}", r.line());
    assert_eq!((r.levels.len(), r.blocks), (2, 46));
    // The step of a turn is 18.8 / 7 = 2.686 mm: on a straight wall that is 62 deg; in the bore it is more.
    assert!(r.contact_after > 62.0 && r.contact_after < 115.0, "{}", r.line());
}

#[test]
fn each_broken_place_of_the_path_goes_red() {
    let (j, xs, n) = (job(), stations(), stations().len());
    let with = |edit: &dyn Fn(&mut Vec<f64>)| {
        let mut v = xs.clone();
        edit(&mut v);
        path(&[5.0, 0.0], 1.0, &v)
    };
    let r = red("the wall 0.01 too large", &with(&|v| v[n - 4..n - 1].copy_from_slice(&[-20.01, 20.01, -20.01])), &j, "wall");
    assert!((r.wall_over - 0.01).abs() < 0.001, "{}", r.line());
    red("the wall 0.01 too large", &with(&|v| v[n - 4..n - 1].copy_from_slice(&[-20.01, 20.01, -20.01])), &j, "gouge");
    let r = red("the wall 0.01 too small", &with(&|v| v[n - 4..n - 1].copy_from_slice(&[-19.99, 19.99, -19.99])), &j, "wall");
    assert!((r.wall_short - 0.01).abs() < 0.001, "{}", r.line());
    red("one half of the wall circle left out", &with(&|v| v.truncate(n - 2)), &j, "wall");
    red("the lift straight from the wall", &with(&|v| v.truncate(n - 1)), &j, "wall mark");
    red("a plunge on the wall", &path(&[5.0, 0.0], 20.0, &[-20.0, 20.0, 10.0]), &j, "wall mark");
    red("a plunge on the wall", &path(&[5.0, 0.0], 20.0, &[-20.0, 20.0, 10.0]), &j, "plunge");
    // Four turns of the spiral left out: a ring of floor stays, and the cutter takes its whole width.
    red("a part of the spiral left out", &with(&|v| drop(v.drain(3..11))), &j, "floor left");
    red("a part of the spiral left out", &with(&|v| drop(v.drain(3..9))), &j, "contact");
    // Straight onto the wall, and 290 degrees of the wall (the arc onto the wall itself covers the last few degrees).
    let level = |f: &dyn Fn(&mut Hand)| {
        let mut h = Hand::new();
        h.rapid([1.0, 0.0, CLEAR]);
        h.down(5.0);
        h.halves(&xs[..n - 4]);
        f(&mut h);
        h.up();
        h.out
    };
    let one = Job { floor: 5.0, ..job() };
    let line = level(&|h| {
        h.go(MoveKind::Feed, [20.0, 0.0, 5.0], Some(800.0), None);
        h.halves(&[-20.0, 20.0, 10.0]);
    });
    red("a straight line onto the wall", &line, &one, "wall corner");
    red("a straight line onto the wall", &line, &one, "lines");
    let short = level(&|h| {
        h.halves(&[-20.0, 20.0]);
        let a = 110f64.to_radians();
        h.go(MoveKind::Feed, [20.0 * a.cos(), 20.0 * a.sin(), 5.0], Some(800.0), Some(([0.0, 0.0], true)));
        h.go(MoveKind::Feed, [0.0, 0.0, 5.0], Some(800.0), None);
    });
    assert!(red("a wall circle of 290 deg", &short, &one, "wall").wall_short > 0.01);
}

#[test]
fn each_broken_order_height_and_rate_goes_red() {
    let (j, xs) = (job(), stations());
    red("the levels reversed", &path(&[0.0, 5.0], 1.0, &xs), &j, "order");
    red("one level of 10", &path(&[0.0], 1.0, &xs), &j, "bite");
    red("the last level left out", &path(&[5.0], 1.0, &xs), &j, "floor level");
    red("a cut under the floor", &path(&[5.0, -0.02], 1.0, &xs), &j, "below floor");
    red("a level in the air", &path(&[10.0, 5.0, 0.0], 1.0, &xs), &j, "air level");
    let mut m = good();
    m.pop();
    red("no last retract", &m, &j, "end");
    let mut m = good();
    m[1].feed = Some(800.0);
    red("the plunge at the cutting feed", &m, &j, "feeds");
    let mut m = good();
    m[4].feed = Some(200.0);
    red("the cut at the plunge feed", &m, &j, "feeds");
    let mut m = good();
    m.remove(9);
    red("one half circle left out", &m, &j, "chain");
    let mut m = good();
    m[1].kind = MoveKind::Rapid;
    red("a rapid into the stock", &m, &j, "rapid");
    let conventional = Job { climb: false, ..job() };
    red("the wrong hand", &good(), &conventional, "hand");
    red("no plunge is stated", &good(), &Job { plunge_r: 0.0, ..job() }, "plunge");
    // A slope of 45 degrees down the first turn.
    let mut m = good();
    m[1] = Move::new(MoveKind::Plunge, m[1].from, Point3::new(m[1].to.x, m[1].to.y, 8.0), Some(200.0));
    m[2].from.z = 8.0;
    m[2].feed = Some(200.0);
    red("a steep way down", &m, &j, "steep");
}

/// Four paths that a first version of the measure passed: each cuts the hole to its size.
#[test]
fn a_wrong_hand_an_uneven_wall_a_low_start_and_a_low_rapid_go_red() {
    let (j, xs, n) = (job(), stations(), stations().len());
    // Only the circles on the wall climb; the spiral, the ring and the way onto the wall turn the other way.
    let mut m = good();
    for a in m.iter_mut() {
        let on_wall = a.arc.is_some_and(|c| (c.center.x - C[0]).abs() < 1e-9 && ((a.from.x - c.center.x).abs() - 20.0).abs() < 1e-9);
        a.arc = a.arc.map(|c| ArcMove { ccw: on_wall, ..c });
    }
    red("a conventional spiral", &m, &j, "hand");
    // No ring: the spiral ends at 19.8 and goes onto the wall, which then takes up to half a turn of stock.
    let mut no_ring = xs.clone();
    no_ring.drain(n - 6..n - 4);
    let r = red("no ring", &path(&[5.0, 0.0], 1.0, &no_ring), &j, "wall stock");
    assert!(r.wall_stock > 1.0, "{}", r.line());
    let r = measure(&good(), &j);
    assert!((r.wall_stock - 0.2).abs() < 0.002, "{}", r.line());
    // The path starts 0.5 mm over the block.
    let mut m = good();
    m[0].from.z = 10.5;
    m[0].to.z = 10.5;
    m[1].from.z = 10.5;
    red("a low start", &m, &j, "start");
    // A rapid of 12 mm across the finished floor, then up.
    let mut m = good();
    let last = m.len() - 1;
    let (from, up) = (m[last].from, m[last].to);
    m[last] = Move::new(MoveKind::Rapid, from, Point3::new(from.x + 12.0, from.y, from.z), None);
    m.push(Move::new(MoveKind::Rapid, m[last].to, Point3::new(from.x + 12.0, from.y, up.z), None));
    red("a rapid across the floor", &m, &j, "low rapid");
}

#[test]
fn the_whole_tool_is_read_against_the_stock_that_stands() {
    let g = good();
    // The flute of 8 mm is long enough for a bite of 5; the shank above it is wider than the cutter: at Z0 it stands 2 mm in the wall.
    let wide = Job { bands: vec![(0.0, 8.0, 5.0), (8.0, 60.0, 6.0)], ..job() };
    red("a wide shank in the wall", &g, &wide, "band");
    let thin = Job { bands: vec![(0.0, 8.0, 5.0), (8.0, 60.0, 5.0)], ..job() };
    assert_eq!(measure(&g, &thin).problems(&thin), Vec::<&str>::new());
    red("a flute of 4 for a bite of 5", &g, &Job { bands: vec![(0.0, 4.0, 5.0), (4.0, 60.0, 5.0)], ..job() }, "flute");
    // The holder (R22 from 8 mm) reaches a rib that stands 26 to 30 mm from the centre, over a block that was faced.
    let faced = |top: f64| Job {
        top,
        patches: vec![Patch::Box([-43.0, -53.0, 32.9, 47.0], 7.0)],
        bands: vec![(0.0, 8.0, 5.0), (8.0, 40.0, 22.0)],
        ..job()
    };
    red("a rib beside the bore", &g, &faced(10.0), "band");
    let low = faced(7.9);
    assert!(!measure(&g, &low).problems(&low).contains(&"band"), "the rib is under the holder");
    // A jaw beside the bore, at the height of the holder only.
    let jaw = |x: f64| Job { jaws: vec![[C[0] + x, -50.0, 63.0, C[0] + x + 5.0, 50.0, 70.0]], ..job() };
    red("a jaw at the holder", &g, &jaw(41.9), "jaw");
    assert_eq!(measure(&g, &jaw(42.1)).jaw, 0, "the holder reaches 20 + 22 mm");
}

/// The seeded job of the window: R25, D6, stepover 3, stepdown 5, 20 deep, plunge, on the old planner. D10 beside it.
fn old(d: f64) -> (Report, Job) {
    let p = CircularParams {
        center: Point2::new(C[0], C[1]),
        radius: 25.0,
        bottom_z: 0.0,
        top_z: 20.0,
        tool_diameter: d,
        stock_to_leave: 0.0,
        stepover: 3.0,
        stepdown: 5.0,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: false,
        pass_start: PassStart::Auto,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: Links::PLANAR,
    };
    let area = camcraft_cl::geo2d::Region::empty();
    let path = circular(&area, &p).unwrap_or_else(|e| panic!("{e}"));
    let j = Job { r: 0.5 * d, top: 20.0, clearance: 30.0, plunge_r: 25.0, bands: vec![(0.0, 30.0, 0.5 * d), (30.0, 80.0, 0.5 * d)], ..job() };
    let r = measure(&path.moves, &j);
    eprintln!("old D{d}: {:?} {}", r.problems(&j), r.line());
    (r, j)
}

/// The known points of the old planner as numbers: it enters 0.5 to 0.8 mm beside the wall and goes onto it in one
/// straight line, with a corner on the wall; its first ring is a slot; with a stepover of the tool radius (the default
/// of the window) it lifts between all rings, on the wall too.
#[test]
fn the_old_planner_corners_on_the_wall_and_slots_its_first_ring() {
    for (d, lifts, on_wall) in [(6.0, 32, 4), (10.0, 4, 0)] {
        let (r, j) = old(d);
        assert_eq!(r.levels, vec![15.0, 10.0, 5.0, 0.0]);
        assert_eq!((r.lifts, r.wall_verticals, r.wall_breaks), (lifts, on_wall, 4), "{}", r.line());
        let ring = std::f64::consts::TAU * (25.0 - 0.5 * d);
        assert!(r.slot_mm > 0.9 * ring && r.slot_mm < 1.1 * ring, "the first ring is a full slot: {}", r.line());
        assert!(r.wall_over < 0.002 && r.wall_short < 0.002 && r.floor_gap < 0.002, "{}", r.line());
        assert!(r.problems(&j).contains(&"wall corner") && r.problems(&j).contains(&"slot") && r.problems(&j).contains(&"wall stock"));
    }
}
