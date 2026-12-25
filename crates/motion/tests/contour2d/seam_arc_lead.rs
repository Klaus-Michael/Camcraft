//! A shrunk arc lead may not cross its own ring (#6234): on a pocket
//! whose rounded corners leave the cutter center a tight corner arc,
//! the automatic seam lands on that arc, the lead law shrinks the 1 mm
//! arc lead to 0.125 mm, and the shrunk arc - within the room's slack -
//! cut across the ring's own closing arc: two feeds crossing in XY at
//! one depth. The oracle is the verifier's own crossing law.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour,
//! lead_fit), camcraft_motion::verify.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::verify::crossed_pairs;

/// A `w` x `h` pocket outline with corner fillets of radius `rc`, each
/// fillet tessellated into `n` chords (a made-up part).
fn rounded(w: f64, h: f64, rc: f64, n: usize) -> Vec<Point2> {
    let corners = [(w - rc, rc, -90.0), (w - rc, h - rc, 0.0), (rc, h - rc, 90.0), (rc, rc, 180.0_f64)];
    let mut v = Vec::new();
    for (cx, cy, a0) in corners {
        for k in 0..=n {
            let a = (a0 + 90.0 * k as f64 / n as f64).to_radians();
            v.push(Point2::new(cx + rc * a.cos(), cy + rc * a.sin()));
        }
    }
    v
}

/// `pts` turned `deg` degrees about Z (the work frame turn of the report).
fn turned(pts: &[Point2], deg: f64) -> Vec<Point2> {
    let (s, c) = deg.to_radians().sin_cos();
    pts.iter().map(|q| Point2::new(q.x * c - q.y * s, q.x * s + q.y * c)).collect()
}

fn params(tool: f64, climb: bool) -> ContourParams {
    ContourParams {
        tool_diameter: tool,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb,
        side: Side::Inside,
        lead: Lead::Arc { radius: 1.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn a_shrunk_arc_lead_at_a_tight_corner_seam_does_not_cross_its_ring() {
    // Before the fix: 30 x 20 pocket, R3.2 corners in 3 chords, Ø6 tool,
    // climb - the lead shrank to 0.125 mm and crossed the ring's closing
    // arc (moves [3, 21]); R4 corners with Ø8 likewise ([3, 17]); a finer
    // 12-chord R3.2 corner on a 40 x 25 pocket shrank it to 0.0625 mm.
    // After it: no size crosses there, so the ring starts mid-run on a
    // straight wall instead (the lead room's reseat), named in the notes.
    let cases = [(30.0, 20.0, 3.2, 3, 6.0), (30.0, 20.0, 4.0, 3, 8.0), (40.0, 25.0, 3.2, 12, 6.0)];
    for (w, h, rc, n, tool) in cases {
        for deg in [0.0, -90.0, 90.0] {
            for climb in [true, false] {
                let lp = Loop::new(turned(&rounded(w, h, rc, n), deg)).unwrap();
                let region = Region::new(vec![lp]).unwrap();
                let t = contour(&region, &params(tool, climb)).unwrap();
                let crossed = crossed_pairs(&t, 0.01);
                assert!(
                    crossed.is_empty(),
                    "{w}x{h} R{rc}/{n} Ø{tool} turned {deg} climb {climb}: feeds cross {crossed:?}\nnotes {:?}",
                    t.notes
                );
                assert!(t.notes.iter().any(|m| m.starts_with("lead:")), "the moved or shrunk lead is named: {:?}", t.notes);
            }
        }
    }
}
