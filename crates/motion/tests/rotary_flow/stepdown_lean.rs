//! #7342 on the #7470 stepdown: a leaned Rotary Flow pass cut in radial
//! levels. The lean turns the pose about the ball centre, so the centres
//! a level holds outside its floor are the quiet program's own; what the
//! lean adds is the turn in the air before each plunge. The pins, on the
//! stepdown suite's oval tube:
//! - the ladder plans the levels the quiet program plans, and on every
//!   level the ball's lowest point, read along each cut move under the
//!   controller's blend of its two poses, stays outside the level's
//!   floor (a chord between two held stations sags under the budget);
//! - on every level each plunge arrives under a pose the tool already
//!   holds in the air (the rapid before it states the same pose), and no
//!   cut chord turns more than about one station step;
//! - no rapid, the turn in the air too, brings the ball inside the
//!   blank's radius;
//! - the same holds where a level breaks into spans (a blank the oval's
//!   major axis stands out of): each span is entered leaned;
//! - a one-rotary lead keeps every pose square to the part axis.
//!
//! Gate map (#7342, #7470): covers camcraft_motion::multiaxis
//! (rotary_flow_emit::pose under rotary_flow_family and rotary_ladder)
//! on this crate's own fixtures.
//!
//! Provenance: our own fixtures; nothing of vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::{rotary_flow_ladder, rotary_flow_levels, AxisControl};

use crate::fixture::*;
use crate::stepdown::{blank, ladder, oval_pair, oval_tube, tool, BALL_R, BLANK_R, LEAVE};

/// The most a chord between two held stations may sag under a floor, mm
/// (the quiet program's own sag here is 0.0051).
const SAG: f64 = 0.01;

fn turn(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees()
}

/// What one program's moves state.
struct Read {
    /// The ball's lowest radius on the cut moves, and on the rapids, at
    /// 65 points of each move's own blend of tip and pose.
    low: f64,
    low_rapid: f64,
    plunges: usize,
    /// The largest turn of the pose over a feed move after a cut move.
    cut_turn: f64,
    /// The feed moves whose pose stands the whole lean off its radial.
    leaned: usize,
    /// The largest part of a pose along the part axis (world Z).
    off_plane: f64,
}

fn read(tag: &str, path: &Toolpath, lean_deg: f64) -> Read {
    let mut out = Read { low: f64::INFINITY, low_rapid: f64::INFINITY, plunges: 0, cut_turn: 0.0, leaned: 0, off_plane: 0.0 };
    let mut prev: Option<([f64; 3], MoveKind)> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let a1 = m.axis.unwrap_or_else(|| panic!("{tag}: move {i} states no pose"));
        let (a0, before) = prev.unwrap_or((a1, MoveKind::Rapid));
        for k in 0..=64 {
            let t = f64::from(k) / 64.0;
            let l = [a0[0] + (a1[0] - a0[0]) * t, a0[1] + (a1[1] - a0[1]) * t, a0[2] + (a1[2] - a0[2]) * t];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let (x, y) = (m.from.x + (m.to.x - m.from.x) * t + l[0] / n * BALL_R, m.from.y + (m.to.y - m.from.y) * t + l[1] / n * BALL_R);
            let bottom = x.hypot(y) - BALL_R;
            if m.kind == MoveKind::Rapid { out.low_rapid = out.low_rapid.min(bottom) } else { out.low = out.low.min(bottom) }
        }
        if m.kind == MoveKind::Plunge {
            out.plunges += 1;
            // The lean is taken in the air: the rapid before the plunge
            // states the plunge's own pose, bit for bit.
            assert_eq!(before, MoveKind::Rapid, "{tag}: move {i} plunges after a {before:?}");
            assert_eq!(a0, a1, "{tag}: move {i} plunges turning the axis");
        }
        if m.kind == MoveKind::Feed {
            if before != MoveKind::Rapid {
                out.cut_turn = out.cut_turn.max(turn(a0, a1));
            }
            let c = center_of(m, BALL_R).expect("pose");
            let rho = c.x.hypot(c.y);
            if (turn(a1, [c.x / rho, c.y / rho, 0.0]) - lean_deg).abs() < 1e-6 {
                out.leaned += 1;
            }
        }
        out.off_plane = out.off_plane.max(a1[2].abs());
        prev = Some((a1, m.kind));
    }
    out
}

/// The levels of the oval band in `skin` (radius `skin_r`) under `c`:
/// the floors `want`, each level read and pinned.
fn levels_hold(tag: &str, skin: &[Triangle], skin_r: f64, c: &AxisControl, about: bool, want: &[Option<f64>]) -> Vec<Read> {
    let (facets, t) = (oval_tube(), tool());
    let mut q = params(&t, Some(1.0));
    q.lean_about_axis = about;
    let lean_deg = c.lead_deg.abs();
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(skin), &stated_axis(), &q, c, LEAVE, &ladder())
        .unwrap_or_else(|e| panic!("{tag}: the ladder plans: {e}"));
    let got: Vec<Option<f64>> = lv.cut.iter().map(|(f, _)| *f).collect();
    assert_eq!(got.len(), want.len(), "{tag}: the levels: {got:?}");
    let mut reads = Vec::new();
    for (w, (g, p)) in want.iter().zip(&lv.cut) {
        assert!(w.is_some() == g.is_some() && w.zip(*g).is_none_or(|(w, g)| (w - g).abs() < 1e-9), "{tag}: {got:?}");
        let rd = read(&format!("{tag}, level {g:?}"), p, lean_deg);
        if let Some(f) = g {
            assert!(rd.low >= f - SAG, "{tag}: level {f}: the ball reaches {:.4}, {:.4} under its floor", rd.low, f - rd.low);
            assert!(rd.low <= f + 1e-6, "{tag}: level {f} never rides its floor: {:.4}", rd.low);
        }
        assert!(rd.low_rapid >= skin_r, "{tag}: level {g:?}: a rapid brings the ball to {:.4}, inside the blank", rd.low_rapid);
        assert!(rd.cut_turn < 5.0, "{tag}: level {g:?}: a cut chord turns {:.3} deg", rd.cut_turn);
        assert!(rd.leaned > 100, "{tag}: level {g:?}: {} feeds stand the lean off the radial", rd.leaned);
        assert!(!about || rd.off_plane < 1e-9, "{tag}: level {g:?}: a pose tilts {:.2e} off the turn plane", rd.off_plane);
        reads.push(rd);
    }
    reads
}

fn lead(deg: f64) -> AxisControl {
    AxisControl { lead_deg: deg, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

#[test]
fn a_leaned_level_holds_its_floor_and_takes_the_lean_in_the_air() {
    // The stepdown suite's round blank: 5 levels, as with no lean
    // (`stepdown::every_level_holds_one_stepdown_inside_the_one_above`).
    let want = [Some(9.5), Some(8.5), Some(7.5), Some(6.5), None];
    for (tag, c, about) in [("lead 10", lead(10.0), false), ("one rotary, lead 20", lead(20.0), true)] {
        let reads = levels_hold(tag, &blank(), BLANK_R, &c, about, &want);
        // The blank is round: the top level's 5 passes are whole, each
        // entered once. #7574: a deeper level skips the moves a level
        // above cut (move for move), so its passes break into spans -
        // each entered leaned, as `levels_hold` pins.
        assert_eq!(reads[0].plunges, 5, "{tag}");
        assert!(reads[1..].iter().all(|rd| rd.plunges > 5), "{tag}: {:?}", reads.iter().map(|r| r.plunges).collect::<Vec<_>>());
    }
}

#[test]
fn a_leaned_level_enters_each_stock_span_leaned() {
    // A blank of radius 8: the oval's major axis (10) stands out of it,
    // so each pass breaks into two spans by the stock's air test, and
    // the ladder needs 2 levels (floor 7), as with no lean.
    let skin = prism(96, 8.0, -7.0, 7.0);
    for (tag, c, about) in [("lead 20", lead(20.0), false), ("one rotary, lead -10", lead(-10.0), true)] {
        for rd in levels_hold(tag, &skin, 8.0, &c, about, &[Some(7.0), None]) {
            assert_eq!(rd.plunges, 10, "{tag}: two spans a pass");
        }
        // Joined and proved against the bare part: the same laws.
        let (facets, t) = (oval_tube(), tool());
        let mut q = params(&t, Some(1.0));
        q.lean_about_axis = about;
        let path = rotary_flow_ladder(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &c, LEAVE, &ladder())
            .unwrap_or_else(|e| panic!("{tag}: the joined ladder: {e}"));
        assert!(path.is_chained() && path.all_finite());
        let rd = read(tag, &path, c.lead_deg.abs());
        assert_eq!(rd.plunges, 20, "{tag}");
        assert!(rd.low_rapid >= 8.0 && rd.cut_turn < 5.0, "{tag}: rapid {:.4}, turn {:.3}", rd.low_rapid, rd.cut_turn);
        assert!(path.notes.iter().any(|n| n.contains("level 1 of 2") && n.contains("skipped 520 air moves")), "{tag}: {:?}", path.notes);
    }
}
