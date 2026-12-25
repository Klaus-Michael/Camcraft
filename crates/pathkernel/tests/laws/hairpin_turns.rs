//! #4895 step b3, law `hairpin_turns`: the hairpin turn stage 3h (`docs/design/path-kernel-k0-rev3.md` 4.3, 6.4, 7.3 row b3; `docs/decisions/4895-hairpin-shortening.md`, `4895-b3-hairpin.md`). On control 4: each stroke has exactly one hairpin; g <= rho on each move at 0.05 mm sampling (the closed form of g, computed in the kit); each return ends at least the wall stop from the clearing boundary; each shortened turn-back has a note and a value from the list.

use super::hairpin_kit::{Fixture, PIN, R_OUT, R_PIN, SAMPLE, closed_4, control_4, diamond, dist, joint, points, wall_dist};
use camcraft_pathkernel::hairpin::{Feed, MoveKind, Stroke};
use camcraft_pathkernel::{Note, Point2, Stage};
use std::f64::consts::PI;

const TOL: f64 = 0.001;
const STEP: f64 = 1.6;
const LIST: [f64; 4] = [5.0, 4.0, 3.2, 2.4];

fn kinds(s: &Stroke) -> Vec<MoveKind> {
    let mut out: Vec<MoveKind> = Vec::new();
    for m in s.moves() {
        if out.last() != Some(&m.kind()) {
            out.push(m.kind());
        }
    }
    out
}

fn in_list(d: f64, scale: f64) -> bool {
    LIST.iter().any(|v| (v * scale - d).abs() <= 1e-9)
}

#[test]
fn hairpin_turns_control_4_has_one_stroke_for_each_branch_and_one_hairpin_in_each() {
    let Fixture { field, plan, .. } = control_4();
    let want: usize = field.fronts().iter().map(|f| f.branches().len()).sum();
    assert_eq!(plan.strokes().len(), want, "one stroke for each branch of each front");
    assert_eq!(want, 2 * field.fronts().len(), "control 4: two branches on each front");
    let mut seen = std::collections::HashSet::new();
    for s in plan.strokes() {
        assert!(seen.insert((s.front(), s.branch())), "a branch has one stroke only");
        // Cut, one turn-back, return, and the biarc into the next front when it lands.
        let k = kinds(s);
        let tail = if s.join().is_some() {
            vec![MoveKind::Cut, MoveKind::Turn, MoveKind::Return, MoveKind::Biarc]
        } else {
            vec![MoveKind::Cut, MoveKind::Turn, MoveKind::Return]
        };
        assert_eq!(k, tail, "front {} branch {}", s.front(), s.branch());
        let turns: Vec<_> = s.moves().iter().filter(|m| m.kind() == MoveKind::Turn).collect();
        assert_eq!(turns.len(), 1, "exactly one hairpin");
        let a = turns[0].arc();
        assert!((a.sweep() - PI).abs() <= 1e-12, "a half circle");
        assert!((a.radius() * 2.0 - s.diameter()).abs() <= 1e-12 && in_list(s.diameter(), 1.0), "the diameter {} is on the list", s.diameter());
    }
    // Branch A first: by rank, then by front; 41 fronts for each rank.
    assert!(plan.strokes().windows(2).all(|w| (w[0].rank(), w[0].front()) < (w[1].rank(), w[1].front())));
    assert_eq!(plan.strokes().iter().filter(|s| s.rank() == 0).count(), field.fronts().len());
}

#[test]
fn hairpin_turns_control_4_climbs_with_g3_cuts_and_g2_returns_and_labels_the_feed() {
    for s in control_4().plan.strokes() {
        for m in s.moves() {
            let (sw, feed) = (m.arc().sweep(), m.feed());
            match m.kind() {
                MoveKind::Cut => assert!(sw > 0.0 && feed == Feed::Cut, "the cut is G3 at the cut feed"),
                MoveKind::Turn => assert!(sw > 0.0 && feed == Feed::Turn),
                MoveKind::Return => assert!(sw < 0.0 && feed == Feed::Cut, "the return is G2"),
                MoveKind::Biarc => assert!(sw > 0.0 && feed == Feed::Corner),
            }
        }
    }
}

#[test]
fn hairpin_turns_control_4_is_never_ahead_of_the_front_and_stays_in_the_pocket() {
    let (mut n, mut worst) = (0usize, 0.0_f64);
    for s in control_4().plan.strokes() {
        for m in s.moves() {
            let want = match m.kind() {
                MoveKind::Cut => Some(s.rho()),
                MoveKind::Return => Some(s.rho() - s.diameter()),
                _ => None,
            };
            let bound = if m.kind() == MoveKind::Biarc { s.rho() + STEP } else { s.rho() };
            for q in points(m.arc()) {
                n += 1;
                let g = closed_4(q);
                worst = worst.max(g - bound);
                assert!(g <= bound + TOL, "{:?} of front {} at {q:?}: g {g} above {bound}", m.kind(), s.front());
                if let Some(w) = want {
                    assert!((g - w).abs() <= TOL, "{:?} of front {} at {q:?}: g {g}, the front {w}", m.kind(), s.front());
                }
                // Inside the two circles, each within 0.006: the polygon of the region is within ARC_TOL (0.005) of its circle; the stage checks the region exactly, so no move leaves it between two checks (`hairpin_cover`).
                assert!(
                    q.x.hypot(q.y) <= R_OUT + 0.006 && dist(q, Point2::new(PIN.0, PIN.1)) >= R_PIN - 0.006,
                    "{:?} of front {} leaves the pocket at {q:?}",
                    m.kind(),
                    s.front()
                );
            }
        }
    }
    assert!(n > 100_000, "{n} samples at {SAMPLE} mm");
    assert!(worst <= TOL);
}

#[test]
fn hairpin_turns_control_4_ends_each_return_at_least_the_wall_stop_from_the_clearing_boundary() {
    let stop = 3.3;
    let (mut n, mut least) = (0, f64::MAX);
    for s in control_4().plan.strokes() {
        let ret = s.moves().iter().rev().find(|m| m.kind() == MoveKind::Return).expect("each stroke returns");
        let e = ret.arc().point(1.0);
        least = least.min(wall_dist(e));
        n += 1;
        // The clearing boundary is a polygon in the circles (0.005): the stop holds within that.
        assert!(wall_dist(e) >= stop - 0.006, "front {} branch {}: the return ends {} from the wall", s.front(), s.branch(), wall_dist(e));
    }
    assert_eq!(n, control_4().plan.strokes().len());
    assert!(least < stop + 0.4, "the stop is the binding rule somewhere ({least})");
}

#[test]
fn hairpin_turns_control_4_joins_are_tangent_and_each_biarc_lands_on_the_next_front() {
    let Fixture { plan, .. } = control_4();
    let by_branch: std::collections::HashMap<(usize, usize), &Stroke> = plan.strokes().iter().map(|s| ((s.front(), s.branch()), s)).collect();
    let (mut biarcs, mut worst) = (0, 0.0_f64);
    for s in plan.strokes() {
        for w in s.moves().windows(2) {
            let (gap, deg) = joint(w[0].arc(), w[1].arc());
            assert!(gap <= 1e-6 && deg < 1.0, "front {}: {:?} to {:?}: gap {gap}, break {deg} deg", s.front(), w[0].kind(), w[1].kind());
            worst = worst.max(deg);
        }
        let Some(nxt) = s.join() else { continue };
        biarcs += 1;
        let (last, next) = (s.moves().last().expect("moves"), by_branch.get(&nxt).expect("the joined branch has a stroke"));
        assert_eq!(last.kind(), MoveKind::Biarc);
        assert_eq!(nxt.0, s.front() + 1, "the next front");
        let end = last.arc().point(1.0);
        assert!((closed_4(end) - (s.rho() + STEP)).abs() <= TOL, "the biarc ends on the front g = rho + step");
        let (gap, deg) = joint(last.arc(), next.moves()[0].arc());
        assert!(gap <= 1e-6 && deg < 1.0, "front {} to {}: gap {gap}, break {deg} deg", s.front(), nxt.0);
    }
    assert!(biarcs >= 70, "{biarcs} of the strokes join the next front");
    assert!(worst < 1.0);
}

fn check_notes(f: &Fixture, scale: f64) -> usize {
    let short: Vec<&Stroke> = f.plan.strokes().iter().filter(|s| s.diameter() < LIST[0] * scale - 1e-9).collect();
    assert!(f.plan.strokes().iter().all(|s| in_list(s.diameter(), scale)), "each diameter is a value of the list");
    let notes: Vec<&Note> = f.notes.iter().filter(|n| n.text().contains("shortened turn-back")).collect();
    assert_eq!(notes.len(), short.len(), "one note for each shortened turn-back");
    for s in &short {
        let tag = format!("front {} branch {}: shortened turn-back, diameter {:.3}", s.front(), s.branch(), s.diameter());
        assert!(notes.iter().any(|n| n.stage() == Stage::Hairpin && n.text().starts_with(&tag)), "a note names the stroke and the diameter: {tag}");
    }
    short.len()
}

#[test]
fn hairpin_turns_each_shortened_turn_back_has_a_note_and_a_value_from_the_list() {
    assert_eq!(check_notes(control_4(), 1.0), 0, "control 4 at the step 1.6 needs no shorter turn-back (design 6.4 says 2 of 80: see the decision file)");
    let n = check_notes(diamond(), 1.0);
    assert!(n >= 1, "the diamond pocket has a stroke that needs a shorter turn-back");
    let d = diamond();
    // On the diamond S sees each point: g = |p - S|. A shorter turn-back is still behind its front.
    for s in d.plan.strokes() {
        for m in s.moves() {
            let bound = if m.kind() == MoveKind::Biarc { s.rho() + STEP } else { s.rho() };
            for q in points(m.arc()) {
                assert!(q.x.hypot(q.y) <= bound + TOL, "front {} {:?} ahead at {q:?}", s.front(), m.kind());
                assert!(q.x.abs() + q.y.abs() <= 25.0 - 4.2 * std::f64::consts::SQRT_2 + 1e-6, "front {} {:?} leaves the pocket at {q:?}", s.front(), m.kind());
            }
        }
        let k = kinds(s);
        assert!(k.starts_with(&[MoveKind::Cut, MoveKind::Turn, MoveKind::Return]), "one hairpin in each stroke");
    }
}

#[test]
fn hairpin_turns_is_pure() {
    let (a, b) = (diamond(), diamond());
    assert_eq!(a.plan, b.plan);
    let f = &diamond().field;
    let again = camcraft_pathkernel::hairpin::hairpin(&diamond().region, f, &diamond().order, &super::hairpin_kit::input()).unwrap();
    assert_eq!(again.out(), Some(&diamond().plan));
}
