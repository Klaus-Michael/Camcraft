//! #6981 (review of 723b20cd3): the per-axis rule holds only where a
//! path's X, Y, Z are the machine's linear X, Y, Z slides, which is a
//! mill's. A lathe lays a turning path's radius on the world +Y meridian
//! (its X slide) and threads in XY half turns about the spindle axis (the
//! spindle turns, not the slides); a mill-turn turns the same way. Every
//! machine that is not a mill keeps the base's slowest-axis rule and its
//! refusals, word for word. Also pinned: a NaN feed and a move too short
//! to square are refused, never passed.
//! Provenance: our own tests over the shipped lathe and mill-turn files.
//! Gate map (M4.4): covers post::machine.

use std::path::Path;

use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{
    AxisLimits, Machine, MachineCheck, SourceLocation, axis_shares, feed_problem, parse_mch, slowest_axis,
};

fn shipped(name: &str) -> Machine {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    parse_mch(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn declared(kind: Option<&str>) -> Machine {
    let ax = |n: &str, f: f64| AxisLimits { name: n.into(), feed: Some(f), ..Default::default() };
    Machine {
        model: "Bench".into(),
        kind: kind.map(str::to_owned),
        axes: vec![ax("X", 4000.0), ax("Y", 4000.0), ax("Z", 1500.0)],
        ..Default::default()
    }
}

fn feed(from: [f64; 3], to: [f64; 3], f: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(from[0], from[1], from[2]), Point3::new(to[0], to[1], to[2]), Some(f))
}

/// The base's rule (main's `check_path`), written out: the slowest stated
/// feed among the axes the chord moves, named as the base named it.
fn base(m: &Machine, i: usize, mv: &Move) -> Option<String> {
    let f = mv.feed?;
    let ceil = m.feed_ceiling([mv.to.x - mv.from.x, mv.to.y - mv.from.y, mv.to.z - mv.from.z])?;
    (f > ceil).then(|| format!("move {i} feeds {f:.0} mm/min, {} tops out at {ceil:.0}", slowest_axis(&m.axes, ceil)))
}

/// The per-axis rule alone would pass `mv`: the case the review found.
fn per_axis_passes(m: &Machine, mv: &Move) -> bool {
    let c = m.move_feed_ceiling(axis_shares(mv)).expect("an axis states a feed");
    mv.feed.is_some_and(|f| f <= c.feed)
}

fn check(m: &Machine, mv: Move) -> Vec<String> {
    let mut out = MachineCheck::default();
    let p = Toolpath::new(vec![mv]);
    out.check_path(m, Some(SourceLocation::Operation("Turn")), &p, [0.0; 3], [false; 3], false);
    out.problems
}

/// Review probes P1a and P1b: a taper on the +Y meridian (the X slide
/// running near the whole feed) on two shipped 2-axis lathes. The base
/// refused both; the per-axis rule passed them at 3x to 5x the X limit.
#[test]
fn a_turning_taper_on_a_two_axis_lathe_keeps_the_base_refusal() {
    for (file, f, want) in [
        ("tormach-15l-slant-pro.mch", 8000.0, "move 0 feeds 8000 mm/min, X tops out at 1524"),
        ("lathe.mch", 10000.0, "move 0 feeds 10000 mm/min, Z tops out at 4000"),
    ] {
        let m = shipped(file);
        let taper = feed([0.0, 20.0, 0.0], [0.0, 10.0, -1.0], f);
        assert!(per_axis_passes(&m, &taper), "{file}: the case under review");
        assert_eq!(base(&m, 0, &taper).as_deref(), Some(want), "{file}");
        assert_eq!(feed_problem(&m, 0, &taper).as_deref(), Some(want), "{file}");
        assert_eq!(check(&m, taper), [format!("Turn: {want}")], "{file}");
    }
}

/// Review probe P2: a thread's half turn about the spindle axis (an XY arc
/// about the origin, as `turning::thread` writes it). The spindle turns;
/// the shares of X and Y are not slide speeds. The base's verdict, either
/// way: refused at F1800 on the 15L (X and Z 1524), and passed at F3500 on
/// `lathe.mch` (the chord moves Y and Z only, Z 4000), which the per-axis
/// rule refused on X's 3000.
#[test]
fn a_thread_half_turn_on_a_lathe_keeps_the_base_verdict() {
    let half = |r: f64, dz: f64, f: f64| feed([0.0, r, 0.0], [0.0, -r, dz], f).with_arc(Point2::new(0.0, 0.0), true);
    let m = shipped("tormach-15l-slant-pro.mch");
    let coarse = half(2.0, -5.0, 1800.0);
    assert!(per_axis_passes(&m, &coarse), "the case under review");
    let want = "move 0 feeds 1800 mm/min, X tops out at 1524";
    assert_eq!(base(&m, 0, &coarse).as_deref(), Some(want));
    assert_eq!(check(&m, coarse), [format!("Turn: {want}")]);
    let m = shipped("lathe.mch");
    let fine = half(20.0, -1.0, 3500.0);
    assert!(!per_axis_passes(&m, &fine) && base(&m, 0, &fine).is_none());
    assert!(check(&m, fine).is_empty(), "the base's verdict on a lathe");
}

/// A mill-turn turns on the same meridian (its own X/Y/Z 4000, C 6000):
/// a taper and a milling slope both keep the base rule on it.
#[test]
fn a_mill_turn_keeps_the_base_refusal() {
    let m = shipped("millturn.mch");
    for mv in [feed([0.0, 20.0, 0.0], [0.0, 10.0, -1.0], 4010.0), feed([0.0, 0.0, 0.0], [10.0, 0.0, -1.0], 4010.0)] {
        assert!(per_axis_passes(&m, &mv));
        let want = base(&m, 0, &mv).expect("the base refuses");
        assert_eq!(check(&m, mv), [format!("Turn: {want}")]);
    }
}

/// The whole class by kind: the per-axis rule is a mill's (declared, or a
/// file that states only X, Y and Z); every other kind keeps the base rule.
#[test]
fn only_a_mill_is_judged_per_axis() {
    let slope = feed([0.0, 0.0, 0.0], [10.0, 0.0, -1.0], 4000.0);
    for kind in [None, Some("mill"), Some("router")] {
        assert_eq!(feed_problem(&declared(kind), 0, &slope), None, "{kind:?}");
    }
    for kind in ["lathe", "mill-turn", "plasma", "waterjet", "laser", "wire_edm", "sinker_edm"] {
        let m = declared(Some(kind));
        assert!(per_axis_passes(&m, &slope), "{kind}");
        assert_eq!(feed_problem(&m, 0, &slope).as_deref(), Some("move 0 feeds 4000 mm/min, Z tops out at 1500"), "{kind}");
    }
}

/// Review SHOULD-FIX: a NaN feed fails closed under both rules (the
/// slowest-axis branch compared `feed > ceil`, which a NaN passes).
#[test]
fn a_nan_feed_is_refused_under_both_rules() {
    let mut flat = feed([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], f64::NAN);
    assert!(feed_problem(&declared(None), 0, &flat).is_some(), "per axis");
    assert!(feed_problem(&declared(Some("lathe")), 0, &flat).is_some(), "a lathe");
    flat.axis = Some([0.0, 0.6, 0.8]);
    assert!(feed_problem(&declared(None), 0, &flat).is_some(), "a leaning move");
}

/// Review SHOULD-FIX: a move whose components square to zero still drives
/// its axis. The base refused it; the length must not underflow to "no move".
#[test]
fn a_move_too_short_to_square_is_still_judged() {
    let m = declared(None);
    let tiny = feed([0.0, 0.0, 0.0], [1e-200, 0.0, 0.0], 5000.0);
    let want = "move 0 feeds 5000 mm/min, X tops out at 4000";
    assert_eq!(base(&m, 0, &tiny).as_deref(), Some(want));
    assert_eq!(feed_problem(&m, 0, &tiny).as_deref(), Some(want));
}
