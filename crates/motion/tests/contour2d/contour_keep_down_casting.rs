//! #8553 pins: a whole-model 2D Contour with the pass link Keep down over
//! two stepped bodies in near-net castings. The base rings start at Z 6
//! (no casting stands above Z 7 in their reach), so the ring-to-ring link
//! from body to body lifts (the way between them is not proved) and dives
//! at the next ring's lead-in. That dive meets at most 1 mm of the casting:
//! it is posted, not refused, and no move of the path cuts deeper than one
//! stepdown into the stock.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_pass_floor, contour_stock_start, contour_link).
//!
//! Provenance: our own extruded manifold test meshes and a height-grid
//! reading of the path; the 2.5D Z-level rule of published machining
//! practice. No vendor material.

use camcraft_motion::approach::{KEEP_DOWN_DIVE_REFUSAL, refusal};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle, cube, slice};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, StockSolid, contour_whole_bodies};
use camcraft_motion::machining3d::Entry3D;

const TOP: f64 = 15.0;
const STEP: f64 = 3.0;
const R: f64 = 3.0;
/// Height-grid pitch (mm) and the reading's margin inside the tool radius.
const PITCH: f64 = 0.25;
const INSET: f64 = 0.05;
const LO: f64 = -45.0;
const HI: f64 = 135.0;

fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// A `boss` half width square from `step` to `top` on a `base` half width
/// square from Z 0 to `step`, centred on `(cx, cy)`: one closed shell.
fn stepped(cx: f64, cy: f64, base: f64, boss: f64, step: f64) -> Vec<Triangle> {
    let sq = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let p = |q: (f64, f64), z: f64| Point3::new(cx + q.0, cy + q.1, z);
    let (o, b) = (sq(base), sq(boss));
    let mut f = Vec::new();
    quad(&mut f, p(o[0], 0.0), p(o[3], 0.0), p(o[2], 0.0), p(o[1], 0.0));
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(&mut f, p(o[k], 0.0), p(o[n], 0.0), p(o[n], step), p(o[k], step));
        quad(&mut f, p(o[k], step), p(o[n], step), p(b[n], step), p(b[k], step));
        quad(&mut f, p(b[k], step), p(b[n], step), p(b[n], TOP), p(b[k], TOP));
    }
    quad(&mut f, p(b[0], TOP), p(b[1], TOP), p(b[2], TOP), p(b[3], TOP));
    f
}

/// The issue's input: Outside, D6, stepdown 3, pass link Keep down.
fn params(lead: Lead, transition: Option<Entry3D>, stock: StockSolid) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { pass: Link::KeepDown, transition, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: Some(stock),
    }
}

/// The stock height at `(x, y)` of the castings round bodies at `centres`:
/// a 24 x 24 boss to Top Z on a 64 x 64 base to Z 7.
fn casting_height(centres: &[(f64, f64)], x: f64, y: f64) -> f64 {
    centres.iter().fold(0.0_f64, |h, &(cx, cy)| {
        let d = (x - cx).abs().max((y - cy).abs());
        h.max(if d <= 12.0 { TOP } else if d <= 32.0 { 7.0 } else { 0.0 })
    })
}

/// The deepest axial engagement of a move of `tp` in the stock, read on a
/// height grid that each move's tool disc lowers (move index, depth). A
/// rapid counts as cutting with any engagement.
fn deepest(tp: &Toolpath, centres: &[(f64, f64)]) -> (usize, f64) {
    let n = ((HI - LO) / PITCH).ceil() as usize + 1;
    let at = |i: usize| LO + i as f64 * PITCH;
    let mut h: Vec<f64> = (0..n * n).map(|k| casting_height(centres, at(k % n), at(k / n))).collect();
    let r = R - INSET;
    let idx = |v: f64| ((v - LO) / PITCH).round().clamp(0.0, (n - 1) as f64) as usize;
    let mut worst = (usize::MAX, 0.0_f64);
    for (i, m) in tp.moves.iter().enumerate() {
        for (a, b) in m.segments3(0.01) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let (cx, cy, z) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
                let mut deep = 0.0_f64;
                for j in idx(cy - r)..=idx(cy + r) {
                    for k in idx(cx - r)..=idx(cx + r) {
                        if (at(k) - cx).hypot(at(j) - cy) <= r {
                            let c = &mut h[j * n + k];
                            deep = deep.max(*c - z);
                            *c = c.min(z);
                        }
                    }
                }
                let deep = if m.kind == MoveKind::Rapid && deep > 1e-6 { f64::INFINITY } else { deep };
                if deep > worst.1 {
                    worst = (i, deep);
                }
            }
        }
    }
    worst
}

fn run(centres: &[(f64, f64)], lead: Lead, transition: Option<Entry3D>) -> Toolpath {
    let mut part = Vec::new();
    let mut stock = Vec::new();
    let mut bodies = Vec::new();
    for &(cx, cy) in centres {
        let start = part.len();
        part.extend(stepped(cx, cy, 30.0, 10.0, 5.0));
        bodies.push(start..part.len());
        stock.extend(stepped(cx, cy, 32.0, 12.0, 7.0));
    }
    let p = params(lead, transition, StockSolid::new(stock, 0.0).expect("stock solid"));
    let top = slice::slice(&part, TOP - 1e-3).expect("top slice");
    contour_whole_bodies(&top, &part, &bodies, &p).expect("whole contour")
}

#[test]
fn a_keep_down_contour_in_near_net_castings_dives_into_at_most_one_stepdown() {
    for second in [(90.0, 30.0), (90.0, 90.0)] {
        let centres = [(0.0, 0.0), second];
        for (lead, transition) in [(Lead::Linear { length: 2.0 }, None), (Lead::Arc { radius: 2.0 }, Some(Entry3D::Arc))] {
            let tp = run(&centres, lead, transition);
            let what = format!("second body {second:?}, {lead:?}, transition {transition:?}");
            assert!(tp.all_finite() && tp.is_chained(), "{what}");
            assert!(
                !tp.notes.iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL)),
                "{what}: refused although at most 1 mm of the casting stands on the dive: {:?}",
                tp.notes
            );
            assert_eq!(refusal(&tp), None, "{what}");
            let (at, d) = deepest(&tp, &centres);
            assert!(
                d <= STEP + 0.05,
                "{what}: move {at} ({:?}) cuts {d:.3} mm deep, more than the {STEP} mm stepdown",
                tp.moves.get(at).map(|m| (m.kind, m.from, m.to))
            );
        }
    }
}

#[test]
fn a_full_block_keeps_the_keep_down_path_move_for_move() {
    // The control of the issue: with a block to Top Z over both bodies the
    // stock gives no first level below Top Z, so the path stays as the path
    // without the stock read; the block alone never opens a column.
    let block = cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(130.0, 130.0, TOP)).facets.to_vec();
    let mut part = Vec::new();
    let mut bodies = Vec::new();
    for (cx, cy) in [(0.0, 0.0), (90.0, 90.0)] {
        let start = part.len();
        part.extend(stepped(cx, cy, 30.0, 10.0, 5.0));
        bodies.push(start..part.len());
    }
    let top = slice::slice(&part, TOP - 1e-3).expect("top slice");
    let lead = Lead::Linear { length: 2.0 };
    let with = params(lead, None, StockSolid::new(block, 0.0).expect("stock solid"));
    let bare = ContourParams { stock_solid: None, ..with.clone() };
    let a = contour_whole_bodies(&top, &part, &bodies, &with).expect("with the block");
    let b = contour_whole_bodies(&top, &part, &bodies, &bare).expect("without a stock");
    assert_eq!(a, b, "a block to Top Z changes nothing");
}
