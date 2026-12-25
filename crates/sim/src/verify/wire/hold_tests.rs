//! The hold law (#539): a freed piece with nothing holding it is
//! refused, a stated capture lets it drop, and a tabbed cut holds the
//! slug through its main cut and frees it in the cut-off.
//! Provenance: our own fixtures.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.2;

fn square(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn walk(start: Point2, pts: &[(f64, f64)]) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    for &(x, y) in pts {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn job(tp: &Toolpath, cutoff_from: Option<usize>, capture: bool) -> WireVerdict {
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: square(5.0), stock: Some(square(15.0)) }).collect();
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side: CutSide::Die,
        start: Some(Point2::new(0.0, 0.0)),
        sections,
        cutoff_from,
        capture,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

const H: f64 = 5.0 - K;

/// The closed die cut, untabbed.
fn closed() -> Vec<(f64, f64)> {
    vec![(-H, 0.0), (-H, -H), (H, -H), (H, H), (-H, H), (-H, 0.0), (0.0, 0.0)]
}

/// The main cut leaving one tab on the top side between X-1 and X1
/// (a 2 mm gap: a 1.6 mm bridge), then the cut-off across it.
fn tabbed() -> (Vec<(f64, f64)>, usize) {
    let main = vec![
        (-H, 0.0), (-H, -H), (H, -H), (H, H), (1.0, H),
        (H, H), (H, -H), (-H, -H), (-H, 0.0), (-H, H), (-1.0, H),
        (-H, H), (-H, 0.0), (0.0, 0.0),
    ];
    let m = main.len();
    let mut all = main;
    all.extend([(-H, 0.0), (-H, H), (-1.0, H), (1.0, H), (-1.0, H), (-H, H), (-H, 0.0), (0.0, 0.0)]);
    (all, m)
}

#[test]
fn an_unheld_slug_is_refused_unless_captured() {
    let o = Point2::new(0.0, 0.0);
    let tp = walk(o, &closed());
    let v = job(&tp, None, false);
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::Unsupported { .. })).expect("unsupported");
    assert!(f.describe().contains("drops unsupported") && f.describe().contains("state tabs"), "{}", f.describe());
    let v = job(&tp, None, true);
    assert!(v.findings.is_empty() && v.captured && !v.held, "{v:?}");
}

#[test]
fn tabs_hold_the_slug_until_the_cut_off_frees_it() {
    let o = Point2::new(0.0, 0.0);
    let (pts, m) = tabbed();
    let tp = walk(o, &pts);
    let v = job(&tp, Some(m), false);
    assert!(v.findings.is_empty(), "{:?}", v.findings);
    assert!(v.held && !v.captured, "{v:?}");
    assert_eq!(v.slugs.len(), 1, "the cut-off frees the slug: {:?}", v.slugs);
    assert!(v.slugs[0].product_area < SLUG_AREA_TOL, "{:?}", v.slugs);
    // A "tabbed" path whose main cut already closes: the tabs hold nothing.
    let mut shut = closed();
    let n = shut.len();
    shut.extend(closed());
    let v = job(&walk(o, &shut), Some(n), false);
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { .. })).expect("not held");
    assert!(f.describe().contains("the tabs do not hold it"), "{}", f.describe());
}

/// The main cut's boundary is exact (M3 on PR #1158): its last move is
/// judged with it, the cut-off's first move is not. Case A's main cut
/// closes the gap on its LAST move, so the tabs hold nothing; case B's
/// main cut stops one move short and the cut-off's FIRST move closes
/// it, so the tabs hold. Reading one point less misses A's closing
/// move; one point more takes B's cut-off move into the main cut.
#[test]
fn the_main_cut_ends_on_its_own_last_move() {
    let o = Point2::new(0.0, 0.0);
    // A: lead in, round the square, the last main move shuts the left side.
    let main = [(-H, 0.0), (-H, -H), (H, -H), (H, H), (-H, H), (-H, 0.0)];
    let mut pts = main.to_vec();
    pts.push((0.0, 0.0));
    let v = job(&walk(o, &pts), Some(main.len()), false);
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { .. }));
    assert!(f.is_some() && !v.held, "the last main move closes the cut: {v:?}");
    // B: the main cut leaves the left side's upper half; the cut-off shuts it.
    let main = [(-H, 0.0), (-H, -H), (H, -H), (H, H), (-H, H)];
    let mut pts = main.to_vec();
    pts.extend([(-H, 0.0), (0.0, 0.0)]);
    let v = job(&walk(o, &pts), Some(main.len()), false);
    assert!(v.findings.is_empty(), "the cut-off's first move is not the main cut's: {:?}", v.findings);
    assert!(v.held && v.slugs.len() == 1, "{v:?}");
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop");
    Region::new(vec![l]).expect("region")
}

/// A tabbed punch cut on `stock`: lead in from `start`, the main cut
/// `main`, then the tab cut-off `cutoff`.
fn tabbed_punch(start: (f64, f64), main: &[(f64, f64)], cutoff: &[(f64, f64)], part: &Region, stock: &Region) -> WireVerdict {
    let mut pts = main.to_vec();
    pts.extend_from_slice(cutoff);
    let start = Point2::new(start.0, start.1);
    let tp = walk(start, &pts);
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: part.clone(), stock: Some(stock.clone()) }).collect();
    judge(&WireJob {
        path: &tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side: CutSide::Punch,
        start: Some(start),
        sections,
        cutoff_from: Some(main.len()),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// The wire's offset from the 10 x 10 punch's sides.
const P: f64 = 5.0 + K;

/// A tabbed punch 10 x 10 whose one tab (X-1..1) stands on its top
/// edge, on a plate whose top edge is at `edge`; the main cut, then the
/// cut-off across the tab.
fn punch_by_edge(edge: f64) -> WireVerdict {
    let main = [(-P, 0.0), (-P, P), (-1.0, P), (-P, P), (-P, -P), (P, -P), (P, P), (1.0, P)];
    tabbed_punch((-8.0, 0.0), &main, &[(-1.0, P)], &square(5.0), &rect(-15.0, -15.0, 15.0, edge))
}

fn assert_loose(v: &WireVerdict, case: &str) {
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { .. }));
    assert!(f.is_some() && !v.held, "{case}: {v:?}");
}

fn assert_held(v: &WireVerdict, case: &str) {
    assert!(v.findings.is_empty(), "{case}: {:?}", v.findings);
    assert!(v.held && v.slugs.len() == 1 && v.slugs[0].product_area > SLUG_AREA_TOL, "{case}: {v:?}");
}

/// #8347: the main cut's kerf runs off the plate's edge on both sides
/// of the tab, so the tab joins the punch only to a sliver of steel
/// that nothing links to the clamped plate. The tabs hold nothing: the
/// main cut frees the punch. A plate edge past the kerf's reach (5.4)
/// leaves the tab joined to the plate, and the punch is held.
#[test]
fn a_tab_on_a_sliver_cut_off_from_the_plate_holds_nothing() {
    for edge in [5.1, 5.3] {
        assert_loose(&punch_by_edge(edge), &format!("plate edge at Y{edge}"));
    }
    assert_held(&punch_by_edge(15.0), "plate edge at Y15");
}

/// The punch with a 6 x 1 dent (X-3..3) in its top edge and its tab
/// (X-1..1) at the dent's floor, on a plate whose top edge is at
/// `edge`; the cut-off crosses the tab in two moves.
fn dented_punch_by_edge(edge: f64) -> WireVerdict {
    let l = Loop::new(
        [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (3.0, 5.0), (3.0, 4.0), (-3.0, 4.0), (-3.0, 5.0), (-5.0, 5.0)]
            .iter()
            .map(|&(x, y)| Point2::new(x, y))
            .collect(),
    )
    .expect("loop");
    let part = Region::new(vec![l]).expect("region");
    let (d, f) = (3.0 - K, 4.0 + K);
    let main = [(-P, 0.0), (-P, P), (-d, P), (-d, f), (-1.0, f), (-d, f), (-d, P), (-P, P), (-P, -P), (P, -P), (P, P), (d, P), (d, f), (1.0, f)];
    tabbed_punch((-8.0, 0.0), &main, &[(0.0, f), (-1.0, f)], &part, &rect(-15.0, -15.0, 15.0, edge))
}

/// #8347 (pre-review B1): the tab at the floor of a dent facing the
/// plate edge. The kerf runs off the edge on both sides of the dent, so
/// the tab joins the punch only to the plug of steel left in the dent,
/// bounded by kerf and plate edge. The plug lies outside the cut's
/// filled outline, but inside the hull of its kerf, so it is not the
/// clamped plate: the tabs hold nothing. With the edge far off, the
/// plug is part of the plate and the punch is held.
#[test]
fn a_tab_on_a_plug_left_in_a_dent_holds_nothing() {
    for edge in [5.1, 5.3] {
        assert_loose(&dented_punch_by_edge(edge), &format!("plate edge at Y{edge}"));
    }
    assert_held(&dented_punch_by_edge(15.0), "plate edge at Y15");
}

/// A punch across a strip of plate: the kerf runs off the strip's top
/// and bottom edges and splits the plate in two halves, both past the
/// cut, both clamped. The tab on the left side joins the punch to the
/// left half, which is plate: held. Both edges also hold a tab on the
/// top side only through a sliver: loose.
#[test]
fn a_tab_on_either_half_of_a_split_plate_holds() {
    let strip = rect(-15.0, -5.1, 15.0, 5.1);
    let main = [(-P, 3.0), (-P, 1.0), (-P, 3.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, -1.0)];
    assert_held(&tabbed_punch((-8.0, 3.0), &main, &[(-P, 1.0)], &square(5.0), &strip), "tab on the left half");
    let main = [(-P, 0.0), (-P, P), (-1.0, P), (-P, P), (-P, -P), (P, -P), (P, P), (1.0, P)];
    assert_loose(&tabbed_punch((-8.0, 0.0), &main, &[(-1.0, P)], &square(5.0), &strip), "tab on the top sliver");
}

/// #8347 (pre-review N1): a tab on the left of a plate whose left edge is
/// at X-5.45 and whose top and bottom edges run inside the kerf band. The
/// punch is held through its tab, but the kerf and the plate edges cut a
/// thin strip off the plate beside it: that strip drops loose. The finding
/// names a loose scrap piece and still refuses; with the plate edges at
/// Y5.1 the punch itself is freed, and the finding says the tabs do not
/// hold it.
#[test]
fn a_loose_scrap_piece_is_named_as_scrap() {
    let main = [(-P, 3.0), (-P, 1.0), (-P, 3.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, -1.0)];
    let run = |half: f64| tabbed_punch((-8.0, 3.0), &main, &[(-P, 1.0)], &square(5.0), &rect(-5.45, -half, 20.0, half));
    let v = run(5.2);
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { scrap: true, .. })).expect("scrap finding");
    assert!(!v.held, "{v:?}");
    let t = f.describe();
    assert!(t.contains("loose scrap piece") && !t.contains("the tabs do not hold it"), "{t}");
    let v = run(5.1);
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::TabsDoNotHold { scrap: false, .. })).expect("punch finding");
    assert!(f.describe().contains("the tabs do not hold it"), "{}", f.describe());
}

/// #8360: `cut_stock` removes an earlier closed punch's kerf and freed
/// slug from the plate, so a second tabbed punch whose tab sits in the
/// earlier opening (or a sliver between kerfs) refuses with
/// `TabsDoNotHold`; heights outside the earlier cut's Z span keep the
/// full plate; and any earlier cut (open, centre, or closed) that
/// splits a plate piece into more than one piece refuses by name for
/// a later closed cut while keeping all remaining pieces for a later
/// open cut.
#[test]
fn cut_stock_removes_earlier_wire_cuts_and_refuses_split_plates() {
    let plate = rect(-30.0, -30.0, 30.0, 40.0);
    // First punch centred at (0, 0), 10 x 10 (Y -5..5, kerf Y -5.4..5.4 at K = 0.2).
    let p1_path = walk(Point2::new(-8.0, 0.0), &[(-P, 0.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, 0.0), (-8.0, 0.0)]);
    let prior = PriorCut { name: "Punch1", path: &p1_path, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let after_p1 = cut_stock(&plate, 6.0, &prior, true).expect("subtracts Punch1");
    assert!(after_p1.contains(Point2::new(-20.0, 0.0)), "outer plate remains");
    assert!(!after_p1.contains(Point2::new(0.0, 0.0)), "Punch1 slug dropped");
    assert!(!after_p1.contains(Point2::new(0.0, 5.3)), "Punch1 kerf removed");
    assert!(cut_stock(&plate, 15.0, &prior, true).expect("outside z span").contains(Point2::new(0.0, 0.0)));

    // Second punch 10 x 10 at Y 5.6..15.6 (bottom Y 5.6, kerf Y 5.2..5.6):
    // overlaps Punch1's top kerf (5.4), leaving no continuous plate bridge at tab (X -1..1).
    let p2_part = rect(-5.0, 5.6, 5.0, 15.6);
    let main = [(-P, 10.6), (-P, 15.6 + K), (P, 15.6 + K), (P, 5.6 - K), (1.0, 5.6 - K), (P, 5.6 - K), (P, 15.6 + K), (-P, 15.6 + K), (-P, 10.6), (-P, 5.6 - K), (-1.0, 5.6 - K)];
    assert_loose(&tabbed_punch((-8.0, 10.6), &main, &[(1.0, 5.6 - K)], &p2_part, &after_p1), "gap 0.6 below 2*2*K");

    // Open cut across the full plate height splits it into two separate pieces:
    // a later closed cut refuses by name instead of guessing which side is clamped;
    // a later open cut keeps both remaining pieces.
    let split = walk(Point2::new(-32.0, 0.0), &[(32.0, 0.0)]);
    let open_prior = PriorCut { name: "Split1", path: &split, kerf_offset: K, skim_offsets: &[], side: CutSide::Open, taper: false, z_span: (0.0, 12.0) };
    let err = cut_stock(&plate, 6.0, &open_prior, true).expect_err("split plate before closed cut must refuse");
    assert!(err.contains("Split1") && err.contains("split the plate into 2 separate pieces"), "{err}");
    let kept_open = cut_stock(&plate, 6.0, &open_prior, false).expect("open follower keeps both halves");
    assert!(kept_open.contains(Point2::new(0.0, -10.0)) && kept_open.contains(Point2::new(0.0, 10.0)));
    let centre_prior = PriorCut { side: CutSide::Centre, ..open_prior };
    let err_centre = cut_stock(&plate, 6.0, &centre_prior, true).expect_err("centre split must refuse");
    assert!(err_centre.contains("Split1") && err_centre.contains("split the plate into 2 separate pieces"), "{err_centre}");

    // Closed punch cutting a strip in two also refuses by name for a later closed cut.
    let strip = rect(-30.0, -5.1, 30.0, 5.1);
    let err_punch = cut_stock(&strip, 6.0, &prior, true).expect_err("split strip from closed punch must refuse");
    assert!(err_punch.contains("Punch1") && err_punch.contains("split the plate into 2 separate pieces"), "{err_punch}");
}
