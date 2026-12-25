//! #7441: what each tool kind is credited, that every reader of the program ahead gets the credited
//! column, and that the credit is in the rest digest (a path made under the old credit reads Stale).
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::operation::{Height, SrcRef};
use crate::rest::{ahead, drills_ahead, prior_plan, stage_prior};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel};
use crate::tools::catalog;
use crate::world::new_world;
use flecs_ecs::prelude::World;

const TOP: f64 = 20.0;

fn hole_op(radius: f64, floor: f64, stepped: bool, bottom: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: bottom.map(Height::fixed),
        cycle: if stepped { CycleChoice::Auto } else { CycleChoice::Drill },
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: floor, through: false, stepped }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn tool(kind: ToolKind) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0800").map(|(_, t)| t).expect("catalog drill");
    (t.kind, t.diameter, t.tip_angle, t.tip_diameter, t.width, t.pitch) = (kind, 8.0, 0.0, 0.0, 0.0, 0.0);
    t
}

#[test]
fn each_kind_is_credited_what_it_surely_removed() {
    use ToolKind as K;
    let p = hole_op(4.0, 5.0, false, None);
    let nothing = [
        K::Probe, K::Torch, K::Electrode, K::Wire, K::TSlot, K::Keyseat, K::Dovetail, K::Lollipop, K::CenterDrill, K::FormMill,
    ];
    for k in nothing {
        assert_eq!(of(&tool(k), &p), None, "{k:?}");
    }
    let full = Some(Credit { radius: 4.0, lift: 0.0, flat_bottom: false, corner: None });
    let whole = [
        K::EndMill, K::BallNose, K::BullNose, K::Taper, K::Drill, K::SpotDrill, K::Bore, K::Turning, K::Groove, K::Thread,
        K::Form, K::Waterjet, K::Laser, K::Counterbore, K::Reamer,
    ];
    for k in whole {
        assert_eq!(of(&tool(k), &p), full, "{k:?}");
    }
    // A pilot of 3 x 8 mm: the body ends at the cutting face, 8 mm above the tip.
    let piloted = Tool { tip_diameter: 3.0, width: 8.0, ..tool(K::Counterbore) };
    assert_eq!(of(&piloted, &p), Some(Credit { radius: 4.0, lift: 8.0, flat_bottom: true, corner: None }));
    // A 90 degree lead from 6 to 8 mm is 1 mm long.
    let led = of(&Tool { tip_diameter: 6.0, tip_angle: 90.0, ..tool(K::Reamer) }, &p).expect("a reamer is credited");
    assert!(led.radius == 4.0 && (led.lift - 1.0).abs() < 1e-9 && led.flat_bottom, "{led:?}");
    for k in [K::Tap, K::ThreadMill, K::ThreadMillSingle] {
        let c = of(&Tool { pitch: 1.25, tip_angle: 60.0, ..tool(k) }, &p).expect("a thread core");
        assert!(c.lift == 0.0 && (3.2..3.4).contains(&c.radius), "{k:?}: an M8 core is about 6.65 mm across, got {c:?}");
        assert_eq!(of(&Tool { pitch: 20.0, tip_angle: 60.0, ..tool(k) }, &p), None, "{k:?} with no core");
    }
}

/// A 3 mm bore to Z5, a counterbore 8 mm (face Z16, pilot 3 x 8) and one more operation after them.
fn counterbored() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, Location::default()).expect("stock"));
    let mut bore = catalog().into_iter().find(|(n, _)| *n == "DR-0300").map(|(_, t)| t).expect("drill");
    bore.flute_len = 20.0;
    h.execute(&world, AddTool::new(&world, "D3", bore).expect("tool"));
    let cb = catalog().into_iter().find(|(n, _)| *n == "CB-1100").map(|(_, t)| t).expect("counterbore");
    let cb = Tool { diameter: 8.0, shank_d: 8.0, tip_diameter: 3.0, width: 8.0, ..cb };
    h.execute(&world, AddTool::new(&world, "CB", cb).expect("tool"));
    for (name, tool, p) in [
        ("A", "D3", hole_op(1.5, 5.0, false, None)),
        ("B", "CB", hole_op(1.5, 5.0, true, Some(16.0))),
        ("C", "D3", hole_op(1.5, 5.0, false, None)),
    ] {
        h.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, p).expect("create"));
        if name != "C" {
            h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        }
    }
    world
}

/// The standing height at radius `r` on the X axis.
fn at(dex: &Dexel, r: f64) -> f64 {
    crate::verify::prior_surface(&Columns::of_grid(dex), Point2::new(r, 0.0), 0.05).expect("a readable column")
}

#[test]
fn every_reader_of_a_piloted_counterbore_sees_the_body_end_at_its_face() {
    let world = counterbored();
    let drills = drills_ahead(&world, "C", None);
    let low = |i: usize| drills[i].moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert_eq!((drills.len(), drills[1].radius), (2, 4.0));
    assert!((low(0) - 5.0).abs() < 1e-9 && (low(1) - 16.0).abs() < 1e-9, "bore {}, counterbore {}", low(0), low(1));
    assert!(drills[0].cone.is_some());
    assert_eq!(drills[1].cone, None);

    let plan = prior_plan(&world, "C", None, 1.5).expect("readable").expect("cut ahead");
    let rest = stage_prior(&world, "C", None, 1.5).expect("staged").simulate().expect("simulated").grid.expect("a grid");
    for (what, dex) in [("left", plan.simulate().expect("left")), ("sure", plan.simulate_sure().expect("sure")), ("rest", rest)] {
        assert!((at(&dex, 2.7) - 16.0).abs() < 1e-6, "{what}: the ring stands at the face, got {}", at(&dex, 2.7));
        assert!(at(&dex, 0.0) < 8.0, "{what}: the bore keeps its own credit, got {}", at(&dex, 0.0));
        assert!((at(&dex, 6.0) - TOP).abs() < 1e-6, "{what}: outside the body");
    }
}

#[test]
fn a_changed_pilot_length_reads_another_grid_than_the_cached_one() {
    // The stock chain caches each prefix by a key over the raised moves. The tool changes and the old
    // path stays on record.
    let world = counterbored();
    let top = || at(&prior_plan(&world, "C", None, 1.5).expect("readable").expect("cut ahead").simulate().expect("left"), 2.7);
    assert!((top() - 16.0).abs() < 1e-6);
    let e = crate::model::find_by_name(&world, "CB").expect("tool");
    let longer = Tool { width: 9.0, ..crate::model::tool_of(&world, &e).expect("tool") };
    History::default().execute(&world, crate::commands::ChangeTool::new(&world, "CB", longer).expect("change"));
    assert!((top() - 17.0).abs() < 1e-6, "tip Z8 and a 9 mm pilot: the face stands at Z17, got {}", top());
}

#[test]
fn the_credit_is_in_the_rest_digest_so_an_old_path_reads_stale() {
    let world = counterbored();
    let chain = || ahead::all_ahead(&world, "C", false);
    let now = ahead::digest_of(&chain());
    assert_eq!(now, ahead::digest_of(&chain()), "the digest is stable");
    let mut before_flat_credit = chain();
    before_flat_credit[1].flat_bottom = false;
    let raised_as_point = ahead::digest_of(&before_flat_credit);
    assert_ne!(raised_as_point, now, "a raised face without its flat shape");
    // The credit of a saved file of the old law: the body down to the pilot's tip.
    before_flat_credit[1].lift = 0.0;
    assert_ne!(ahead::digest_of(&before_flat_credit), raised_as_point, "the lift of a pilot");
    // A tap was credited its full diameter, an undercut cutter was credited at all.
    let mut core = chain();
    core[1].radius -= 0.6;
    assert_ne!(ahead::digest_of(&core), now, "the radius");
    let mut none = chain();
    none[1].cut = false;
    assert_ne!(ahead::digest_of(&none), now, "no credit");
}
