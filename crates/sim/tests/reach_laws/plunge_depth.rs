//! Issue #3679: law (d3) judges a feed plunge against the floor that the
//! cuts before it left under the FULL tool disc - a dive whose rim
//! stands on stock that no level above cut convicts when its cutter
//! reaches deeper below that stock than one stepdown of the operation.
//! A dive exactly one stepdown deep, a dive in the kerf of the level
//! above (the reporter's workaround, 2.7 mm), and a pecked dive stay
//! clean. `plunge_stepdown: None` keeps the law silent.
//! A named dive stands as the floor for the cuts after it (#3722,
//! `docs/decisions/3722-dive-floor.md`).
//!
//! Provenance: our own fixtures, specced from the reporter's program of
//! #3453 (18 mm sheet, stepdown 4.5, four tabs) and the shop rule "one
//! stepdown of material per plunge"; no vendor material.
//!
//! The cycle fixtures also pin law (e): the first wider shank or holder
//! band must stay above the hole mouth (#4697).
//!
//! Gate map: covers camcraft_sim::verify (plunge_depth, rapids, rest, reach).

use camcraft_sim::cl::{Cycle, CycleKind, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};
use camcraft_tools::holder_profile::{HolderBand, HolderStack};

/// The reporter's stepdown (#3453).
const STEP: f64 = 4.5;

fn rect(half_width: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(-half_width, -half_width),
        Point2::new(half_width, -half_width),
        Point2::new(half_width, half_width),
        Point2::new(-half_width, half_width),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn at(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    }
}

/// A closed square of flat feeds at `z` about `(cx, cy)`, half-width `h`.
fn square(m: &mut Vec<Move>, cx: f64, cy: f64, h: f64, z: f64) {
    let (lo, hi) = ((cx - h, cy - h), (cx + h, cy + h));
    let corners = [lo, (hi.0, lo.1), hi, (lo.0, hi.1)];
    for k in 0..4 {
        let a = corners[k];
        let b = corners[(k + 1) % 4];
        m.push(at(MoveKind::Feed, (a.0, a.1, z), (b.0, b.1, z)));
    }
}

/// `moves` on a flat tool of radius 3 over a stock box whose top is Z 0.
fn judge(moves: Vec<Move>, stepdown: Option<f64>) -> Vec<Warning> {
    let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let region = rect(40.0);
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 3.0,
        holder_len: 1.0,
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        tool: &tool,
        mode: Mode::Boundary,
        stock_top_z: 0.0,
        clearance_z: 12.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        plunge_stepdown: stepdown,
        ..Default::default()
    };
    verify(&p, &cx)
}

/// The reporter's program shape (#3453, #3678): levels cut in squares
/// far from the dive (no chord of theirs reaches the dive's disc), then
/// a rapid to the dive station and one 18 mm feed plunge beside stock
/// that no level above cut, then the levels the dive entered for.
fn tabbed_program() -> Vec<Move> {
    let mut m = Vec::new();
    // The far levels: entered one stepdown at a time, cut as squares
    // about (30, 30) - their chords stay more than 20 mm from the dive.
    m.push(at(MoveKind::Rapid, (0.0, 0.0, 25.0), (30.0, 30.0, 5.0)));
    m.push(at(MoveKind::Plunge, (30.0, 30.0, 5.0), (30.0, 30.0, -4.5)));
    square(&mut m, 30.0, 30.0, 5.0, -4.5);
    m.push(at(MoveKind::Rapid, (30.0, 30.0, -4.5), (30.0, 30.0, 5.0)));
    m.push(at(MoveKind::Plunge, (30.0, 30.0, 5.0), (30.0, 30.0, -9.0)));
    square(&mut m, 30.0, 30.0, 5.0, -9.0);
    // The tab window dive: one 18 mm feed plunge at a station no level
    // above cut (#3678's open case).
    m.push(at(MoveKind::Rapid, (30.0, 30.0, -9.0), (30.0, 30.0, 12.0)));
    m.push(at(MoveKind::Rapid, (30.0, 30.0, 12.0), (0.0, 0.0, 12.0)));
    m.push(at(MoveKind::Plunge, (0.0, 0.0, 12.0), (0.0, 0.0, -18.0)));
    // The levels the dive entered for: the bottom level after it, and
    // a mid-level re-entry through the dive's own kerf.
    square(&mut m, 0.0, 0.0, 5.0, -18.0);
    m.push(at(MoveKind::Rapid, (0.0, 0.0, -18.0), (0.0, 0.0, 12.0)));
    m.push(at(MoveKind::Plunge, (0.0, 0.0, 12.0), (0.0, 0.0, -13.5)));
    square(&mut m, 0.0, 0.0, 5.0, -13.5);
    m
}

/// The dive index of [`tabbed_program`].
const DIVE: usize = 14;

#[test]
fn a_feed_plunge_deeper_than_one_stepdown_below_uncut_stock_is_named() {
    let w = judge(tabbed_program(), Some(STEP));
    assert_eq!(w, vec![Warning::PlungeTooDeep { at: DIVE, mm: 18.0, limit_mm: STEP }], "{w:?}");
}

#[test]
fn no_stated_stepdown_keeps_every_verdict_as_it_was() {
    let w = judge(tabbed_program(), None);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_dive_exactly_one_stepdown_below_the_uncut_top_is_clean() {
    let w = judge(
        vec![
            at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 5.0)),
            at(MoveKind::Plunge, (0.0, 0.0, 5.0), (0.0, 0.0, -4.5)),
        ],
        Some(STEP),
    );
    assert!(w.is_empty(), "{w:?}");
}

/// A ring at Z -9 whose pass swept the dive's whole disc (the square
/// about the origin, half-width 2, encloses the disc of radius 3 with
/// every sample within reach of its edges), entered one stepdown at a
/// time. The dive below it is judged against ITS floor.
fn ring_above_dive() -> Vec<Move> {
    let mut m = Vec::new();
    m.push(at(MoveKind::Rapid, (0.0, 0.0, 25.0), (-2.0, -2.0, 5.0)));
    m.push(at(MoveKind::Plunge, (-2.0, -2.0, 5.0), (-2.0, -2.0, -4.5)));
    square(&mut m, 0.0, 0.0, 2.0, -4.5);
    m.push(at(MoveKind::Rapid, (-2.0, -2.0, -4.5), (-2.0, -2.0, 5.0)));
    m.push(at(MoveKind::Plunge, (-2.0, -2.0, 5.0), (-2.0, -2.0, -9.0)));
    square(&mut m, 0.0, 0.0, 2.0, -9.0);
    m
}

#[test]
fn a_ring_entry_dive_below_the_floor_the_levels_left_is_clean() {
    // The reporter's workaround shape (#3678): each dive 2.7 mm below
    // the floor the level above left under the whole disc.
    let mut m = ring_above_dive();
    m.push(at(MoveKind::Rapid, (-2.0, -2.0, -9.0), (0.0, 0.0, 12.0)));
    m.push(at(MoveKind::Plunge, (0.0, 0.0, 12.0), (0.0, 0.0, -11.7)));
    let w = judge(m, Some(STEP));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_dive_just_past_one_stepdown_below_the_floor_is_named() {
    let mut m = ring_above_dive();
    m.push(at(MoveKind::Rapid, (-2.0, -2.0, -9.0), (0.0, 0.0, 12.0)));
    m.push(at(MoveKind::Plunge, (0.0, 0.0, 12.0), (0.0, 0.0, -13.6)));
    let w = judge(m, Some(STEP));
    match w.as_slice() {
        [Warning::PlungeTooDeep { at: 13, mm, limit_mm }] => {
            assert!((mm - 4.6).abs() < 1e-9, "the depth below the floor reads 4.6, not {mm}");
            assert!((*limit_mm - STEP).abs() < 1e-12);
        }
        other => panic!("one finding at the dive, not {other:?}"),
    }
}

#[test]
fn a_pecked_dive_of_one_stepdown_per_peck_is_clean() {
    let w = judge(
        vec![
            at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 5.0)),
            at(MoveKind::Plunge, (0.0, 0.0, 5.0), (0.0, 0.0, -4.5)),
            at(MoveKind::Rapid, (0.0, 0.0, -4.5), (0.0, 0.0, 5.0)),
            at(MoveKind::Rapid, (0.0, 0.0, 5.0), (0.0, 0.0, -4.4)),
            at(MoveKind::Plunge, (0.0, 0.0, -4.4), (0.0, 0.0, -9.0)),
            at(MoveKind::Rapid, (0.0, 0.0, -9.0), (0.0, 0.0, 5.0)),
            at(MoveKind::Rapid, (0.0, 0.0, 5.0), (0.0, 0.0, -8.9)),
            at(MoveKind::Plunge, (0.0, 0.0, -8.9), (0.0, 0.0, -13.5)),
            at(MoveKind::Rapid, (0.0, 0.0, -13.5), (0.0, 0.0, 5.0)),
            at(MoveKind::Rapid, (0.0, 0.0, 5.0), (0.0, 0.0, -13.4)),
            at(MoveKind::Plunge, (0.0, 0.0, -13.4), (0.0, 0.0, -18.0)),
        ],
        Some(STEP),
    );
    assert!(w.is_empty(), "{w:?}");
}

/// A feed that starts inside stock - a rapid broke the surface above
/// its start - answers for its own descent only: the material above
/// the start is the rapid law's to name (it does, and it holds the
/// post). The bite is the lesser of the start and the floor.
#[test]
fn a_feed_that_a_rapid_already_stood_inside_stock_answers_for_its_own_bite_only() {
    let w = judge(
        vec![
            at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, -2.0)),
            at(MoveKind::Plunge, (0.0, 0.0, -2.0), (0.0, 0.0, -4.4)),
        ],
        Some(STEP),
    );
    // The rapid's own crime is named - the fixture is the buried start.
    assert!(w.contains(&Warning::RapidInStock { at: 0 }), "the rapid that broke the surface went unnamed: {w:?}");
    // The feed's bite is 2.4 mm, one stepdown of its own take.
    assert!(!w.iter().any(|x| matches!(x, Warning::PlungeTooDeep { .. })), "{w:?}");
}

#[test]
fn a_feed_plunge_buried_deeper_than_one_stepdown_is_named_for_its_own_bite() {
    let w = judge(
        vec![
            at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, -2.0)),
            at(MoveKind::Plunge, (0.0, 0.0, -2.0), (0.0, 0.0, -8.0)),
        ],
        Some(STEP),
    );
    let bites: Vec<(usize, f64, f64)> = w
        .iter()
        .filter_map(|x| match x {
            Warning::PlungeTooDeep { at, mm, limit_mm } => Some((*at, *mm, *limit_mm)),
            _ => None,
        })
        .collect();
    match bites.as_slice() {
        [(1, mm, limit_mm)] => {
            // The bite is 6.0 mm (Z -2 to Z -8), not the 8 mm column.
            assert!((mm - 6.0).abs() < 1e-9, "the bite reads 6.0 mm, not {mm}");
            assert!((limit_mm - STEP).abs() < 1e-12);
        }
        other => panic!("one finding for the feed's own bite, not {other:?} in {w:?}"),
    }
}

#[test]
fn a_non_finite_stepdown_fails_closed_on_a_dive_in_stock() {
    let w = judge(
        vec![
            at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 5.0)),
            at(MoveKind::Plunge, (0.0, 0.0, 5.0), (0.0, 0.0, -18.0)),
        ],
        Some(f64::NAN),
    );
    // A limit that cannot be read is no acquittal: the dive is named.
    match w.as_slice() {
        [Warning::PlungeTooDeep { at: 1, mm, .. }] => assert!((mm - 18.0).abs() < 1e-9, "{mm}"),
        other => panic!("the unreadable limit convicts, not {other:?}"),
    }
}

const DRILL: ToolGeom = ToolGeom {
    radius: 4.0,
    nose_radius: 0.0,
    flute_len: 20.0,
    shank_radius: 4.0,
    shank_len: 30.0,
    holder_radius: 15.0,
    holder_len: 40.0,
};
const CYCLE_HIT: Warning = Warning::ShankHit { at: 1, part: true, point: None, short_mm: 0.0 };

/// #4697: the plate edges are 100 mm from the cycle, outside both band radii.
fn judge_cycle(tool: &ToolGeom, cutter: Option<Cutter>, entry_z: f64, r_z: f64, bottom_z: f64) -> Vec<Warning> {
    judge_cycle_of(CycleKind::Drill, tool, cutter, entry_z, r_z, bottom_z)
}

fn judge_cycle_of(
    kind: CycleKind,
    tool: &ToolGeom,
    cutter: Option<Cutter>,
    entry_z: f64,
    r_z: f64,
    bottom_z: f64,
) -> Vec<Warning> {
    let region = rect(100.0);
    let path = Toolpath {
        moves: vec![
            at(MoveKind::Rapid, (0.0, 0.0, r_z + 5.0), (0.0, 0.0, r_z)),
            at(MoveKind::Feed, (0.0, 0.0, r_z), (0.0, 0.0, bottom_z)),
        ],
        cycles: vec![Cycle {
            kind,
            xy: Point2::new(0.0, 0.0),
            r_z,
            bottom_z,
            entry_z,
            peck: 0.0,
            dwell: 0.0,
            first_move: 1, deep: None,
        }],
        ..Toolpath::default()
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        tool,
        cutter,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: 10.0,
        gouge_tol: 0.05,
        z_tol: 0.05,
        ..Default::default()
    };
    verify(&path, &cx)
}

#[test]
fn cycle_reach_refuses_the_reported_holder_intrusion() {
    assert_eq!(judge_cycle(&DRILL, None, 0.0, 0.0, -55.0), [CYCLE_HIT]);
    assert!(CYCLE_HIT.blocks_post());
}

#[test]
fn cycle_reach_measures_from_the_hole_mouth_to_the_first_wider_band() {
    // The holder face is 50 mm above the tip. Air below R is not depth,
    // and the stock's global top is not the hole mouth.
    assert!(judge_cycle(&DRILL, None, 7.0, 11.0, -43.0).is_empty());
    assert_eq!(judge_cycle(&DRILL, None, 7.0, 11.0, -43.125), [CYCLE_HIT]);

    let wider_shank = ToolGeom { shank_radius: 5.0, ..DRILL };
    assert!(judge_cycle(&wider_shank, None, 0.0, 0.0, -20.0).is_empty());
    assert_eq!(judge_cycle(&wider_shank, None, 0.0, 0.0, -20.125), [CYCLE_HIT]);
}

#[test]
fn cycle_reach_credits_a_profiled_holder_nose_that_fits() {
    let stack = HolderStack {
        bands: vec![
            HolderBand { above: 50.0, r: 4.0, len: 10.0 },
            HolderBand { above: 60.0, r: 15.0, len: 30.0 },
        ],
        top: 90.0,
        neck: Vec::new(),
    };
    let cutter = Cutter::flat(&DRILL).with_body(&DRILL, &stack);
    assert!(cutter.body.is_some());
    assert!(judge_cycle(&DRILL, Some(cutter), 0.0, 0.0, -55.0).is_empty());
    assert_eq!(judge_cycle(&DRILL, Some(cutter), 0.0, 0.0, -61.0), [CYCLE_HIT]);
}

#[test]
fn cycle_reach_keeps_the_total_limit_when_no_band_is_wider() {
    let matched = ToolGeom { holder_radius: 4.0, ..DRILL };
    assert!(judge_cycle(&matched, None, 0.0, 0.0, -90.0).is_empty());
    assert_eq!(judge_cycle(&matched, None, 0.0, 0.0, -91.0), [CYCLE_HIT]);

    let no_holder = ToolGeom { holder_len: 0.0, ..DRILL };
    assert!(judge_cycle(&no_holder, None, 0.0, 0.0, -50.0).is_empty());
    assert_eq!(judge_cycle(&matched, None, f64::NAN, 0.0, -10.0), [CYCLE_HIT]);
}

/// #4697 review: a tap, bore or ream runs in a hole that an earlier
/// operation opened. The app judges its shank against that real hole
/// (#84), so the band limit applies only to a cycle that cuts its own
/// bore. The shape is an M4 tap: dia. 4 cutter, flute 18, dia. 4.5 shank.
#[test]
fn cycle_reach_keeps_the_full_limit_for_a_tool_in_a_prior_hole() {
    let tap = ToolGeom {
        radius: 2.0,
        nose_radius: 0.0,
        flute_len: 18.0,
        shank_radius: 2.25,
        shank_len: 40.0,
        holder_radius: 22.0,
        holder_len: 35.0,
    };
    let in_a_prior_hole = [
        CycleKind::Tap,
        CycleKind::FloatingTap,
        CycleKind::Bore,
        CycleKind::BackBore,
        CycleKind::Ream,
        CycleKind::FineBore,
    ];
    for kind in in_a_prior_hole {
        assert!(judge_cycle_of(kind, &tap, None, 0.0, 0.0, -25.0).is_empty(), "{kind:?}");
        assert!(judge_cycle_of(kind, &tap, None, 0.0, 0.0, -93.0).is_empty(), "{kind:?}");
        assert_eq!(judge_cycle_of(kind, &tap, None, 0.0, 0.0, -93.125), [CYCLE_HIT], "{kind:?}");
    }
    for kind in [CycleKind::Spot, CycleKind::Drill, CycleKind::Peck, CycleKind::Deep] {
        assert!(judge_cycle_of(kind, &tap, None, 0.0, 0.0, -18.0).is_empty(), "{kind:?}");
        assert_eq!(judge_cycle_of(kind, &tap, None, 0.0, 0.0, -25.0), [CYCLE_HIT], "{kind:?}");
    }
}

/// #3722 (decision `docs/decisions/3722-dive-floor.md`): a named
/// over-deep dive stands as a proven floor for the cuts after it. The
/// rest model holds what was removed, unsafe or not, so the mid-level
/// re-entry through the dive's own column takes no more than it bites
/// and is clean; the dive itself is named. Control: the same re-entry
/// with no dive before it is named, so the clean reading comes from the
/// dive's column, not from the re-entry's depth.
#[test]
fn a_named_dive_stands_as_the_floor_for_a_later_re_entry() {
    let program = tabbed_program();
    let reentry = program
        .iter()
        .position(|m| m.kind == MoveKind::Plunge && (m.to.z + 13.5).abs() < 1e-9)
        .expect("the mid-level re-entry plunge");
    assert!(reentry > DIVE, "the re-entry comes after the dive");
    let w = judge(program.clone(), Some(STEP));
    assert!(w.contains(&Warning::PlungeTooDeep { at: DIVE, mm: 18.0, limit_mm: STEP }), "the dive is named: {w:?}");
    assert!(
        !w.iter().any(|x| matches!(x, Warning::PlungeTooDeep { at, .. } if *at == reentry)),
        "the re-entry reads the dive's column as cleared: {w:?}"
    );
    // The control: the same re-entry at the same station, with no dive
    // and no bottom level before it.
    let control = vec![
        at(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 12.0)),
        at(MoveKind::Plunge, (0.0, 0.0, 12.0), (0.0, 0.0, -13.5)),
    ];
    let w = judge(control, Some(STEP));
    assert_eq!(w, vec![Warning::PlungeTooDeep { at: 1, mm: 13.5, limit_mm: STEP }], "without the dive the re-entry is named: {w:?}");
}
