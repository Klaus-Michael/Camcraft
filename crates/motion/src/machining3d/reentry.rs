//! A pass restart inside a 3-D ladder level (#3670): the op's own entry,
//! the ramp along the pass, or a named plunge, with a full-disc clearance
//! proof separate from the non-centre-cutting plunge law (`plunge_law`).
//!
//! Provenance: standard CNC entry motions (helix, ramp, plunge) per public
//! G-code manuals and machining handbooks; the cleared-column test is this
//! crate's own geometry. No vendor material.

use super::coarse_cross;
use super::descent::{Ask, descend, fallback, feed_down, mat_top, push_zig3, zig_fallback};
use super::level_ctx::{LevelCtx, feed_leg};
use super::params::Entry3D;
use super::rest_standing::{deep_bite, rest_top};

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Said once per path where a pass start inside a ring level is entered
/// from its open side by a tool that is not centre-cutting.
pub const OPEN_SIDE_ENTRY: &str = "entry: a pass start inside the level is entered by a plunge where an earlier cut of the level cleared the cutter, then a feed in sideways";

/// A straight cut by this same tool clears its full disc at every point
/// of its centre line. Require the restart axis on that line, rather
/// than merely near it (the core law permits an offset of half a radius).
/// This sufficient proof can miss clearance made by several cuts. That
/// costs an entry, never a plunge into stock. Arcs do not prove a line:
/// their tessellation chords can lie outside the actual cleared sweep.
fn disc_into_solid(moves: &[Move], xy: Point2, z: f64, top: f64) -> bool {
    if ![xy.x, xy.y, z, top].iter().all(|v| v.is_finite()) {
        return true;
    }
    if z >= top - 1e-6 {
        return false;
    }
    !moves.iter().rev().any(|m| {
        if m.kind == MoveKind::Rapid
            || m.arc.is_some()
            || !m.from.z.is_finite()
            || !m.to.z.is_finite()
            || m.from.z.max(m.to.z) > z + 1e-6
        {
            return false;
        }
        let (ax, ay) = (xy.x - m.from.x, xy.y - m.from.y);
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let len2 = dx * dx + dy * dy;
        let along = ax * dx + ay * dy;
        // No XY slack: an offset centre line does not contain this disc.
        // Explicit endpoint equality also covers a stationary plunge.
        (xy.x == m.from.x && xy.y == m.from.y)
            || (xy.x == m.to.x && xy.y == m.to.y)
            || (len2.is_finite() && len2 > 0.0 && along >= 0.0 && along <= len2 && ax * dy == ay * dx)
    })
}

/// The open side of a restart at `s` (a face mill enters from the edge,
/// never onto the stock): the nearest end, within one tool diameter, of
/// an earlier cut of this level, a straight or an arc (#5440) - [`disc_into_solid`] proves its
/// disc cleared - from which a feed at the level reaches `s` inside the
/// cutter-center area, crossing no planned path and no earlier cut.
fn open_side(moves: &[Move], lvl: &LevelCtx, s: Point2, tip: f64) -> Option<Point2> {
    let reach2 = lvl.p.tool_diameter * lvl.p.tool_diameter;
    let mut ends: Vec<(f64, Point2)> = moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.from.z.max(m.to.z) <= tip + 1e-6)
        .flat_map(|m| [Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)])
        .map(|e| ((e.x - s.x).powi(2) + (e.y - s.y).powi(2), e))
        .filter(|&(d2, _)| d2 > 1e-12 && d2 <= reach2)
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    ends.into_iter().map(|(_, e)| e).find(|&e| {
        let leg = Move::new(MoveKind::Feed, Point3::new(e.x, e.y, tip), Point3::new(s.x, s.y, tip), Some(lvl.p.feed));
        crate::machining2d::chord_clears(lvl.cen, e, s)
            && !crate::entry::chord_hits_plan(e, s, lvl.passes)
            && !crate::machining2d::moves_cross_prior(&[leg], moves)
    })
}

/// A pass start inside a level, reached by a hop (#3670): a straight
/// plunge stands only over a cleared column, or when the user's entry is
/// itself the plunge on a centre-cutting tool. A tool that is not
/// centre-cutting takes [`fallback`] (M11.3): over an uncut core it can
/// refuse; over a cleared core (#3885) a clean helix or ramp is kept,
/// else the plunge that the core law permits, named. Any other tool takes
/// the op's own `entry` (helix, ramp, arc) where that descent posts no
/// plunge into solid itself, else the ramp along the pass, else the
/// plunge, named. On a ring level (no HSM plan, no shell) a tool that is
/// not centre-cutting first takes its [`open_side`]: a plunge over the
/// cleared disc, then a feed in. `None`: plunge as before; `Some(dive
/// start)`: posted.
pub(super) fn reenter(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, entry: Entry3D, coarse: &[Move]) -> Option<Option<Point2>> {
    const WHY: &str = "a pass start inside the level";
    let (top, tip) = (mat_top(lvl, a), lvl.tip(a.entry, 0.0));
    if !disc_into_solid(b.moves(), a.entry, tip, rest_top(lvl, a.entry, tip, top)) {
        return None;
    }
    // Each candidate runs on a copy and is kept only if it is clean: no
    // plunge into solid (a helix that fits only far off the pass start
    // dives again there) and no crossing of a move already posted (the
    // verifier's Crossing law, which a lifted shell's legs can meet), of
    // this leg or of the coarse leg that a rest leg follows (#7122), nor
    // refused for the stock that stands under a plunge (#8610).
    let n0 = b.moves().len();
    let clean = |t: &PathBuilder| {
        let mv = t.moves();
        !t.notes().iter().any(|n| n.starts_with(crate::approach::DEEP_PLUNGE_REFUSAL))
            && !crate::machining2d::moves_cross_prior(&mv[n0..], &mv[..n0])
            && !coarse_cross::crosses(&mv[n0..], coarse)
            && !(n0..mv.len()).any(|i| {
                let m = &mv[i];
                let q = Point2::new(m.to.x, m.to.y);
                m.kind == MoveKind::Plunge && disc_into_solid(&mv[..i], q, m.to.z, rest_top(lvl, q, m.to.z, top))
            })
    };
    if !lvl.p.links.approach.center_cutting {
        // #5440: a ring level rides arcs too; only the HSM plan (Adaptive
        // with its arcs) keeps its own hops.
        let ring_level = lvl.arcs.is_none() || lvl.p.strategy != crate::machining2d::PocketStrategy::Adaptive;
        if let Some(e) = (ring_level && lvl.field.is_none()).then(|| open_side(b.moves(), lvl, a.entry, tip)).flatten() {
            let mut trial = b.clone();
            let at = trial.at();
            if (at.x, at.y) != (e.x, e.y) {
                trial.push(MoveKind::Rapid, Point3::new(e.x, e.y, at.z), None);
            }
            feed_down(&mut trial, lvl, &Ask { entry: e, ..*a }, e, tip, lvl.p.plunge_feed);
            feed_leg(&mut trial, lvl, a.entry, 0.0);
            let refused = trial.notes().iter().any(|n| n.starts_with(crate::approach::CENTER_CUT_REFUSAL));
            if !refused && clean(&trial) {
                *b = trial;
                b.note_once(OPEN_SIDE_ENTRY);
                return Some(Some(e));
            }
        }
        if crate::plunge_law::into_solid(b, a.entry, tip, rest_top(lvl, a.entry, tip, top), lvl.p.tool_diameter * 0.5) {
            return Some(fallback(b, lvl, a, WHY, false));
        }
        let mut trial = b.clone();
        let dove = fallback(&mut trial, lvl, a, WHY, false);
        // #3885: the core law permits the plunge here, so the fallback's
        // refusal does not stand; only a posted, clean helix or ramp wins.
        let refused = trial.notes().iter().any(|n| n.starts_with(crate::approach::CENTER_CUT_REFUSAL));
        if !refused && clean(&trial) {
            *b = trial;
            return Some(dove);
        }
        b.note_once("entry: a pass start inside the level has no room for a helix or ramp - the tool is not centre-cutting, plunged over its cleared core");
        return None;
    }
    if entry == Entry3D::Plunge && deep_bite(b, lvl, a.entry, tip).is_none() {
        return None;
    }
    let mut trial = b.clone();
    let dove = descend(&mut trial, lvl, &Ask { arm: entry, ..*a });
    if clean(&trial) {
        *b = trial;
        return Some(dove);
    }
    if let Ok((pre, n, zf)) = zig_fallback(lvl, a) {
        let mut trial = b.clone();
        if push_zig3(&mut trial, lvl, a, &pre, n, zf) && clean(&trial) {
            *b = trial;
            b.note_once("entry: a pass start inside the level has no room for the entry - ramp along the pass instead");
            return Some(None);
        }
    }
    b.note_once("entry: a pass start inside the level has no room for the entry or a ramp - plunged there");
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    #[test]
    fn cleared_core_does_not_prove_the_outer_disc_clear() {
        let cut = Move::new(MoveKind::Feed, Point3::new(-5.0, 0.0, 0.0), Point3::new(5.0, 0.0, 0.0), Some(100.0));
        let restart = Point2::new(0.0, 1.0);
        assert!(!crate::plunge_law::into_solid_at(&[cut], restart, 0.0, 2.0, 3.0), "the core law still permits this offset");
        // (0, 3.5) lies 2.5 mm from the restart axis, but 3.5 mm
        // from the earlier cut: the outer disc contains uncut stock.
        assert!(disc_into_solid(&[cut], restart, 0.0, 2.0));
        assert!(!disc_into_solid(&[cut], Point2::new(0.0, 0.0), 0.0, 2.0));
    }

    #[test]
    fn an_arc_chord_does_not_prove_a_cleared_disc() {
        let arc = Move::new(MoveKind::Feed, Point3::new(-5.0, 0.0, 0.0), Point3::new(5.0, 0.0, 0.0), Some(100.0))
            .with_arc(Point2::new(0.0, 0.0), true);
        assert!(disc_into_solid(&[arc], Point2::new(0.0, 0.0), 0.0, 2.0));
    }

    /// #3885: a pass restart at the origin of level Z -1 (material top
    /// Z 0) for a radius-3 tool that is not centre-cutting. One earlier
    /// cut at the level ran at `y = prior_y`. `room` gives the helix and
    /// the ramp space; without it, neither fits.
    fn non_cc_restart(prior_y: f64, cut_end: f64, room: bool) -> (Option<Option<Point2>>, crate::cl::Toolpath, usize) {
        let mut p = crate::machining3d::Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 6.0,
            stepover: 2.4,
            stock_to_leave: 0.0,
            clearance_z: 5.0,
            top_z: 0.0,
            bottom_z: -1.0,
            stepdown: 1.0,
            feed: 1000.0,
            plunge_feed: 300.0,
            climb: true,
            strategy: crate::machining2d::PocketStrategy::Zigzag,
            retract_z: None,
            entry: Entry3D::Helix,
            helix_radius: 1.5,
            optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
            links: crate::links::Links::ROUGH3D,
        };
        p.links.approach.center_cutting = false;
        p.validate().expect("valid params");
        let s = if room { 20.0 } else { 0.2 };
        let sq = crate::geo2d::Loop::new(vec![
            Point2::new(-s, -s),
            Point2::new(s, -s),
            Point2::new(s, s),
            Point2::new(-s, s),
        ])
        .expect("loop");
        let cen = crate::geo2d::Region::new(vec![sq]).expect("region");
        let pass = if room { vec![Point2::new(0.0, 0.0), Point2::new(15.0, 0.0)] } else { vec![Point2::new(0.0, 0.0), Point2::new(0.1, 0.0)] };
        let lvl = LevelCtx {
            cen: &cen,
            passes: &[],
            z: -1.0,
            hop_z: 2.0,
            p: &p,
            field: None,
            rest: None,
            rest_whole: false,
            now: None,
            tz: 2.0,
            kept: false,
            settle: std::cell::Cell::new(0.0),
            arcs: None,
            feed_scales: &[],
            active_feed_scale: std::cell::Cell::new(1.0),
        };
        let a = Ask {
            arm: Entry3D::Plunge,
            transition: false,
            rest: false,
            entry: Point2::new(0.0, 0.0),
            first_pass: &pass,
            prev_z: 0.0,
            prev_cut: Some(0.0),
            air: false,
            restart: true,
        };
        let mut b = PathBuilder::new(Point3::new(-10.0, prior_y, -1.0));
        b.push(MoveKind::Feed, Point3::new(cut_end, prior_y, -1.0), Some(p.feed));
        b.push(MoveKind::Rapid, Point3::new(cut_end, prior_y, 2.0), None);
        let n0 = b.moves().len();
        let re = reenter(&mut b, &lvl, &a, p.entry, &[]);
        (re, b.finish(), n0)
    }

    /// The core law of M11.3 (`plunge_law`) permits this plunge: the
    /// earlier cut runs 1 mm from the axis, inside the half-radius core
    /// reach. The outer disc is not proven clear. With no room for a
    /// helix or a ramp, the restart plunges by name, as before #3857. It
    /// is not refused.
    #[test]
    fn a_non_centre_cutting_restart_over_a_cleared_core_plunges_without_room() {
        let (re, path, n0) = non_cc_restart(1.0, 10.0, false);
        assert_eq!(crate::approach::refusal(&path), None, "a legal plunge is not refused: {:?}", path.notes);
        assert_eq!(re, None, "the caller posts the plunge");
        assert_eq!(path.moves.len(), n0, "no helix or ramp is posted: {:?}", &path.moves[n0..]);
        assert!(path.notes.iter().any(|n| n.contains("plunged over its cleared core")), "the plunge is named: {:?}", path.notes);
    }

    /// With room, the same restart takes the helix or the ramp of the
    /// non-centre-cutting fallback: the outer disc is not proven clear.
    #[test]
    fn a_non_centre_cutting_restart_over_a_cleared_core_prefers_an_entry() {
        let (re, path, n0) = non_cc_restart(1.0, 10.0, true);
        assert_eq!(crate::approach::refusal(&path), None, "{:?}", path.notes);
        assert!(re.is_some(), "an entry is posted, not a plunge");
        assert!(path.moves.len() > n0, "the entry moves are posted");
        assert!(!path.moves[n0..].iter().any(|m| m.kind == MoveKind::Plunge && m.to.z < 0.0), "no plunge into the material: {:?}", &path.moves[n0..]);
    }

    /// A face mill never enters onto the stock: an earlier cut of the
    /// level ends 4.5 mm from the restart, inside one diameter, so the
    /// restart plunges at that end - its disc is cleared - and feeds in
    /// sideways to the pass start; no helix, no ramp.
    #[test]
    fn a_non_centre_cutting_restart_enters_from_its_open_side() {
        let (re, path, n0) = non_cc_restart(4.0, 2.0, true);
        let new = &path.moves[n0..];
        assert_eq!(re, Some(Some(Point2::new(2.0, 4.0))), "{new:?}");
        assert!(path.notes.iter().any(|n| n == OPEN_SIDE_ENTRY), "{:?}", path.notes);
        assert!(new.iter().all(|m| m.arc.is_none()), "no helix: {new:?}");
        let dives: Vec<_> = new.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.to.x, m.to.y, m.to.z)).collect();
        assert_eq!(dives, vec![(2.0, 4.0, -1.0)], "one plunge, at the cut's end: {new:?}");
        let last = new.last().expect("moves");
        assert!(last.kind == MoveKind::Feed && (last.to.x, last.to.y, last.to.z) == (0.0, 0.0, -1.0), "fed in to the pass start: {new:?}");
    }

    /// The core law is unchanged: over an uncleared core (the earlier cut
    /// runs 2 mm from the axis, outside the 1.5 mm core reach) and with no
    /// room, the operation is refused by name.
    #[test]
    fn a_non_centre_cutting_restart_over_solid_core_is_refused_without_room() {
        let (_, path, _) = non_cc_restart(2.0, 10.0, false);
        let why = crate::approach::refusal(&path).expect("refused by the centre-cutting law");
        assert!(why.contains("a pass start inside the level"), "{why}");
    }
}
