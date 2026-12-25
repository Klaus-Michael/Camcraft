//! #8864: an inside 2D Contour with Blend turns beside a "Do not touch" box
//! that starts below the first level. The first level rounds the corners of
//! the whole ring. At one corner the arc is small, and the rest that it
//! leaves is 0.05 mm thick. From the second level the box splits the ring,
//! and the open piece runs to the sharp point of that corner: it cut the
//! rest of all the levels above in one move.
//!
//! The pin measures the axial engagement of every feed on a 0.25 mm height
//! grid. A cut clears its whole disc, and its engagement is read 0.02 mm
//! inside the tool radius. The stock stands at Top Z.
//!
//! Gate map (#8864): covers camcraft_motion::machining2d (contour_avoid_stock,
//! contour_avoid_piece).
//! Provenance: the input of issue #8864, our own test; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const TOP: f64 = 36.5;
const STEP: f64 = 4.0;
const R: f64 = 3.0;
const CELL: f64 = 0.25;
const HALF: f64 = 25.0;
/// The issue's reading: cells this far inside the cutter radius.
const INSET: f64 = 0.02;

fn region(points: Vec<Point2>) -> Region {
    Region::new(vec![Loop::new(points).unwrap()]).unwrap()
}

fn outline() -> Region {
    let points = [
        (13.080185, -6.681135),
        (14.269517, 3.322569),
        (9.287053, 17.164758),
        (-8.275532, 11.485197),
        (-13.973381, 3.909095),
        (-14.81837, -12.533625),
        (-0.626194, -17.269963),
    ];
    region(points.map(|(x, y)| Point2::new(x, y)).to_vec())
}

fn params(bottom_z: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z,
        stepdown: STEP,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: 1.5 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
        blend_turns: true,
        blend_radius: None,
        links: Links { level: Link::KeepDown, transition: Some(Entry3D::Arc), ..Links::PLANAR },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// A box X9 to X13, Y-2 to Y2, from Z10 to `top`, clearance 1 mm.
fn item(top: f64) -> AvoidSpec {
    let v = |i: usize| Point3::new([9.0, 13.0][i & 1], [-2.0, 2.0][(i >> 1) & 1], [10.0, top][(i >> 2) & 1]);
    let faces = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [1, 3, 7, 5], [2, 0, 4, 6]];
    let tris = faces.iter().flat_map(|&[a, b, c, d]| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))]).collect();
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec { items: vec![AvoidItem { label: "item".into(), tris, edges: vec![] }], cutter, clearance: 1.0 }
}

/// Deepest axial engagement of any feed and its move. A move meets the
/// stock that the moves before it left.
fn deepest(t: &Toolpath) -> (f64, usize) {
    let n = (2.0 * HALF / CELL) as usize;
    let at = |i: usize| -HALF + (i as f64 + 0.5) * CELL;
    let mut h = vec![TOP; n * n];
    let mut worst = (0.0_f64, 0usize);
    for (k, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
        let mut cut: Vec<(usize, f64, bool)> = Vec::new();
        for (a, b) in m.segments3(0.002) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / 0.05).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let f = s as f64 / steps as f64;
                let (x, y, z) = (a.x + f * (b.x - a.x), a.y + f * (b.y - a.y), a.z + f * (b.z - a.z));
                let span = |c: f64| {
                    let lo = ((c - R + HALF) / CELL).floor().max(0.0) as usize;
                    lo..(((c + R + HALF) / CELL).ceil().max(0.0) as usize).min(n)
                };
                for j in span(y) {
                    cut.extend(span(x).filter_map(|i| {
                        let d = (at(i) - x).hypot(at(j) - y);
                        (d <= R).then_some((j * n + i, z, d <= R - INSET))
                    }));
                }
            }
        }
        for &(c, z, read) in &cut {
            if read && h[c] - z > worst.0 {
                worst = (h[c] - z, k);
            }
        }
        for (c, z, _) in cut {
            h[c] = h[c].min(z);
        }
    }
    worst
}

/// The four rows of the issue: 8.0, 8.0, 11.1 and 12.0 mm before the fix.
#[test]
fn a_sharp_corner_below_a_rounded_one_cuts_no_deeper_than_the_stepdown() {
    for (top, bottom) in [(30.0, 25.4), (30.0, 22.0), (25.0, 25.4), (25.0, 22.0)] {
        let t = contour_avoid(&outline(), &params(bottom), &item(top)).expect("the input of issue #8864");
        assert!(t.is_chained() && t.all_finite(), "the motion is kept");
        let (depth, k) = deepest(&t);
        let m = &t.moves[k];
        assert!(
            depth <= STEP + 1e-6,
            "item top Z {top}, Bottom Z {bottom}: move {k} from ({:.3}, {:.3}, {:.3}) to ({:.3}, {:.3}, {:.3}) cuts {depth:.3} mm, over the {STEP} mm stepdown",
            m.from.x,
            m.from.y,
            m.from.z,
            m.to.x,
            m.to.y,
            m.to.z
        );
    }
}

/// The finer reading adds no pass on a curved wall at the default
/// tolerance: two levels whose arcs are fitted apart still prove.
#[test]
fn a_curved_wall_beside_an_item_takes_one_pass_for_each_level() {
    for n in [48, 180, 720] {
        let points = (0..n).map(|i| {
            let a = f64::from(i) / f64::from(n) * std::f64::consts::TAU;
            Point2::new(15.0 * a.cos(), 15.0 * a.sin())
        });
        for top in [40.0, 31.0, 25.0] {
            let t = contour_avoid(&region(points.clone().collect()), &params(22.0), &item(top)).expect("a round pocket");
            let mut levels = std::collections::BTreeSet::new();
            for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
                levels.insert((m.to.z * 1000.0).round() as i64);
            }
            assert_eq!(levels.into_iter().collect::<Vec<_>>(), [22000, 24500, 28500, 32500], "{n} points, item top Z {top}");
        }
    }
}
