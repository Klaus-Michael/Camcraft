//! The microlift link's tests (the review of #8527): the plain
//! profile cases, and the crossing low return's two faces - the
//! landing proved (the fallback posts, at the plunge feed) and the
//! landing unproved (the named refusal stays, nothing posts).

use super::{link, link_at, PlungeLaw};
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::adaptive::Return;
use crate::machining2d::levels::Motion;
use crate::verify::crossed_pairs;

#[test]
fn microlift_link_stays_below_prior_level_and_avoids_entry_crossings() {
    let run_case = |z_lvl: f64, lift: f64| {
        let mut b = PathBuilder::new(Point3::new(-10.0, 0.0, 5.0));
        b.push(MoveKind::Rapid, Point3::new(-10.0, 0.0, 0.0), None);
        b.push(MoveKind::Feed, Point3::new(10.0, 0.0, 0.0), Some(500.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, -10.0, 5.0), None);
        b.push(MoveKind::Plunge, Point3::new(0.0, -10.0, z_lvl), Some(150.0));
        b.push(MoveKind::Feed, Point3::new(0.0, -5.0, z_lvl), Some(500.0));
        // The plain profile never reaches the fallback, so the law is
        // inert here: its landing test reads only the fallback.
        let land = |_: &PathBuilder, _: Point2| false;
        let descend = |pb: &mut PathBuilder, e: Point2| {
            pb.push(MoveKind::Plunge, Point3::new(e.x, e.y, z_lvl), Some(500.0));
        };
        let law = PlungeLaw { land: &land, descend: &descend };
        let ret = Return {
            lift,
            high: false,
            up: vec![Point2::new(0.0, -3.0)],
            via: vec![Point2::new(0.0, 3.0)],
            down: vec![Point2::new(0.0, 5.0)],
        };
        link_at(&mut b, &ret, z_lvl, 5.0, 500.0, &law);
        b.push(MoveKind::Feed, Point3::new(0.0, 10.0, z_lvl), Some(500.0));
        let path = b.finish();
        crossed_pairs(&path, 0.01)
    };

    // Case 1: stepdown=0.30, lift=0.30 reaches exact prior plane z=0.0
    assert!(run_case(-0.30, 0.30).is_empty(), "stepdown=0.30");
    // Case 2: stepdown=0.50 with escalated lift=0.60 over prior ramp/level
    // [0.0, 0.30] and planar cut at -0.15 must scale strictly below -0.15.
    {
        let mut b = PathBuilder::new(Point3::new(-10.0, 0.0, 5.0));
        b.push(MoveKind::Rapid, Point3::new(-10.0, 0.0, 0.0), None);
        b.push(MoveKind::Feed, Point3::new(10.0, 0.0, 0.0), Some(500.0));
        b.push(MoveKind::Feed, Point3::new(10.0, 0.0, 0.30), Some(500.0));
        b.push(MoveKind::Feed, Point3::new(-10.0, 0.0, 0.0), Some(500.0));
        b.push(MoveKind::Rapid, Point3::new(-10.0, -4.0, 5.0), None);
        b.push(MoveKind::Plunge, Point3::new(-10.0, -4.0, -0.15), Some(150.0));
        b.push(MoveKind::Feed, Point3::new(10.0, -4.0, -0.15), Some(500.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, -10.0, 5.0), None);
        b.push(MoveKind::Plunge, Point3::new(0.0, -10.0, -0.50), Some(150.0));
        b.push(MoveKind::Feed, Point3::new(0.0, -5.0, -0.50), Some(500.0));
        let land = |_: &PathBuilder, _: Point2| false;
        let descend = |pb: &mut PathBuilder, e: Point2| {
            pb.push(MoveKind::Plunge, Point3::new(e.x, e.y, -0.50), Some(500.0));
        };
        let law = PlungeLaw { land: &land, descend: &descend };
        let ret = Return {
            lift: 0.60,
            high: false,
            up: vec![Point2::new(0.0, -3.0)],
            via: vec![Point2::new(0.0, 3.0)],
            down: vec![Point2::new(0.0, 5.0)],
        };
        let before = b.moves_len();
        link_at(&mut b, &ret, -0.50, 5.0, 500.0, &law);
        let path = b.finish();
        let c = crossed_pairs(&path, 0.01);
        assert!(c.is_empty(), "escalated lift 0.60 at z=-0.50 vs prior z=0.0/-0.15: {c:?}");
        let link_feeds: Vec<_> = path.moves[before..].iter().filter(|m| m.kind == MoveKind::Feed).collect();
        assert!(
            link_feeds.iter().any(|m| m.to.z > -0.45) && link_feeds.iter().all(|m| m.to.z < -0.15 - 1e-6),
            "scaled lift stayed strictly between -0.50 and prior -0.15: {link_feeds:?}"
        );
    }
    // Case 3: Tiny gap (0.01 mm) too thin for safe low lift -> must retract cleanly
    assert!(run_case(-0.01, 0.30).is_empty(), "tiny gap 0.01");
}

#[test]
fn microlift_crossing_low_return_is_proved_or_refused_by_the_landing_law() {
    // Issue #8419 (the review of #8527): the fallback's landing is
    // tested, not its crossing - the full tool disc at the lead down
    // to the plane against the moves already posted. The 2-D plain
    // join's law: `disc_into_solid` over the material top with the
    // tool's own radius, and the dive at the plunge feed (never the
    // cutting feed).
    let mat_top = 0.5;
    let z = 0.0;
    let tool_r = 5.0;
    let plunge_feed = 300.0;

    // The issue's job's fixture: a same-level ramp crossing the lead's
    // column. `clear` adds the cut that clears the disc at (0, 5): a
    // straight feed at the plane whose centre line holds the landing
    // point proves the whole disc exactly. The cut posts BEFORE the
    // ramp, so the return's climb still crosses it (the fallback fires
    // for both ramp rows exactly as in the refusing fixture).
    let ramp_crossing = |clear: bool, y: f64| {
        let mut b = PathBuilder::new(Point3::new(-10.0, y, 5.0));
        if clear {
            b.push(MoveKind::Rapid, Point3::new(-6.0, 5.0, 5.0), None);
            b.push(MoveKind::Plunge, Point3::new(-6.0, 5.0, 0.0), Some(150.0));
            b.push(MoveKind::Feed, Point3::new(6.0, 5.0, 0.0), Some(500.0));
        }
        b.push(MoveKind::Rapid, Point3::new(-10.0, y, 0.50), None);
        b.push(MoveKind::Feed, Point3::new(10.0, y, 0.0), Some(500.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, -10.0, 5.0), None);
        b.push(MoveKind::Plunge, Point3::new(0.0, -10.0, 0.0), Some(150.0));
        b.push(MoveKind::Feed, Point3::new(0.0, -5.0, 0.0), Some(500.0));
        let land = |pb: &PathBuilder, e: Point2| crate::plunge_law::disc_into_solid(pb, e, z, mat_top, tool_r);
        let descend = |pb: &mut PathBuilder, e: Point2| {
            pb.push(MoveKind::Plunge, Point3::new(e.x, e.y, z), Some(plunge_feed));
        };
        let law = PlungeLaw { land: &land, descend: &descend };
        let ret = Return {
            lift: 0.30,
            high: false,
            up: vec![Point2::new(0.0, -3.0)],
            via: vec![Point2::new(0.0, 3.0)],
            down: vec![Point2::new(0.0, 5.0)],
        };
        let before = b.moves_len();
        link_at(&mut b, &ret, z, 5.0, 500.0, &law);
        let path = b.finish();
        (path, before)
    };

    // The present fixture, the case that refuses: no earlier move
    // cleared the disc at the lead's column, the landing is unproved
    // and the named refusal stays - nothing posts. This assertion goes
    // red when the landing check is removed: the fallback would post
    // its traverse and its dive into the unproved column.
    for y in [-10.0 / 3.0, 4.25] {
        let (path, before) = ramp_crossing(false, y);
        assert!(
            crate::approach::refusal(&path).is_some(),
            "the unproved landing refuses by name at y={y}"
        );
        assert_eq!(path.moves.len(), before, "nothing posts under the refusal at y={y}");
    }

    // The case that posts: the cut clears the disc, the landing is
    // proved, the fallback posts - the traverse rides the retract
    // plane and the plunge runs at the plunge feed, never at the
    // cutting feed.
    for y in [-10.0 / 3.0, 4.25] {
        let (path, before) = ramp_crossing(true, y);
        assert!(crate::approach::refusal(&path).is_none(), "the proved landing posts at y={y}");
        let new = &path.moves[before..];
        assert!(
            new.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z == 5.0),
            "the traverse rides the retract plane: {new:?}"
        );
        let plunges: Vec<_> = new.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z == 0.0).collect();
        assert_eq!(plunges.len(), 1, "the lead takes one feed plunge: {new:?}");
        assert_eq!(plunges[0].feed, Some(plunge_feed), "the plunge runs at the plunge feed: {new:?}");
        assert!(crossed_pairs(&path, 0.01).is_empty(), "the fallback crosses nothing at y={y}");
    }
}

#[test]
fn microlift_link_rides_the_plain_join_descent_at_the_plunge_feed() {
    // The 2-D entry's own wiring: `link` builds the law from the
    // motion - the landing over the material top with the tool's own
    // radius, the descent through the plain join's dive at
    // `plunge_feed` (the review of #8527: the fallback never runs at
    // the cutting feed).
    let mut b = PathBuilder::new(Point3::new(-10.0, 4.25, 5.0));
    // The cut that clears the disc at the lead (0, 5) posts BEFORE the
    // ramp, as in the two-face fixture above: the landing is proved and
    // the return's climb still crosses the ramp, so the fallback fires.
    b.push(MoveKind::Rapid, Point3::new(-6.0, 5.0, 5.0), None);
    b.push(MoveKind::Plunge, Point3::new(-6.0, 5.0, 0.0), Some(150.0));
    b.push(MoveKind::Feed, Point3::new(6.0, 5.0, 0.0), Some(500.0));
    b.push(MoveKind::Rapid, Point3::new(-10.0, 4.25, 0.50), None);
    b.push(MoveKind::Feed, Point3::new(10.0, 4.25, 0.0), Some(500.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, -10.0, 5.0), None);
    b.push(MoveKind::Plunge, Point3::new(0.0, -10.0, 0.0), Some(150.0));
    b.push(MoveKind::Feed, Point3::new(0.0, -5.0, 0.0), Some(500.0));
    let m = Motion::new(5.0, None, 500.0, 300.0).with_arc_radius(10.0);
    let ret = Return {
        lift: 0.30,
        high: false,
        up: vec![Point2::new(0.0, -3.0)],
        via: vec![Point2::new(0.0, 3.0)],
        down: vec![Point2::new(0.0, 5.0)],
    };
    let before = b.moves_len();
    link(&mut b, &ret, 0.0, 0.5, &m);
    let path = b.finish();
    assert!(crate::approach::refusal(&path).is_none(), "the proved landing posts");
    let new = &path.moves[before..];
    let plunges: Vec<_> = new.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z == 0.0).collect();
    assert_eq!(plunges.len(), 1, "the lead takes one feed plunge: {new:?}");
    assert_eq!(plunges[0].feed, Some(300.0), "the dive runs at the plunge feed, not the cutting feed: {new:?}");
    assert!(
        !new.iter().any(|m| m.kind == MoveKind::Plunge && m.feed == Some(500.0)),
        "no plunge at the cutting feed posts: {new:?}"
    );
}

#[test]
fn microlift_link_proves_the_landing_disc_at_the_tool_radius() {
    // Issue #8565: pin the real 2-D caller (`link`) on an uncleared
    // landing and at the tool-radius boundary. `link` must prove the
    // full tool disc (`m.tool_r()`) over `mat_top` before the fallback
    // posts: an unproved landing refuses by name and adds no move, and
    // a wrong radius (too small or too large) or a missing proof fails.
    let run = |clear_offset: Option<f64>, ramp_y: f64| {
        let mut b = PathBuilder::new(Point3::new(-12.0, ramp_y, 5.0));
        if let Some(d) = clear_offset {
            for y in [5.0 - d, 5.0 + d] {
                b.push(MoveKind::Rapid, Point3::new(-12.0, y, 5.0), None);
                b.push(MoveKind::Plunge, Point3::new(-12.0, y, 0.0), Some(150.0));
                b.push(MoveKind::Feed, Point3::new(12.0, y, 0.0), Some(500.0));
            }
        }
        b.push(MoveKind::Rapid, Point3::new(-10.0, ramp_y, 0.50), None);
        b.push(MoveKind::Feed, Point3::new(10.0, ramp_y, 0.0), Some(500.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, -10.0, 5.0), None);
        b.push(MoveKind::Plunge, Point3::new(0.0, -10.0, 0.0), Some(150.0));
        b.push(MoveKind::Feed, Point3::new(0.0, -5.0, 0.0), Some(500.0));
        let m = Motion::new(5.0, None, 500.0, 300.0).with_arc_radius(10.0);
        let ret = Return {
            lift: 0.30,
            high: false,
            up: vec![Point2::new(0.0, -3.0)],
            via: vec![Point2::new(0.0, 3.0)],
            down: vec![Point2::new(0.0, 5.0)],
        };
        let before = b.moves_len();
        link(&mut b, &ret, 0.0, 0.5, &m);
        (b.finish(), before)
    };

    // No clearing cut at the lead (0, 5): unproved landing refuses by
    // name and posts no move. Fails when `land` gives no proof.
    for ramp_y in [-10.0 / 3.0, 4.25] {
        let (path, before) = run(None, ramp_y);
        assert_eq!(
            crate::approach::refusal(&path).as_deref(),
            Some(crate::approach::MICROLIFT_REFUSAL),
            "unproved landing refuses by name at ramp_y={ramp_y}"
        );
        assert_eq!(path.moves.len(), before, "no move posts under the refusal at ramp_y={ramp_y}");
    }

    // Two cuts at y = 5 +/- 4.8 leave the centre outside the R5 disc's
    // proof reach (~4.636), so R5 refuses while a doubled radius (D=10)
    // would wrongly prove the disc and post.
    let (path, before) = run(Some(4.8), 4.25);
    assert_eq!(
        crate::approach::refusal(&path).as_deref(),
        Some(crate::approach::MICROLIFT_REFUSAL),
        "partially cleared boundary disc refuses at tool_r=5"
    );
    assert_eq!(path.moves.len(), before, "no move posts for the unproved boundary disc");

    // Two cuts at y = 5 +/- 2.5 clear the full R5 disc (max dist 2.5 <=
    // ~4.636), so R5 posts the fallback while a shrunk radius (0 or
    // 0.5 * tool_r = 2.5, reach ~2.313) would wrongly refuse.
    let (path, before) = run(Some(2.5), 4.25);
    assert!(crate::approach::refusal(&path).is_none(), "boundary-cleared R5 disc posts");
    let new = &path.moves[before..];
    assert!(
        new.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z == 5.0),
        "fallback traverse rides hop_z: {new:?}"
    );
    let plunges: Vec<_> = new.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z == 0.0).collect();
    assert_eq!(plunges.len(), 1, "fallback posts one plunge: {new:?}");
    assert_eq!(plunges[0].feed, Some(300.0), "fallback dives at plunge_feed: {new:?}");
}
