//! Provenance: issue #4303's radial finish bands (rough, finishing and
//! spring passes), pinned on a synthetic square.
//! Gate map: covers camcraft_motion::machining2d (contour_finish).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{
    BandKind, ContourFinish, ContourParams, Lead, Side, contour, contour_finish_bands, finish_feed_refusal,
    finish_schedule,
};
use camcraft_motion::machining3d::Entry3D;

const R: f64 = 3.0;

fn square() -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(40.0, 0.0),
        Point2::new(40.0, 40.0),
        Point2::new(0.0, 40.0),
    ])
    .expect("loop")])
    .expect("square")
}

fn params(side: Side, leave: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: leave,
        clearance_z: 20.0,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side,
        lead: Lead::Arc { radius: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn finish(allowance: f64, passes: u32, spring_passes: u32) -> ContourFinish {
    ContourFinish { allowance, passes, spring_passes }
}

/// The distance of a point from the square's boundary (outside or in).
fn wall_gap(p: Point2) -> f64 {
    let dx = (p.x - 20.0).abs() - 20.0;
    let dy = (p.y - 20.0).abs() - 20.0;
    if dx > 0.0 || dy > 0.0 {
        (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
    } else {
        -dx.max(dy)
    }
}

/// The pairs of planar feed moves that cross properly in XY at one depth:
/// the verifier's crossing law, read on the chords here.
fn crossings(path: &Toolpath) -> Vec<(usize, usize)> {
    let orient = |a: Point2, b: Point2, c: Point2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let cross = |(a, b): (Point2, Point2), (c, d): (Point2, Point2)| {
        let (o1, o2) = (orient(a, b, c), orient(a, b, d));
        let (o3, o4) = (orient(c, d, a), orient(c, d, b));
        o1 * o2 < -1e-12 && o3 * o4 < -1e-12
    };
    let chords: Vec<(usize, f64, (Point2, Point2))> = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
        .flat_map(|(i, m)| m.chords(0.001).into_iter().map(move |c| (i, m.to.z, c)))
        .collect();
    let mut out = Vec::new();
    for (k, &(i, z, c)) in chords.iter().enumerate() {
        for &(j, w, d) in &chords[k + 1..] {
            if i != j && (z - w).abs() < 1e-9 && cross(c, d) && !out.contains(&(i, j)) {
                out.push((i, j));
            }
        }
    }
    out
}

#[test]
fn schedule_of_the_research_example() {
    let s = finish_schedule(0.0, &finish(0.30, 2, 1)).expect("schedule");
    let kinds: Vec<BandKind> = s.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BandKind::Rough, BandKind::Finish, BandKind::Finish, BandKind::Spring]);
    let leaves: Vec<f64> = s.iter().map(|b| b.leave).collect();
    assert!((leaves[0] - 0.30).abs() < 1e-12 && (leaves[1] - 0.15).abs() < 1e-12, "{leaves:?}");
    assert_eq!(leaves[2], 0.0, "the last finishing pass stands exactly on S");
    assert_eq!(leaves[3], 0.0, "a spring pass stands on S");
}

#[test]
fn positive_stock_remains_and_zero_allowance_keeps_every_pass() {
    let s = finish_schedule(0.2, &finish(0.3, 3, 2)).expect("schedule");
    assert!((s[0].leave - 0.5).abs() < 1e-12);
    assert!((s[1].leave - 0.4).abs() < 1e-12 && (s[2].leave - 0.3).abs() < 1e-12, "{s:?}");
    assert!(s[3..].iter().all(|b| b.leave == 0.2), "the final passes stand at S: {s:?}");
    let zero = finish_schedule(0.1, &finish(0.0, 3, 1)).expect("zero allowance");
    assert_eq!(zero.len(), 5, "rough, three finishing passes and one spring pass");
    assert!(zero.iter().all(|b| b.leave == 0.1));
}

#[test]
fn refusals_name_the_field_and_value() {
    let say = |f: ContourFinish, s: f64| f.refusal(s).unwrap_or_default();
    assert!(say(finish(-0.1, 1, 0), 0.0).contains("finish allowance"));
    assert!(say(finish(f64::NAN, 1, 0), 0.0).contains("finish allowance"));
    assert!(say(finish(f64::MAX, 1, 0), f64::MAX).contains("not a finite offset"));
    assert!(say(finish(0.1, 0, 0), 0.0).contains("finishing passes must be 1 to 64, not 0"));
    assert!(say(finish(0.1, 65, 0), 0.0).contains("not 65"));
    assert!(say(finish(0.1, 1, 5), 0.0).contains("spring passes must be 0 to 4, not 5"));
    assert_eq!(ContourFinish::DEFAULT.refusal(0.0), None);
    assert!(finish_feed_refusal(Some(0.0)).is_some_and(|w| w.contains("finish feed")));
    assert!(finish_feed_refusal(Some(f64::INFINITY)).is_some());
    assert_eq!(finish_feed_refusal(None), None);
    assert_eq!(finish_feed_refusal(Some(800.0)), None);
}

fn walls_at(path: &Toolpath, feed: f64) -> Vec<f64> {
    let mut gaps: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.feed == Some(feed) && m.from.z == m.to.z)
        .filter(|m| (m.from.x - m.to.x).abs() > 10.0 || (m.from.y - m.to.y).abs() > 10.0)
        .map(|m| wall_gap(Point2::new(m.to.x, m.to.y)))
        .collect();
    gaps.sort_by(f64::total_cmp);
    gaps.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    gaps
}

#[test]
fn each_band_is_a_fresh_contour_at_its_offset_and_feed() {
    for side in [Side::Outside, Side::Inside] {
        let p = params(side, 0.0);
        let f = finish(0.30, 2, 1);
        let path = contour_finish_bands(&square(), None, &p, &f, Some(600.0)).expect("bands");
        // The rough band is the single contour at S + A: the other bands'
        // rings stand on its material side, out of its leads' way.
        let mut rp = p.clone();
        rp.stock_to_leave = 0.30;
        let rough_one = contour(&square(), &rp).expect("rough alone");
        let n = rough_one.moves.len();
        assert_eq!(path.moves[..n], rough_one.moves[..], "{side:?}: the rough band is a fresh contour");
        // A later band's leads are fenced off the other bands' rings: no
        // feed crosses another at a shared depth (the verifier's law).
        assert_eq!(crossings(&path), Vec::new(), "{side:?}: {:?}", path.notes);
        // The rough wall rides 0.30 + r off the square, the finishing
        // walls 0.15 + r and r, on both sides by the same formula.
        let rough = walls_at(&path, 1000.0);
        assert_eq!(rough.len(), 1, "{side:?}: one rough offset: {rough:?}");
        assert!((rough[0] - (R + 0.30)).abs() < 1e-6, "{side:?}: {rough:?}");
        let fin = walls_at(&path, 600.0);
        assert_eq!(fin.len(), 2, "{side:?}: two finish offsets: {fin:?}");
        assert!((fin[0] - R).abs() < 1e-6 && (fin[1] - (R + 0.15)).abs() < 1e-6, "{side:?}: {fin:?}");
    }
}

#[test]
fn the_tool_rises_to_clearance_between_bands_and_spring_passes_remain() {
    let p = params(Side::Outside, 0.0);
    let path = contour_finish_bands(&square(), None, &p, &finish(0.30, 2, 1), None).expect("bands");
    let one = contour(&square(), &p).expect("one");
    // Without an override every band cuts at the wall feed.
    assert_eq!(walls_at(&path, p.feed).len(), 3, "the 0.30, 0.15 and 0 offsets, all at the wall feed");
    // Each traverse between two bands runs at the clearance plane.
    let deep = |m: &Move| m.from.z.min(m.to.z) < p.clearance_z - 1e-9;
    for w in path.moves.windows(2) {
        if w[0].kind == MoveKind::Rapid && w[1].kind == MoveKind::Rapid {
            let xy = (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y);
            if xy > 1.0 {
                assert!(!deep(&w[1]), "a traverse below clearance: {:?}", w[1]);
            }
        }
    }
    // At the deepest level the final offset is cut twice: by the last
    // finishing pass and by the spring pass.
    let bottom_final = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - p.bottom_z).abs() < 1e-9)
        .filter(|m| (m.from.x - m.to.x).abs() > 10.0 && (wall_gap(Point2::new(m.to.x, m.to.y)) - R).abs() < 1e-6)
        .count();
    let per_ring = one
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - p.bottom_z).abs() < 1e-9)
        .filter(|m| (m.from.x - m.to.x).abs() > 10.0)
        .count();
    assert_eq!(bottom_final, 2 * per_ring, "the final wall is cut by the last finishing pass and the spring pass");
}

#[test]
fn the_band_join_traverses_at_clearance_before_diving_at_the_origin() {
    fn rectangle(x: f64, y: f64) -> Region {
        Region::new(vec![Loop::new(vec![
            Point2::new(x, y),
            Point2::new(x + 30.0, y),
            Point2::new(x + 30.0, y + 30.0),
            Point2::new(x, y + 30.0),
        ])
        .expect("loop")])
        .expect("rectangle")
    }

    let mut p = params(Side::Inside, 0.0);
    p.lead = Lead::None;
    p.links.approach.plunge_height = 1.0;
    let centre = rectangle(0.0, 0.0).offset(-R).expect("tool centre region");
    let dive = camcraft_motion::entry::dive_room(&centre, 0.0).expect("dive site");
    let region = rectangle(-dive.x, -dive.y);
    let path = contour_finish_bands(&region, None, &p, &finish(0.3, 1, 0), None).expect("bands");

    let rapid = |m: &Move| m.kind == MoveKind::Rapid;
    let same_xy = |m: &Move| m.from.x == m.to.x && m.from.y == m.to.y;
    for m in path.moves.iter().filter(|m| rapid(m) && m.from.z == p.clearance_z) {
        assert!(same_xy(m) || m.to.z == p.clearance_z, "rapid leaves clearance during XY travel: {m:?}");
    }
    assert!(
        path.moves.windows(2).any(|w| {
            let traverse = &w[0];
            let descent = &w[1];
            rapid(traverse)
                && !same_xy(traverse)
                && traverse.from.z == p.clearance_z
                && traverse.to == descent.from
                && rapid(descent)
                && same_xy(descent)
                && descent.from.x == 0.0
                && descent.from.y == 0.0
                && descent.from.z == p.clearance_z
                && descent.to.z < p.clearance_z
        }),
        "the tool traverses to the origin at clearance and then descends"
    );
}

#[test]
fn work_bound_and_a_collapsed_band_refuse_the_operation() {
    let mut p = params(Side::Outside, 0.0);
    p.stepdown = 0.0001;
    let err = contour_finish_bands(&square(), None, &p, &finish(0.3, 64, 4), None).expect_err("over the bound");
    assert!(err.to_string().contains("pass bound"), "{err}");
    // A bore that holds the final pass but not the rough one: refused,
    // with the band named.
    let bore = Region::new(vec![Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(6.2, 0.0),
        Point2::new(6.2, 6.2),
        Point2::new(0.0, 6.2),
    ])
    .expect("loop")])
    .expect("bore");
    let mut q = params(Side::Inside, 0.0);
    q.lead = Lead::None;
    let err = contour_finish_bands(&bore, None, &q, &finish(0.5, 1, 0), None).expect_err("rough band collapses");
    assert!(err.to_string().contains("rough band 1 of 2"), "{err}");
}
