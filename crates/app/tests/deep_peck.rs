//! #4095: the Drill operation's optional deep-hole pecking group. Off by default (an
//! operation without it is the operation it was); values that make no chain are refused by name
//! when the command is made; changing the cycle away from Deep with the group on is refused and
//! keeps the values; the generated chain follows the laws and its cycle record carries the
//! numbers; a deepened start with no pilot hole is said; the project file steps to its own
//! version only when the group is on, reads back byte for byte, and a stale cached cycle that
//! carries the numbers steps it too.
//!
//! Gate map (#4095): covers camcraft_app::operation (generate, deep_start_note, types::deep_peck,
//! types::sane, params::holes), camcraft_app::project (deep_peck_dto, deep_peck_version, entity,
//! params_impl), camcraft_motion::drilling (deep_peck), camcraft_cl::cl (deep_peck, text).
//!
//! Provenance: our own fixtures (common::solid_part); the behaviour is the deep-hole peck of the
//! published HEIDENHAIN manuals, read for behaviour only. No vendor material.

mod common;

use common::solid_part::{circle, plate, rect};
use flecs_ecs::prelude::World;

use camcraft_app::cl::{CycleKind, DeepPeck, MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock,
};
use camcraft_app::machine::Machine;
use camcraft_app::units::{self, Unit};
use camcraft_app::drilling::{CrossHole, CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

fn holed_plate() -> Vec<Triangle> {
    let mut f = Vec::new();
    plate(&rect(-20.0, -20.0, 20.0, 20.0), Some((&circle((0.0, 0.0), 4.0, 48), 0.0)), 0.0, 10.0, &mut f);
    f
}

/// The plate in a solid stock of the same footprint, 0.5 taller, with a 6 mm drill.
fn fresh() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(holed_plate())));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.5 }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "DR-0600", t).expect("tool"));
    (world, h)
}

fn group() -> DeepPeck {
    DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.2,
        advance_stop: 1.0,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

/// A Drill of the hole in the plate, R plane 12, floor 2 (a stated bottom plane).
fn drill(cycle: CycleChoice, peck: f64, deep_peck: Option<DeepPeck>) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(2.0)),
        cycle,
        peck,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 2.0, through: false, stepped: false }],
        cross: Vec::new(),
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck,
    }
}

fn create(world: &World, name: &str, p: OpParams) -> Result<CreateOperation, CommandError> {
    CreateOperation::new(world, name, "DR-0600", SrcRef::Entity("plate".into()), p)
}

fn refusal(world: &World, p: OpParams) -> String {
    match create(world, "X", p) {
        Err(e) => format!("{e:?}"),
        Ok(_) => panic!("the command must refuse"),
    }
}

fn made(world: &World, h: &mut History, name: &str, p: OpParams) -> Toolpath {
    h.execute(world, create(world, name, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    assert_eq!(camcraft_app::operation::status_of(world, &e), OpStatus::Ok, "{name}");
    model::toolpath_of(world, &e).expect("cached path").path.clone()
}

fn plunge_zs(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect()
}

fn said(t: &Toolpath, text: &str) -> bool {
    t.notes.iter().any(|n| n.contains(text))
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].as_u64().expect("version")
}

#[test]
fn values_that_make_no_chain_are_refused_by_name_when_the_command_is_made() {
    let (world, _h) = fresh();
    let on = |g: DeepPeck| drill(CycleChoice::Deep, 4.0, Some(g));
    let cases: Vec<(OpParams, &str)> = vec![
        (on(DeepPeck { advance_stop: 0.0, ..group() }), "advance stop"),
        (on(DeepPeck { advance_stop: 4.0, ..group() }), "advance stop"),
        (on(DeepPeck { decrement: 1.0, ..group() }), "minimum peck"),
        (on(DeepPeck { min_peck: 5.0, ..group() }), "minimum peck"),
        (on(DeepPeck { chip_break_depth: 2.0, chip_break_retract: 0.0, ..group() }), "chip-break retract"),
        (on(DeepPeck { chip_break_depth: 4.0, ..group() }), "chip-break depth"),
        (on(DeepPeck { start_depth: -1.0, ..group() }), "deepened start"),
        (on(DeepPeck { preposition_feed: Some(0.0), ..group() }), "pre-positioning feed"),
        (on(DeepPeck { decrement: f64::NAN, ..group() }), "finite"),
        (drill(CycleChoice::Deep, 0.0, Some(group())), "Peck depth"),
        (drill(CycleChoice::Peck, 4.0, Some(group())), "needs cycle Deep"),
        (drill(CycleChoice::Auto, 4.0, Some(group())), "needs cycle Deep"),
        (
            match drill(CycleChoice::Deep, 4.0, Some(group())) {
                OpParams::Drill { clearance_z, retract_z, top_z, bottom_z, cycle, peck, feed, plunge_feed, holes, cross, break_through, break_through_from, picks, deep_peck, .. } => {
                    OpParams::Drill { clearance_z, retract_z, top_z, bottom_z, cycle, peck, dwell: 0.5, feed, plunge_feed, holes, cross, break_through, break_through_from, picks, deep_peck }
                }
                other => other,
            },
            "cannot dwell",
        ),
    ];
    for (p, word) in cases {
        let why = refusal(&world, p);
        assert!(why.contains(word), "wanted `{word}` in: {why}");
    }
    // The same numbers, inch or not, pass: one step at the limit is a chain.
    assert!(create(&world, "ok", on(DeepPeck { advance_stop: 3.999, ..group() })).is_ok());
    assert!(create(&world, "ok2", on(DeepPeck { start_depth: 7.999, ..group() })).is_ok());
}

#[test]
fn changing_the_cycle_away_from_deep_with_the_group_on_is_refused_and_the_values_stay() {
    let (world, mut h) = fresh();
    let g = DeepPeck { decrement: 0.5, min_peck: 1.0, advance_stop: 0.5, ..group() };
    made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(g)));
    let e = EditOperationParams::new(&world, "D1", drill(CycleChoice::Drill, 4.0, Some(g)));
    let why = match e {
        Err(e) => format!("{e:?}"),
        Ok(_) => panic!("refused"),
    };
    assert!(why.contains("turn deep-hole pecking off before changing the cycle"), "{why}");
    let op = model::operation_of(&world, &model::find_by_name(&world, "D1").expect("op")).expect("operation");
    assert!(matches!(op.params, OpParams::Drill { cycle: CycleChoice::Deep, deep_peck: Some(d), .. } if d == g), "values kept");
    // Turning the group off first is the way, in one undoable command.
    h.execute(&world, EditOperationParams::new(&world, "D1", drill(CycleChoice::Drill, 4.0, None)).expect("off, then drill"));
    h.undo(&world);
    let op = model::operation_of(&world, &model::find_by_name(&world, "D1").expect("op")).expect("operation");
    assert!(matches!(op.params, OpParams::Drill { deep_peck: Some(_), .. }), "undo brings the group back");
}

#[test]
fn the_chain_follows_the_laws_and_the_cycle_record_carries_the_numbers() {
    let (world, mut h) = fresh();
    let g = DeepPeck { advance_stop: 1.0, ..group() };
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(g)));
    assert_eq!(plunge_zs(&t), vec![8.0, 4.0, 2.0], "pecks of 4 from R 12, the last clipped to the floor 2");
    let c = &t.cycles[0];
    assert_eq!((c.kind, c.deep, c.peck), (CycleKind::Deep, Some(g), 4.0));
    // Off: the plain Deep cycle it was.
    let plain = made(&world, &mut h, "D2", drill(CycleChoice::Deep, 4.0, None));
    assert_eq!(plain.cycles[0].deep, None);
    assert_eq!(plunge_zs(&plain), vec![8.0, 4.0, 2.0]);
}

#[test]
fn a_deepened_start_with_no_pilot_hole_is_said_and_one_in_air_or_after_a_pilot_is_not() {
    let note = "no pilot hole";
    let (world, mut h) = fresh();
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { start_depth: 3.0, ..group() })));
    assert!(said(&t, note) && said(&t, "hole 1"), "feeding into solid stock names the hole: {:?}", t.notes);
    let (world, mut h) = fresh();
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { start_depth: 1.0, ..group() })));
    assert!(!said(&t, note), "a start in the air above the stock needs no pilot: {:?}", t.notes);
    // A drill of the same size ahead is the pilot.
    let (world, mut h) = fresh();
    made(&world, &mut h, "Pilot", drill(CycleChoice::Drill, 0.0, None));
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { start_depth: 3.0, ..group() })));
    assert!(!said(&t, note), "a pilot drilled ahead opens the start: {:?}", t.notes);
}

#[test]
fn the_file_steps_only_when_the_group_is_on_and_reads_back_byte_for_byte() {
    let (world, mut h) = fresh();
    made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, None));
    let off = project::save_text(&world).expect("save off");
    assert_eq!(version(&off), u64::from(project::PROJECT_VERSION), "no group: no step");
    assert!(!off.contains("deep_peck") && !off.contains("\"deep\":"), "no key at all when off");

    let g = DeepPeck { decrement: 0.5, min_peck: 1.0, advance_stop: 0.5, preposition_feed: Some(45.5), ..group() };
    h.execute(&world, EditOperationParams::new(&world, "D1", drill(CycleChoice::Deep, 4.0, Some(g))).expect("on"));
    let on = project::save_text(&world).expect("save on");
    assert_eq!(version(&on), u64::from(project::DEEP_PECK_PROJECT_VERSION), "the group steps the file");
    let back = camcraft_app::world::new_world();
    project::open(&back, &on).expect("open");
    assert_eq!(project::save_text(&back).expect("save again"), on, "byte-identical round trip");
    let op = model::operation_of(&back, &model::find_by_name(&back, "D1").expect("op")).expect("operation");
    assert!(matches!(op.params, OpParams::Drill { deep_peck: Some(d), .. } if d == g));

    // A reader without the key sees a version above its newest and refuses the file.
    const { assert!(project::DEEP_PECK_PROJECT_VERSION > project::CONTOUR_TAB_PROJECT_VERSION) };
    let mut doc: serde_json::Value = serde_json::from_str(&on).expect("json");
    doc["version"] = (project::NEWEST_PROJECT_VERSION + 1).into();
    assert!(matches!(project::open(&camcraft_app::world::new_world(), &doc.to_string()), Err(project::ProjectError::UnsupportedVersion(_))));
}

#[test]
fn a_stale_cached_cycle_that_carries_the_numbers_steps_the_file_too() {
    let (world, mut h) = fresh();
    made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(group())));
    // Turn the group off and leave the cache: stale, with the numbers still on its cycle.
    h.execute(&world, EditOperationParams::new(&world, "D1", drill(CycleChoice::Deep, 4.0, None)).expect("off"));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(project::DEEP_PECK_PROJECT_VERSION), "the cache holds the group");
}

#[test]
fn the_chain_of_a_small_drill_has_no_rapid_in_stock_and_the_cycle_check_stays_quiet() {
    for d in [1.0, 2.0] {
        let (world, mut h) = fresh();
        let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        let name = format!("DR-{d}");
        h.execute(&world, AddTool::new(&world, &name, camcraft_app::tools::Tool { diameter: d, shank_d: d, ..base }).expect("tool"));
        let g = DeepPeck { decrement: 0.5, min_peck: 1.0, advance_stop: 0.5, ..group() };
        h.execute(&world, CreateOperation::new(&world, "D1", &name, SrcRef::Entity("plate".into()), drill(CycleChoice::Deep, 3.0, Some(g))).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
        let e = model::find_by_name(&world, "D1").expect("op");
        assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok, "dia {d}");
        let tp = model::toolpath_of(&world, &e).expect("cached path");
        let rapid = tp.warnings.iter().any(|w| matches!(w, camcraft_app::verify::Warning::RapidInStock { .. }));
        assert!(!rapid, "dia {d}: {:?}", tp.warnings);
        assert!(tp.path.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < 12.0 - 1e-9), "the chain re-enters the hole at rapid");
    }
}

/// The by-name refusal of a generated operation, as the sentence the user reads.
fn generate_refusal(world: &World, name: &str) -> String {
    let op = model::operation_of(world, &model::find_by_name(world, name).expect("op")).expect("operation");
    camcraft_app::operation::generate(world, &op, "").err().map(|e| e.to_string()).expect("the generator must refuse")
}

/// #740: every refusal of the group speaks the document's unit at the display rounding: no bare
/// millimetres in an inch document, no float noise (0.1 + 0.2) in either.
#[test]
fn every_refusal_value_speaks_the_document_unit_without_float_noise() {
    let (world, mut h) = fresh();
    // The command door: a minimum peck above the peck depth (0.30000000000000004 against 0.3).
    let noisy = |g: DeepPeck| drill(CycleChoice::Deep, 0.3, Some(g));
    let door = DeepPeck { min_peck: 0.1 + 0.2, advance_stop: 0.05, ..group() };
    let why = refusal(&world, noisy(door));
    assert!(why.contains("the minimum peck 0.300 mm is more than the peck depth 0.300 mm"), "{why}");
    assert!(!why.contains("0.30000000000000004"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: 6.0, ..group() })));
    assert!(why.contains("the advance stop 6.000 mm must be above zero") && why.contains("smallest peck 4.000 mm"), "{why}");
    // The generator's own door: a deepened start at the hole bottom (R 12, floor 2).
    let start = DeepPeck { start_depth: 12.0, ..group() };
    h.execute(&world, create(&world, "S", drill(CycleChoice::Deep, 4.0, Some(start))).expect("the door passes a stated bottom"));
    let why = generate_refusal(&world, "S");
    assert!(
        why.contains("hole 1 at (0.000, 0.000): the deepened start 12.000 mm is not above the hole bottom 2.000 mm (R plane 12.000 mm)"),
        "{why}"
    );
    // The same worlds in inches.
    units::set(&world, Unit::Inches);
    let why = generate_refusal(&world, "S");
    assert!(
        why.contains("hole 1 at (0.00000, 0.00000): the deepened start 0.47244 in is not above the hole bottom 0.07874 in (R plane 0.47244 in)"),
        "{why}"
    );
    assert!(!why.contains(" mm"), "{why}");
    let why = refusal(&world, noisy(door));
    assert!(why.contains("the minimum peck 0.01181 in is more than the peck depth 0.01181 in"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: 6.0, ..group() })));
    assert!(why.contains("the advance stop 0.23622 in") && why.contains("smallest peck 0.15748 in") && !why.contains(" mm"), "{why}");
}

fn lathe() -> Machine {
    Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() }
}

/// #4095 review: a lathe's axial drill is no pecking chain (no lathe post is audited for it): the
/// group is refused by name at the command door when the setup's machine is a lathe, and at
/// generation when the machine was changed after the operation was made.
#[test]
fn a_lathe_axial_drill_with_the_group_is_refused_by_name() {
    let (world, mut h) = fresh();
    h.execute(&world, create(&world, "M", drill(CycleChoice::Deep, 4.0, Some(group()))).expect("a mill takes the group"));
    h.execute(&world, LoadMachine::new(&world, "bench.mch".into(), Some(lathe())).expect("machine"));
    let why = generate_refusal(&world, "M");
    assert!(why.contains("deep-hole pecking is for the mill's Z holes") && why.contains("lathe"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(group())));
    assert!(why.contains("deep-hole pecking is for the mill's Z holes") && why.contains("lathe"), "{why}");
    // The group off is still a Drill on a lathe: the door lets it by.
    assert!(create(&world, "plain", drill(CycleChoice::Deep, 4.0, None)).is_ok());
}

/// Review of #8022: the deepened start is a feed at the pre-positioning feed. Where the stock ahead
/// is not open to the start, a feed above the plunge feed would cut solid stock at a free feed: refused
/// by name. A feed at the plunge feed or less stays a note; a pilot hole ahead keeps the free feed.
#[test]
fn a_pre_positioning_feed_above_the_plunge_feed_is_refused_where_the_start_has_no_pilot_hole() {
    let fast = DeepPeck { start_depth: 3.0, preposition_feed: Some(500.0), ..group() };
    let (world, mut h) = fresh();
    h.execute(&world, create(&world, "D1", drill(CycleChoice::Deep, 4.0, Some(fast))).expect("the door passes it"));
    let why = generate_refusal(&world, "D1");
    assert!(why.contains("pre-positioning feed") && why.contains("solid stock") && why.contains("hole 1"), "{why}");
    assert!(why.contains("drill a pilot first") && why.contains("plunge feed"), "the fix is named: {why}");
    // At the plunge feed (100) or less the start only notes the missing pilot.
    for f in [Some(100.0), Some(40.0), None] {
        let (world, mut h) = fresh();
        let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { preposition_feed: f, ..fast })));
        assert!(said(&t, "no pilot hole"), "{f:?}: {:?}", t.notes);
    }
    // A start in the air above the stock needs no pilot: the free feed stays.
    let (world, mut h) = fresh();
    made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(DeepPeck { start_depth: 1.0, ..fast })));
    // A drill of the same size ahead is the pilot: the free feed stays.
    let (world, mut h) = fresh();
    made(&world, &mut h, "Pilot", drill(CycleChoice::Drill, 0.0, None));
    let t = made(&world, &mut h, "D1", drill(CycleChoice::Deep, 4.0, Some(fast)));
    assert!(!said(&t, "no pilot hole"), "{:?}", t.notes);
}

#[test]
fn the_group_is_refused_by_name_for_radial_holes_and_below_the_posted_resolution() {
    let (world, _h) = fresh();
    let mut p = drill(CycleChoice::Deep, 4.0, Some(group()));
    if let OpParams::Drill { cross, .. } = &mut p {
        cross.push(CrossHole { origin: Point3::new(20.0, 0.0, 5.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 3.0, entry_d: 0.0, floor_d: -6.0, through: false });
    }
    let why = refusal(&world, p);
    assert!(why.contains("deep-hole pecking is for the mill's Z holes, not for radial (cross) holes"), "{why}");
    let why = refusal(&world, drill(CycleChoice::Deep, 4.0, Some(DeepPeck { advance_stop: 0.0005, ..group() })));
    assert!(why.contains("the advance stop 0.000500 mm is under the posted resolution 0.001 mm"), "{why}");
}

/// Review of #8022: v105 is #7907's, v106 is #8037's and v107 is the UI branch's of this issue. The
/// number of this step is 108; whoever merges later renumbers.
#[test]
fn the_project_step_takes_the_number_108() {
    assert_eq!(project::DEEP_PECK_PROJECT_VERSION, 108);
}
