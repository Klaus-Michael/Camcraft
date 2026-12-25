//! #8068: the feed of a surface link's segments. A segment that goes down
//! steeper than 45 degrees is a plunge and takes the plunge feed.
//! Provenance: own fixtures, no outside source.

use super::*;
use crate::approach::DEFAULT_PLUNGE_HEIGHT;
use crate::finishing3d::{FinishPattern, GapLink};

const FEED: f64 = 1500.0;
const PLUNGE: f64 = 300.0;

fn params(plunge_feed: f64) -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.7),
        tool_diameter: 3.175,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 47.0,
        retract_z: None,
        top_z: 15.0,
        bottom_z: 7.0,
        feed: FEED,
        plunge_feed,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

fn plate(z: f64) -> Vec<Triangle> {
    let p = |x, y| Point3::new(x, y, z);
    let (a, b, c, d) = (p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0));
    vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// The link that `certify_links` lays between a run that ends at `a` and one
/// that starts at `b`, over a level stock top `stock`. The hop leaves `a` by
/// `lift`: a feed for two raster rows, a rapid for two waterline rings.
fn link(facets: &[Triangle], p: &Finish3DParams, a: Point3, b: Point3, stock: f64, lift: MoveKind) -> Vec<Move> {
    let up = |q: Point3| Point3::new(q.x, q.y, 47.0);
    let mv = |kind, from, to, feed| Move::new(kind, from, to, feed);
    let (start, end) = (Point3::new(a.x - 5.0, a.y, a.z), Point3::new(b.x - 5.0, b.y, b.z));
    let raw = Toolpath {
        moves: vec![
            mv(MoveKind::Plunge, up(start), start, Some(p.plunge_feed)),
            mv(MoveKind::Feed, start, a, Some(p.feed)),
            mv(lift, a, up(a), (lift == MoveKind::Feed).then_some(p.feed)),
            mv(MoveKind::Rapid, up(a), up(b), None),
            mv(MoveKind::Plunge, up(b), b, Some(p.plunge_feed)),
            mv(MoveKind::Feed, b, end, Some(p.feed)),
        ],
        ..Default::default()
    };
    let top = |_q: Point2| Some(stock);
    let ceiling = StockCeiling { cylinder_at: &top, swept_at: &|_a, _b| Some(stock), ball_at: &top, raw_top_z: 15.0 };
    let out = certify_links(raw, facets, p, &ceiling, None, DEFAULT_PLUNGE_HEIGHT);
    let from = out.moves.iter().position(|m| m.from == a).expect("the link leaves a");
    let to = out.moves.iter().rposition(|m| m.to == b).expect("the link reaches b");
    let moves = out.moves[from..=to].to_vec();
    assert!(moves.iter().all(|m| m.kind == MoveKind::Feed), "a surface link, no hop: {moves:?}");
    moves
}

fn is_steep(m: &Move) -> bool {
    m.from.z - m.to.z > (m.to.x - m.from.x).hypot(m.to.y - m.from.y) + 1e-6
}

/// Each steep descent of `moves` is fed at `down`, each other move at the
/// cutting feed; returns the depth of the deepest steep descent.
fn assert_feeds(moves: &[Move], down: f64) -> f64 {
    for m in moves {
        let want = if is_steep(m) { down } else { FEED };
        assert_eq!(m.feed, Some(want), "{m:?}");
    }
    moves.iter().filter(|m| is_steep(m)).map(|m| m.from.z - m.to.z).fold(0.0, f64::max)
}

/// The issue's shape: the link rides 0.05 mm over 1.5 mm of standing stock
/// and drops to the next row's start on the model.
#[test]
fn a_link_that_drops_into_standing_stock_descends_at_the_plunge_feed() {
    let (a, b) = (Point3::new(0.0, 0.0, 8.0), Point3::new(0.0, 0.7, 8.0));
    let moves = link(&plate(8.0), &params(PLUNGE), a, b, 9.5, MoveKind::Feed);
    let deepest = assert_feeds(&moves, PLUNGE);
    assert!((deepest - 1.55).abs() < 1e-3, "the last segment drops from the stock to the model: {deepest}");
}

/// The step from one waterline ring down to the next takes the same law.
#[test]
fn a_link_between_two_rings_descends_at_the_plunge_feed() {
    let (a, b) = (Point3::new(0.0, 0.0, 9.0), Point3::new(0.0, 0.6, 8.0));
    let moves = link(&plate(8.0), &params(PLUNGE), a, b, 9.2, MoveKind::Rapid);
    let deepest = assert_feeds(&moves, PLUNGE);
    assert!(deepest > 1.0, "the link drops to the lower ring: {deepest}");
}

/// Guard: a link with no steep descent keeps the cutting feed throughout,
/// on level ground and down a 30 degree flank.
#[test]
fn a_link_over_cleared_ground_keeps_the_cutting_feed() {
    let (a, b) = (Point3::new(0.0, 0.0, 8.0), Point3::new(0.0, 0.7, 8.0));
    assert_eq!(assert_feeds(&link(&plate(8.0), &params(PLUNGE), a, b, 8.0, MoveKind::Feed), PLUNGE), 0.0);

    let t = 30f64.to_radians().tan();
    let r = 0.5 * 3.175;
    let p = |x: f64, y: f64| Point3::new(x, y, 8.0 - t * y);
    let (c, d, e, f) = (p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0));
    let flank = vec![Triangle::new(c, d, e), Triangle::new(c, e, f)];
    let tip = |y: f64| Point3::new(0.0, y, 8.0 - t * y + r * (1.0 + t * t).sqrt() - r + 1e-4);
    let moves = link(&flank, &params(PLUNGE), tip(0.0), tip(2.0), 0.0, MoveKind::Feed);
    assert!(moves.iter().any(|m| m.to.z < m.from.z - 0.05), "the link goes down the flank: {moves:?}");
    assert_eq!(assert_feeds(&moves, PLUNGE), 0.0);
}

/// A plunge feed over the cutting feed never speeds a link up.
#[test]
fn a_steep_descent_is_never_faster_than_the_cutting_feed() {
    let (a, b) = (Point3::new(0.0, 0.0, 8.0), Point3::new(0.0, 0.7, 8.0));
    let moves = link(&plate(8.0), &params(2.0 * FEED), a, b, 9.5, MoveKind::Feed);
    assert!(assert_feeds(&moves, FEED) > 1.5);
}

/// The border is 45 degrees: 44 is a ramp, 46 a plunge; a climb is neither.
#[test]
fn a_descent_is_a_plunge_past_45_degrees() {
    let p = params(PLUNGE);
    let feed_at = |deg: f64| {
        let a = deg.to_radians();
        segment_feed(Point3::new(1.0, 2.0, 9.0), Point3::new(1.0 + 0.6 * a.cos(), 2.0 + 0.8 * a.cos(), 9.0 - a.sin()), &p)
    };
    assert_eq!([feed_at(44.0), feed_at(46.0), feed_at(90.0), feed_at(-80.0)], [FEED, PLUNGE, PLUNGE, FEED]);
}
