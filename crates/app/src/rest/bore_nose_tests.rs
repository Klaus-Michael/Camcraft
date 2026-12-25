//! #7452: a boring bar in an axial cycle cuts to its programmed bottom with its rounded nose; it gets no
//! credit below that floor. Provenance: our own fixtures over the plain geometry of a rounded corner.

use super::*;
use crate::cl::MoveKind;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::operation::{Height, SrcRef};
use crate::rest::{ahead, prior_plan};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel};
use crate::tools::{Tool, catalog};
use crate::world::new_world;
use flecs_ecs::prelude::World;

const TOP: f64 = 20.0;

fn hole(radius: f64, floor: f64, r_plane: f64, bottom: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(r_plane),
        bottom_z: Some(Height::fixed(bottom)),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: floor, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn drill(name: &str, d: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog drill");
    Tool { diameter: d, shank_d: d, flute_len: 20.0, ..t }
}

/// A D6 drill to `drill_bottom` and a D8 boring bar of `nose` mm to `bar_bottom`, then a D1 drill.
/// The D1 operation is created, not generated.
fn program(nose: f64, drill_bottom: f64, bar_bottom: f64, r_plane: f64) -> (World, History) {
    program_with(6.0, nose, drill_bottom, bar_bottom, r_plane)
}

/// [`program`] with a pilot drill of `pilot_d` mm. A boring bar needs air on the hole's axis down to its
/// lowest point (#7547, `operation::bore_ahead`): a thin pilot as deep as the bar opens the axis and leaves
/// the floor of the bar outside its own radius to the credit of the bar.
fn program_with(pilot_d: f64, nose: f64, drill_bottom: f64, bar_bottom: f64, r_plane: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 2.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, Location::default()).expect("stock"));
    let bar = Tool { kind: ToolKind::Bore, nose_radius: nose, tip_angle: 0.0, ..drill("DR-0800", 8.0) };
    // The pilot reaches a through bore (21 mm from the stock top).
    let pilot = Tool { flute_len: 25.0, ..drill("DR-0600", pilot_d) };
    for (n, t) in [("D6", pilot), ("BAR", bar), ("D1", drill("DR-0300", 1.0))] {
        h.execute(&world, AddTool::new(&world, n, t).expect("tool"));
    }
    for (n, t, p) in [
        ("A", "D6", hole(pilot_d * 0.5, drill_bottom, TOP, drill_bottom)),
        ("B", "BAR", hole(4.0, bar_bottom, TOP, bar_bottom)),
        ("C", "D1", hole(0.5, 13.0, r_plane, 13.0)),
    ] {
        h.execute(&world, CreateOperation::new(&world, n, t, SrcRef::Entity("Part".into()), p).expect("create"));
        if n != "C" {
            h.execute(&world, GenerateOperation::new(&world, n).expect("generate"));
        }
    }
    (world, h)
}

fn left(world: &World) -> Dexel {
    prior_plan(world, "C", None, 0.5).expect("readable").expect("cut ahead").simulate().expect("simulated")
}

fn at(dex: &Dexel, r: f64) -> f64 {
    crate::verify::prior_surface(&Columns::of_grid(dex), Point2::new(r, 0.0), 0.05).expect("a readable column")
}

/// The floor of an independent sweep: the nose centre rides `nose` above the programmed bottom at
/// `radius - nose`, and the cut surface is the circle under it, rising to the wall.
fn floor(r: f64, radius: f64, nose: f64, bottom: f64) -> f64 {
    let d = r - (radius - nose);
    if d <= 0.0 { return bottom; }
    bottom + nose - (nose * nose - d * d).sqrt()
}

#[test]
fn the_bar_with_a_nose_gets_credit_down_to_its_bottom_only_and_the_later_drill_is_refused() {
    // Fault of #7452: the old credit was a ball of the nose radius on the nose centre path lowered to the tip: the
    // column under the bar went to Z12 (4 mm below the programmed Z16) inside r 2.
    let (world, mut h) = program(2.0, 16.0, 16.0, 15.0);
    let dex = left(&world);
    for r in [0.0, 1.0, 2.0] {
        assert!((at(&dex, r) - 16.0).abs() < 0.06, "r {r}: the floor is Z16 and not Z14, got {}", at(&dex, r));
    }
    let why = GenerateOperation::new(&world, "C").err().expect("an R plane inside the stock is refused").to_string();
    assert!(why.contains("R plane Z 15.000") && why.contains("top Z 16.000"), "{why}");
    // Control A: no nose is the same answer. Control B: a drill to Z14 opens the column, the same R plane posts.
    let (flat, _) = program(0.0, 16.0, 16.0, 15.0);
    assert!(GenerateOperation::new(&flat, "C").is_err());
    let (open, mut ho) = program(2.0, 14.0, 16.0, 15.0);
    ho.execute(&open, GenerateOperation::new(&open, "C").expect("the hole is open to Z14"));
    // Undo and redo keep the credit.
    h.undo(&world);
    h.redo(&world);
    assert!((at(&left(&world), 0.0) - 16.0).abs() < 0.06);
}

#[test]
fn the_credit_is_never_below_an_independent_sweep_of_the_nose() {
    for (nose, bottom) in [(0.0, 16.0), (0.4, 16.0), (1.0, 16.0), (2.0, 16.0), (4.0, 16.0), (6.0, 12.0), (2.0, 19.0), (6.0, 19.0)] {
        // A D1 pilot as deep as the bar (#7547): the floor of the bar is open to this check outside r 0.5.
        let drill_bottom = bottom;
        let (world, _) = program_with(1.0, nose, drill_bottom, bottom, 15.0);
        let dex = left(&world);
        let columns = Columns::of_grid(&dex);
        for i in 0..=39 {
            let (ix, iy) = columns.col(Point2::new(f64::from(i) * 0.1, 0.0)).expect("a readable column");
            let cell = columns.center(ix, iy);
            let r = cell.x.hypot(cell.y);
            let sure = floor(r, 4.0, nose, bottom).min(TOP);
            let got = columns.top_at(ix, iy);
            // Inside the pilot, its tip is a lower bound on the height it leaves.
            let lowest = if r <= 0.6 { sure.min(drill_bottom) } else { sure };
            assert!(got >= lowest - 1e-9, "nose {nose} bottom {bottom} r {r}: credited {got}, sure floor {lowest}");
        }
        assert!((at(&dex, 4.5) - TOP).abs() < 1e-6, "nose {nose}: nothing outside the bar");
    }
}

#[test]
fn a_through_bore_and_a_large_nose_against_a_shallow_bore() {
    // A 1 mm overshoot below the stock bottom (Z0): the corner leaves 0.375 mm at r 3.9.
    // A D1 pilot as deep as the bar opens the axis (#7547); the floor of the bar is read at r 1, outside it.
    let (world, _) = program_with(1.0, 2.0, -1.0, -1.0, 15.0);
    let dex = left(&world);
    assert!(at(&dex, 0.0) <= 0.06 && at(&dex, 3.9) > 0.3, "centre {}, wall {}", at(&dex, 0.0), at(&dex, 3.9));
    for nose in [2.0, 4.0, 6.0] {
        let (world, _) = program_with(1.0, nose, 19.0, 19.0, 15.0);
        let dex = left(&world);
        let inner = at(&dex, 1.0);
        let expected = floor(1.0, 4.0, nose, 19.0);
        assert!((inner - expected).abs() < 0.06, "nose {nose}: r 1 {inner:.6}, expected {expected:.6}");
        assert!((at(&dex, 3.9) - TOP).abs() < 1e-6, "nose {nose}: stock stands at the wall");
    }
    let (world, _) = program_with(1.0, 6.0, 19.0, 19.0, 15.0);
    let bar = crate::rest::drills_ahead(&world, "C", None).into_iter().find(|d| d.radius == 4.0).expect("bar ahead");
    let full_width = bar.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(bar.cone.is_none() && (full_width - 25.0).abs() < 1e-9, "full width opens at Z{full_width}");
}

#[test]
fn a_turning_bar_keeps_its_nose_and_the_stamp_moves_only_for_an_axial_bar_with_a_nose() {
    let (world, _) = program(2.0, 16.0, 16.0, 15.0);
    let nose = |w: &World| ahead::all_ahead(w, "C", false).iter().map(|a| a.nose).collect::<Vec<_>>();
    assert_eq!(nose(&world), vec![None, None], "an axial cycle rides no nose centre");
    let corner = |w: &World| ahead::all_ahead(w, "C", false).iter().map(|a| a.corner).collect::<Vec<_>>();
    assert_eq!(corner(&world), vec![None, Some(2.0)]);
    let (none, _) = program(0.0, 16.0, 16.0, 15.0);
    assert_eq!(corner(&none), vec![None, None], "a nose of 0 is the old square floor");
    assert_ne!(ahead::digest_of(&ahead::all_ahead(&world, "C", false)), ahead::digest_of(&ahead::all_ahead(&none, "C", false)));
    // The credit of a drill or a mill is the same as before.
    let p = hole(4.0, 5.0, TOP, 5.0);
    let bar = Tool { kind: ToolKind::Bore, nose_radius: 2.0, ..drill("DR-0800", 8.0) };
    assert_eq!(of(&bar, &p).map(|c| c.corner), Some(Some(2.0)));
    assert_eq!(of(&Tool { kind: ToolKind::Drill, nose_radius: 2.0, ..bar.clone() }, &p).map(|c| c.corner), Some(None));
    let turn = OpParams::BoringTurning {
        tolerance: 0.05,
        clearance_z: Height::fixed(35.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(0.0),
        feed: 100.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    };
    assert_eq!(of(&bar, &turn).map(|c| c.corner), Some(None), "a turning bar keeps its nose centre path");
}

#[test]
fn a_counterbore_pilot_in_the_nose_corner_is_refused_and_inside_the_flat_passes() {
    let run = |nose: f64, pilot_d: f64| -> Result<(), String> {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("Part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 2.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, Location::default()).expect("stock"));
        let bar = Tool { kind: ToolKind::Bore, nose_radius: nose, tip_angle: 0.0, ..drill("DR-0800", 8.0) };
        let cb = Tool {
            kind: ToolKind::Counterbore,
            diameter: 12.0,
            shank_d: 12.0,
            tip_diameter: pilot_d,
            width: 0.6,
            flute_len: 20.0,
            ..drill("DR-0800", 12.0)
        };
        for (n, t) in [("D6", drill("DR-0600", 6.0)), ("BAR", bar), ("CB", cb)] {
            h.execute(&world, AddTool::new(&world, n, t).expect("tool"));
        }
        let mut cb_hole = hole(pilot_d * 0.5, 16.0, TOP, 19.0);
        if let OpParams::Drill { holes, .. } = &mut cb_hole {
            holes[0].stepped = true;
        }
        for (n, t, p) in [
            ("A", "D6", hole(3.0, 16.0, TOP, 16.0)),
            ("B", "BAR", hole(4.0, 16.0, TOP, 16.0)),
            ("C", "CB", cb_hole),
        ] {
            h.execute(&world, CreateOperation::new(&world, n, t, SrcRef::Entity("Part".into()), p).expect("create"));
            let cmd = GenerateOperation::new(&world, n).map_err(|e| format!("{n}: {e}"))?;
            h.execute(&world, cmd);
        }
        assert_eq!(crate::operation::status_of(&world, &crate::model::find_by_name(&world, "C").expect("op")), crate::operation::OpStatus::Ok);
        Ok(())
    };
    for nose in [0.0, 2.0] {
        run(nose, 7.9).unwrap_or_else(|e| panic!("nose {nose} leaves D7.9 clear: {e}"));
    }
    for nose in [3.0, 4.0, 4.5, 6.0] {
        let err = run(nose, 7.9).expect_err(&format!("nose {nose} enters D7.9 corner"));
        assert!(err.contains("no pilot bore ahead"), "nose {nose}: {err}");
    }
    // A D6.0 pilot under nose 3.0 stands well clear of the corner (arc Z17.0 <= Z18.4) and stays accepted.
    run(3.0, 6.0).unwrap_or_else(|e| panic!("nose 3.0 clears D6.0: {e}"));
}

#[test]
fn drills_ahead_is_never_below_the_nose_arc() {
    for nose in [0.0, 0.4, 1.0, 2.0, 2.4, 2.5, 3.0, 4.0, 4.5, 6.0] {
        // A D1 pilot as deep as the bar opens its axis (#7547); the bar's own entry is what this reads.
        let (world, _) = program_with(1.0, nose, 16.0, 16.0, 15.0);
        let bar = crate::rest::drills_ahead(&world, "C", None)
            .into_iter()
            .find(|d| d.radius == 4.0)
            .expect("bar ahead");
        let tip = bar
            .moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid)
            .map(|m| m.to.z)
            .fold(f64::INFINITY, f64::min);
        let cot = bar.cone.unwrap_or(0.0);
        for i in 0..=40 {
            let r = f64::from(i) * 0.1;
            let credited = tip + r * cot;
            let arc = floor(r, 4.0, nose, 16.0);
            assert!(credited >= arc - 1e-12, "nose {nose} r {r}: credited {credited}, arc {arc}");
        }
        if nose > 4.0 {
            assert!(bar.cone.is_none() && (tip - (16.0 + nose)).abs() < 1e-9, "oversize nose {nose}");
        } else if nose > 4.0 * crate::rest::pilots::STANDARD_POINT_COT {
            assert_eq!(bar.cone, Some(nose / 4.0), "steep corner nose {nose}");
        } else {
            assert_eq!(bar.cone, Some(crate::rest::pilots::STANDARD_POINT_COT), "shallow nose {nose}");
        }
    }
}
