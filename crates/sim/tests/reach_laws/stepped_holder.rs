//! #5695: law (c) - the shank and holder against rest material - reads a
//! column no move has cut at the stock's highest point. On a stepped stock
//! given as a model (a base 100 x 60 x 20 with a post 20 x 60 standing to
//! Z 80 at its -X end), a pocket cut first in the base, 35 mm from the post,
//! with a D12 end mill 62 out of a D34 holder, was convicted on every move
//! whose holder bottom stood under Z 80, though the holder's edge never came
//! nearer than 24 mm to the post. The stock solid under the band acquits it
//! (`acquit_kerf_by_stock_top`, law (c)'s twin of #1091): every band wider
//! than the cutter ends above the highest the solid stands under the square
//! that holds its disc. The holder really over the post (the pocket 2 mm
//! from it) keeps every hit; so do a holder whose disc reaches the post by
//! 1 mm, a post that stands over the holder's bottom on one level, an open
//! shell, a mode whose shank word is not law (c)'s, and a rotary turn, a
//! pose change or a cycle's first move on the move.
//!
//! Provenance: our own fixtures, specced from the #5695 report and the shop
//! rule that the holder stays clear of the stock; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (kerf_stock_top, reach).

use camcraft_sim::cl::{Cycle, CycleKind, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top, verify};

use super::kerf_reach::mv;

/// The post's top: the stock's highest point.
const POST: f64 = 80.0;

/// The D12 end mill of the report: 26 of flute, a D12 shank 36 long (62
/// out), a D34 holder 110 long.
fn em12() -> ToolGeom {
    ToolGeom { radius: 6.0, nose_radius: 0.0, flute_len: 26.0, shank_radius: 6.0, shank_len: 36.0, holder_radius: 17.0, holder_len: 110.0 }
}

/// The stepped stock as one closed, outward shell: the profile in XZ (a
/// base Z 0..20 over X 0..100, the post Z 20..`post` over X 0..20) run
/// along Y 0..60. `open` leaves the post's top out.
fn stepped(post: f64, open: bool) -> Vec<Triangle> {
    let prof = [(0.0, 0.0), (20.0, 0.0), (100.0, 0.0), (100.0, 20.0), (20.0, 20.0), (20.0, post), (0.0, post)];
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    // The end cap, wound in the profile's order: the base, then the post as a fan.
    let cap = [[1, 2, 3], [1, 3, 4], [0, 1, 4], [0, 4, 5], [0, 5, 6]];
    let mut f = Vec::new();
    for c in cap {
        f.push(Triangle::new(p(prof[c[0]], 0.0), p(prof[c[1]], 0.0), p(prof[c[2]], 0.0)));
        f.push(Triangle::new(p(prof[c[0]], 60.0), p(prof[c[2]], 60.0), p(prof[c[1]], 60.0)));
    }
    for k in 0..prof.len() {
        if open && k == 5 {
            continue; // the post's top, (20, post) -> (0, post)
        }
        let (a, b) = (prof[k], prof[(k + 1) % prof.len()]);
        f.push(Triangle::new(p(b, 0.0), p(a, 0.0), p(a, 60.0)));
        f.push(Triangle::new(p(b, 0.0), p(a, 60.0), p(b, 60.0)));
    }
    // Outward: a positive signed volume, else every facet turned over.
    let vol: f64 = f.iter().map(|t| t.a.x * (t.b.y * t.c.z - t.b.z * t.c.y) - t.a.y * (t.b.x * t.c.z - t.b.z * t.c.x) + t.a.z * (t.b.x * t.c.y - t.b.y * t.c.x)).sum();
    if vol < 0.0 { f.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect() } else { f }
}

fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// The pocket 30 x 20 from X `x0`, Y 20..40, 10 deep from the base's top
/// in two levels: a rapid down to Z 25, then at each level a plunge and a
/// ring of the cutter centres one radius in.
fn pocket(x0: f64) -> Toolpath {
    let (a, b, y0, y1) = (x0 + 6.0, x0 + 24.0, 26.0, 34.0);
    let mut moves = vec![mv(MoveKind::Rapid, (a, y0, 100.0), (a, y0, 25.0))];
    let mut z0 = 25.0;
    for z in [15.0, 10.0] {
        moves.push(mv(MoveKind::Plunge, (a, y0, z0), (a, y0, z)));
        let c = [(a, y0), (b, y0), (b, y1), (a, y1), (a, y0)];
        for k in 0..4 {
            moves.push(mv(MoveKind::Feed, (c[k].0, c[k].1, z), (c[k + 1].0, c[k + 1].1, z)));
        }
        z0 = z;
    }
    Toolpath { moves, ..Toolpath::default() }
}

/// The shank and holder hits on the pocket from X `x0` as the laws give
/// them (stock top at the post's), and after the re-read against `solid`.
fn hits(x0: f64, mode: Mode, solid: &[Triangle]) -> (Vec<usize>, Vec<usize>) {
    let (block, region) = (sq(0.0, 0.0, 100.0, 60.0), sq(x0, 20.0, x0 + 30.0, 40.0));
    let tool = em12();
    let cx = VerifyContext {
        region: &region,
        stock: Some(&block),
        tool: &tool,
        mode,
        stock_top_z: POST,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..Default::default()
    };
    let p = pocket(x0);
    let shank = |w: &[Warning]| w.iter().filter_map(|w| if let Warning::ShankHit { at, .. } = *w { Some(at) } else { None }).collect::<Vec<_>>();
    let mut w = verify(&p, &cx);
    let before = shank(&w);
    acquit_kerf_by_stock_top(&p, &cx, &[], &[solid], 0.05, &mut w);
    (before, shank(&w))
}

#[test]
fn a_first_pocket_in_the_low_part_of_a_stepped_stock_is_acquitted_by_its_solid() {
    let (before, after) = hits(55.0, Mode::Area, &stepped(POST, false));
    // Every feed whose holder bottom (tip + 62) stands under Z 80: both levels.
    assert!(!before.is_empty(), "the over-read this re-read is for: {before:?}");
    assert_eq!(after, Vec::<usize>::new(), "the holder stays 24 mm off the post: {before:?}");
}

/// The feeds of the pocket from X `x0` whose holder disc (radius 17) reaches over the post
/// (X < 20) somewhere along the move.
fn over_the_post(x0: f64) -> Vec<usize> {
    let p = pocket(x0);
    (0..p.moves.len()).filter(|&at| p.moves[at].kind != MoveKind::Rapid && p.moves[at].from.x.min(p.moves[at].to.x) - 17.0 < 20.0).collect()
}

#[test]
fn a_holder_over_the_post_keeps_every_hit() {
    // The rub test: the pocket 2 mm from the post. The cutter centre runs at X 28, the
    // holder's edge at X 11, 9 mm over the post at Z 72 and 77. The far side, X 46, holds
    // the holder 9 mm off it.
    let (before, after) = hits(22.0, Mode::Area, &stepped(POST, false));
    let over = over_the_post(22.0);
    assert_eq!(over, vec![1, 2, 4, 5, 6, 7, 9, 10]);
    assert!(over.iter().all(|at| before.contains(at)), "the laws name the holder in the post: {before:?}");
    assert_eq!(after, over, "every move with the holder in the post stays, and only those");
}

#[test]
fn a_holder_disc_that_reaches_the_post_by_a_millimetre_keeps_the_hit() {
    // From X 30 the ring's near side runs at X 36: the holder's edge at X 19, 1 mm over the post.
    let (before, after) = hits(30.0, Mode::Area, &stepped(POST, false));
    let over = over_the_post(30.0);
    assert_eq!(over, vec![1, 2, 4, 5, 6, 7, 9, 10]);
    assert!(over.iter().all(|at| before.contains(at)), "{before:?}");
    assert_eq!(after, over, "1 mm over the post is in it");
    // From X 32 the edge stands 1 mm off it: clear.
    assert_eq!(hits(32.0, Mode::Area, &stepped(POST, false)).1, Vec::<usize>::new());
}

#[test]
fn a_word_law_c_does_not_give_keeps_it() {
    // An engraving, a turned path and an undercut: law (c) does not judge them, so a stock word
    // on them is another law's. And a rapid, in a mode law (c) does judge: the rapid law's.
    let solid = stepped(POST, false);
    let (block, region) = (sq(0.0, 0.0, 100.0, 60.0), sq(55.0, 20.0, 85.0, 40.0));
    let tool = em12();
    for (mode, at) in [(Mode::Engrave, 7), (Mode::Revolve, 7), (Mode::Undercut, 7), (Mode::Area, 0)] {
        let cx = VerifyContext { region: &region, stock: Some(&block), tool: &tool, mode, stock_top_z: POST, clearance_z: 100.0, gouge_tol: 0.01, z_tol: 0.05, ..Default::default() };
        let given = vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }];
        let mut w = given.clone();
        acquit_kerf_by_stock_top(&pocket(55.0), &cx, &[], &[&solid], 0.05, &mut w);
        assert_eq!(w, given, "{mode:?} at {at}");
    }
    // A tool with no band wider than its cutter, on flutes that reach over the post: law (c)
    // judges no band of it and (c4) does not name the move, so the word is another law's.
    let slim = ToolGeom { flute_len: 75.0, holder_radius: 6.0, ..em12() };
    let cx = VerifyContext { region: &region, stock: Some(&block), tool: &slim, mode: Mode::Area, stock_top_z: POST, clearance_z: 100.0, gouge_tol: 0.01, z_tol: 0.05, ..Default::default() };
    let given = vec![Warning::ShankHit { at: 7, part: false, point: None, short_mm: 0.0 }];
    let mut w = given.clone();
    acquit_kerf_by_stock_top(&pocket(55.0), &cx, &[], &[&solid], 0.05, &mut w);
    assert_eq!(w, given, "no band of law (c)'s");
}

#[test]
fn a_post_lower_than_the_holder_bottom_is_clear_and_a_taller_one_is_not() {
    // The post to Z 70: under the holder's bottom on both levels (72 and 77), even in the rub
    // test; the stock top the laws read stays Z 80.
    assert_eq!(hits(22.0, Mode::Area, &stepped(70.0, false)).1, Vec::<usize>::new());
    // To Z 73: 1 mm over the lower level's holder bottom (72), under the upper one's (77). Only
    // the lower level's moves with the holder over the post stay.
    let after = hits(22.0, Mode::Area, &stepped(73.0, false)).1;
    let low: Vec<usize> = over_the_post(22.0).into_iter().filter(|&at| pocket(22.0).moves[at].to.z < 12.0).collect();
    assert_eq!(low, vec![6, 7, 9, 10]);
    assert_eq!(after, low, "the lower level stays, the upper one clears the post");
}

#[test]
fn an_open_shell_acquits_nothing() {
    let (before, after) = hits(55.0, Mode::Area, &stepped(POST, true));
    assert!(!before.is_empty());
    assert_eq!(after, before, "a solid that is not closed bounds nothing");
}

/// A stock word on move 7 of the pocket 35 mm from the post (a feed of the lower level, the
/// holder 24 mm off it), re-read on `path` - that pocket as `edit` leaves it.
fn word_on_move_7(edit: impl FnOnce(&mut Toolpath)) -> Vec<Warning> {
    let (block, region) = (sq(0.0, 0.0, 100.0, 60.0), sq(55.0, 20.0, 85.0, 40.0));
    let tool = em12();
    let cx = VerifyContext { region: &region, stock: Some(&block), tool: &tool, mode: Mode::Area, stock_top_z: POST, clearance_z: 100.0, gouge_tol: 0.01, z_tol: 0.05, ..Default::default() };
    let mut p = pocket(55.0);
    edit(&mut p);
    let mut w = vec![Warning::ShankHit { at: 7, part: false, point: None, short_mm: 0.0 }];
    acquit_kerf_by_stock_top(&p, &cx, &[], &[&stepped(POST, false)], 0.05, &mut w);
    w
}

#[test]
fn a_rotary_turn_a_pose_change_or_a_cycles_first_move_keeps_law_cs_word() {
    let kept = vec![Warning::ShankHit { at: 7, part: false, point: None, short_mm: 0.0 }];
    // The control: on the plain feed the holder clears the solid, and the word goes.
    assert_eq!(word_on_move_7(|_| {}), Vec::<Warning>::new());
    // A rotary turn on the move: law (c) does not judge it in plan.
    assert_eq!(word_on_move_7(|p| p.moves[7].rotary = Some(15.0)), kept, "rotary");
    // A pose change, still upright within its tolerance: law (c3) skipped its mid-turn sweep
    // because law (c) had named it.
    assert_eq!(word_on_move_7(|p| p.moves[7].axis = Some([1e-10, 0.0, 1.0])), kept, "pose change");
    // A cycle's first move: the cycle depth law's word.
    let hole = Cycle { kind: CycleKind::Drill, xy: Point2::new(79.0, 26.0), r_z: 25.0, bottom_z: 10.0, entry_z: 20.0, peck: 0.0, dwell: 0.0, first_move: 7, deep: None };
    assert_eq!(word_on_move_7(|p| p.cycles.push(hole)), kept, "cycle");
}
