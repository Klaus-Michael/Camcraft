//! A wire thread insert (STI) declared on a Thread operation, end to end:
//! the model draws the hole at the insert's NOMINAL size, the operation
//! declares the STI minor and cuts the STI thread out to its major
//! circle. With the declaration the generator's verdict, the post gate
//! and the program simulation pass; without it - or with a nominal that
//! is not the model's wall - the same cut convicts.
//!
//! Provenance: our own synthetic fixture - an M3 x 0.5 insert (nominal
//! Ø3.0), its STI minor Ø3.1296 and depth 0.5413 x pitch (ISO 724, as the
//! generator cites it), a Ø3.15 tap drill inside the STI band. No part of
//! any real job.
//!
//! Gate map: covers app::operation (thread_op door, thread_rims,
//! tap_pair), sim::verify::thread_bore, sim::stock_sim::insert_bore,
//! app::stock_sim, app::posting.
//! Lane shape: runs in seconds.

mod thread_support;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::CreateOperation;
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, SrcRef, ThreadInsert};
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::Tool;

use thread_support::*;

/// The insert's nominal radius, as CAD draws the hole.
const NOMINAL: f64 = 1.5;
/// The STI minor radius the operation declares: (3.0 + 0.2165 x 0.5) / 2.
const STI_MINOR: f64 = 1.5648;
const MILL: &str = "TM-0240-P050";
const M3: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

fn mill() -> Tool {
    Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 15.0) }
}

/// The STI thread at the origin (or at `x`), declaring `insert`.
fn sti(x: f64, insert: Option<ThreadInsert>) -> OpParams {
    let mut p = thread(STI_MINOR, None, ThreadHand::Right, true);
    if let OpParams::Thread { holes, insert: i, infeed, .. } = &mut p {
        holes[0].xy = Point2::new(x, 0.0);
        *i = insert;
        *infeed = 0.1;
    }
    p
}

/// A disc whose hole is drawn at `model_radius`, tap-drilled Ø3.15 ahead
/// (inside the STI band), then threaded by `params`.
fn run(model_radius: f64, params: OpParams) -> (flecs_ecs::prelude::World, Vec<String>) {
    let (world, mut history) = bare_world(model_radius, &[(MILL, mill())]);
    drill_ahead(&world, &mut history, 3.15, DRILL_FLOOR);
    make(&world, &mut history, MILL, params);
    let blocks = blocking(&world);
    (world, blocks)
}

#[test]
fn a_declared_insert_bore_cuts_clean_to_the_sti_major() {
    let (world, blocks) = run(NOMINAL, sti(0.0, Some(M3)));
    assert_eq!(blocks, Vec::<String>::new());
    assert_clean(&world);
}

#[test]
fn the_same_cut_without_the_declaration_convicts() {
    let (world, blocks) = run(NOMINAL, sti(0.0, None));
    assert!(blocks.iter().any(|w| w.contains("gouge") || w.contains("past the finish")), "{blocks:?}");
    let sim = simulate_document(&world).expect("the program simulates");
    assert!(sim.dev.gouge_cells > 0, "the program sim sees the cut past the drawn wall");
}

#[test]
fn a_nominal_that_is_not_the_models_wall_convicts() {
    // The model's hole is drawn at r 1.3: neither the insert's nominal
    // circle nor the STI minor's band holds it.
    let (_, blocks) = run(1.3, sti(0.0, Some(M3)));
    assert!(!blocks.is_empty(), "the thread cuts past a wall the insert does not name");
    // Declared off the drawn wall's centre by more than the band: the
    // nominal circle about the declared axis is not the model's wall.
    let (_, blocks) = run(NOMINAL, sti(0.15, Some(M3)));
    assert!(!blocks.is_empty(), "an off-centre declaration grants nothing");
}

#[test]
fn an_insert_at_another_pitch_is_refused_by_name() {
    let (world, _) = bare_world(NOMINAL, &[(MILL, mill())]);
    let bad = sti(0.0, Some(ThreadInsert { nominal_diameter: 3.0, pitch: 0.45 }));
    let err = match CreateOperation::new(&world, "Thread1", MILL, SrcRef::Entity("disc".into()), bad) {
        Ok(_) => panic!("the door was meant to refuse"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("insert's pitch"), "{err}");
}
