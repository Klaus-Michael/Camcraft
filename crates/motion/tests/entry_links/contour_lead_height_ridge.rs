//! #8367: the vertical lead-in height of a 2D Contour leaves no ridge under
//! the lead-in that a deeper level's flat lead-in, or its rapid, then meets.
//!
//! Provenance: our own axial engagement check on a height grid; no vendor
//! material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_avoid_emit, contour_step, contour_entry_arc, contour_wall_ramp, lead_ext).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const TOP: f64 = 36.5;
const STEP: f64 = 4.0;

fn part() -> Region {
    let pts = [(0.0, 0.0), (60.0, 0.0), (60.0, 60.0), (0.0, 60.0)];
    Region::new(vec![Loop::new(pts.map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap()]).unwrap()
}

/// The input of the issue: Bottom Z 21.5, so the levels are 32.5, 28.5,
/// 24.5 and 21.5.
fn params(entry: Entry3D, transition: Option<Entry3D>, level: Link, lead: Lead, lead_height: f64) -> ContourParams {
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
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level,
            transition,
            approach: Approach { center_cutting: true, lead_height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// An island far enough inside the part that it never clips the ring: the
/// path goes through the "Do not touch" emitter with the same moves.
fn island() -> AvoidSpec {
    let v = |i: usize| Point3::new([10.0, 20.0][i & 1], [10.0, 20.0][(i >> 1) & 1], [20.0, 42.0][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let tris = [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat();
    AvoidSpec {
        items: vec![AvoidItem { label: "island".into(), tris, edges: vec![] }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 25.0,
            shank_radius: 3.0,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

/// The deepest bite of the feeds and of the rapids (mm, with the move's
/// index), 0.05 mm inside the tool radius on a grid of `cell` mm.
fn bites(t: &Toolpath, cell: f64) -> [(f64, usize); 2] {
    let r = 3.0 - 0.05;
    let (x0, y0, n) = (-25.0, -25.0, (110.0 / cell) as usize);
    let mut top = vec![TOP; n * n];
    let mut worst = [(0.0_f64, 0_usize); 2];
    for (idx, m) in t.moves.iter().enumerate() {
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
                let span = |c: f64, o: f64| (((c - r - o) / cell).floor().max(0.0) as usize, (((c + r - o) / cell).ceil() as usize).min(n - 1));
                let ((i0, i1), (j0, j1)) = (span(px, x0), span(py, y0));
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let (cx, cy) = (x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            if *h - pz > worst[slot].0 {
                                worst[slot] = (*h - pz, idx);
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

fn stands_down(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.contains("the vertical lead-in height stands down above a level entered by"))
}

fn assert_safe(label: &str, t: &Toolpath) {
    let [feed, rapid] = bites(t, 0.4);
    assert!(feed.0 <= STEP + 1e-3, "{label}: move {} cut {:.3} mm deep; notes {:?}", feed.1, feed.0, t.notes);
    assert!(rapid.0 <= 1e-3, "{label}: rapid {} went {:.3} mm into stock; notes {:?}", rapid.1, rapid.0, t.notes);
}

/// The issue's input: the lead-in of the second level cut 5.333 mm.
#[test]
fn an_arc_transition_under_a_lead_height_cuts_at_most_one_stepdown() {
    let p = params(Entry3D::Plunge, Some(Entry3D::Arc), Link::Clearance, Lead::Linear { length: 5.0 }, 2.0);
    let t = contour(&part(), &p).unwrap();
    let [feed, rapid] = bites(&t, 0.15);
    assert!(feed.0 <= STEP + 1e-3 && rapid.0 <= 1e-3, "feed {feed:?}, rapid {rapid:?}");
    assert!(stands_down(&t), "the dropped lead height is named: {:?}", t.notes);
}

/// Each transition that lands on the cut plane, through both emitters. The
/// ramp and the helix (a ramp on the wall side) rapided 0.2 mm into the
/// ridge from a height of 3.5 mm.
#[test]
fn no_transition_meets_the_ridge_of_a_lead_height() {
    let (part, avoid) = (part(), island());
    for transition in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
        for level in [Link::Clearance, Link::KeepDown] {
            for lead in [Lead::Linear { length: 1.5 }, Lead::Linear { length: 5.0 }, Lead::Arc { radius: 3.0 }] {
                for height in [0.5, 3.5, 6.0] {
                    let p = params(Entry3D::Plunge, Some(transition), level, lead, height);
                    for (word, t) in [("plain", contour(&part, &p)), ("avoid", contour_avoid(&part, &p, &avoid))] {
                        let t = t.unwrap();
                        let label = format!("{word} {transition:?} {level:?} {lead:?} height {height}");
                        assert_safe(&label, &t);
                        assert!(stands_down(&t), "{label}: not named: {:?}", t.notes);
                    }
                }
            }
        }
    }
}

/// The planes that the straight dives stop at.
fn dive_ends(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect()
}

/// Where each level dives, the height rides on every level, as before.
#[test]
fn a_plunge_transition_keeps_the_lead_height_on_every_level() {
    let (part, avoid) = (part(), island());
    for transition in [None, Some(Entry3D::Plunge)] {
        let p = params(Entry3D::Plunge, transition, Link::Clearance, Lead::Linear { length: 5.0 }, 2.0);
        for t in [contour(&part, &p).unwrap(), contour_avoid(&part, &p, &avoid).unwrap()] {
            assert_safe("plunge", &t);
            assert!(!stands_down(&t), "{:?}", t.notes);
            let ends = dive_ends(&t);
            for z in [32.5, 28.5, 24.5, 21.5] {
                assert!(ends.iter().any(|e| (e - (z + 2.0)).abs() < 1e-9), "no dive stops 2 mm over Z{z}: {ends:?}");
            }
        }
    }
}

/// A tabbed level is always entered by a dive, so the level above it keeps
/// its height: the tabs end at Z32.5, so each level below it has them.
#[test]
fn a_level_above_a_tabbed_level_keeps_its_lead_height() {
    let mut p = params(Entry3D::Plunge, Some(Entry3D::Arc), Link::Clearance, Lead::Linear { length: 5.0 }, 2.0);
    (p.tab_count, p.tab_height) = (2, 11.0);
    let t = contour(&part(), &p).unwrap();
    assert_safe("tabbed", &t);
    assert!(!stands_down(&t), "{:?}", t.notes);
    assert!(dive_ends(&t).iter().any(|e| (e - 34.5).abs() < 1e-9), "{:?}", dive_ends(&t));
}
