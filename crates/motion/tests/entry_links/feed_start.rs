//! The feed-start height of a vertical descent (#4720): the operator
//! chooses where a plunge changes from rapid to feed - the automatic
//! plunge height (the default, every earlier path), an offset above the
//! current material top (zero included), or an absolute Z. A height that
//! asks a rapid into material is refused by name; a height above the
//! descent's start feeds the whole descent; helix and ramp entries keep
//! their own start heights.
//!
//! Gate map (#4720): covers camcraft_motion::feed_start,
//! camcraft_motion::approach, camcraft_motion::machining2d (descent_dive
//! feed_down, pocket, contour_chain, contour_avoid_open).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::feed_start::{FeedStart, FEED_START_REFUSAL, FEED_START_VALUE_REFUSAL};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{
    ContourParams, Lead, PocketParams, PocketStrategy, Side, SlotParams, contour, contour_along_chain,
    contour_along_chain_avoid, pocket, slot,
};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const CLEAR: f64 = 25.0;
const HOP: f64 = 15.0;
const EPS: f64 = 1e-9;

fn rect() -> Region {
    let pts = [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)];
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

fn links(fs: FeedStart) -> Links {
    Links { approach: Approach { feed_start: fs, ..Approach::DEFAULT }, ..Links::PLANAR }
}

/// A pocket 4 mm deep in two 2 mm levels, entered by `entry`.
fn pocket_params(entry: Entry3D, fs: FeedStart) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(HOP),
        entry,
        helix_radius: 1.5,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: links(fs),
    }
}

/// An open run cut on its centreline, 4 mm deep in two levels.
fn contour_params(fs: FeedStart) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: HOP,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: links(fs),
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn run() -> Vec<Point2> {
    vec![Point2::new(0.0, 0.0), Point2::new(30.0, 0.0), Point2::new(30.0, 20.0)]
}

/// Every plunge as (where the feed starts, where it ends).
fn plunges(t: &Toolpath) -> Vec<(f64, f64)> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect()
}

fn pocket_ok(entry: Entry3D, fs: FeedStart) -> Toolpath {
    pocket(&rect(), &pocket_params(entry, fs)).unwrap_or_else(|e| panic!("pocket {fs:?}: {e}"))
}

#[test]
fn feed_start_default_is_the_automatic_plunge_height() {
    assert_eq!(Approach::DEFAULT.feed_start, FeedStart::Auto);
    let auto = pocket_ok(Entry3D::Plunge, FeedStart::Auto);
    // The automatic law: a rapid to 2 mm over the material, then the feed.
    let p = plunges(&auto);
    assert!(!p.is_empty(), "the plunge entry plunges");
    assert!((p[0].0 - 2.0).abs() < EPS, "first feed starts 2 mm over the top: {p:?}");
    // An explicit 2 mm offset is the same path, move for move.
    let two = pocket_ok(Entry3D::Plunge, FeedStart::AboveMaterial(2.0));
    assert_eq!(auto.moves, two.moves, "a 2 mm offset is the automatic path");
}

#[test]
fn feed_start_zero_offset_rapids_to_each_levels_material_top() {
    let t = pocket_ok(Entry3D::Plunge, FeedStart::AboveMaterial(0.0));
    let p = plunges(&t);
    let firsts: Vec<_> = p.iter().filter(|(_, to)| (*to + 2.0).abs() < EPS).collect();
    let seconds: Vec<_> = p.iter().filter(|(_, to)| (*to + 4.0).abs() < EPS).collect();
    assert!(!firsts.is_empty() && !seconds.is_empty(), "both levels plunge: {p:?}");
    // Level 1: the material top is the top of the cut, Z 0.
    assert!(firsts.iter().all(|(from, _)| from.abs() < EPS), "level 1 feeds from Z 0: {p:?}");
    // Level 2: the material top is the floor of level 1, Z -2.
    assert!(seconds.iter().all(|(from, _)| (*from + 2.0).abs() < EPS), "level 2 feeds from Z -2: {p:?}");
}

#[test]
fn feed_start_absolute_z_is_where_every_plunge_feeds_from() {
    let t = pocket_ok(Entry3D::Plunge, FeedStart::AbsoluteZ(1.0));
    let p = plunges(&t);
    assert!(p.len() >= 2, "{p:?}");
    assert!(p.iter().all(|(from, _)| (from - 1.0).abs() < EPS), "every plunge feeds from Z 1: {p:?}");
}

#[test]
fn feed_start_above_the_descent_start_feeds_the_whole_descent() {
    let t = pocket_ok(Entry3D::Plunge, FeedStart::AbsoluteZ(CLEAR + 10.0));
    let p = plunges(&t);
    let Some(&(from, _)) = p.first() else {
        panic!("the pocket must plunge");
    };
    assert!((from - CLEAR).abs() < EPS, "the pocket first feeds from clearance: {p:?}");

    let open = contour_along_chain(&run(), &contour_params(FeedStart::AbsoluteZ(CLEAR + 10.0))).expect("open contour");
    let p = plunges(&open);
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(p.iter().all(|(from, _)| (from - CLEAR).abs() < EPS), "the open run feeds from clearance: {p:?}");
}

#[test]
fn feed_start_below_the_material_top_is_refused_by_name() {
    let e = pocket(&rect(), &pocket_params(Entry3D::Plunge, FeedStart::AbsoluteZ(-1.0)))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.contains(FEED_START_REFUSAL), "pocket: {e}");
    assert!(e.contains("Z -1.000") && e.contains("Z 0.000"), "names the heights: {e}");
    let e = contour_along_chain(&run(), &contour_params(FeedStart::AbsoluteZ(-1.0)))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.contains(FEED_START_REFUSAL), "contour: {e}");
}

#[test]
fn feed_start_open_contour_zero_offset_feeds_from_the_material_top() {
    // Auto: the open chain feeds down from its lift plane, as it always has.
    let auto = contour_along_chain(&run(), &contour_params(FeedStart::Auto)).expect("auto");
    let p = plunges(&auto);
    assert_eq!(p.len(), 2, "the open run plunges once per level: {p:?}");
    assert!(p.iter().all(|(from, _)| (from - CLEAR).abs() < EPS), "auto: {p:?}");
    let zero = contour_along_chain(&run(), &contour_params(FeedStart::AboveMaterial(0.0))).expect("zero");
    let p = plunges(&zero);
    assert_eq!(p.len(), 2);
    assert!(p.iter().all(|(from, _)| from.abs() < EPS), "zero offset: {p:?}");
    let abs = contour_along_chain(&run(), &contour_params(FeedStart::AbsoluteZ(0.5))).expect("abs");
    assert!(plunges(&abs).iter().all(|(from, _)| (from - 0.5).abs() < EPS), "absolute: {:?}", plunges(&abs));
}

fn protected_edge(x: f64) -> AvoidSpec {
    AvoidSpec {
        items: vec![AvoidItem {
            label: "protected edge".into(),
            tris: Vec::new(),
            edges: vec![([x, -10.0, -2.0], [x, 10.0, -2.0])],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 8.0,
            shank_radius: 3.0,
            shank_len: 10.0,
            holder_radius: 3.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

#[test]
fn feed_start_protected_open_contour_feeds_from_the_stated_z() {
    let params = contour_params(FeedStart::AbsoluteZ(7.0));
    // The distant edge leaves the run intact. The crossing edge splits it.
    for (x, count) in [(100.0, 2), (15.0, 4)] {
        let path = contour_along_chain_avoid(&run(), &params, &protected_edge(x)).expect("protected open contour");
        let p = plunges(&path);
        assert_eq!(p.len(), count, "edge at X {x}: {p:?}");
        assert!(p.iter().all(|(from, _)| (from - 7.0).abs() < EPS), "edge at X {x}: {p:?}");
    }
}

#[test]
fn feed_start_protected_open_contour_refuses_a_height_below_material() {
    let params = contour_params(FeedStart::AbsoluteZ(-1.0));
    let err = contour_along_chain_avoid(&run(), &params, &protected_edge(100.0)).expect_err("height below material");
    let why = err.to_string();
    assert!(why.contains(FEED_START_REFUSAL), "{why}");
    assert!(why.contains("Z -1.000") && why.contains("Z 0.000"), "{why}");
}

#[test]
fn feed_start_closed_contour_zero_offset_feeds_from_the_material_top() {
    let mut p = contour_params(FeedStart::AboveMaterial(0.0));
    p.lead = Lead::Perpendicular { length: 4.0 };
    let t = contour(&rect(), &p).expect("closed contour");
    let pl = plunges(&t);
    assert!(!pl.is_empty(), "the closed contour plunges: {pl:?}");
    assert!(pl.iter().all(|(from, _)| from.abs() < EPS), "zero offset: {pl:?}");
    p.links.approach.feed_start = FeedStart::AbsoluteZ(-1.0);
    let e = contour(&rect(), &p).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains(FEED_START_REFUSAL), "closed contour: {e}");
}

/// Two disjoint rectangles: the second ring is reached by the pass link.
fn two_rects() -> Region {
    let ring = |x0: f64| {
        let pts = [(x0, 0.0), (x0 + 20.0, 0.0), (x0 + 20.0, 20.0), (x0, 20.0)];
        Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
    };
    Region::new(vec![ring(0.0), ring(50.0)]).unwrap()
}

#[test]
fn feed_start_ring_to_ring_dive_follows_the_stated_height() {
    let mut p = contour_params(FeedStart::AbsoluteZ(7.0));
    p.links.pass = Link::Clearance;
    for (fs, want) in [(FeedStart::AbsoluteZ(7.0), 7.0), (FeedStart::AbsoluteZ(CLEAR + 10.0), CLEAR)] {
        p.links.approach.feed_start = fs;
        let t = contour(&two_rects(), &p).expect("two closed rings");
        let pl = plunges(&t);
        // Two rings on each of two levels.
        assert_eq!(pl.len(), 4, "{fs:?}: {pl:?}");
        assert!(pl.iter().all(|(from, _)| (from - want).abs() < EPS), "{fs:?}: every dive feeds from Z {want}: {pl:?}");
        // A stated height over the tool feeds the whole descent: no rapid
        // goes down between the clearance plane and the cut.
        let low_rapid = t.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < want - EPS);
        assert!(!low_rapid, "{fs:?}: a rapid goes under Z {want}");
    }
    p.links.approach.feed_start = FeedStart::AbsoluteZ(-1.0);
    let e = contour(&two_rects(), &p).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains(FEED_START_REFUSAL), "two rings: {e}");
}

#[test]
fn ring_to_ring_auto_dive_rapids_to_plunge_height_and_zero_feeds_from_hop() {
    // #6459: in FeedStart::Auto with a positive plunge height, ring-to-ring
    // dives rapid to top_z + plunge_height (capped at hop_z), matching ring 1.
    for (pass, stay_limit) in [(Link::Retract, None), (Link::Clearance, None), (Link::KeepDown, Some(1.0))] {
        let mut p = contour_params(FeedStart::Auto);
        p.links.pass = pass;
        if let Some(lim) = stay_limit {
            p.links.max_stay_down = lim;
        }
        p.links.approach.plunge_height = 2.0;
        let t = contour(&two_rects(), &p).expect("two closed rings auto");
        let pl = plunges(&t);
        assert_eq!(pl.len(), 4, "{pass:?}: {pl:?}");
        assert!(
            pl.iter().all(|(from, _)| (from - 2.0).abs() < EPS),
            "{pass:?}: every ring dive must start at Z 2.0 (plunge_height): {pl:?}"
        );
        let low_rapid = t.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < 2.0 - EPS);
        assert!(!low_rapid, "{pass:?}: rapid went below plunge_height Z 2.0");
        if pass == Link::Clearance {
            // Clearance link drops directly from CLEAR to 2.0 without an intermediate stop at HOP.
            let mid_hop = t.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && (m.to.z - HOP).abs() < EPS);
            assert!(!mid_hop, "Clearance + positive Auto plunge_height should skip intermediate HOP stop");
        }

        // Plunge height larger than hop_z - entry_top() caps cleanly at hop_z.
        p.links.approach.plunge_height = 20.0;
        let t_cap = contour(&two_rects(), &p).expect("two closed rings capped plunge height");
        let pl_cap = plunges(&t_cap);
        assert_eq!(pl_cap.len(), 4, "{pass:?} h=20: {pl_cap:?}");
        assert!(
            pl_cap.iter().all(|(from, _)| (from - HOP).abs() < EPS),
            "{pass:?} h=20: plunges must cap at HOP ({HOP}): {pl_cap:?}"
        );

        // Zero plunge height keeps feeding from the retract plane (hop_z).
        p.links.approach.plunge_height = 0.0;
        let t0 = contour(&two_rects(), &p).expect("two closed rings zero plunge height");
        let pl0 = plunges(&t0);
        assert_eq!(pl0.len(), 4, "{pass:?} h=0: {pl0:?}");
        assert!(
            pl0.iter().all(|(from, _)| *from >= HOP - EPS),
            "{pass:?} h=0: plunges must feed from hop_z/clearance: {pl0:?}"
        );
    }

    // Carried stock above hop_z (entry_top = 18.0 > HOP = 15.0): Clearance link
    // must stop at entry_top (18.0) rather than rapiding into carried stock at 15.0.
    let mut p = contour_params(FeedStart::Auto);
    p.links.pass = Link::Clearance;
    p.links.approach.plunge_height = 2.0;
    p.links.approach.material_top = Some(18.0);
    let tc = contour(&two_rects(), &p).expect("carried stock two rings");
    let low_carried = tc.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < 18.0 - EPS);
    assert!(!low_carried, "Clearance rapid dipped below carried stock Z 18.0");
}

/// The descents that are not vertical plunges: helix turns and ramp legs.
fn shaped_descents(t: &Toolpath) -> Vec<camcraft_motion::cl::Move> {
    t.moves.iter().filter(|m| m.kind != MoveKind::Plunge && m.kind != MoveKind::Rapid && m.to.z < m.from.z).copied().collect()
}

#[test]
fn feed_start_leaves_helix_and_ramp_entries_unchanged() {
    // The helix fits this pocket: its whole path is unchanged.
    let auto = pocket_ok(Entry3D::Helix, FeedStart::Auto);
    assert!(!shaped_descents(&auto).is_empty(), "the helix descends by turns");
    for fs in [FeedStart::AboveMaterial(0.0), FeedStart::AbsoluteZ(1.0)] {
        assert_eq!(auto.moves, pocket_ok(Entry3D::Helix, fs).moves, "helix with {fs:?}");
    }
    // Ramp legs keep their own start heights; only a vertical plunge
    // that stands in follows the feed start.
    let auto = pocket_ok(Entry3D::Ramp, FeedStart::Auto);
    for fs in [FeedStart::AboveMaterial(0.0), FeedStart::AbsoluteZ(1.0)] {
        assert_eq!(shaped_descents(&auto), shaped_descents(&pocket_ok(Entry3D::Ramp, fs)), "ramp with {fs:?}");
    }
}

#[test]
fn feed_start_bad_values_are_refused_at_the_door() {
    for fs in [FeedStart::AboveMaterial(-0.5), FeedStart::AboveMaterial(f64::NAN), FeedStart::AbsoluteZ(f64::INFINITY)] {
        let a = Approach { feed_start: fs, ..Approach::DEFAULT };
        assert!(a.validate().is_err_and(|e| e.contains("feed-start")), "{fs:?}");
    }
    let a = Approach { feed_start: FeedStart::AbsoluteZ(-30.0), ..Approach::DEFAULT };
    assert_eq!(a.validate(), Ok(()), "a low absolute Z is judged at generation, against the material");
}

#[test]
fn feed_start_accepts_the_limit_and_refuses_values_beyond_it() {
    for feed_start in [
        FeedStart::AboveMaterial(100_000.0),
        FeedStart::AbsoluteZ(100_000.0),
        FeedStart::AbsoluteZ(-100_000.0),
    ] {
        let a = Approach { feed_start, ..Approach::DEFAULT };
        assert_eq!(a.validate(), Ok(()), "{feed_start:?}");
    }
    for feed_start in [
        FeedStart::AboveMaterial(100_001.0),
        FeedStart::AbsoluteZ(100_001.0),
        FeedStart::AbsoluteZ(-100_001.0),
    ] {
        let a = Approach { feed_start, ..Approach::DEFAULT };
        assert_eq!(a.validate(), Err(FEED_START_VALUE_REFUSAL), "{feed_start:?}");
    }
}

#[test]
fn feed_start_governs_tab_window_dives_and_repeat_pecks() {
    for (tab_height, depths, ride_depths) in [(1.0, vec![-2.0, -3.0, -4.0], vec![-4.0]), (3.0, vec![-1.0, -2.0, -4.0], vec![-2.0, -4.0])] {
        let mut p = ContourParams {
            lead: Lead::Perpendicular { length: 4.0 },
            tab_count: 2,
            tab_width: 4.0,
            tab_height,
            ..contour_params(FeedStart::AbsoluteZ(8.0))
        };
        // #7117: a tabbed level rides over the tab between its two cuts and
        // comes down from the tab top, under the feed start: that descent is
        // already a feed. The ride stands just above the cut tab top.
        let tab_top = p.bottom_z + tab_height + camcraft_motion::machining2d::TAB_RIDE_LIFT;
        let path = contour(&rect(), &p).expect("tabbed contour");
        let (rides, starts): (Vec<_>, Vec<_>) = plunges(&path).into_iter().partition(|&(from, _)| from == tab_top);
        assert_eq!(starts.iter().map(|&(_, depth)| depth).collect::<Vec<_>>(), depths, "tabs at {tab_height}");
        assert!(starts.iter().all(|&(from, _)| from == 8.0), "tabs at {tab_height}: {starts:?}");
        assert_eq!(rides.iter().map(|&(_, depth)| depth).collect::<Vec<_>>(), ride_depths, "tabs at {tab_height}: rides");
        assert!(path.moves.iter().all(|m| m.kind != MoveKind::Rapid || m.to.z >= m.from.z || m.to.z >= 8.0));

        p.links.approach.feed_start = FeedStart::AbsoluteZ(CLEAR + 10.0);
        let path = contour(&rect(), &p).expect("tabbed contour with high feed start");
        assert!(path.moves.iter().all(|m| m.kind != MoveKind::Rapid || m.to.z >= m.from.z));
        // A feed start over the clearance plane does not lift the ride: it
        // still comes down from over the tab top (before #7117 the hop's dive
        // was held at the retract plane).
        let high_rides = plunges(&path).into_iter().filter(|&(from, _)| from == tab_top).count();
        assert_eq!(high_rides, ride_depths.len(), "tabs at {tab_height}: rides under a high feed start");

        p.links.approach.feed_start = FeedStart::AbsoluteZ(-1.0);
        let err = contour(&rect(), &p).expect_err("feed start below the material");
        assert!(err.to_string().contains(FEED_START_REFUSAL));
    }
}

#[test]
fn feed_start_leaves_slot_plunges_at_the_automatic_heights() {
    let path = |fs| {
        let p = SlotParams {
            links: links(fs),
            tool_diameter: 6.0,
            width: 6.0,
            stock_to_leave: 0.0,
            clearance_z: CLEAR,
            retract_z: Some(HOP),
            top_z: 0.0,
            bottom_z: -4.0,
            stepdown: 2.0,
            stepover: 2.0,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
        };
        slot(Point2::new(0.0, 0.0), Point2::new(30.0, 0.0), &p)
            .unwrap_or_else(|e| panic!("slot with {fs:?}: {e}"))
    };
    let auto = path(FeedStart::Auto);
    assert_eq!(plunges(&auto), [(2.0, -2.0), (0.0, -4.0)]);
    for fs in [FeedStart::AboveMaterial(0.0), FeedStart::AbsoluteZ(-1.0)] {
        let stated = path(fs);
        assert_eq!(plunges(&stated), plunges(&auto), "slot with {fs:?}");
        assert_eq!(stated.moves, auto.moves, "slot with {fs:?}");
    }
}
