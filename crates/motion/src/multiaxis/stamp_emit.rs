//! The stamp's emission (split out of `stamp.rs` at the AGENTS
//! 400-line seam, so a second pose law posts through the same laws):
//! every station's ball centre written back as the tip its pose puts
//! the stream at, a move that never leans kept as its exact intent, a
//! lean that arrives from air swung at a standstill before the cut.
//!
//! A second law can swing about the ball's centre instead
//! ([`Swing::AboutBall`]): every pose of the turn is judged, and a swing
//! that touches refuses.
//!
//! Provenance: moved from `stamp.rs`; the swing about the ball centre is
//! our own design note (a sphere turned about its centre sweeps nothing new).

use crate::cl::{is_vertical, MoveKind, PathBuilder, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::retip::{along, tip_of, UP};
use super::stamp::Station;

/// How a pose that arrives from air is reached at a standstill.
pub(super) enum Swing<'a> {
    /// About the tip the machine holds (the stamp's law, #3414).
    /// `recentre` (#5793, a twisted region): the swing moved the ball off
    /// the plan's centre, so it goes back there in air before the cut.
    AtTip { recentre: bool },
    /// About the ball's centre, which holds still, so the ball sweeps
    /// nothing new and never dips. Each pose of the turn, [`JUDGE_STEP`]
    /// degrees apart, is judged by the predicate (ball centre, axis);
    /// one that touches refuses the path. The holder tilt's law (#5623).
    AboutBall(&'a dyn Fn(Point3, [f64; 3]) -> bool),
}

/// The step between the judged poses of a swing about the ball, degrees.
const JUDGE_STEP: f64 = 0.25;
/// The step between the posted poses of a swing about the ball, degrees:
/// the tip moves on a chord between two of them, so the ball centre
/// leaves its place by at most r(1 - cos 1 deg), and only upward along
/// the turn's mean axis.
const POST_STEP: f64 = 2.0;

/// Post the stations of `path` (`st`, grouped by their base move) under
/// the `poses` they hold, each as the kind `kinds` gives it, through
/// the air points `vias`. `r` is the ball radius the stations are
/// centres of. `swing` is how a pose that arrives from air is reached.
pub(super) fn emit(
    path: &Toolpath,
    st: &[Station],
    poses: &[Option<[f64; 3]>],
    kinds: &[MoveKind],
    vias: &[Option<[Point3; 2]>],
    r: f64,
    swing: &Swing,
) -> Result<Toolpath, GenError> {
    let mut b = PathBuilder::new(path.start().unwrap_or(Point3::ZERO));
    let mut k = 0usize;
    // #3414: the pose the last pushed move carried, and whether the
    // machine is in air (after a rapid, or before any move). A lean
    // that arrives from air swings at a standstill first; a lean that
    // arrives while cutting keeps the modal law.
    let mut held_pose: Option<[f64; 3]> = None;
    let mut in_air = true;
    for (i, mv) in path.moves.iter().enumerate() {
        let k0 = k;
        while k < st.len() && st[k].mv == i {
            k += 1;
        }
        let group = &poses[k0..k];
        let upright = group.iter().all(|p| p.is_none_or(|a| is_vertical(&a)))
            && kinds[k0..k].iter().zip(&st[k0..k]).all(|(kd, s)| *kd == s.kind)
            && vias[k0..k].iter().all(Option::is_none);
        match (mv.arc, upright, group.last()) {
            // A move that never leans keeps its exact intent: its
            // upright tips are the plan's own, bit for bit - except
            // the standstill swing below when the rotaries must
            // return to upright out of air first.
            (Some(a), true, Some(pose)) => {
                b.set_axis(*pose);
                // #3414, the upright arms: a return to upright out of
                // air swings at a standstill too. A preceding rapid
                // can hand this move a leaned held_pose, and the
                // rotaries must not turn back to upright while the
                // descent reaches the part. The zero-travel rapid
                // below posts the new pose at the tip the machine
                // already holds; the ball only rises through the swing
                // (the old axis's Z stays non-negative), so nothing
                // new is swept. An opening upright move
                // (held_pose == None) states the upright home as its
                // own (#3300) and swings nothing; a pose that already
                // matches drops in the builder, byte for byte as
                // before.
                if in_air && mv.kind != MoveKind::Rapid && held_pose.is_some_and(|h| Some(h) != *pose) {
                    swing_to(&mut b, swing, held_pose, *pose, r, path, i)?;
                }
                b.push_arc_in(mv.kind, mv.to, mv.feed, a.center, a.ccw, a.plane);
                held_pose = *pose;
                in_air = mv.kind == MoveKind::Rapid;
            }
            (None, true, Some(pose)) => {
                b.set_axis(*pose);
                // #3414: the same standstill swing before the upright
                // descent - see the arc arm above.
                if in_air && mv.kind != MoveKind::Rapid && held_pose.is_some_and(|h| Some(h) != *pose) {
                    swing_to(&mut b, swing, held_pose, *pose, r, path, i)?;
                }
                b.push(mv.kind, mv.to, mv.feed);
                held_pose = *pose;
                in_air = mv.kind == MoveKind::Rapid;
            }
            _ => {
                for (((s, pose), kind), via) in st[k0..k].iter().zip(group).zip(&kinds[k0..k]).zip(&vias[k0..k]) {
                    b.set_axis(*pose);
                    // #3414: a lean never rides the move that reaches
                    // the part: out of air, the rotaries swing at a
                    // standstill, at the tip the machine already
                    // holds, as a zero-travel rapid whose pose is the
                    // only change - then the cut descends under the
                    // pose already held. The builder keeps a
                    // zero-travel move whose pose changed, and the
                    // post solves it as a pure rotary reorientation.
                    // When the pose already matches, the swing drops
                    // and nothing changes. A lean while already
                    // cutting keeps the modal law below.
                    if in_air && *kind != MoveKind::Rapid && *pose != held_pose {
                        swing_to(&mut b, swing, held_pose, *pose, r, path, i)?;
                        if matches!(swing, Swing::AtTip { recentre: true }) {
                            b.push(MoveKind::Rapid, tip_of(s.from, *pose, r), None);
                        }
                    }
                    for v in via.iter().flatten() {
                        b.push(MoveKind::Rapid, tip_of(*v, *pose, r), None);
                    }
                    let feed = if *kind == MoveKind::Rapid { None } else { s.feed };
                    b.push(*kind, tip_of(s.to, *pose, r), feed);
                    held_pose = *pose;
                    in_air = *kind == MoveKind::Rapid;
                }
            }
        }
    }
    let mut stamped = b.finish();
    if !stamped.all_finite() {
        return Err(GenError::Invalid("a 5-axis stamp left the finite horizon".into()));
    }
    // #6181: the posed path is a new path, but the base plan's notes
    // (each a fallback the status line must say) stay its notes, first
    // and in order - a stamp never makes a fallback silent.
    let own = std::mem::take(&mut stamped.notes);
    path.copy_notes_to(&mut stamped).extend(own);
    Ok(stamped)
}

/// The standstill swing from `held` to `pose` before move `i` of `path`
/// (the builder's axis is already `pose`). [`Swing::AtTip`] posts one
/// zero-travel rapid. [`Swing::AboutBall`] judges the turn about the ball
/// centre that the machine holds, then posts it in [`POST_STEP`] steps.
fn swing_to(
    b: &mut PathBuilder,
    swing: &Swing,
    held: Option<[f64; 3]>,
    pose: Option<[f64; 3]>,
    r: f64,
    path: &Toolpath,
    i: usize,
) -> Result<(), GenError> {
    let Swing::AboutBall(clear) = swing else {
        let here = b.at();
        b.push(MoveKind::Rapid, here, None);
        return Ok(());
    };
    let (h, a) = (held.unwrap_or(UP), pose.unwrap_or(UP));
    let c = along(b.at(), h, r);
    let w = (h[0] * a[0] + h[1] * a[1] + h[2] * a[2]).clamp(-1.0, 1.0).acos();
    let turns = w > 1e-12;
    // The great-circle turn from h to a, t in [0, 1].
    let at = |t: f64| -> [f64; 3] {
        if !turns {
            return a;
        }
        let (p, q) = (((1.0 - t) * w).sin() / w.sin(), (t * w).sin() / w.sin());
        [p * h[0] + q * a[0], p * h[1] + q * a[1], p * h[2] + q * a[2]]
    };
    let steps = |deg: f64| (w.to_degrees() / deg).ceil().clamp(1.0, 1.0e4) as usize;
    let judged = steps(JUDGE_STEP);
    let touches = !w.is_finite()
        || (turns && w.sin() < 1e-9)
        || (0..=judged).any(|j| !clear(c, at(j as f64 / judged as f64)));
    if touches {
        return Err(GenError::Invalid(format!(
            "the holder tilt cannot turn the tool into its lean before move {i} (the ball centre at X{:.3} Y{:.3} \
             Z{:.3}) without touching the part - give the cut an approach from clear air, use a longer tool, or \
             turn the holder tilt off",
            c.x, c.y, c.z
        ))
        .with_ghost_moves(path.moves.get(..i).unwrap_or_default()));
    }
    if !turns {
        // Only the stated pose changes: the stamp's zero-travel rapid.
        let here = b.at();
        b.push(MoveKind::Rapid, here, None);
        return Ok(());
    }
    let posted = steps(POST_STEP);
    for j in 1..posted {
        let p = at(j as f64 / posted as f64);
        b.set_axis(Some(p));
        b.push(MoveKind::Rapid, tip_of(c, Some(p), r), None);
    }
    b.set_axis(pose);
    b.push(MoveKind::Rapid, tip_of(c, pose, r), None);
    Ok(())
}
