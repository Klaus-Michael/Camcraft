//! #8412: each kind of stored place against each action that changes where
//! the part lies: a turn, a move of the part, a move to another setup, a
//! paste after a turn, and the load of an older project. The two matches in
//! `expected` have no wildcard, so a new law or action needs its own cell.
//! Provenance: our own fixture and the frame rule of `turn_places`.

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::{CHECK, Places, REPICK, check_loaded};
use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportDxf, ImportModel, MoveModel, SetOperationSetup, SetStock};
use crate::drilling::{CrossHole, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::links::TypedHole;
use crate::model;
use crate::operation::{CornerReliefChoice, CornerReliefOverride, EdgeFollow, JetTabsOp, OpParams, OpType, SrcRef, Tilt, WireFourAxis, WireSyncPair, WireTabs, seed_params};
use crate::path_picks::PathPick;
use crate::schema::{Location, Operation, OperationMeta};
use crate::stock::StockShape;

const TOOL: &str = "EM-0400-2FL";
const AT: Point2 = Point2 { x: 6.0, y: 4.0 };
const MOVE_X: f64 = 5.0;

/// How a kind of place takes a change.
#[derive(Clone, Copy, Debug)]
enum Law {
    /// It goes with the part as the setup holds it.
    Setup,
    /// It is a place of the document: only a move of the part shifts it.
    Document,
    /// It lies on the stock (a DXF profile). The stock stands still at a turn here.
    Stock,
    /// It is the rotary line of the machine: it stays, and the generation
    /// refuses a part that does not lie on it.
    Machine,
    /// It cannot follow: the action is refused by name.
    Refused,
    /// It is on no hole that recognition finds: the operation is held.
    Held,
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Turn,
    MovePart,
    MoveSetup,
    Paste,
    LoadOlder,
}

#[derive(Debug, PartialEq)]
enum Outcome {
    At(Point2),
    Refused,
    Held,
    /// The load of an older project asks for one review, or for none.
    Asks(bool),
}

fn expected(law: Law, action: Action) -> Outcome {
    let turned = Point2::new(-AT.y, AT.x);
    let moved = Point2::new(AT.x + MOVE_X, AT.y);
    match action {
        Action::Turn | Action::Paste => match law {
            Law::Setup => Outcome::At(turned),
            Law::Document | Law::Stock | Law::Machine => Outcome::At(AT),
            Law::Refused => Outcome::Refused,
            Law::Held => Outcome::Held,
        },
        Action::MovePart => match law {
            Law::Setup | Law::Document | Law::Stock => Outcome::At(moved),
            Law::Machine => Outcome::At(AT),
            Law::Refused => Outcome::Refused,
            Law::Held => Outcome::Held,
        },
        Action::MoveSetup => match law {
            Law::Setup => Outcome::At(turned),
            Law::Document | Law::Machine => Outcome::At(AT),
            // A profile belongs to one setup.
            Law::Stock | Law::Refused => Outcome::Refused,
            Law::Held => Outcome::Held,
        },
        Action::LoadOlder => match law {
            Law::Setup | Law::Stock | Law::Refused | Law::Held => Outcome::Asks(true),
            Law::Document | Law::Machine => Outcome::Asks(false),
        },
    }
}

type Put = fn(&mut OpParams);
type Read = fn(&OpParams) -> Point2;

struct Row {
    what: &'static str,
    kind: OpType,
    law: Law,
    put: Put,
    read: Read,
}

fn start(p: &OpParams) -> Point2 {
    p.path_picks().start[0].xy
}

fn put_start(p: &mut OpParams) {
    p.path_picks_mut().expect("picks").start = vec![PathPick::xy(AT)];
}

fn sheet(p: &mut OpParams, tabs: Option<JetTabsOp>, action: bool) {
    let point = crate::sheet::rules::ActionPoint { at: AT, length: 5.0, feed: 0.5, thc_lock: false, signal: None };
    let actions = if action { vec![point] } else { Vec::new() };
    match p {
        OpParams::WaterjetProfile(o) => (o.tabs, o.rules.actions) = (tabs, actions),
        OpParams::LaserProfile(o) => (o.tabs, o.rules.actions) = (tabs, actions),
        OpParams::PlasmaProfile(o) => (o.tabs, o.rules.actions) = (tabs, actions),
        _ => panic!("a sheet kind"),
    }
}

fn read_action(p: &OpParams) -> Point2 {
    match p {
        OpParams::WaterjetProfile(o) => o.rules.actions[0].at,
        OpParams::LaserProfile(o) => o.rules.actions[0].at,
        OpParams::PlasmaProfile(o) => o.rules.actions[0].at,
        _ => panic!("a sheet kind"),
    }
}

fn axis(p: &mut OpParams) -> &mut Option<[f64; 3]> {
    match p {
        OpParams::RotaryContour { stated_axis, .. } | OpParams::RotaryParallel { stated_axis, .. } | OpParams::RotaryOffset { stated_axis, .. }
        | OpParams::RotaryFlow { stated_axis, .. } | OpParams::RotaryGuided { stated_axis, .. } => stated_axis,
        _ => panic!("a rotary kind"),
    }
}

fn put_axis(p: &mut OpParams) {
    *axis(p) = Some([AT.x, AT.y, 0.0]);
}

fn read_axis(p: &OpParams) -> Point2 {
    let [x, y, _] = axis(&mut p.clone()).expect("stated");
    Point2::new(x, y)
}

fn hole() -> Hole {
    Hole { xy: AT, radius: 2.0, entry_z: 20.0, floor_z: 0.0, through: true, stepped: false }
}

fn unread(_: &OpParams) -> Point2 {
    panic!("this place never moves")
}

fn rows() -> Vec<Row> {
    use Law::{Document, Held, Machine, Refused, Setup, Stock};
    let row = |what, kind, law, put: Put, read: Read| Row { what, kind, law, put, read };
    let put_action: Put = |p| sheet(p, None, true);
    let put_tabs: Put = |p| sheet(p, Some(JetTabsOp { count: 1, width: 1.0, at: vec![[AT.x, AT.y]], ..Default::default() }), false);
    let mut rows = vec![
        row("start point", OpType::Contour, Setup, put_start, start),
        row("exit point", OpType::Contour, Setup, |p| p.path_picks_mut().expect("picks").exit = vec![PathPick::xy(AT)], |p| p.path_picks().exit[0].xy),
        row("contour tab", OpType::Contour, Setup, |p| p.path_picks_mut().expect("picks").tabs = vec![PathPick::xy(AT)], |p| p.path_picks().tabs[0].xy),
        row("wire start hole", OpType::WireContour, Setup, put_start, start),
        row("wire exit", OpType::WireContour, Setup, |p| p.path_picks_mut().expect("picks").exit = vec![PathPick::xy(AT)], |p| p.path_picks().exit[0].xy),
        row("slot end", OpType::Slot, Setup, |p| if let OpParams::Slot { b, .. } = p { *b = AT }, |p| if let OpParams::Slot { b, .. } = p { *b } else { panic!("slot") }),
        row("trochoidal slot end", OpType::TrochoidalSlot, Setup, |p| if let OpParams::TrochoidalSlot { a, .. } = p { *a = AT }, |p| if let OpParams::TrochoidalSlot { a, .. } = p { *a } else { panic!("slot") }),
        row("undercut end", OpType::SlotUndercut, Setup, |p| if let OpParams::SlotUndercut(s) = p { s.a = AT }, |p| if let OpParams::SlotUndercut(s) = p { s.a } else { panic!("undercut") }),
        row("circular centre", OpType::Circular, Setup, |p| if let OpParams::Circular { center, .. } = p { *center = AT }, |p| if let OpParams::Circular { center, .. } = p { *center } else { panic!("circular") }),
        row("tilted plane", OpType::Slot, Document, |p| *p.tilt_slot().expect("tilt") = Some(Tilt { a_deg: 0.0, b_deg: 0.0, origin: [AT.x, AT.y, 20.0], basis_version: 1 }), |p| {
            let o = p.tilt().expect("tilt").origin;
            Point2::new(o[0], o[1])
        }),
        row("start point on a profile", OpType::Contour, Stock, put_start, start),
        row("action point on a profile", OpType::PlasmaProfile, Stock, put_action, read_action),
        row("probe target", OpType::Probe, Refused, |_| {}, unread),
        row("electrode", OpType::SinkerBurn, Refused, |_| {}, unread),
        row("side electrode", OpType::SinkerSideBurn, Refused, |_| {}, unread),
        row("axial window", OpType::RotaryGuided, Refused, |p| if let OpParams::RotaryGuided { axial_window, .. } = p { *axial_window = Some([2.0, 12.0]) }, unread),
        row("typed entry hole", OpType::Pocket, Refused, |p| p.links_mut().expect("links").approach.typed_hole = Some(TypedHole { x: AT.x, y: AT.y, diameter: 10.0, bottom_z: -10.0, exists: true }), unread),
        row("corner relief", OpType::Pocket, Refused, |p| if let OpParams::Pocket { corner_relief, .. } = p { corner_relief.overrides.push(CornerReliefOverride { at: AT, choice: CornerReliefChoice::Dogbone }) }, unread),
        row("kept edge", OpType::Trace, Refused, |p| if let OpParams::Trace { edge, .. } = p { *edge = Some(EdgeFollow { keep: Some([[1.0, 2.0], [3.0, 4.0]]), ..Default::default() }) }, unread),
        row("wire tab", OpType::WireContour, Refused, |p| if let OpParams::WireContour(w) = p { w.tabs = Some(WireTabs { at: vec![[1.0, 3.0]], ..Default::default() }) }, unread),
        row("wire matching point", OpType::WireContour, Refused, |p| if let OpParams::WireContour(w) = p {
            w.four_axis = Some(WireFourAxis { sync: vec![WireSyncPair { upper: Some([1.0, 3.0]), lower: Some([1.0, 4.0]) }], ..Default::default() });
        }, unread),
        row("radial drill hole", OpType::Drill, Held, |p| if let OpParams::Drill { cross, .. } = p {
            *cross = vec![CrossHole { origin: Point3::new(20.0, 0.0, 10.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 2.0, entry_d: 0.0, floor_d: -5.0, through: false }];
        }, unread),
        row("drill hole", OpType::Drill, Held, |p| if let OpParams::Drill { holes, .. } = p { *holes = vec![hole()] }, unread),
        row("bore hole", OpType::Bore, Held, |p| if let OpParams::Bore { holes, .. } = p { *holes = vec![hole()] }, unread),
        row("thread hole", OpType::Thread, Held, |p| if let OpParams::Thread { holes, .. } = p { *holes = vec![hole()] }, unread),
    ];
    for kind in [OpType::PlasmaProfile, OpType::LaserProfile, OpType::WaterjetProfile] {
        rows.push(row("action point", kind, Setup, put_action, read_action));
        rows.push(row("sheet tab", kind, Refused, put_tabs, unread));
    }
    for kind in [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided] {
        rows.push(row("stated axis", kind, Machine, put_axis, read_axis));
    }
    rows
}

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-15\n20\n-15\n10\n15\n20\n-15\n10\n15\n20\n15\n10\n-15\n20\n15\n0\nENDSEC\n0\nEOF\n";

/// A block of 40 x 40 x 20 round the origin, its box stock, a DXF profile
/// and two setups. The operation `S` takes the params of the row: the
/// table reads the laws of the places, not the doors of each kind.
fn job(row: &Row) -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, ImportDxf::from_bytes(&world, None, "plate.dxf", DXF.as_bytes(), &Default::default()).expect("profile"));
    let part = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "S", TOOL, part.clone(), seed_params(OpType::Face.ordinal())).expect("create"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let mut op = stored(&world);
    op.params = seed_params(row.kind.ordinal());
    (row.put)(&mut op.params);
    op.src = if matches!(row.law, Law::Stock) { SrcRef::Entity("plate".into()) } else { part };
    let e = model::find_by_name(&world, "S").expect("S");
    e.entity_view(&world).set(op);
    e.entity_view(&world).set(OperationMeta::default());
    (world, h)
}

fn stored(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "S").expect("S")).expect("operation")
}

fn notes(world: &World) -> Vec<String> {
    model::operation_meta_of(world, &model::find_by_name(world, "S").expect("S")).needs_review
}

fn turn(world: &World, setup: &str) -> Result<AlignPartToSetup, crate::commands::CommandError> {
    AlignPartToSetup::angles(world, setup, [0.0, 0.0, 90.0])
}

/// A refusal counts only when it names the place that cannot follow, not
/// for any other reason (a kind that a setup does not take, for example).
fn refused(row: &Row, e: &impl std::fmt::Display) -> Outcome {
    let said = e.to_string();
    let by_law = !matches!(row.law, Law::Refused) || ["clear the", "need setting again", "position cannot follow"].iter().any(|w| said.contains(w));
    assert!(by_law, "{} ({:?}) is refused for another reason: {said}", row.what, row.kind);
    Outcome::Refused
}

fn outcome(row: &Row, action: Action) -> Outcome {
    let (world, mut h) = job(row);
    let read = |op: &Operation, notes: &[String]| {
        if notes.iter().any(|n| n == REPICK) { Outcome::Held } else { Outcome::At((row.read)(&op.params)) }
    };
    match action {
        Action::Turn => match turn(&world, "Setup1") {
            Ok(c) => h.execute(&world, c),
            Err(e) => return refused(row, &e),
        },
        Action::MovePart => {
            let to = Location { pos: Point3::new(MOVE_X, 0.0, 0.0), ..Default::default() };
            match MoveModel::new(&world, "part", to) {
                Ok(c) => h.execute(&world, c),
                Err(e) => return refused(row, &e),
            }
        }
        Action::MoveSetup => {
            h.execute(&world, turn(&world, "Setup2").expect("no operation is in Setup2"));
            match SetOperationSetup::new(&world, "S", Some("Setup2")) {
                Ok(c) => h.execute(&world, c),
                Err(e) => return refused(row, &e),
            }
        }
        Action::Paste => {
            let mut op = stored(&world);
            let copied = Places::copy(&world, &op);
            let e = model::find_by_name(&world, "S").expect("S");
            let plain = Operation { params: seed_params(OpType::Face.ordinal()), ..op.clone() };
            e.entity_view(&world).set(plain);
            h.execute(&world, turn(&world, "Setup1").expect("a plain operation"));
            let mut said = Vec::new();
            return match copied.place(&world, "S2", &mut op, &mut said) {
                Ok(()) => read(&op, &said),
                Err(e) => refused(row, &e),
            };
        }
        Action::LoadOlder => {
            let op = stored(&world);
            let e = model::find_by_name(&world, "S").expect("S");
            e.entity_view(&world).set(Operation { params: seed_params(OpType::Face.ordinal()), ..op.clone() });
            h.execute(&world, turn(&world, "Setup1").expect("a plain operation"));
            e.entity_view(&world).set(op);
            check_loaded(&world, &HashSet::new());
            return Outcome::Asks(notes(&world).iter().any(|n| n == CHECK));
        }
    }
    read(&stored(&world), &notes(&world))
}

#[test]
fn each_stored_place_takes_each_action_by_the_law_of_its_frame() {
    let mut bad = Vec::new();
    for row in rows() {
        for action in [Action::Turn, Action::MovePart, Action::MoveSetup, Action::Paste, Action::LoadOlder] {
            let (want, got) = (expected(row.law, action), outcome(&row, action));
            let same = match (&want, &got) {
                (Outcome::At(a), Outcome::At(b)) => (a.x - b.x).hypot(a.y - b.y) < 1e-8,
                _ => want == got,
            };
            if !same {
                bad.push(format!("{} ({:?}), {action:?}: {got:?}, the law {:?} says {want:?}", row.what, row.kind, row.law));
            }
        }
    }
    assert!(bad.is_empty(), "{} cells\n{}", bad.len(), bad.join("\n"));
}
