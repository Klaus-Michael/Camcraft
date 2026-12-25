//! #6898: a request does exactly what its text states, or it is refused by
//! name; and an undo gives back the same saved document.
//! Provenance: our own fixtures; no vendor material consulted.

use std::collections::BTreeSet;

use flecs_ecs::core::EntityViewGet;

use super::tests::{all_24_samples, sample_holding, sample_sheet_job, sample_station, save_text, seeded_session};
use super::{LengthUnit, ReplayRefusal, Request};
use crate::commands::{AddTool, CreateSetup};
use crate::geometry::Point3;
use crate::model;
use crate::operation::{Height, OpParams, ProbeEntry, ProbeResults};
use crate::schema::{Location, StockSourceOnly};
use crate::session::Session;
use crate::stock::StockShape;
use crate::tools::{WorkMaterial, catalog};
use crate::units::Unit;

const TOOL: &str = "EM-1000-4FL";
/// A quarter turn about Z.
const TURN: [f64; 4] = [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];

/// [`seeded_session`] with the setup `Op1`.
fn with_setup() -> Session {
    let mut s = seeded_session();
    let mk = CreateSetup::new(s.world(), Some("Op1"), None).expect("setup");
    s.execute(mk);
    s
}

fn at(s: &Session, name: &str) -> Location {
    let e = model::find_by_name(s.world(), name).unwrap_or_else(|| panic!("no entity {name}"));
    model::transform_of(s.world(), &e).expect("placement")
}

fn assert_pose(got: Location, pos: [f64; 3], rot: [f64; 4]) {
    let p = [got.pos.x, got.pos.y, got.pos.z];
    let off = p.iter().zip(pos).chain(got.rot.iter().zip(rot)).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(off < 1e-12, "{got:?} is not at {pos:?} {rot:?}");
}

fn stock_shape(s: &Session) -> StockShape {
    let e = crate::setup::stock_entity(s.world(), Some("Op1")).expect("stock");
    model::stock_def_of(s.world(), &e).expect("stock parameters")
}

fn marked_raw(s: &Session) -> bool {
    let e = crate::setup::stock_entity(s.world(), Some("Op1")).expect("stock");
    e.entity_view(s.world()).try_get::<&StockSourceOnly>(|_| ()).is_some()
}

/// Send each request as text, as a recorded log does.
struct Sent(BTreeSet<&'static str>);

impl Sent {
    fn run(&mut self, s: &mut Session, req: Request) {
        let decoded = Request::from_json(&req.to_json().expect("encode")).expect("decode");
        assert_eq!(decoded, req);
        assert_eq!(s.apply(&decoded), Ok(true), "{}", req.name());
        self.0.insert(req.name());
    }
}

#[test]
fn each_variant_puts_its_stated_values_in_the_document() {
    let mut sent = Sent(BTreeSet::new());
    stock_and_wcs_requests(&mut sent);
    machine_and_tool_requests(&mut sent);
    setup_and_operation_requests(&mut sent);
    let all: BTreeSet<&str> = all_24_samples().iter().map(Request::name).collect();
    assert_eq!(sent.0, all, "each variant is applied one time or more");
}

fn stock_and_wcs_requests(sent: &mut Sent) {
    let mut s = with_setup();
    sent.run(&mut s, Request::SetUnits { unit: LengthUnit::Inches });
    assert_eq!(crate::units::of(s.world()), Unit::Inches);
    sent.run(&mut s, Request::Undo {});
    assert_eq!(crate::units::of(s.world()), Unit::Millimeters);
    sent.run(&mut s, Request::Redo {});
    assert_eq!(crate::units::of(s.world()), Unit::Inches);

    sent.run(&mut s, Request::SetStockBox { setup: Some("Op1".into()), dx: 50.0, dy: 41.0, dz: 15.0, pos: [20.0, 16.0, 3.0], rot: TURN });
    assert_eq!(stock_shape(&s), StockShape::Box { dx: 50.0, dy: 41.0, dz: 15.0 });
    assert_pose(at(&s, "Stock"), [20.0, 16.0, 3.0], TURN);
    sent.run(&mut s, Request::SetStockCylinder { setup: Some("Op1".into()), diameter: 30.0, height: 22.0, pos: [4.0, 5.0, 6.0], rot: TURN });
    assert_eq!(stock_shape(&s), StockShape::Cylinder { diameter: 30.0, height: 22.0 });
    assert_pose(at(&s, "Stock"), [4.0, 5.0, 6.0], TURN);

    // The model stands away from the origin, so "on the model" is not "at zero".
    let part = model::find_by_name(s.world(), "part").expect("part");
    model::set_transform(s.world(), &part, Location { pos: Point3::new(100.0, 50.0, 7.0), rot: TURN });
    sent.run(&mut s, Request::SetStockFromModel { setup: Some("Op1".into()), source: "part".into() });
    assert_eq!(stock_shape(&s), StockShape::FromModel { source: "part".into() });
    assert_pose(at(&s, "Stock"), [100.0, 50.0, 7.0], TURN);
    sent.run(&mut s, Request::SetRawStockOnly { setup: Some("Op1".into()), raw_only: true });
    assert!(marked_raw(&s));
    sent.run(&mut s, Request::SetRawStockOnly { setup: Some("Op1".into()), raw_only: false });
    assert!(!marked_raw(&s));
    sent.run(&mut s, Request::SetStockMaterial { setup: Some("Op1".into()), material: Some("aluminium_6061".into()) });
    assert_eq!(crate::stock_material::of_setup(s.world(), Some("Op1")), Some(WorkMaterial::Aluminium6061));

    sent.run(&mut s, Request::SetWcs { setup: Some("Op1".into()), pos: [1.0, 2.0, 15.0], rot: TURN });
    let wcs = crate::setup::wcs_entity(s.world(), Some("Op1")).expect("wcs");
    assert_pose(model::transform_of(s.world(), &wcs).expect("wcs pose"), [1.0, 2.0, 15.0], TURN);
    sent.run(&mut s, Request::SetWcsFlip { setup: Some("Op1".into()), flip: [false, true, false] });
    assert_eq!(crate::setup_wcs_flip::of_setup(s.world(), Some("Op1")), [false, true, false]);
}

fn machine_and_tool_requests(sent: &mut Sent) {
    let mut s = seeded_session();
    sent.run(&mut s, Request::LoadBuiltinMachine { name: "Haas VF-2".into() });
    let (path, machine) = crate::setup_mount::document_machine(s.world());
    assert_eq!(path, crate::posting::builtin_path("Haas VF-2"));
    assert!(machine.is_some());
    sent.run(&mut s, Request::ClearMachine {});
    assert_eq!(crate::setup_mount::document_machine(s.world()), (String::new(), None));

    let tool = |s: &Session, n: &str| model::find_by_name(s.world(), n).and_then(|e| model::tool_of(s.world(), &e));
    let tools = |s: &Session| -> BTreeSet<String> {
        model::named_entities(s.world()).into_iter().filter(|(_, e)| model::is_tool(s.world(), e)).map(|(n, _)| n).collect()
    };
    let original = tool(&s, TOOL).expect("tool");
    sent.run(&mut s, Request::SetToolNumber { name: TOOL.into(), number: Some(7) });
    let e = model::find_by_name(s.world(), TOOL).expect("tool");
    assert_eq!(model::tool_number_of(s.world(), &e), Some(7));
    sent.run(&mut s, Request::DuplicateTool { name: TOOL.into() });
    let copy = tools(&s).into_iter().find(|n| n != TOOL).expect("the copy");
    assert_eq!(tool(&s, &copy), Some(original.clone()));
    sent.run(&mut s, Request::RenameTool { from: copy.clone(), to: "Rougher".into() });
    assert_eq!(tools(&s), BTreeSet::from([TOOL.to_owned(), "Rougher".to_owned()]));
    assert_eq!(tool(&s, "Rougher"), Some(original));
    sent.run(&mut s, Request::DeleteTool { name: TOOL.into() });
    assert_eq!(tools(&s), BTreeSet::from(["Rougher".to_owned()]));

    sent.run(&mut s, Request::DuplicateModel { source: "part".into(), new_name: Some("twin".into()) });
    let facets = |n: &str| model::find_by_name(s.world(), n).and_then(|e| model::facets_of(s.world(), &e)).map(|f| f.len());
    assert!(facets("twin").is_some() && facets("twin") == facets("part"));
    sent.run(&mut s, Request::DeleteEntity { name: "part".into() });
    assert!(model::find_by_name(s.world(), "part").is_none() && model::find_by_name(s.world(), "twin").is_some());
}

fn setup_and_operation_requests(sent: &mut Sent) {
    let mut s = with_setup();
    let setup = || "Op1".to_owned();
    sent.run(&mut s, Request::SetSetupWorkholdingRpm { setup: setup(), max_rpm: Some(3000.0) });
    assert_eq!(crate::setup_workholding::of(s.world(), Some("Op1")), Some(3000.0));
    sent.run(&mut s, Request::SetSetupWcsFromPivot { setup: setup(), value: Some([1.0, 2.0, 3.0]) });
    assert_eq!(crate::setup::def_of(s.world(), "Op1").expect("def").wcs_from_pivot, Some([1.0, 2.0, 3.0]));
    sent.run(&mut s, Request::SetPartInSpindle { setup: setup(), holding: Some(sample_holding()) });
    sent.run(&mut s, Request::SetTableStation { setup: setup(), tool: TOOL.into(), station: Some(sample_station(TOOL)) });
    let record = crate::part_in_spindle::of(s.world(), Some("Op1")).expect("record");
    assert_eq!((record.holding, record.stations), (sample_holding(), vec![sample_station(TOOL)]));

    let mut s = with_setup();
    sent.run(&mut s, Request::SetSheetJob { setup: Some("Op1".into()), job: Some(sample_sheet_job()) });
    assert_eq!(crate::sheet_job::of(s.world(), "Op1"), Some(sample_sheet_job()));
    assert_eq!(stock_shape(&s), StockShape::Box { dx: 600.0, dy: 400.0, dz: 12.0 });

    let mut s = with_setup();
    sent.run(&mut s, face_to_size());
    assert_eq!(stock_shape(&s), StockShape::Box { dx: 50.0, dy: 40.0, dz: 12.0 });
    assert_pose(at(&s, "Stock"), [0.0, 0.0, 2.0], Location::default().rot);
    let e = model::find_by_name(s.world(), "Face1").expect("the operation");
    let op = model::operation_of(s.world(), &e).expect("operation");
    assert_eq!(op.tool, TOOL);
    let OpParams::Face { cut_z, top_z, stepdown, stepover, climb, feed, plunge_feed, .. } = op.params else {
        panic!("not a Face: {:?}", op.params);
    };
    assert_eq!((top_z, cut_z), (Some(Height::fixed(14.0)), Height::fixed(11.0)));
    assert_eq!((stepdown, stepover, climb, feed, plunge_feed), (Some(1.5), 6.0, false, 500.0, 100.0));
}

fn face_to_size() -> Request {
    Request::FaceToSize {
        setup: Some("Op1".into()),
        name: Some("Face1".into()),
        tool: TOOL.into(),
        stock: Some([50.0, 40.0, 12.0]),
        top_z: 14.0,
        final_z: 11.0,
        stepdown: 1.5,
        stepover: 6.0,
        climb: false,
        feed: 500.0,
        plunge_feed: 100.0,
    }
}

#[test]
fn a_stated_pose_of_a_stock_from_a_model_is_refused() {
    for pose in [r#""pos":[0,0,0],"rot":[0,0,0,1]"#, r#""pos":[0,0,0.000000001],"rot":[0,0,0,1]"#, r#""pos":[0,0,0]"#] {
        let text = format!(r#"{{"op":"set_stock_from_model","setup":null,"source":"part",{pose}}}"#);
        let err = Request::from_json(&text).expect_err("a stock from a model sits on its model").to_string();
        assert!(err.contains("unknown field `pos`"), "{err}");
    }
}

#[test]
fn a_repeated_key_is_refused_at_each_level() {
    let station = r#""tool":"A","work_offset":1,"side":"plus_x","spindle":"m3""#;
    for text in [
        r#"{"op":"set_setup_workholding_rpm","setup":"Op1","max_rpm":3000.0,"max_rpm":null}"#.to_owned(),
        r#"{"op":"undo","op":"clear_machine"}"#.to_owned(),
        r#"{"op":"set_part_in_spindle","setup":"Op1","holding":{"h_register":1,"stick_out":25.0,"stick_out":95.0,"collet_od":16.0}}"#.to_owned(),
        format!(r#"{{"op":"set_table_station","setup":"Op1","tool":"A","station":{{"tool":"B",{station}}}}}"#),
    ] {
        let err = Request::from_json(&text).expect_err(&text).to_string();
        assert!(err.contains("duplicate field"), "{text}: {err}");
    }
}

#[test]
fn a_number_that_is_not_finite_is_not_recorded() {
    let rot = Location::default().rot;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut face = face_to_size();
        if let Request::FaceToSize { plunge_feed, .. } = &mut face {
            *plunge_feed = bad;
        }
        let mut job = sample_sheet_job();
        job.clamp_clearance = bad;
        let mut holding = sample_holding();
        holding.collet_od = bad;
        for req in [
            Request::SetSetupWorkholdingRpm { setup: "Op1".into(), max_rpm: Some(bad) },
            Request::SetSetupWcsFromPivot { setup: "Op1".into(), value: Some([0.0, 0.0, bad]) },
            Request::SetStockBox { setup: Some("Op1".into()), dx: 1.0, dy: 1.0, dz: bad, pos: [0.0; 3], rot },
            Request::SetStockCylinder { setup: Some("Op1".into()), diameter: 1.0, height: 1.0, pos: [0.0, bad, 0.0], rot },
            Request::SetWcs { setup: Some("Op1".into()), pos: [0.0; 3], rot: [0.0, 0.0, bad, 1.0] },
            Request::SetSheetJob { setup: Some("Op1".into()), job: Some(job) },
            Request::SetPartInSpindle { setup: "Op1".into(), holding: Some(holding) },
            face,
        ] {
            let err = req.to_json().expect_err(req.name()).to_string();
            assert!(err.contains(req.name()) && err.contains("not finite"), "{err}");
        }
    }
}

#[test]
fn a_stopped_replay_names_the_request_and_keeps_the_ones_before_it() {
    let mut s = with_setup();
    let limit = |max_rpm| Request::SetSetupWorkholdingRpm { setup: "Op1".into(), max_rpm };
    let log = [limit(Some(3000.0)), Request::DeleteEntity { name: "ghost".into() }, limit(None)];
    let err = s.replay(&log).expect_err("no entity ghost");
    let ReplayRefusal { index, request, reason } = &err;
    assert_eq!((*index, *request), (1, "delete_entity"));
    assert!(reason.contains("ghost"), "{reason}");
    assert!(err.to_string().contains("request 2 (delete_entity)") && err.to_string().contains("incomplete"), "{err}");
    assert_eq!(crate::setup_workholding::of(s.world(), Some("Op1")), Some(3000.0));
}

/// Two setups, the second a copy of the first, an operation with imported
/// measurements, and a tool that no operation uses.
fn full_document() -> Session {
    let mut s = with_setup();
    s.apply(&face_to_size()).expect("stock and operation");
    s.apply(&Request::SetStockMaterial { setup: Some("Op1".into()), material: Some("mild_steel".into()) }).expect("material");
    s.apply(&Request::SetWcs { setup: Some("Op1".into()), pos: [1.0, 2.0, 14.0], rot: TURN }).expect("wcs");
    s.apply(&Request::SetWcsFlip { setup: Some("Op1".into()), flip: [true, false, false] }).expect("flip");
    let (name, tool) = catalog().into_iter().find(|(n, _)| *n != TOOL).expect("second tool");
    let add = AddTool::new(s.world(), name, tool).expect("tool");
    s.execute(add);
    s.apply(&Request::SetToolNumber { name: name.into(), number: Some(9) }).expect("number");
    s.apply(&Request::DuplicateModel { source: "part".into(), new_name: Some("twin".into()) }).expect("twin");
    let entry = ProbeEntry { k: 1, op: 2, raw: [1.0, 2.0, 3.0], model: [4.0, 5.0, 6.0], deviation: 0.25 };
    let face = model::find_by_name(s.world(), "Face1").expect("operation");
    face.entity_view(s.world()).set(ProbeResults { units: Unit::Millimeters, file: "probe.txt".into(), entries: vec![entry] });
    let copy = CreateSetup::new(s.world(), Some("Op2"), Some("Op1")).expect("Op2");
    s.execute(copy);
    s
}

#[test]
fn delete_and_undo_of_each_entity_gives_back_the_same_saved_document() {
    let mut s = full_document();
    let before = save_text(&s, "each-before");
    for word in ["copied_stock", "probe_results"] {
        assert!(before.contains(word), "the document holds {word}");
    }
    let mut deleted = BTreeSet::new();
    for (name, _) in model::named_entities(s.world()) {
        match s.apply(&Request::DeleteEntity { name: name.clone() }) {
            Ok(done) => {
                assert!(done && model::find_by_name(s.world(), &name).is_none(), "{name}");
                assert_eq!(s.apply(&Request::Undo {}), Ok(true), "{name}");
                deleted.insert(name.clone());
            }
            Err(why) => assert!(why.contains(&name), "{name}: {why}"),
        }
        assert_eq!(save_text(&s, "each-after"), before, "{name}");
    }
    for name in ["part", "twin", "Stock", "Op2/Stock", "G54", "Face1"] {
        assert!(deleted.contains(name), "{name} was not deleted: {deleted:?}");
    }
    assert!(deleted.iter().any(|n| catalog().iter().any(|(t, _)| t == n)), "no tool was deleted: {deleted:?}");
    assert!(!deleted.contains("Op1") && !deleted.contains("Op2"), "DeleteSetup handles a setup");
}
