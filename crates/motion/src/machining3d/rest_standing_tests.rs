//! #8610: the stock that stands NOW under a descent - the stock before the
//! operation, less the moves the ladder marked as posted - and the straight
//! feed that takes at most one stepdown of it at a time.

use std::cell::Cell;

use super::super::level_ctx::{LevelCtx, plunge_from_top};
use super::super::params::{Entry3D, Pocket3DParams};
use super::{StockNow, deep_bite, standing};
use crate::approach::DEEP_PLUNGE_REFUSAL;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::PocketStrategy;
use crate::stock_sim::{Backend, Stock};

const AT: Point2 = Point2 { x: 20.0, y: 20.0 };

/// Run `f` on a level at Z 5 (stepdown 5, a D10 tool with the corner radius
/// `corner`, centre-cutting or not) of a 40 x 40 block that stands to Z 20.
fn on_block(corner: f64, center_cutting: bool, f: impl FnOnce(&LevelCtx, &StockNow, &mut PathBuilder)) {
    let st = Stock::block(Backend::Column, 0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("block");
    let cols = st.columns().expect("columns");
    let mut p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 10.0,
        stepover: 5.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 20.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 0.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.links.approach.tool_corner = corner;
    p.links.approach.center_cutting = center_cutting;
    let square = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    let cen = Region::new(vec![Loop::new(square.map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")]).expect("region");
    let now = StockNow::new();
    let lvl = LevelCtx {
        cen: &cen,
        passes: &[],
        z: 5.0,
        hop_z: 25.0,
        p: &p,
        field: None,
        rest: Some(&cols),
        rest_whole: true,
        now: Some(&now),
        tz: 25.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    };
    let mut b = PathBuilder::new(Point3::new(AT.x, AT.y, 25.0));
    f(&lvl, &now, &mut b);
}

fn cut_at(b: &mut PathBuilder, z: f64) {
    b.push(MoveKind::Plunge, Point3::new(AT.x, AT.y, z), Some(300.0));
}

#[test]
fn the_stock_is_read_less_the_marked_moves_and_never_a_trial_s_own() {
    on_block(0.0, true, |lvl, now, b| {
        let read = |b: &PathBuilder| standing(b, lvl, &[AT], 0.0, 5.0);
        assert_eq!(read(b), 20.0, "the stock before the operation");
        cut_at(b, 10.0);
        assert_eq!(read(b), 20.0, "a trial's own move is not posted yet");
        now.mark(b);
        assert_eq!(read(b), 10.0, "the operation cut there: no second raise");
        // The rim of a disc 2 mm aside still meets the block.
        assert_eq!(standing(b, lvl, &[Point2::new(22.0, 20.0)], 0.0, 5.0), 20.0);
        // A helix of radius 2 about the cut sweeps past its rim too.
        assert_eq!(standing(b, lvl, &[AT], 2.0, 5.0), 20.0);
        assert_eq!(standing(b, lvl, &[AT], 0.0, 12.0), 12.0, "never below the base");
    });
}

#[test]
fn the_cusp_a_ball_left_under_itself_does_not_raise_its_next_descent() {
    on_block(5.0, true, |lvl, now, b| {
        cut_at(b, 10.0);
        now.mark(b);
        let top = standing(b, lvl, &[AT], 0.0, 5.0);
        assert!((top - 10.0).abs() < 1e-6, "the ball's own bed reads as cut to its tip: {top}");
    });
}

fn refused(b: &PathBuilder) -> bool {
    b.notes().iter().any(|n| n.starts_with(DEEP_PLUNGE_REFUSAL))
}

/// Each plunge of `b`, as (from Z, to Z).
fn dives(b: &PathBuilder) -> Vec<(f64, f64)> {
    b.moves().iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect()
}

#[test]
fn a_straight_feed_through_standing_stock_goes_down_at_the_stepdown() {
    // 15 mm stand at a stepdown of 5: three feeds, each from the plunge
    // height (2 mm) over the floor that the feed before left.
    on_block(0.0, true, |lvl, now, b| {
        now.mark(b);
        assert_eq!(deep_bite(b, lvl, AT, 5.0), Some(15.0));
        plunge_from_top(b, lvl, AT, 300.0);
        assert_eq!(dives(b), vec![(22.0, 15.0), (17.0, 10.0), (12.0, 5.0)], "{:?}", b.moves());
        assert!(!refused(b), "{:?}", b.notes());
        assert!(b.notes().iter().any(|n| n.contains("in steps of one stepdown")), "{:?}", b.notes());
    });
    // One stepdown of it is one feed, as before.
    on_block(0.0, true, |lvl, now, b| {
        cut_at(b, 10.0);
        now.mark(b);
        assert_eq!(deep_bite(b, lvl, AT, 5.0), None);
        plunge_from_top(b, lvl, AT, 300.0);
        assert_eq!(dives(b).len(), 2, "the seed's cut and one plunge: {:?}", b.moves());
        assert!(b.notes().is_empty(), "{:?}", b.notes());
    });
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_refused_there_by_name() {
    on_block(0.0, false, |lvl, now, b| {
        now.mark(b);
        plunge_from_top(b, lvl, AT, 300.0);
        assert!(refused(b), "{:?}", b.notes());
        assert_eq!(dives(b).len(), 1, "no steps: {:?}", b.moves());
    });
}
