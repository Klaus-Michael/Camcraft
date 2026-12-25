//! #7534: the editable rows of the Operation graph. Each row label is a
//! short Properties name with a hover text; the rows that the panel edits
//! name their parameter, exactly where the panel shows the field; an edit
//! made from a row's value goes through `EditOperationParams` (the panel's
//! Apply command): a good value is stored as one undo step and undoes, and
//! a bad value (not finite, negative, zero, out of range) is refused with
//! the panel's words and changes nothing.
//! Provenance: our own tests, specced from the maintainer's order on #7534.
//!
//! Gate map: covers app::operation::stage_edit, app::operation::stage_ports.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, SetStock};
use camcraft_app::machining2d::{PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::stage_edit::{Param, Value, read, write};
use camcraft_app::operation::stage_ports::{OPERATION, pocket_ports};
use camcraft_app::operation::stage_trace::POCKET_NODES;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// A pocket: by stepover ("P1": Zigzag, plunge, no retract, no arc) or by
/// load ("P2": Offset rings, helix, a retract height, the arc entry on).
fn pocket(by_load: bool) -> OpParams {
    let mut links = camcraft_app::links::Links::PLANAR;
    links.approach.arc_xy = by_load;
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links,
        tilt: None,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: by_load.then(|| Height::fixed(22.0)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: if by_load { PocketStrategy::OffsetRings } else { PocketStrategy::Zigzag },
        entry: if by_load { Entry3D::Helix } else { Entry3D::Plunge },
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn fixture() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    history.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"));
    for (name, by_load) in [("P1", false), ("P2", true)] {
        let cmd = CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, pocket(by_load));
        history.execute(&world, cmd.expect("create operation"));
    }
    (world, history)
}

fn op(world: &World, name: &str) -> camcraft_app::schema::Operation {
    let e = camcraft_app::model::find_by_name(world, name).expect("op");
    camcraft_app::model::operation_of(world, &e).expect("operation")
}

fn editable(world: &World, name: &str) -> Vec<Param> {
    let o = op(world, name);
    let none = |_: &str| None;
    POCKET_NODES.iter().flat_map(|(n, _)| pocket_ports(world, &o, n, &none)).filter_map(|p| p.param).collect()
}

#[test]
fn each_label_is_a_short_plain_name_with_a_hover_text() {
    let (world, _) = fixture();
    let none = |_: &str| None;
    for name in ["P1", "P2"] {
        let o = op(&world, name);
        for (node, _) in POCKET_NODES {
            assert!(node.split_whitespace().count() <= 3, "node title {node:?}");
            for p in pocket_ports(&world, &o, node, &none) {
                let l = p.label();
                assert!(l.split_whitespace().count() <= 3, "{node}: label {l:?} is at most three words");
                assert!(!l.contains(['·', '_', '/', '(']), "{node}: label {l:?} has no code-like sign");
                // The old data names and the code ratio stay out of the label.
                assert!(!["In from", "Out to", "ae/D"].iter().any(|w| l.contains(w)), "{node}: label {l:?}");
                assert!(!["levels", "guides", "planes", "loops"].contains(&l.to_lowercase().as_str()), "{node}: label {l:?}");
                assert!(!p.tip().is_empty(), "{node}: {l} has a hover text");
                assert!(p.param.is_none() || p.peer == OPERATION, "{node}: only an operation value is editable, never a wire");
            }
        }
    }
    let o = op(&world, "P2");
    let load = pocket_ports(&world, &o, "Tool load", &none).into_iter().find(|p| p.name == "Optimal load").expect("load row");
    assert!(load.tip().contains("ae/D 0.146"), "the technical detail is in the hover: {}", load.tip());
}

#[test]
fn a_row_is_editable_exactly_where_the_panel_shows_its_field() {
    let (world, _) = fixture();
    let p1 = editable(&world, "P1");
    let p2 = editable(&world, "P2");
    // P1 (Zigzag, plunge, no retract, no arc): Stepover, not Optimal load.
    let want1: Vec<Param> = Param::ALL
        .into_iter()
        .filter(|p| !matches!(p, Param::OptimalLoad | Param::RetractZ | Param::HelixRadius | Param::ArcRadius | Param::ArcSweep))
        .collect();
    // P2 (Offset rings, helix, retract, arc on): Optimal load, not Stepover.
    let want2: Vec<Param> = Param::ALL.into_iter().filter(|p| *p != Param::Stepover).collect();
    let sorted = |mut v: Vec<Param>| {
        v.sort_by_key(|p| format!("{p:?}"));
        v
    };
    assert_eq!(sorted(p1), sorted(want1));
    assert_eq!(sorted(p2), sorted(want2));
}

/// A good new value of `p` for the fixture.
fn good(p: Param) -> Value {
    match p {
        Param::Stepover => Value::Length(2.0),
        Param::StockToLeave => Value::Length(0.2),
        Param::FloorStock => Value::Length(0.1),
        Param::PassStart => Value::Start(PassStart::Inside),
        Param::Climb => Value::Flag(false),
        Param::OptimalLoad => Value::Ratio(0.2),
        Param::Stepdown => Value::Length(1.5),
        Param::Feed => Value::Feed(900.0),
        Param::PlungeFeed => Value::Feed(150.0),
        Param::ClearanceZ => Value::Height(Height::fixed(30.0)),
        Param::RetractZ => Value::Height(Height::fixed(23.0)),
        Param::TopZ => Value::Height(Height::fixed(19.0)),
        Param::BottomZ => Value::Height(Height::fixed(12.0)),
        Param::Entry => Value::Entry(Entry3D::Ramp),
        Param::HelixRadius => Value::Length(1.5),
        Param::ArcRadius => Value::Length(2.0),
        Param::ArcSweep => Value::Angle(60.0),
    }
}

#[test]
fn a_good_edit_goes_through_the_panel_command_as_one_undo_step() {
    let (world, mut history) = fixture();
    for p in Param::ALL {
        let name = if p == Param::Stepover { "P1" } else { "P2" };
        let before = op(&world, name);
        let next = write(&before.params, p, good(p)).expect("a pocket takes the value");
        let cmd = EditOperationParams::new(&world, name, next).unwrap_or_else(|e| panic!("{p:?}: {e}"));
        history.execute(&world, cmd);
        let after = op(&world, name);
        assert_eq!(read(&after.params, p), Some(good(p)), "{p:?} is stored");
        assert!(after.stamp.is_none(), "{p:?}: the operation reads changed (no stamp), as after a panel edit");
        assert!(history.undo(&world), "{p:?}: one undo step");
        assert_eq!(op(&world, name).params, before.params, "{p:?}: undo puts the old value back");
        assert!(history.redo(&world));
        assert_eq!(read(&op(&world, name).params, p), Some(good(p)), "{p:?}: redo");
    }
}

#[test]
fn a_bad_edit_is_refused_in_the_panels_words_and_changes_nothing() {
    let (world, _) = fixture();
    let before = camcraft_app::project::save_text(&world).expect("save");
    let bad = [
        ("P1", Param::Stepover, Value::Length(f64::NAN)),
        ("P1", Param::Stepover, Value::Length(-1.0)),
        ("P1", Param::Stepover, Value::Length(0.0)),
        ("P1", Param::Stepdown, Value::Length(f64::INFINITY)),
        ("P1", Param::Feed, Value::Feed(0.0)),
        ("P1", Param::PlungeFeed, Value::Feed(-5.0)),
        ("P1", Param::StockToLeave, Value::Length(-0.5)),
        ("P2", Param::OptimalLoad, Value::Ratio(0.9)),
        ("P2", Param::HelixRadius, Value::Length(0.0)),
        ("P1", Param::TopZ, Value::Height(Height::fixed(f64::NAN))),
    ];
    for (name, p, v) in bad {
        let next = write(&op(&world, name).params, p, v).expect("a pocket takes the value");
        let Err(e) = EditOperationParams::new(&world, name, next) else { panic!("{p:?} = {v:?} must be refused") };
        assert!(!e.to_string().trim().is_empty(), "{p:?}: the refusal names why");
    }
    let Err(e) = EditOperationParams::new(&world, "P1", write(&op(&world, "P1").params, Param::Stepover, Value::Length(-1.0)).expect("value"))
    else {
        panic!("refused")
    };
    assert!(e.to_string().contains("stepover must be greater than 0"), "{e}");
    assert_eq!(camcraft_app::project::save_text(&world).expect("save"), before, "a refused value changes nothing");
}

#[test]
fn a_wrong_value_kind_or_an_off_retract_writes_nothing() {
    let (world, _) = fixture();
    let p1 = op(&world, "P1").params;
    assert!(write(&p1, Param::Stepover, Value::Feed(1.0)).is_none(), "a feed is no stepover");
    assert!(read(&p1, Param::RetractZ).is_none(), "no retract height: the row is off");
    assert!(write(&p1, Param::RetractZ, Value::Height(Height::fixed(22.0))).is_none(), "an edit never turns the retract on");
}
