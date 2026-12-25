//! #8250: a closed 2D Contour ring that stays down between its levels cuts
//! its lead-out on each level, so no move cuts deeper than the stepdown. The
//! lead-out used to run on the bottom level only, through the full height
//! of the stock beside the ring.
//!
//! Each case measures the axial engagement of each feed on a 0.5 mm height
//! grid that the moves before it have cut.
//!
//! Gate map (#8250): covers camcraft_motion::machining2d (contour,
//! contour_avoid_emit, contour_stay_default).
//! Provenance: the input of issue #8250, our own test; no vendor material.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

/// The part is 60 x 60 mm; the stock stands 20 mm past it on each side.
const PART: f64 = 60.0;
const MARGIN: f64 = 20.0;
const TOP: f64 = 36.5;
const BOTTOM: f64 = 26.0;
/// The raw stock past the cleared band of the issue. The operation does
/// not know it, so only the leads that stay in the band are read against it.
const RAW: f64 = 47.0;
const STEPDOWN: f64 = 4.0;
const R: f64 = 3.0;
const CELL: f64 = 0.5;
const EPS: f64 = 1e-6;

fn part() -> Region {
    let points = [(0.0, 0.0), (PART, 0.0), (PART, PART), (0.0, PART)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(points.to_vec()).unwrap()]).unwrap()
}

/// Distance from the part's square; 0 inside it.
fn off_part(x: f64, y: f64) -> f64 {
    let out = |v: f64| (-v).max(v - PART).max(0.0);
    out(x).hypot(out(y))
}

fn params(level: Link, asks: bool, lead: Lead, arm: Entry3D) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 60.0,
        retract_z: 50.0,
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: STEPDOWN,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level,
            transition: Some(arm),
            helix_pitch: 2.0,
            approach: Approach { stay_down_closed: asks, tool_flute: 15.0, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The stock as heights on a square grid, cut by the moves in their order.
struct Grid {
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    /// The stock that the operations ahead leave: an 11 mm band beside the
    /// wall at `TOP`, and stock up to `outer` past it.
    fn new(outer: f64) -> Self {
        let n = ((PART + 2.0 * MARGIN) / CELL) as usize;
        let mut h = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                h.push(if off_part(Self::at(i), Self::at(j)) <= 11.0 { TOP } else { outer });
            }
        }
        Self { n, h }
    }

    fn at(i: usize) -> f64 {
        (i as f64 + 0.5) * CELL - MARGIN
    }

    /// The cells under the flat tool centred at `(x, y)`.
    fn under(&self, x: f64, y: f64) -> Vec<usize> {
        let span = |v: f64| {
            let lo = ((v - R + MARGIN) / CELL).floor().max(0.0) as usize;
            let hi = ((v + R + MARGIN) / CELL).ceil().max(0.0) as usize;
            lo..hi.min(self.n)
        };
        let mut cells = Vec::new();
        for j in span(y) {
            for i in span(x) {
                if (Self::at(i) - x).hypot(Self::at(j) - y) <= R {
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
        let n = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.5)).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            out.push(Point3::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y), a.z + t * (b.z - a.z)));
        }
    }
    out
}

/// The deepest axial engagement of a move, and the index of that move. The
/// stock of a move is what the moves before it left.
fn deepest(t: &Toolpath, outer: f64) -> (f64, usize) {
    let mut grid = Grid::new(outer);
    let mut worst = (0.0, 0);
    for (k, m) in t.moves.iter().enumerate() {
        let cuts: Vec<(Vec<usize>, f64)> = samples(m).iter().map(|q| (grid.under(q.x, q.y), q.z)).collect();
        for (cells, z) in &cuts {
            for &c in cells {
                if grid.h[c] - z > worst.0 {
                    worst = (grid.h[c] - z, k);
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

fn lifts_between_levels(t: &Toolpath) -> usize {
    let first = t.moves.iter().position(|m| m.kind == MoveKind::Feed).expect("the contour cuts");
    let last = t.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("the contour cuts");
    t.moves[first..last].iter().filter(|m| m.to.z > TOP + EPS).count()
}

/// No move is deeper than the stepdown, and no cut comes into the part.
fn assert_steps_down(t: &Toolpath, outer: f64, what: &str) {
    let (depth, at) = deepest(t, outer);
    assert!(depth <= STEPDOWN + EPS, "{what}: move {at} of {} cuts {depth:.3} mm deep: {:?}", t.moves.len(), t.moves[at]);
    for m in t.moves.iter().filter(|m| m.to.z < TOP - EPS) {
        for q in samples(m) {
            assert!(off_part(q.x, q.y) >= R - 0.011, "{what}: the tool comes into the part: {m:?}");
        }
    }
}

const LEADS: [Lead; 4] = [
    Lead::Linear { length: 5.0 },
    Lead::Arc { radius: 4.0 },
    Lead::Tangential { radius: 3.0 },
    Lead::Perpendicular { length: 5.0 },
];

#[test]
fn an_auto_link_cuts_no_lead_out_deeper_than_the_stepdown() {
    let p = params(Link::Clearance, true, LEADS[0], Entry3D::Plunge);
    let t = contour(&part(), &p).expect("the input of the issue");
    assert_steps_down(&t, RAW, "Auto");
    assert_eq!(lifts_between_levels(&t), 0, "the ring still steps down in place (#6548)");
}

#[test]
fn each_lead_out_shape_and_descent_stays_within_the_stepdown() {
    for lead in LEADS {
        for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
            for (level, asks) in [(Link::Clearance, true), (Link::KeepDown, false)] {
                let what = format!("{lead:?} {arm:?} {level:?} asks={asks}");
                let t = contour(&part(), &params(level, asks, lead, arm)).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                assert_steps_down(&t, TOP, &what);
                if level == Link::KeepDown {
                    assert_eq!(lifts_between_levels(&t), 0, "{what}: a stated Keep down link stays down");
                }
            }
        }
    }
}

#[test]
fn a_lead_out_of_its_own_shape_is_cut_on_each_level() {
    // No lead-in, a stated lead-out: the bottom level alone had it.
    let mut p = params(Link::KeepDown, false, Lead::None, Entry3D::Plunge);
    p.links.approach.lead_out = Some(Lead::Perpendicular { length: 5.0 });
    let t = contour(&part(), &p).expect("a stated lead-out");
    assert_steps_down(&t, TOP, "lead-out only");
    assert_eq!(lifts_between_levels(&t), 0);
}

#[test]
fn a_ring_without_a_lead_out_posts_no_extra_move() {
    let t = contour(&part(), &params(Link::Clearance, true, Lead::None, Entry3D::Plunge)).expect("no leads");
    let feeds = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    // Three levels of four sides, four corner arcs and the seam's split arc.
    assert_eq!(feeds, 27, "{:?}", t.moves);
}

#[test]
fn a_protected_part_away_from_the_ring_keeps_the_stepped_lead_out() {
    // Far from the ring, so nothing is clipped: the "Do not touch" emitter
    // takes its own copy of the level loop.
    let tri = Triangle::new(Point3::new(200.0, 200.0, 0.0), Point3::new(210.0, 200.0, 0.0), Point3::new(200.0, 210.0, 10.0));
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "far block".into(), tris: vec![tri], edges: vec![] }],
        cutter,
        clearance: 1.0,
    };
    for lead in LEADS {
        let p = params(Link::KeepDown, false, lead, Entry3D::Plunge);
        let t = contour_avoid(&part(), &p, &spec).unwrap_or_else(|e| panic!("{lead:?}: {e:?}"));
        assert_steps_down(&t, TOP, &format!("Do not touch, {lead:?}"));
        assert_eq!(lifts_between_levels(&t), 0, "{lead:?}");
    }
}
