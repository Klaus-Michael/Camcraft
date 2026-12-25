//! #8305: a vise that stands at the raw block of a turned setup has one row
//! in Issues, the Fixture check does not pass, and the row's button seats the
//! vise in one undo step. The vise dialog reads a machined stock once for
//! each change, not on each frame.
//! Gate map: covers ui::egui_app::issues_card (seat_rows, checks, rows), ui::state_vise.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, InsertVise, LoadMachine, SetStock,
    VisePlacement,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::vise_fit::VisePreview;

use crate::egui_app::issues_card::checks::{self, Check, Verdict};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::{FixtureLibDialog, State};

const TOOL: &str = "EM-1000-4FL";

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 6.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A 29 mm block faced to Z 27, turned over in Setup2, with the vise where
/// the raw block ended (Z -2).
fn job() -> (State, String) {
    let mut st = State::new();
    let (w, h) = (&st.world, &mut st.history);
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    h.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("machine"));
    h.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0))));
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(w, AddTool::new(w, TOOL, tool).expect("tool"));
    h.execute(w, CreateSetup::new(w, Some("Setup1"), None).expect("Setup1"));
    h.execute(w, CreateSetup::new(w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(w, AlignPartToSetup::preset(w, "Setup2", AlignPreset::FlipX).expect("flip"));
    for (setup, op, cut) in [("Setup1", "Top", 27.0), ("Setup2", "Back", 27.0)] {
        h.execute(w, ActivateSetup::new(w, Some(setup)).expect("activate"));
        h.execute(w, CreateOperation::new(w, op, TOOL, SrcRef::Stock, face(cut)).expect("op"));
        h.execute(w, GenerateOperation::new(w, op).expect("generate"));
    }
    let mut p = camcraft_app::vise::size("5 in").expect("5 in").params(53.72);
    (p.jaw_height, p.housing_height) = (12.0, 12.0);
    let at = Location { pos: Point3::new(0.0, 26.86, -2.0), ..Default::default() };
    let cmd = InsertVise::new(w, &p, Some("Setup2"), VisePlacement::At(at)).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(w, cmd);
    st.doc_version += 1;
    (st, name)
}

fn z(st: &State, name: &str) -> f64 {
    model::transform_of(&st.world, &model::find_by_name(&st.world, name).expect("vise")).unwrap_or_default().pos.z
}

fn fixture_verdict(st: &State) -> (Verdict, String) {
    let row = checks::collect(st).into_iter().find(|r| r.check == Check::Fixture).expect("the Fixture row");
    (row.verdict, row.cause)
}

#[test]
fn a_vise_at_the_raw_block_has_a_row_that_seats_it_and_the_check_does_not_pass() {
    let (mut st, name) = job();
    let fix = Fix::SeatFixture(name.clone());
    let row = rows::collect(&st).into_iter().find(|r| r.fix == fix).expect("the row");
    assert!(row.level == Level::Failed && row.cause.contains("2.000 mm up"), "{row:?}");
    let (verdict, cause) = fixture_verdict(&st);
    assert!(verdict == Verdict::Failed && cause.contains(&name), "{cause}");
    assert_eq!(z(&st, &name), -2.0, "nothing moves before the button");

    crate::egui_app::issues_card::apply(&mut st, fix.clone());
    assert!(z(&st, &name).abs() < 1e-6, "{}", z(&st, &name));
    assert!(!rows::collect(&st).iter().any(|r| r.fix == fix));
    assert_eq!(fixture_verdict(&st).0, Verdict::Passed);

    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    assert_eq!(z(&st, &name), -2.0, "one undo step");
    assert!(rows::collect(&st).iter().any(|r| r.fix == fix), "and the row is back");
}

#[test]
fn the_vise_dialog_fits_to_the_machined_stock_and_reads_it_once_for_each_change() {
    let (mut st, _) = job();
    st.open_vise_dialog("Setup2".into());
    st.read_vise_fit();
    let fit = |st: &State| match st.fixture_lib.as_ref() {
        Some(FixtureLibDialog::Vise(d)) => d.fit.clone(),
        _ => None,
    };
    assert!(matches!(fit(&st), Some(VisePreview::Fits { at, .. }) if at.z.abs() < 1e-6), "{:?}", fit(&st));
    // A frame with no change keeps the answer; a marked one shows that.
    let Some(FixtureLibDialog::Vise(d)) = st.fixture_lib.as_mut() else { panic!("the dialog") };
    d.fit = Some(VisePreview::NoStock);
    st.read_vise_fit();
    assert_eq!(fit(&st), Some(VisePreview::NoStock), "read again on a still frame");
    st.doc_version += 1;
    st.read_vise_fit();
    assert!(matches!(fit(&st), Some(VisePreview::Fits { .. })), "a change reads it again");
}

#[test]
fn the_user_says_that_the_part_hangs_and_the_row_goes() {
    let (mut st, name) = job();
    let about = |st: &State| rows::collect(st).into_iter().filter(|r| r.subject() == Some(name.as_str())).count();
    assert!(about(&st) > 0);
    crate::egui_app::issues_card::apply(&mut st, Fix::ConfirmHang(name.clone()));
    assert_eq!(z(&st, &name), -2.0, "the word moves nothing");
    assert_eq!(about(&st), 0, "{:?}", rows::collect(&st));
    assert_eq!(fixture_verdict(&st).0, Verdict::Passed);
}
