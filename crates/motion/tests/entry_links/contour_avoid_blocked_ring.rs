//! #8902: a 2D Contour of two rings, where a "Do not touch" item blocks the first
//! ring fully. The second ring is then the first cut of each level, so each
//! level enters it as a level change: the dive stops at the vertical lead-in
//! height. It was linked as a ring after another ring from the second level
//! on, and that dive went to the level itself, through the ridge that the
//! height of the level above left under the lead-in.
//!
//! The pins measure the axial engagement of every move, the rapids included,
//! on a height grid read 0.05 mm inside the tool radius.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_avoid_emit).
//! Provenance: our own axial engagement check; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const TOP: f64 = 36.5;
const STEP: f64 = 4.0;
const LEVELS: [f64; 4] = [32.5, 28.5, 24.5, 21.5];
/// The two squares in X; each is 20 mm wide, from Y0 to Y20.
const SQUARES: [[f64; 2]; 2] = [[0.0, 20.0], [48.0, 68.0]];

fn squares() -> Region {
    let square = |x: [f64; 2]| Loop::new([(x[0], 0.0), (x[1], 0.0), (x[1], 20.0), (x[0], 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap();
    Region::new(SQUARES.map(square).to_vec()).unwrap()
}

/// An item over the whole of one square, `grow` mm past it, up to `top`.
fn item_over(square: usize, grow: f64, top: f64) -> AvoidSpec {
    let (x, y, z) = ([SQUARES[square][0] - grow, SQUARES[square][1] + grow], [-grow, 20.0 + grow], [0.0, top]);
    let v = |i: usize| Point3::new(x[i & 1], y[(i >> 1) & 1], z[(i >> 2) & 1]);
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let tris = [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat();
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 20.0 };
    AvoidSpec { items: vec![AvoidItem { label: "item".into(), tris, edges: vec![] }], cutter: Cutter::flat(&tool), clearance: 1.0 }
}

fn params(transition: Option<Entry3D>, pass: Link, lead_height: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: 21.5,
        stepdown: STEP,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass,
            transition,
            approach: Approach { center_cutting: true, lead_height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The deepest bite of the feeds and of the rapids, in mm.
fn bites(t: &Toolpath) -> [f64; 2] {
    let (cell, r) = (0.4, 3.0 - 0.05);
    let (x0, y0, n) = (-20.0, -40.0, 280_usize);
    let mut top = vec![TOP; n * n];
    let mut worst = [0.0_f64; 2];
    for m in &t.moves {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= TOP {
                    continue;
                }
                let span = |c: f64, o: f64| (((c - r - o) / cell).floor().max(0.0) as usize)..((((c + r - o) / cell).ceil() as usize).min(n));
                for j in span(py, y0) {
                    for i in span(px, x0) {
                        let (cx, cy) = (x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst[slot] = worst[slot].max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

fn assert_safe(label: &str, t: &Toolpath) {
    let [feed, rapid] = bites(t);
    assert!(feed <= STEP + 1e-3 && rapid <= 1e-3, "{label}: feed {feed:.3} mm, rapid {rapid:.3} mm deep; notes {:?}", t.notes);
}

/// The planes that the straight dives stop at.
fn dive_ends(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect()
}

/// The dive of the second level cut 5.481 mm with a height of 2 mm, and
/// 6.597 mm with 3.5 mm (4.815 mm for the first on this grid). The item
/// stands on each square in turn, because the ring order decides which one
/// is first.
#[test]
fn a_ring_after_a_blocked_ring_cuts_at_most_one_stepdown() {
    for square in [0, 1] {
        for transition in [None, Some(Entry3D::Plunge)] {
            for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
                for height in [2.0, 3.5] {
                    let label = format!("item on square {square}, {transition:?}, pass {pass:?}, height {height}");
                    let t = contour_avoid(&squares(), &params(transition, pass, height), &item_over(square, 1.0, 42.0)).unwrap();
                    assert_safe(&label, &t);
                    let ends = dive_ends(&t);
                    for z in LEVELS {
                        assert!(ends.iter().any(|e| (e - (z + height)).abs() < 1e-9), "{label}: no dive stops {height} mm over Z{z}: {ends:?}");
                    }
                }
            }
        }
    }
}

/// The blocked ring changes from level to level: the item is lower than the
/// first levels, or it takes a part of the ring only.
#[test]
fn an_item_that_blocks_from_a_lower_level_keeps_the_stepdown() {
    for square in [0, 1] {
        for (grow, top) in [(1.0, 34.0), (1.0, 30.0), (1.0, 26.0), (-4.0, 42.0), (-9.0, 30.0)] {
            for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
                for height in [0.0, 2.0, 3.5] {
                    let t = contour_avoid(&squares(), &params(None, pass, height), &item_over(square, grow, top)).unwrap();
                    assert_safe(&format!("item on square {square}, grow {grow}, top {top}, pass {pass:?}, height {height}"), &t);
                }
            }
        }
    }
}

/// With no ring blocked, the second ring stays a ring after another ring.
#[test]
fn a_ring_after_a_cut_ring_is_still_linked_as_one() {
    let t = contour_avoid(&squares(), &params(None, Link::Retract, 2.0), &item_over(0, -9.0, 20.0)).unwrap();
    assert_safe("no ring blocked", &t);
    let ends = dive_ends(&t);
    for z in LEVELS {
        assert!(ends.iter().any(|e| (e - z).abs() < 1e-9), "the second ring dives to Z{z}: {ends:?}");
    }
}
