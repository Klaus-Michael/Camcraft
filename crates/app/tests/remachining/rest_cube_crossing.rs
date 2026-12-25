//! #7122: the rest leg of a 3D Pocket with `rest_rough` on a cube with a
//! step, after a larger rough. The rest leg's pass restarts were checked
//! against the rest leg's own moves only. A restart ramp of the rest leg
//! crossed a ramp of the coarse leg at one depth, just over the stock top,
//! and the post was held.
//!
//! Gate map (#7122): covers camcraft_motion::machining3d (coarse_cross,
//! reentry), camcraft_app::operation (generate).
//!
//! Provenance: a made-up cube with a step and round edges, built as a grid
//! height field here. No vendor material.

use super::*;

/// A 30 mm cube about the origin, R3.125 on its edges, one open quadrant
/// 15 mm deep, its heights in steps of 0.25 mm.
fn cube(x: f64, y: f64) -> f64 {
    const R: f64 = 3.125;
    let edge = |ax: f64, ay: f64| {
        let (qx, qy) = (ax - (15.0 - R), ay - (15.0 - R));
        if qx > 0.0 && qy > 0.0 { R - qx.hypot(qy) } else { (15.0 - ax).min(15.0 - ay) }
    };
    let d = edge(x.abs(), y.abs());
    if d <= 0.0 {
        return 0.0;
    }
    let step = (-x).max(-y);
    let (top, d) = if step < 0.0 { (15.0, d) } else { (30.0, d.min(step)) };
    let drop = if d < R { R - (R * R - (R - d) * (R - d)).sqrt() } else { 0.0 };
    ((top - drop) / 0.25).round() * 0.25
}

/// The 6.35 mm offset-rings rest op after the 12.7 mm offset-rings rough.
fn cube_rest_posts(entry3: Entry3D, stepdown: f64) {
    let levels: Vec<f64> = (0..=120).map(|k| k as f64 * 0.25).collect();
    let world = new_world();
    let mut h = History::default();
    for (name, base, d) in [("EM 12.7", "EM-1200-2FL", 12.7), ("EM 6.35", "EM-0800-4FL", 6.35)] {
        let mut t = cutter(base, ToolKind::EndMill, d, 0.0);
        t.flute_len = 40.0;
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    let stock = SetStock::new(&world, StockShape::Box { dx: 36.0, dy: 36.0, dz: 30.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("CUBE", field(cube, &levels)));
    let on_cube = |mut p: OpParams, e: Entry3D| {
        if let OpParams::Pocket3D { top_z, clearance_z, entry, .. } = &mut p {
            *top_z = Height::fixed(30.0);
            *clearance_z = Height::fixed(45.0);
            *entry = e;
        }
        p
    };
    let rings = PocketStrategy::OffsetRings;
    let rough = on_cube(pocket(0.3, 4.5, 0.3, 12.0, rings, 12.7, false), Entry3D::Helix);
    let rest = on_cube(pocket(0.2, stepdown, 0.15, 12.0, rings, 6.35, true), entry3);
    for (name, tool, params) in [("A rough", "EM 12.7", rough), ("B rest", "EM 6.35", rest)] {
        let cmd = CreateOperation::new(&world, name, tool, SrcRef::Entity("CUBE".into()), params);
        h.execute(&world, cmd.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        let e = model::find_by_name(&world, name).expect("op");
        let tp = model::toolpath_of(&world, &e).expect("toolpath");
        assert!(tp.path.moves.len() > 1000, "{name}: cuts ({} moves)", tp.path.moves.len());
        let held: Vec<_> = tp.warnings.iter().filter(|w| w.blocks_post()).map(|w| (w, with_moves(&tp.path, w))).collect();
        assert!(held.is_empty(), "{name}, rest entry {entry3:?}, stepdown {stepdown}: the post is held for {held:#?}");
    }
}

#[test]
fn a_helix_restart_of_the_rest_leg_at_1_5_mm_does_not_cross_the_coarse_leg() {
    cube_rest_posts(Entry3D::Helix, 1.5);
}

#[test]
fn a_ramp_restart_of_the_rest_leg_at_1_5_mm_does_not_cross_the_coarse_leg() {
    cube_rest_posts(Entry3D::Ramp, 1.5);
}
