//! #6555 (S2): pins of the box the level read takes - each move grown by
//! the tool's radius, an XY arc's whole circle, no box for no move.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

fn bounds(r: &Region) -> (Point2, Point2) {
    r.bounds().expect("bounds")
}

#[test]
fn the_swept_box_holds_each_move_grown_by_the_tool_radius() {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
    b.push(MoveKind::Feed, Point3::new(10.0, 4.0, 5.0), Some(100.0));
    let (lo, hi) = bounds(&rect(swept_bounds(&b.finish(), 2.0).expect("bounds")).expect("a box"));
    assert_eq!((lo.x, lo.y, hi.x, hi.y), (-2.0, -2.0, 12.0, 6.0));
}

#[test]
fn an_xy_arc_counts_its_whole_circle_and_no_move_gives_no_box() {
    let mut b = PathBuilder::new(Point3::new(10.0, 0.0, 5.0));
    b.push_arc(MoveKind::Feed, Point3::new(-10.0, 0.0, 5.0), Some(100.0), Point2::new(0.0, 0.0), true);
    let path = b.finish();
    assert!(path.moves.iter().any(|m| m.arc.is_some()), "the half circle stays an arc");
    let (lo, hi) = bounds(&rect(swept_bounds(&path, 1.0).expect("bounds")).expect("a box"));
    assert!(hi.y >= 11.0 - 1e-9 && lo.y <= -11.0 + 1e-9, "the bulge counts: {lo:?} {hi:?}");
    assert!(swept_bounds(&Toolpath::new(Vec::new()), 1.0).is_err());
}

/// A 100 x 100 stock to Z47, cut ahead to Z36.5 everywhere but (with
/// `strip`) the band X20..22, which stands at Z47.
fn fixture(strip: bool) -> (Vec<Triangle>, PriorCell) {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
    let mut g = crate::stock_sim::Dexel::block(-50.0, -50.0, 50.0, 50.0, 36.5, 0.5).expect("grid");
    let mut y = -49.75;
    while strip && y < 50.0 {
        for x in [20.25, 20.75, 21.25, 21.75] {
            let k = g.col(Point2::new(x, y)).expect("a cell");
            g.set(k, 47.0);
        }
        y += 0.5;
    }
    (stock, PriorCell::of_grids(Some(g), None))
}

fn feed_to(x: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 36.0));
    b.push(MoveKind::Feed, Point3::new(x, 0.0, 36.0), Some(100.0));
    b.finish()
}

/// A replan with the lowered top can reach further
/// than the first plan (a wall-arc entry from a lower first level has a
/// longer chord: 7.60 to 8.93 mm in a measured case). The replan is
/// kept only inside the first plan's box, or when a read over both boxes
/// gives the same top; else the arm keeps its first plan and raw top.
#[test]
fn a_replan_past_the_first_box_is_kept_only_when_a_read_over_both_agrees() {
    let (stock, mut prior) = fixture(true);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: 3.0, doubt: None,
    };
    let first = feed_to(10.0); // box X-3..13: all cut to Z36.5
    let run = |prior: &mut PriorCell, to: f64, notes: &mut Vec<String>| {
        ls.reread(prior, notes, Some(47.0), &first, |st, _| {
            assert_eq!(st, Some(36.5), "the replan takes the laid top");
            Ok::<_, ()>(feed_to(to))
        }, |p| p)
        .expect("plans")
        .map(|p| p.moves[0].to.x)
    };
    let mut notes = Vec::new();
    assert_eq!(run(&mut prior, 9.0, &mut notes), Some(9.0), "inside the first box: kept");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(run(&mut prior, 18.0, &mut notes), None, "past the box onto the uncut strip: the first plan stands");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0], "Stock at start: the second plan leaves the first read box and reaches standing stock - the levels start from the raw stock top Z47.000");
    let (stock, mut prior) = fixture(false);
    let ls2 = LevelStock { declared: Some(&stock), part: &stock, ..ls };
    let mut notes = Vec::new();
    let kept = ls2.reread(&mut prior, &mut notes, Some(47.0), &first, |_, _| Ok::<_, ()>(feed_to(18.0)), |p| p).expect("plans");
    assert!(kept.is_some() && notes.is_empty(), "past the box over cut stock: a read over both agrees: {notes:?}");
}

#[test]
fn vertical_arc_boxes_cover_the_radius_on_the_in_plane_axis() {
    for (plane, from, to, expected) in [
        (ArcPlane::Xz, Point3::new(13.0, 20.0, 5.0), Point3::new(10.0, 20.0, 2.0), (6.0, 19.0, 14.0, 21.0)),
        (ArcPlane::Yz, Point3::new(20.0, 13.0, 5.0), Point3::new(20.0, 10.0, 2.0), (19.0, 6.0, 21.0, 14.0)),
    ] {
        let arc = Move::new(MoveKind::Feed, from, to, Some(100.0)).with_arc_in(Point2::new(10.0, 5.0), true, plane);
        assert!(arc.arc.is_some());
        let (lo, hi) = swept_bounds(&Toolpath::new(vec![arc]), 1.0).expect("vertical arc bounds");
        assert_eq!((lo.x, lo.y, hi.x, hi.y), expected, "{plane:?}");
    }
}

#[test]
fn an_unbounded_arc_is_named_in_both_plans() {
    let (stock, mut prior) = fixture(false);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: 3.0, doubt: None,
    };
    let plain = feed_to(10.0);
    let mut broken = plain.clone();
    broken.moves[0].arc = Some(crate::cl::ArcMove { center: Point2::new(f64::NAN, 0.0), ccw: true, plane: ArcPlane::Xy });
    for (first, again) in [(&broken, &plain), (&plain, &broken)] {
        let mut notes = Vec::new();
        let kept = ls.reread(&mut prior, &mut notes, Some(47.0), first, |_, _| Ok::<_, ()>(again.clone()), |p| p).expect("plans");
        assert!(kept.is_none());
        assert_eq!(notes, ["Stock at start: the toolpath contains an arc whose sweep cannot be bounded - the levels start from the raw stock top Z47.000"]);
    }
}

#[test]
fn a_clear_band_cannot_drop_the_level_when_either_sweep_reaches_stock() {
    let (stock, mut prior) = fixture(true);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: 3.0, doubt: None,
    };
    let band = rect((Point2::new(-4.0, -4.0), Point2::new(13.0, 4.0))).expect("band");
    assert_eq!(ls.remaining(&band, &mut prior), Some(36.5));
    for (first, again) in [(18.0, 10.0), (10.0, 18.0)] {
        let mut notes = Vec::new();
        let kept = ls.reread_rings(&mut prior, &mut notes, Some(47.0), &feed_to(first), Some(&band), |_, _| {
            Ok::<_, ()>(feed_to(again))
        }).expect("plans");
        assert!(kept.is_none(), "X{first} to X{again}: the raw plan must stand");
    }
}

#[test]
fn a_clear_band_cannot_drop_the_level_when_only_a_rapid_link_reaches_stock() {
    let (stock, mut prior) = fixture(true);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: 3.0, doubt: None,
    };
    let band = rect((Point2::new(-4.0, -4.0), Point2::new(14.0, 4.0))).expect("band");
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 36.5));
    b.push(MoveKind::Feed, Point3::new(10.0, 0.0, 36.5), Some(100.0));
    b.push(MoveKind::Rapid, Point3::new(30.0, 0.0, 36.5), None);
    b.push(MoveKind::Feed, Point3::new(40.0, 0.0, 36.5), Some(100.0));
    let path = b.finish();
    assert_eq!(ls.remaining(&band, &mut prior), Some(36.5));
    let far_feed = rect((Point2::new(27.0, -3.0), Point2::new(43.0, 3.0))).expect("far feed box");
    assert_eq!(ls.remaining(&far_feed, &mut prior), Some(36.5));
    let kept = ls.reread_rings(&mut prior, &mut Vec::new(), Some(47.0), &path, Some(&band), |_, _| {
        Ok::<_, ()>(path.clone())
    }).expect("plans");
    assert!(kept.is_none(), "the rapid crosses the standing strip, so the raw top must stand");
}

#[test]
fn a_clear_band_cannot_drop_the_level_when_an_arc_reaches_past_its_chord() {
    let stock = crate::geometry::cube(Point3::new(-0.25, 0.85, 0.0), Point3::new(0.25, 1.15, 47.0)).facets.to_vec();
    let mut grid = crate::stock_sim::Dexel::block(-0.25, 0.85, 0.25, 1.15, 36.5, 0.002).expect("grid");
    let standing = Point2::new(0.001, 1.099);
    grid.set(grid.col(standing).expect("standing cell"), 47.0);
    let mut prior = PriorCell::of_grids(Some(grid), None);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: 0.1, doubt: None,
    };
    let chord_y = 0.99_f64.sqrt();
    let mut b = PathBuilder::new(Point3::new(0.1, chord_y, 36.5));
    b.push_arc(MoveKind::Feed, Point3::new(-0.1, chord_y, 36.5), Some(100.0), Point2::new(0.0, 0.0), true);
    let path = b.finish();
    let chords = path.moves[0].chords(0.01);
    let &[(a, b)] = chords.as_slice() else { panic!("the short arc must have one chord") };
    let chord_sweep = crate::machining2d::capsule_region(a, b, ls.tool_r).expect("chord sweep");
    let band = rect((Point2::new(-0.21, 0.89), Point2::new(0.21, 1.0955))).expect("clear band");
    assert_eq!(ls.remaining(&band, &mut prior), Some(36.5));
    assert_eq!(ls.remaining(&chord_sweep, &mut prior), Some(36.5));
    assert!(standing.x.hypot(standing.y - 1.0) < ls.tool_r, "the arc apex reaches the standing cell");
    let kept = ls.reread_rings(&mut prior, &mut Vec::new(), Some(47.0), &path, Some(&band), |_, _| {
        Ok::<_, ()>(path.clone())
    }).expect("plans");
    assert!(kept.is_none(), "the arc reaches standing stock past the chord, so the raw top must stand");
}
