//! #3527: owed pins of Face with "Do not touch" (#3343). The swept cutter
//! disc is measured against the protected item with the shape mask, not
//! centre points; a lower level clipped more than the level above keeps
//! each level clear by its own keep-out; a level whose first rows are
//! blocked is entered one time; and the hole note names the holes only
//! where a hole made the facer lift.
//!
//! Provenance: original synthetic plate, item and tool dimensions; our own
//! hand arithmetic below; no vendor material consulted.
//!
//! Gate map (#3527): covers camcraft_motion::machining2d (face, face_keep, face_holes).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{face_over_kept, FaceHoles, FaceKeep, FaceParams, GenError};

use crate::common::shape_mask::{CutDepth, MaskSpec, ShapeMask};

/// Tool radius and the clearance that the keep-outs below stand for.
const R: f64 = 3.0;
const CLEARANCE: f64 = 1.0;
const HOLE_NOTE: &str = "lifted over the region's holes";

fn sq_loop(c: (f64, f64), hx: f64, hy: f64) -> Loop {
    Loop::new(vec![
        Point2::new(c.0 - hx, c.1 - hy),
        Point2::new(c.0 + hx, c.1 - hy),
        Point2::new(c.0 + hx, c.1 + hy),
        Point2::new(c.0 - hx, c.1 + hy),
    ])
    .unwrap()
}

fn sq(c: (f64, f64), hx: f64, hy: f64) -> Region {
    Region::new(vec![sq_loop(c, hx, hy)]).unwrap()
}

/// The 60x40 plate about the origin: rows at Y -17, -14 .. 16, 17 for the
/// 3 mm stepover, from X -33 to 33.
fn plate() -> Region {
    sq((0.0, 0.0), 30.0, 20.0)
}

fn p(blend: bool, staged: bool, stepover: f64) -> FaceParams {
    FaceParams {
        tool_diameter: 2.0 * R,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 5.0,
        cut_z: -2.0,
        top_z: staged.then_some(0.0),
        stepdown: staged.then_some(1.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        blend_turns: blend,
        blend_radius: None,
        holes: FaceHoles::default(),
        stock_top: None,
    }
}

/// Everything the tool may sweep: the rows' band with the overrun and the
/// blended turns (X to 33 + 1.5 + 3), less `item` grown by `margin`.
fn allowed(item: &Region, margin: f64) -> Region {
    sq((0.0, 0.0), 38.0, 20.5).difference(&item.offset_sharp(margin).unwrap()).unwrap()
}

/// The swept disc of each feed and plunge of `t` at `depth` stays inside `allowed`.
fn assert_swept_inside(name: &str, t: &Toolpath, allowed: &Region, depth: CutDepth) {
    let spec = MaskSpec { name, expected: allowed, path: t, tool_diameter: 2.0 * R, cell: 0.2, depth, diff_dir: None };
    let mask = ShapeMask::evaluate(&spec).expect("mask");
    assert!(mask.metrics().swept_cells > 0, "{name}: the mask read no cut");
    mask.assert_no_overcut();
}

/// Item 1: the swept disc, arcs of the blended turns included, stays the
/// clearance away from the items. One item stands in the middle of the
/// rows; one stands off the +X row ends, where the step from the row at
/// Y -5 to the row at Y -2 (and its semicircle, out to X 34.5) would run.
#[test]
fn the_swept_disc_stays_the_clearance_away_from_the_protected_items() {
    let items = sq((0.0, 0.0), 3.0, 3.0).union(&sq((38.5, -3.5), 0.5, 0.25)).unwrap();
    let keepout = items.offset_sharp(R + CLEARANCE).unwrap();
    let at = |_z: f64| -> Result<Region, GenError> { Ok(keepout.clone()) };
    // One grid cell (0.2 mm) of the mask is the reading's tolerance.
    let free = allowed(&items, CLEARANCE);
    for (blend, staged) in [(false, false), (true, false), (false, true), (true, true)] {
        let keep = FaceKeep { names: "box".into(), at: &at };
        let t = face_over_kept(&plate(), &p(blend, staged, 3.0), 0.0, None, Some(&keep)).unwrap();
        assert_eq!(t.moves.iter().any(|m| m.arc.is_some()), blend, "the blended turns ride arcs");
        let name = format!("face_keep_swept_blend_{blend}_staged_{staged}");
        assert_swept_inside(&name, &t, &free, CutDepth::AllCut);
    }
}

/// Item 3: the keep-out is 6 mm about the origin at Z -1 and 12 mm at
/// Z -2 (an item wider under the face). Each level is clipped by its own
/// keep-out: the lower level keeps out of the wider one, and the upper
/// level still cuts up to the narrow one.
#[test]
fn a_lower_level_clipped_more_than_the_level_above_keeps_each_level_clear() {
    let half = |z: f64| if z < -1.5 { 12.0 } else { 6.0 };
    let at = |z: f64| -> Result<Region, GenError> { Ok(sq((0.0, 0.0), half(z), half(z))) };
    for blend in [false, true] {
        let keep = FaceKeep { names: "cone".into(), at: &at };
        let t = face_over_kept(&plate(), &p(blend, true, 3.0), 0.0, None, Some(&keep)).unwrap();
        for z in [-1.0, -2.0] {
            // The item under the keep-out of this level: the keep-out less the tool radius.
            let free = allowed(&sq((0.0, 0.0), half(z) - R, half(z) - R), 0.0);
            let name = format!("face_keep_levels_blend_{blend}_z{}", -z);
            assert_swept_inside(&name, &t, &free, CutDepth::NearZ { z, tol: 1e-6 });
            // The rows through the keep-out stop exactly at its sides.
            let nearest = t
                .moves
                .iter()
                .filter(|m| m.kind == MoveKind::Feed && m.from.z == z && m.to.z == z && m.to.y.abs() < 5.5)
                .map(|m| m.from.x.abs().min(m.to.x.abs()))
                .fold(f64::INFINITY, f64::min);
            assert_eq!(nearest, half(z), "blend {blend}: level {z} is cut short at its own keep-out");
        }
    }
}

fn plunges(t: &Toolpath) -> Vec<(f64, f64, f64)> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.to.x, m.to.y, m.to.z)).collect()
}

/// Item 4: with the first row (or the first two rows) of each level inside
/// the keep-out, the level is entered one time at its first piece. The old
/// path plunged there, lifted to the clearance plane and plunged again at
/// the same point.
#[test]
fn a_level_with_blocked_first_rows_is_entered_one_time() {
    // (keep-out half height about Y -17, first row cut, moves of one level)
    // 13 rows; `n` are cut: n feeds and n - 1 steps.
    for (hy, first_y, level_moves) in [(1.0, -14.0, 12 + 11), (4.0, -11.0, 11 + 10)] {
        let at = |_z: f64| -> Result<Region, GenError> { Ok(sq((0.0, -17.0), 100.0, hy)) };
        let keep = FaceKeep { names: "rail".into(), at: &at };
        let one = face_over_kept(&plate(), &p(false, false, 3.0), 0.0, None, Some(&keep)).unwrap();
        // Rapid to the start, plunge, the level, final lift.
        let kinds: Vec<MoveKind> = one.moves.iter().take(3).map(|m| m.kind).collect();
        assert_eq!(kinds, [MoveKind::Rapid, MoveKind::Plunge, MoveKind::Feed], "{:?}", &one.moves[..4]);
        assert_eq!(plunges(&one).len(), 1, "one entry: {:?}", plunges(&one));
        assert_eq!(one.moves.len(), 1 + 1 + level_moves + 1, "keep-out half height {hy}");
        let entry = plunges(&one)[0];
        assert_eq!((entry.1, entry.2), (first_y, -2.0), "the level is entered at its first cut row");

        // Staged (levels at Z -1 and -2): one entry for each level, at the
        // same point, with the level link (lift, rapid) between them.
        let two = face_over_kept(&plate(), &p(false, true, 3.0), 0.0, None, Some(&keep)).unwrap();
        assert_eq!(plunges(&two), [(entry.0, entry.1, -1.0), (entry.0, entry.1, -2.0)]);
        assert_eq!(two.moves.len(), 2 * (1 + 1 + level_moves) + 1 + 1, "keep-out half height {hy}");
    }
}

/// The plate with one 4x2 hole at `c`; grown by the tool radius it parts
/// each row within 4 mm of its Y.
fn holed(c: (f64, f64)) -> Region {
    Region::new(vec![sq_loop((0.0, 0.0), 30.0, 20.0), sq_loop(c, 2.0, 1.0)]).unwrap()
}

/// Item 5: the hole note is for a lift that a hole caused. The hole at
/// Y 1 parts the rows at Y -2, 1 and 4 alone, and a keep-out bar over the
/// whole width takes these three rows, so no lift is the hole's. The bar
/// makes the only lift, or a pin on the row end at Y -11 makes one more:
/// the note must not name the holes. A hole on the rows about Y 13 still
/// gets the note, with or without the keep-out.
#[test]
fn the_hole_note_is_silent_when_only_the_keepout_caused_the_lift() {
    let says = |t: &Toolpath, what: &str| t.notes.iter().any(|n| n.contains(what));
    let params = p(false, false, 3.0);
    let bar = || sq_loop((0.0, 1.0), 45.0, 4.5);
    for (what, loops) in [("bar", vec![bar()]), ("bar and pin", vec![bar(), sq_loop((33.0, -11.0), 4.0, 1.0)])] {
        let zone = Region::new(loops).unwrap();
        let at = |_z: f64| -> Result<Region, GenError> { Ok(zone.clone()) };
        let keep = FaceKeep { names: "pin".into(), at: &at };
        let between = face_over_kept(&holed((0.0, 1.0)), &params, 0.0, None, Some(&keep)).unwrap();
        assert!(plunges(&between).len() > 1, "{what}: the keep-out makes the facer lift");
        assert!(says(&between, "Do not touch (pin)"), "{:?}", between.notes);
        assert!(!says(&between, HOLE_NOTE), "{what}: no hole caused a lift: {:?}", between.notes);

        let on_row = face_over_kept(&holed((0.0, 13.0)), &params, 0.0, None, Some(&keep)).unwrap();
        assert!(says(&on_row, "Do not touch (pin)") && says(&on_row, HOLE_NOTE), "{:?}", on_row.notes);
    }
    let unkept = face_over_kept(&holed((0.0, 13.0)), &params, 0.0, None, None).unwrap();
    assert!(says(&unkept, HOLE_NOTE), "{:?}", unkept.notes);
}
