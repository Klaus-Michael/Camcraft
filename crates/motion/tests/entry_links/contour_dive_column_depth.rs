//! #8399: a "Do not touch" item below the first level changes the free room
//! of a pocket from one level to the next. The dive of an inside 2D Contour
//! with entry Plunge then went to a place that no level above had cut, and
//! the plunge and the feed to the ring cut two or more stepdowns deep.
//!
//! Each case measures the axial engagement of each move, the plunges
//! included, on a height grid that the moves before it have cut.
//!
//! Gate map (#8399): covers camcraft_motion::machining2d (contour_bore).
//! Provenance: the input of issue #8399, our own test; no vendor material.

use camcraft_motion::approach::{Approach, refusal};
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
const FLOOR: f64 = 24.0;
const STEPDOWN: f64 = 4.0;
const R: f64 = 3.0;
const CELL: f64 = 0.4;
/// Half the side of the grid; the pocket is 40 x 40 at the origin.
const HALF: f64 = 24.0;

fn pocket() -> Region {
    let q = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(q.to_vec()).unwrap()]).unwrap()
}

/// An upright prism over the corners `q` (counter-clockwise).
fn prism(q: &[(f64, f64)], lo: f64, hi: f64) -> Vec<Triangle> {
    let p = |i: usize, z: f64| Point3::new(q[i % q.len()].0, q[i % q.len()].1, z);
    let mut out = Vec::new();
    for i in 0..q.len() {
        out.push(Triangle::new(p(i, lo), p(i + 1, lo), p(i + 1, hi)));
        out.push(Triangle::new(p(i, lo), p(i + 1, hi), p(i, hi)));
    }
    for i in 1..q.len() - 1 {
        out.push(Triangle::new(p(0, hi), p(i, hi), p(i + 1, hi)));
        out.push(Triangle::new(p(0, lo), p(i + 1, lo), p(i, lo)));
    }
    out
}

fn spec(tris: Vec<Triangle>) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 });
    AvoidSpec { items: vec![AvoidItem { label: "pin".into(), tris, edges: vec![] }], cutter, clearance: 1.0 }
}

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: FLOOR,
        stepdown: STEPDOWN,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 2.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { level: Link::Auto, transition: None, approach: Approach { tool_flute: 25.0, ..Approach::DEFAULT }, ..Links::PLANAR },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The deepest axial engagement of a move that is not a rapid, with its
/// index.
fn deepest(t: &Toolpath) -> (f64, usize) {
    let n = (2.0 * HALF / CELL) as usize;
    let at = |i: usize| (i as f64 + 0.5) * CELL - HALF;
    let mut h = vec![TOP; n * n];
    let mut worst = (0.0, 0);
    let r = R - 0.05;
    for (k, m) in t.moves.iter().enumerate() {
        let mut cut: Vec<(usize, f64)> = Vec::new();
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let f = s as f64 / steps as f64;
                let (x, y, z) = (a.x + f * (b.x - a.x), a.y + f * (b.y - a.y), a.z + f * (b.z - a.z));
                if z >= TOP {
                    continue;
                }
                let range = |v: f64| (((v - R + HALF) / CELL).floor().max(0.0) as usize)..(((v + R + HALF) / CELL).ceil().max(0.0) as usize).min(n);
                for j in range(y) {
                    for i in range(x) {
                        if (at(i) - x).hypot(at(j) - y) <= r {
                            cut.push((j * n + i, z));
                        }
                    }
                }
            }
        }
        for &(c, z) in &cut {
            assert!(m.kind != MoveKind::Rapid || h[c] <= z + 1e-6, "move {k} is a rapid in the material: {m:?}");
            if h[c] - z > worst.0 {
                worst = (h[c] - z, k);
            }
        }
        for (c, z) in cut {
            h[c] = h[c].min(z);
        }
    }
    worst
}

fn check(t: &Toolpath, what: &str, bad: &mut Vec<String>) {
    if let Some(why) = refusal(t) {
        bad.push(format!("{what}: {why}"));
    }
    let (d, k) = deepest(t);
    if d > STEPDOWN + 1e-6 {
        let m = &t.moves[k];
        bad.push(format!("{what}: move {k} of {} ({:?}) cuts {d:.3} mm: ({:.3}, {:.3}, {:.3}) to ({:.3}, {:.3}, {:.3})", t.moves.len(), m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z));
    }
}

/// The item of each case: the pin of the issue, a triangle, and an item
/// outside the pocket. Each is lower than the first level.
fn items() -> Vec<(&'static str, Vec<Triangle>)> {
    vec![
        ("the pin of the issue", prism(&[(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)], FLOOR, 30.0)),
        ("a triangle", prism(&[(-3.0, -3.0), (4.0, -2.0), (0.0, 4.0)], FLOOR, 30.0)),
        ("a pin off the centre", prism(&[(4.0, 3.0), (8.0, 3.0), (8.0, 7.0), (4.0, 7.0)], FLOOR, 27.0)),
        ("an item outside the pocket", prism(&[(26.0, -4.0), (32.0, -4.0), (32.0, 4.0), (26.0, 4.0)], FLOOR, 30.0)),
    ]
}

#[test]
fn a_dive_that_moves_at_a_lower_level_cuts_one_stepdown() {
    let mut bad = Vec::new();
    for (what, tris) in items() {
        for lead in [Lead::None, Lead::Linear { length: 5.0 }, Lead::Arc { radius: 3.0 }] {
            for level in [Link::Auto, Link::Clearance, Link::KeepDown] {
                for transition in [None, Some(Entry3D::Ramp), Some(Entry3D::Helix), Some(Entry3D::Arc)] {
                    let mut p = ContourParams { lead, ..params() };
                    (p.links.level, p.links.transition) = (level, transition);
                    let what = format!("{what}, {lead:?}, {level:?}, transition {transition:?}");
                    match contour_avoid(&pocket(), &p, &spec(tris.clone())) {
                        Ok(t) => check(&t, &what, &mut bad),
                        Err(e) => bad.push(format!("{what}: refused: {e:?}")),
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
}

/// The other entries place their descent in the same room of each level.
#[test]
fn the_other_entries_cut_one_stepdown_beside_an_item() {
    let mut bad = Vec::new();
    for (what, tris) in items() {
        for lead in [Lead::None, Lead::Linear { length: 5.0 }] {
            for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
                for transition in [None, Some(Entry3D::Plunge)] {
                    let mut p = ContourParams { lead, entry, ..params() };
                    p.links.transition = transition;
                    let what = format!("{what}, {lead:?}, entry {entry:?}, transition {transition:?}");
                    match contour_avoid(&pocket(), &p, &spec(tris.clone())) {
                        Ok(t) => check(&t, &what, &mut bad),
                        Err(e) => bad.push(format!("{what}: refused: {e:?}")),
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} inputs\n{}", bad.len(), bad.join("\n"));
}

/// The control: with no item the dive stays in one column.
#[test]
fn with_no_item_each_dive_stays_in_its_column() {
    let mut bad = Vec::new();
    check(&contour(&pocket(), &params()).expect("no item"), "no item", &mut bad);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
