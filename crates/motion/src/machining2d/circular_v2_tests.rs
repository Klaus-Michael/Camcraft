//! Unit tests of the V2 Circular (#4888): the half circles of a level, the
//! proofs on hand-changed moves, the refusals and the work bound. The paths
//! are read by the independent measure in `tests/kernel_laws/circular_v2.rs`.
//! Provenance: our own tests.

use super::path::{Sizes, Start, Track, sizes, track};
use super::*;
use crate::cl::Move;
use crate::links::Links;

pub(super) fn band(name: &str, lo: f64, hi: f64, r: f64) -> Band {
    Band { name: name.into(), lo, hi, r }
}

/// The seeded job of the window with a tool of 10 mm: R25, stepover 3, stepdown 5, 20 deep, plunge.
pub(super) fn params() -> CircularParams {
    let mut links = Links::PLANAR;
    (links.approach.stock_top, links.approach.center_cutting) = (Some(20.0), true);
    CircularParams {
        center: Point2::new(4.0, -7.0),
        radius: 25.0,
        bottom_z: 0.0,
        top_z: 20.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 3.0,
        stepdown: 5.0,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: false,
        pass_start: PassStart::Auto,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        links,
    }
}

pub(super) fn job(bands: &[Band]) -> CircularV2Job<'_> {
    CircularV2Job { raw_top: 20.0, hole_top: 20.0, beside: &[], stock_bottom: 0.0, flute: Some(band("flute", 0.0, 22.0, 5.0)), bands, obstacles: &[] }
}

pub(super) fn plan(p: &CircularParams) -> Result<Toolpath, String> {
    circular_v2(p, &job(&[band("shank", 22.0, 62.0, 5.0)])).map_err(|e| e.to_string())
}

pub(super) fn made(rc: f64, r: f64, step: f64, start: Start) -> (Sizes, Track) {
    let s = sizes("test", rc, r, step, start).expect("sizes");
    (s, track(s, rc, r, 10.0))
}

/// The room, the tool radius, the stepover and the start: from the smallest hole to a large one.
const ROOMS: [(f64, f64, f64, Start); 9] = [
    (0.05, 3.0, 3.0, Start::Plunge),
    (0.3, 3.0, 3.0, Start::Plunge),
    (0.3, 3.0, 0.1, Start::Plunge),
    (0.31, 3.0, 3.0, Start::Plunge),
    (1.2, 3.0, 3.0, Start::Helix(1.0)),
    (0.25, 3.0, 3.0, Start::Helix(0.2)),
    (3.0, 3.0, 0.3, Start::Plunge),
    (22.0, 3.0, 3.0, Start::Plunge),
    (95.0, 25.0, 20.0, Start::Helix(13.0)),
];

#[test]
fn each_half_circle_is_tangent_to_the_next_and_the_level_ends_away_from_the_wall() {
    for (rc, r, step, start) in ROOMS {
        let (_, t) = made(rc, r, step, start);
        let halves: Vec<_> = t.halves().collect();
        for (k, w) in halves.windows(2).enumerate() {
            // The two centres and the joint are on the X axis, on the same side of the joint: one tangent, no corner.
            let x = t.xs[k + 1];
            assert!((x - w[0].cx) * (x - w[1].cx) > 0.0, "{rc}: a corner at joint {k}: {:?}", t.xs);
            assert!(w[0].upper != w[1].upper);
        }
        assert!(t.xs[t.onto..t.onto + 3].iter().map(|x| x.abs()).all(|x| x == rc), "the wall circle is exact: {:?}", t.xs);
        assert!(t.xs.iter().all(|x| x.abs() <= rc));
        let end = t.xs.last().expect("an end").abs();
        assert!(rc - end >= (0.5 * rc).min(r) - 1e-12 && t.rise > 0.0, "the lift is away from the wall: {end} of {rc}");
        assert!(t.step("test").is_ok(), "{rc}: one arc for each half circle");
    }
}

#[test]
fn no_turn_takes_more_than_the_stepover_and_the_wall_circle_takes_its_allowance() {
    for (rc, r, step, start) in ROOMS {
        let (s, t) = made(rc, r, step, start);
        let two_on = |k: usize| t.xs.get(k + 2).map(|x| x.abs() - t.xs[k].abs());
        for k in 0..t.onto.saturating_sub(2) {
            assert!(two_on(k).is_none_or(|d| d <= step + 1e-9), "{rc}: the turn at {k} takes {:?} of {step}", two_on(k));
        }
        if let Some(ring) = s.ring {
            assert!((rc - ring - 0.2f64.min(step)).abs() < 1e-12);
            assert_eq!(t.xs[t.onto - 1], ring, "the ring closes before the wall");
            assert_eq!(t.xs[t.onto - 2], -ring);
        }
    }
    let (_, t) = made(22.0, 3.0, 3.0, Start::Plunge);
    assert_eq!((t.turns, t.xs[0]), (7, 1.0), "7 turns of 2.971 mm from the radius 1");
    assert!((t.pitch - 20.8 / 7.0).abs() < 1e-12);
    // A whole number of steps gives no sliver turn.
    let (s, _) = made(10.2, 3.0, 3.0, Start::Helix(1.0));
    assert_eq!(s.turns, 3.0);
}

#[test]
fn the_short_form_and_a_helix_on_the_ring_have_no_spiral() {
    let (_, t) = made(0.05, 3.0, 3.0, Start::Plunge);
    assert_eq!((t.xs, t.rise), (vec![0.025, -0.05, 0.05, -0.05, -0.025], 0.0125));
    let (_, t) = made(1.2, 3.0, 3.0, Start::Helix(1.0));
    assert_eq!((t.turns, t.xs[0]), (0, 1.0));
    let why = sizes("test", 1.19, 3.0, 3.0, Start::Helix(1.0)).expect_err("no room").to_string();
    assert!(why.contains("the largest that fits this hole is 0.990 mm"), "{why}");
}

#[test]
fn the_default_job_is_planned_with_one_entry_and_one_lift_for_each_level() {
    let path = plan(&params()).unwrap_or_else(|e| panic!("{e}"));
    let lifts = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z > m.from.z).count();
    let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert_eq!((lifts, plunges), (4, 4));
    assert!(path.moves.iter().all(|m| m.kind != MoveKind::Feed || m.arc.is_some()), "only arcs cut");
    // The load stage reads the cut itself: at most the stepover and its 5 percent, and not far under the radial step.
    let read = path.notes.iter().find_map(|n| n.strip_prefix("V2 circular: 7 turns a level at a 2.686 mm step, then one circle on the wall; the widest cut reads ")?.split(' ').next()?.parse::<f64>().ok());
    assert!(read.is_some_and(|w| (2.6..=3.15).contains(&w)), "{read:?} {:?}", path.notes);
}

#[test]
fn conventional_is_the_exact_mirror() {
    let (up, down) = (plan(&params()).expect("climb"), plan(&CircularParams { climb: false, ..params() }).expect("conventional"));
    assert_eq!(up.moves.len(), down.moves.len());
    for (a, b) in up.moves.iter().zip(&down.moves) {
        assert!((a.to.x - b.to.x).abs() < 1e-9 && (a.to.y + b.to.y + 14.0).abs() < 1e-9 && a.to.z == b.to.z);
        assert!(a.arc.zip(b.arc).is_none_or(|(p, q)| p.ccw != q.ccw));
        assert_eq!(a.arc.is_some(), b.arc.is_some());
    }
}

type Edit = fn(&mut CircularParams);

#[test]
fn each_setting_that_is_not_planned_is_refused_by_name() {
    let cases: [(&str, Edit); 21] = [
        ("Vault", |p| p.vault = true),
        ("Outside", |p| p.pass_start = PassStart::Outside),
        ("Ramp entry", |p| p.entry = Entry3D::Ramp),
        ("Arc entry", |p| p.entry = Entry3D::Arc),
        ("level transition", |p| p.links.transition = Some(Entry3D::Helix)),
        ("helix pitch", |p| p.links.helix_pitch = 0.5),
        ("keep-down link", |p| p.links.level = Link::KeepDown),
        ("retract-plane", |p| p.links.level = Link::Retract),
        ("cutter compensation", |p| p.links.approach.compensation = crate::approach::Compensation::Control),
        ("Lead out", |p| p.links.approach.lead_out = Some(crate::machining2d::Lead::Perpendicular { length: 2.0 })),
        ("over the tool radius (5.000 mm)", |p| p.stepover = 5.1),
        ("negative stock to leave", |p| p.stock_to_leave = -0.1),
        ("clearance plane", |p| p.clearance_z = 20.0),
        ("top of the stock", |p| p.links.approach.stock_top = None),
        ("under the bottom of the stock", |p| p.bottom_z = -0.5),
        ("no depth", |p| (p.bottom_z, p.top_z) = (20.0, 20.0)),
        ("Use Drill or Bore", |p| p.radius = 5.04),
        ("does not cut at its centre. Set Entry to Helix", |p| p.links.approach.center_cutting = false),
        ("over the tool radius (5.000 mm) a core", |p| (p.entry, p.helix_radius) = (Entry3D::Helix, 5.5)),
        ("2.500 mm or more", |p| (p.entry, p.links.approach.center_cutting) = (Entry3D::Helix, false)),
        ("too much work", |p| (p.radius, p.stepover, p.stepdown) = (1000.0, 0.1, 0.05)),
    ];
    for (words, edit) in cases {
        let mut p = params();
        edit(&mut p);
        let why = plan(&p).expect_err(words);
        assert!(why.contains(words), "{words}: {why}");
    }
    // These keep their old names or have no meaning of their own here.
    for ok in [|p: &mut CircularParams| p.pass_start = PassStart::Inside, |p| p.links.level = Link::Auto, |p| p.links.transition = Some(Entry3D::Plunge)] as [Edit; 3] {
        let mut p = params();
        ok(&mut p);
        assert_eq!(plan(&p).expect("planned").moves, plan(&params()).expect("planned").moves);
        assert!(circular_v2_settings(&p));
    }
    assert!(!circular_v2_settings(&CircularParams { vault: true, ..params() }));
}

#[test]
fn the_shank_and_the_holder_are_read_against_the_raw_top() {
    let run = |p: &CircularParams, bands: &[Band], raw: f64| circular_v2(p, &CircularV2Job { raw_top: raw, hole_top: raw, ..job(bands) }).map(|_| ()).map_err(|e| e.to_string());
    let wide = [band("shank", 15.0, 60.0, 6.0)];
    // At Z5 the shank starts at Z20: it reaches the top of the block, 1 mm wider than the cutter.
    let why = run(&params(), &wide, 20.0).expect_err("the shank hits");
    assert!(why.contains("Z5.000: the shank (Ø12.0) is 1.000 mm too wide for the hole, from Z20.000 up"), "{why}");
    // The stock over the hole is at 14.9 and the shank starts at 15: free, but not with a rib of 15 beside the hole.
    let mut low = params();
    (low.top_z, low.links.approach.stock_top) = (14.9, Some(14.9));
    assert!(run(&low, &wide, 14.9).is_ok());
    assert!(run(&low, &wide, 15.1).expect_err("the rib").contains("stands up to Z15.100"));
    assert!(run(&low, &wide, 15.0).expect_err("contact").contains("shank"), "the shank rests on the rib");
    // The clearance plane is over the hole and under the rib.
    assert!(run(&params(), &[], 31.0).expect_err("a rib over the clearance plane").contains("above the top of the stock (Z31.000)"));
    // Each band is read, and a shank as wide as the cutter is free.
    let two = [band("shank", 15.0, 18.0, 5.0), band("holder", 18.0, 60.0, 22.0)];
    assert!(run(&params(), &two, 20.0).expect_err("the holder").contains("holder"));
    assert!(run(&params(), &two[..1], 20.0).is_ok());
    let deep = CircularParams { stepdown: 23.0, ..params() };
    assert!(run(&CircularParams { top_z: 23.0, ..deep }, &[], 20.0).expect_err("flute").contains("deeper than the flute (22.000 mm)"));
    let none = CircularV2Job { flute: None, ..job(&[]) };
    assert!(circular_v2(&params(), &none).expect_err("no flute").to_string().contains("needs the flute"));
}

#[test]
fn a_fixture_in_reach_is_refused_with_its_name_and_contact_counts() {
    let bands = [band("shank", 22.0, 62.0, 5.0), band("holder", 62.0, 90.0, 22.0)];
    let run = |bx: [f64; 6]| {
        let obstacles = [Obstacle { who: "fixture 'jaw'".into(), bx }];
        circular_v2(&params(), &CircularV2Job { obstacles: &obstacles, ..job(&bands) }).map(|_| ()).map_err(|e| e.to_string())
    };
    // The hole is about X4: the cutter reaches X29, the holder (from Z62) X46.
    assert!(run([29.0, -50.0, 0.0, 60.0, 50.0, 30.0]).expect_err("contact").contains("flute (Ø10.0) off the fixture 'jaw'"));
    assert!(run([29.01, -50.0, 0.0, 60.0, 50.0, 61.9]).is_ok());
    assert!(run([29.01, -50.0, 0.0, 60.0, 50.0, 62.0]).expect_err("the holder rests on it").contains("holder"));
    assert!(run([45.9, -50.0, 0.0, 60.0, 50.0, 62.1]).expect_err("the holder").contains("holder"));
    assert!(run([46.1, -50.0, 0.0, 60.0, 50.0, 90.0]).is_ok());
    assert!(run([3.0, -8.0, 0.0, 5.0, -6.0, 1.0]).is_err(), "a clamp over the floor of the hole");
    assert!(run([3.0, -8.0, -10.0, 5.0, -6.0, 0.0]).is_ok(), "under the floor it is out of the way");
    assert!(run([f64::NAN, -50.0, 0.0, 60.0, 50.0, 30.0]).is_err(), "a box that is no number is never free");
}

#[test]
fn a_column_is_clear_only_inside_the_wall_and_above_the_stock() {
    let bands = [band("flute", 0.0, 10.0, 5.0), band("holder", 10.0, 40.0, 22.0)];
    let all: Vec<(&Band, f64)> = bands.iter().map(|b| (b, 20.0)).collect();
    let hit = |off: f64, z: f64| check::column_clear(&all, off, z, 25.0).map(|b| b.name.clone());
    assert_eq!(hit(3.0, 9.0), None, "the holder at R22 + 3 touches the wall and does not cut it");
    assert_eq!(hit(3.1, 9.0).as_deref(), Some("holder"));
    assert_eq!(hit(3.1, 10.0), None, "the holder is above the stock");
    assert_eq!(hit(20.1, 9.0).as_deref(), Some("flute"));
}

/// The facts of [`params`] as the proofs read them.
fn judged(moves: Vec<Move>, edit: impl Fn(&mut check::Facts<'_>)) -> Result<(), String> {
    let flute = band("flute", 0.0, 22.0, 5.0);
    let bands = [(&flute, 20.0)];
    let levels = [(15.0, 20.0), (10.0, 15.0), (5.0, 10.0), (0.0, 5.0)];
    let mut f = check::Facts {
        at: Point2::new(4.0, -7.0),
        rc: 20.0,
        r: 5.0,
        levels: &levels,
        raw_top: 20.0,
        hole_top: 20.0,
        clearance: 30.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        plunge: true,
        angle: 3.0,
        bands: &bands,
    };
    edit(&mut f);
    check::judge(&Toolpath::new(moves), &f)
}

#[test]
fn the_proofs_read_the_moves_and_name_what_is_wrong() {
    let good = plan(&params()).expect("planned").moves;
    assert_eq!(judged(good.clone(), |_| {}), Ok(()));
    let red = |why: &str, words: &str, edit: &dyn Fn(&mut Vec<Move>)| {
        let mut m = good.clone();
        edit(&mut m);
        let e = judged(m, |_| {}).expect_err(why);
        assert!(e.contains(words), "{why}: {e}");
    };
    let at = |k: usize| good.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed).nth(k).map(|(i, _)| i).expect("a cut");
    red("a gap", "one path", &|m| m.retain(|n| *n != good[5]));
    red("no last lift", "end at the clearance", &|m| m.truncate(good.len() - 1));
    red("a wrong feed", "wrong feed", &|m| m[at(3)].feed = Some(200.0));
    red("a chord for an arc", "no arc", &|m| m[at(3)].arc = None);
    red("a rapid down to the floor", "too near", &|m| m.iter_mut().filter(|m| m.kind == MoveKind::Plunge).for_each(|m| (m.kind, m.feed) = (MoveKind::Rapid, None)));
    red("the wrong hand", "", &|m| m.iter_mut().for_each(|m| m.arc = m.arc.map(|a| crate::cl::ArcMove { ccw: false, ..a })));
    let half = good.len() / 2;
    red("a cut after the way off the wall", "no arc", &|m| {
        let k = m.iter().position(|m| m.to.z > 15.0 && m.from.z == 15.0 && m.arc.is_some()).expect("the way off");
        let back = Move { from: m[k].to, to: m[k].from, ..m[k] };
        let flat = Move { from: m[k].to, to: crate::geometry::Point3::new(m[k].from.x, m[k].from.y, m[k].to.z), ..back };
        let up = Move::new(MoveKind::Rapid, flat.to, crate::geometry::Point3::new(flat.to.x, flat.to.y, 30.0), None);
        m.splice(k + 1.., [flat, up]);
    });
    red("a way off as high as a level", "upwards", &|m| {
        let k = m.iter().position(|m| m.to.z > 15.0 && m.from.z == 15.0 && m.arc.is_some()).expect("the way off");
        (m[k].to.z, m[k + 1].from.z) = (20.0, 20.0);
    });
    red("only two levels", "each level", &|m| m.truncate(half));
    let e = judged(good.clone(), |f| f.hole_top = 20.1).expect_err("a rib over the hole");
    assert!(e.contains("too near the material at Z20.100"), "{e}");
    let e = judged(good.clone(), |f| f.rc = 19.99).expect_err("over the wall");
    assert!(e.contains("over the wall"), "{e}");
    let e = judged(good.clone(), |f| f.rc = 20.01).expect_err("short of the wall");
    assert!(e.contains("one full circle on the wall"), "{e}");
    let e = judged(good.clone(), |f| f.r = 0.9).expect_err("a tool too small for the step");
    assert!(e.contains("leave material on the floor"), "{e}");
    let e = judged(good.clone(), |f| f.plunge = false).expect_err("no plunge");
    assert!(e.contains("no helix"), "{e}");
    let e = judged(good.clone(), |f| f.at.x += 0.01).expect_err("off the centre");
    assert!(e.contains("over the wall"), "{e}");
}

/// A core at the centre is a hole in the floor proof of its own: a helix of radius 3 read with a cutter of radius 2
/// leaves 1 mm standing there, and each turn after it overlaps.
#[test]
fn a_core_at_the_centre_is_named_by_the_floor_proof() {
    let p = CircularParams { entry: Entry3D::Helix, helix_radius: 3.0, stepover: 1.5, ..params() };
    let moves = plan(&p).expect("planned").moves;
    assert_eq!(judged(moves.clone(), |f| f.plunge = false), Ok(()));
    let e = judged(moves, |f| (f.plunge, f.r) = (false, 2.0)).expect_err("a core");
    assert!(e.contains("material on the floor at Z15.000, 0.000 mm from the centre"), "{e}");
}

/// The verifier reports each feed that crosses an earlier one at its depth. No path of the recipe has one.
#[test]
fn no_feed_crosses_an_earlier_one_at_its_depth() {
    use crate::verify::{crossed_pairs, verify_crossed_pairs};
    for (radius, step, entry, helix) in [(25.0, 3.0, Entry3D::Plunge, 0.0), (25.0, 3.0, Entry3D::Helix, 4.0), (8.0, 2.0, Entry3D::Helix, 2.5), (6.2, 3.0, Entry3D::Helix, 1.0), (5.1, 3.0, Entry3D::Plunge, 0.0), (60.0, 5.0, Entry3D::Plunge, 0.0)] {
        for climb in [true, false] {
            let path = plan(&CircularParams { radius, stepover: step, entry, helix_radius: f64::max(helix, 1.0), climb, ..params() }).unwrap_or_else(|e| panic!("{radius}: {e}"));
            for tol in [0.01, 0.001] {
                assert_eq!((verify_crossed_pairs(&path, tol), crossed_pairs(&path, tol)), (vec![], vec![]), "R{radius} by {entry:?}");
            }
        }
    }
}
