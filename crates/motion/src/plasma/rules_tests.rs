//! The plasma path rules and action points (#4583): corner slowdown and
//! THC lock, the small-hole lock, the cut-end and lead-in rules, a
//! manual action point with a named signal, the refusals by name, and
//! the signal spans round-tripping through the text dump.

use super::*;
use crate::cl::{text, ContourRole, Move, Signal, SignalSpan, Toolpath, TorchSpan};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new(
        (0..96)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 96.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect(),
    )
    .unwrap()
}

const FEED: f64 = 2500.0;

fn params(rules: PathRules) -> PlasmaParams {
    PlasmaParams {
        kerf: 1.5,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(FEED),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules,
        tabs: None,
        leads: Default::default(),
        finish: Default::default(),
    }
}

/// A 100 x 60 plate with a Ø40 hole and a Ø10 (small) hole: cut order
/// C0 and C1 the holes, C2 the outline.
fn cut(rules: PathRules) -> Result<Toolpath, GenError> {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0), circle(75.0, 30.0, 5.0)];
    let part = Region::new(loops.clone()).unwrap();
    plasma_profile(&loops, &[], &part, &params(rules))
}

fn len(m: &Move) -> f64 {
    let mut at = Point2::new(m.from.x, m.from.y);
    let mut l = 0.0;
    for (_, q) in m.chords(0.0005) {
        l += (q.x - at.x).hypot(q.y - at.y);
        at = q;
    }
    l
}

fn torch(path: &Toolpath, role: ContourRole, small: bool) -> TorchSpan {
    *path.plasma.as_ref().unwrap().torches.iter().find(|t| t.role == role && t.small.is_some() == small).unwrap()
}

fn signals(path: &Toolpath, t: &TorchSpan, s: &Signal) -> Vec<SignalSpan> {
    let rec = path.plasma.as_ref().unwrap();
    rec.signals.iter().filter(|g| &g.signal == s && g.first >= t.on && g.last <= t.off).cloned().collect()
}

/// The lit length of torch `t` cut at `feed`.
fn length_at(path: &Toolpath, t: &TorchSpan, feed: f64) -> f64 {
    path.moves[t.on..=t.off].iter().filter(|m| m.feed.is_some_and(|f| (f - feed).abs() < 1e-6)).map(len).sum()
}

fn corner_rule() -> CornerRule {
    CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None }
}

#[test]
fn the_corner_rule_slows_and_locks_the_thc_round_each_outline_corner() {
    let path = cut(PathRules { corner: Some(corner_rule()), ..PathRules::default() }).unwrap();
    let outer = torch(&path, ContourRole::Outer, false);
    let slow = length_at(&path, &outer, 0.5 * FEED);
    assert!((slow - 16.0).abs() < 0.05, "2 + 2 mm round each of the 4 corners, got {slow}");
    let locks = signals(&path, &outer, &Signal::ThcLock);
    assert_eq!(locks.len(), 4, "{locks:?}");
    for g in &locks {
        let m = &path.moves[g.first..=g.last];
        assert!(m.iter().all(|m| m.feed == Some(0.5 * FEED)), "the lock spans the slowed moves");
        let corner = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]
            .into_iter()
            .map(|(x, y)| (m[0].from.x - x).hypot(m[0].from.y - y))
            .fold(f64::INFINITY, f64::min);
        assert!(corner < 3.0, "a lock starts {corner} mm from the nearest corner");
    }
    // The round holes have no corner under 100 degrees.
    let hole = torch(&path, ContourRole::Inner, false);
    assert!(signals(&path, &hole, &Signal::ThcLock).is_empty());
    assert_eq!(length_at(&path, &hole, 0.5 * FEED), 0.0);
    assert!(path.plasma.as_ref().unwrap().is_sane(&path.moves));
}

#[test]
fn no_rule_lays_the_path_move_for_move() {
    let plain = cut(PathRules::default()).unwrap();
    assert!(plain.plasma.as_ref().unwrap().signals.is_empty());
    let loose = cut(PathRules {
        corner: Some(CornerRule { angle: 10.0, ..corner_rule() }),
        ..PathRules::default()
    })
    .unwrap();
    assert_eq!(plain.moves, loose.moves, "a rule that finds no corner changes no move");
}

#[test]
fn the_small_hole_lock_covers_the_whole_small_hole() {
    let path = cut(PathRules { small_hole_thc_lock: true, ..PathRules::default() }).unwrap();
    let small = torch(&path, ContourRole::Inner, true);
    assert_eq!(signals(&path, &small, &Signal::ThcLock), vec![SignalSpan { first: small.on, last: small.off, signal: Signal::ThcLock }]);
    let big = torch(&path, ContourRole::Inner, false);
    assert!(signals(&path, &big, &Signal::ThcLock).is_empty(), "only the small hole is locked");
    assert!(path.moves[small.on..=small.off].iter().all(|m| m.feed == Some(FEED * SMALL_HOLE_FEED)));
}

#[test]
fn the_cut_end_rule_slows_and_locks_through_the_lead_out() {
    let path = cut(PathRules { cut_end: Some(EndRule { distance: 5.0, feed: 0.7, thc_lock: true }), ..PathRules::default() }).unwrap();
    let outer = torch(&path, ContourRole::Outer, false);
    let slow = length_at(&path, &outer, 0.7 * FEED);
    assert!((slow - 8.0).abs() < 0.05, "5 mm of cut and the 3 mm lead-out, got {slow}");
    let locks = signals(&path, &outer, &Signal::ThcLock);
    assert_eq!(locks.len(), 1);
    assert_eq!(locks[0].last, outer.off, "the THC stays locked to the torch off");
}

#[test]
fn the_lead_in_rule_slows_the_lead_in_only() {
    let path = cut(PathRules { lead_in: Some(LeadInRule { feed: 0.6, thc_lock: false }), ..PathRules::default() }).unwrap();
    let outer = torch(&path, ContourRole::Outer, false);
    assert_eq!(path.moves[outer.on].feed, Some(0.6 * FEED), "the lead-in arc");
    let slow = length_at(&path, &outer, 0.6 * FEED);
    assert!((slow - 4.0).abs() < 0.05, "the 4 mm lead-in, got {slow}");
    assert!(path.plasma.as_ref().unwrap().signals.is_empty());
}

#[test]
fn an_action_point_holds_a_named_signal_and_a_slow_feed() {
    let a = ActionPoint { at: Point2::new(50.0, 0.0), length: 10.0, feed: 0.4, thc_lock: false, signal: Some("MARK".into()) };
    let path = cut(PathRules { actions: vec![a], ..PathRules::default() }).unwrap();
    let outer = torch(&path, ContourRole::Outer, false);
    let slow = length_at(&path, &outer, 0.4 * FEED);
    assert!((slow - 10.0).abs() < 0.05, "got {slow}");
    let marks = signals(&path, &outer, &Signal::Named("MARK".into()));
    assert_eq!(marks.len(), 1);
    let m = &path.moves[marks[0].first];
    assert!((m.from.x - 50.0).abs() < 0.01 && (m.from.y + 0.75).abs() < 0.01, "starts on the kerf line under the point: {m:?}");
    assert!(path.notes.iter().any(|n| n.contains("action point A1 lies on contour C2")), "{:?}", path.notes);
}

#[test]
fn path_rules_refuse_by_name() {
    let err = |r: PathRules| match cut(r) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected a refusal"),
    };
    let far = ActionPoint { at: Point2::new(50.0, -20.0), length: 5.0, feed: 0.5, thc_lock: false, signal: None };
    assert!(err(PathRules { actions: vec![far], ..PathRules::default() }).contains("action point A1"));
    let idle = ActionPoint { at: Point2::new(50.0, 0.0), length: 5.0, feed: 1.0, thc_lock: false, signal: None };
    assert!(err(PathRules { actions: vec![idle], ..PathRules::default() }).contains("does nothing"));
    let bad_name = ActionPoint { at: Point2::new(50.0, 0.0), length: 5.0, feed: 1.0, thc_lock: false, signal: Some("THC".into()) };
    assert!(err(PathRules { actions: vec![bad_name], ..PathRules::default() }).contains("signal name"));
    assert!(err(PathRules { corner: Some(CornerRule { feed: 1.5, ..corner_rule() }), ..PathRules::default() }).contains("feed factor"));
    assert!(err(PathRules { corner: Some(CornerRule { before: 0.0, after: 0.0, ..corner_rule() }), ..PathRules::default() })
        .contains("distance before or after"));

    let loops = vec![rect(0.0, 0.0, 100.0, 60.0)];
    let part = Region::new(loops.clone()).unwrap();
    let rules = PathRules { corner: Some(corner_rule()), ..PathRules::default() };
    let comp = PlasmaParams { control_comp: true, ..params(rules.clone()) };
    assert!(plasma_profile(&loops, &[], &part, &comp).unwrap_err().to_string().contains("computer's kerf offset"));
    let auto = PlasmaParams { feed: None, ..params(rules) };
    assert!(plasma_profile(&loops, &[], &part, &auto).unwrap_err().to_string().contains("AutoFS"));
    let lock_only = PathRules { small_hole_thc_lock: true, ..PathRules::default() };
    assert!(plasma_profile(&loops, &[], &part, &PlasmaParams { feed: None, ..params(lock_only) }).is_ok(), "a lock needs no feed");
}

#[test]
fn signal_spans_round_trip_through_the_dump() {
    let a = ActionPoint { at: Point2::new(100.0, 30.0), length: 6.0, feed: 1.0, thc_lock: true, signal: Some("MARK".into()) };
    let path = cut(PathRules {
        corner: Some(corner_rule()),
        small_hole_thc_lock: true,
        cut_end: Some(EndRule { distance: 3.0, feed: 0.8, thc_lock: true }),
        actions: vec![a],
        ..PathRules::default()
    })
    .unwrap();
    let dump = text::to_text(&path).unwrap();
    assert!(dump.contains("; THC OFF") && dump.contains("; SIGNAL ON MARK"), "{dump}");
    let back = text::from_text(&dump).unwrap();
    assert_eq!(back.plasma, path.plasma);
}

/// #5052: the shared lay keeps plasma's note words - an action point that
/// runs past its torch off says so, and the summary counts the THC locks.
#[test]
fn plasma_rule_notes_keep_their_words_after_the_shared_lay() {
    let a = ActionPoint { at: Point2::new(50.0, 0.0), length: 1000.0, feed: 0.5, thc_lock: false, signal: None };
    let path = cut(PathRules { actions: vec![a], ..PathRules::default() }).unwrap();
    assert!(path.notes.iter().any(|n| n.starts_with("plasma: action point A1 runs past the torch off of contour C2")), "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.starts_with("plasma: path rules - 0 corner(s) found") && n.ends_with("the THC locked over 0 piece(s)")), "{:?}", path.notes);
}

/// #5053: the corner rule with its dwell.
fn dwelling(secs: f64) -> PathRules {
    PathRules { corner: Some(CornerRule { dwell: Some(secs), ..corner_rule() }), ..PathRules::default() }
}

#[test]
fn the_corner_dwell_stands_once_at_each_ruled_corner_and_nowhere_else() {
    let path = cut(dwelling(0.5)).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    let outer = torch(&path, ContourRole::Outer, false);
    assert_eq!(rec.dwells.len(), 4, "one dwell at each of the 4 outline corners: {:?}", rec.dwells);
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];
    let mut met = [0usize; 4];
    for d in &rec.dwells {
        assert_eq!(d.secs, 0.5);
        assert!(outer.on <= d.at && d.at <= outer.off, "the dwell rides the outline's lit span: {d:?}");
        let end = path.moves[d.at].to;
        let (k, gap) = corners
            .iter()
            .enumerate()
            .map(|(k, (x, y))| (k, (end.x - x).hypot(end.y - y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        // The kerf ring turns round the corner at the kerf radius, 0.75
        // mm: the dwell stands on the corner's bisector, mid-join.
        assert!((gap - 0.75).abs() < 0.01, "a dwell {gap} mm from the nearest corner");
        let (cx, cy) = corners[k];
        assert!(((end.x - cx).abs() - (end.y - cy).abs()).abs() < 0.01, "off the bisector: {end:?}");
        assert_eq!(path.moves[d.at].feed, Some(0.5 * FEED), "the dwell lies inside the slowed stretch");
        met[k] += 1;
    }
    assert_eq!(met, [1; 4], "each corner once");
    // The round holes have no corner under the angle: no dwell there.
    for hole in [torch(&path, ContourRole::Inner, false), torch(&path, ContourRole::Inner, true)] {
        assert!(rec.dwells.iter().all(|d| d.at < hole.on || d.at > hole.off), "no dwell on a round hole");
    }
    assert!(path.notes.iter().any(|n| n.contains("the torch dwells at 4 corner(s)")), "{:?}", path.notes);
    let back = text::from_text(&text::to_text(&path).unwrap()).unwrap();
    assert_eq!(back.plasma, path.plasma, "the dwells round-trip the dump");
}

#[test]
fn with_the_dwell_off_the_corner_rule_lays_no_dwell_and_the_moves_it_always_laid() {
    let plain = cut(PathRules { corner: Some(corner_rule()), ..PathRules::default() }).unwrap();
    assert!(plain.plasma.as_ref().unwrap().dwells.is_empty());
    assert!(!plain.notes.iter().any(|n| n.contains("dwell")), "{:?}", plain.notes);
    assert!(cut(PathRules::default()).unwrap().plasma.unwrap().dwells.is_empty());
    // A dwell only splits a piece at its corner (zero motion): the slowed
    // length (to the chord tolerance of the split arcs) and the locks are
    // the same, and the moves end where they ended.
    let dwelt = cut(dwelling(0.25)).unwrap();
    let (a, b) = (torch(&plain, ContourRole::Outer, false), torch(&dwelt, ContourRole::Outer, false));
    let (la, lb) = (length_at(&plain, &a, 0.5 * FEED), length_at(&dwelt, &b, 0.5 * FEED));
    assert!((la - lb).abs() < 1e-3, "{la} against {lb}");
    assert_eq!(plain.moves[a.off].to, dwelt.moves[b.off].to);
    assert_eq!(signals(&dwelt, &b, &Signal::ThcLock).len(), 4);
}

#[test]
fn a_corner_dwell_the_records_cannot_state_is_refused_by_name() {
    for bad in [-1.0, 0.0, 0.0004, f64::NAN, f64::INFINITY, 60.5] {
        let why = cut(dwelling(bad)).map(|_| ()).unwrap_err().to_string();
        assert!(why.contains("corner dwell must lie from 0.001 to 60 s"), "{bad}: {why}");
    }
    assert!(cut(dwelling(60.0)).is_ok() && cut(dwelling(0.001)).is_ok());
}

#[test]
fn the_corner_dwell_stands_on_the_bisector_of_an_inside_corner_too() {
    // An L plate: five outside corners and one inside corner at (40, 30),
    // where the kerf ring meets itself at a sharp vertex r / sin 45 deg off.
    let l = Loop::new(
        [(0.0, 0.0), (80.0, 0.0), (80.0, 30.0), (40.0, 30.0), (40.0, 60.0), (0.0, 60.0)]
            .into_iter()
            .map(|(x, y)| Point2::new(x, y))
            .collect(),
    )
    .unwrap();
    let part = Region::new(vec![l.clone()]).unwrap();
    let path = plasma_profile(&[l], &[], &part, &params(dwelling(0.5))).unwrap();
    let rec = path.plasma.as_ref().unwrap();
    assert_eq!(rec.dwells.len(), 6, "{:?}", rec.dwells);
    let end = path.moves[rec.dwells.iter().map(|d| d.at).find(|&i| {
        let e = path.moves[i].to;
        (e.x - 40.0).hypot(e.y - 30.0) < 2.0
    }).expect("a dwell at the inside corner")]
    .to;
    let off = 0.75 / std::f64::consts::FRAC_1_SQRT_2;
    assert!(((end.x - 40.0).hypot(end.y - 30.0) - off).abs() < 0.01, "the ring's vertex: {end:?}");
    assert!(((end.x - 40.0) - (end.y - 30.0)).abs() < 0.01, "on the bisector: {end:?}");
}
