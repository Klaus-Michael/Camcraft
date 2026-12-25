//! #7909: the heights key card and the operation page's height rows give
//! one Z for one height, in the setup's work offset, and the card names that
//! frame. A self-made block (model Z 0..20, stock top 22) with the work zero
//! at the stock top, and the same block with the work zero at the model
//! origin, where no number moves.
//! Provenance: our own tests over RS-274 work-offset semantics; no vendor
//! material.
//! Gate map: covers ui::egui_app::heights_key.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// The issue's heights: Clearance 47, Retract 32, Top 20, Bottom 0 (model Z).
fn contour() -> OpParams {
    let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), contour_kind());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
        *clearance_z = Height::fixed(47.0);
        *retract_z = Height::fixed(32.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(0.0);
    }
    params
}

fn contour_kind() -> usize {
    camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "2D Contour").expect("2D Contour")
}

/// A 20 mm block in a 22 mm stock (top at Z 22), one 2D Contour shown;
/// the work zero at `wcs_z`, or never placed.
fn block(wcs_z: Option<f64>) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 40.0, dy: 40.0, dz: 22.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, TOOL, em).expect("tool"));
    let part = ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 20.0)));
    state.history.execute(&state.world, part);
    if let Some(z) = wcs_z {
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    }
    let params = contour();
    let op = CreateOperation::new(&state.world, "C1", TOOL, SrcRef::Stock, params.clone()).expect("operation");
    state.history.execute(&state.world, op);
    state.op_ui.name = "C1".into();
    state.op_ui.tool = TOOL.into();
    state.op_ui.params = params;
    run(&mut state, CommandKind::Select(Some("C1".into())));
    state
}

/// The leading number of a shown value ("-2.00 mm" -> -2.0).
fn number(text: &str) -> f64 {
    let head = text.split_whitespace().next().unwrap_or_default();
    head.parse().unwrap_or_else(|_| panic!("a number at the start of {text:?}"))
}

/// Each key row beside the page's folded Heights summary of the same height.
fn key_and_page(state: &State) -> Vec<(String, f64, f64)> {
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &state.op_ui.params else { panic!("a contour") };
    let setup = crate::interact::shown_setup(state);
    let page = |h: &Height| crate::egui_app::heights_row::summary_z(&state.world, setup.as_deref(), Some(&SrcRef::Stock), None, h);
    let rows = super::rows(state);
    assert_eq!(rows.len(), 4, "four planes: {rows:?}");
    rows.iter()
        .map(|row| {
            let h = match row.name.as_str() {
                "Clearance" => clearance_z,
                "Retract" => retract_z,
                "Top" => top_z,
                "Bottom" => bottom_z,
                other => panic!("an unexpected row {other}"),
            };
            (row.name.clone(), number(&row.value), number(&page(h).0))
        })
        .collect()
}

/// #7909 (1): with the work zero at the stock top, the key and the page give
/// the same Z for each height - the program Z, "Top -2 / Bottom -22".
#[test]
fn the_key_and_the_page_give_one_z_for_one_height() {
    let state = block(Some(22.0));
    let rows = key_and_page(&state);
    for (name, key, page) in &rows {
        assert!((key - page).abs() < 0.006, "{name}: key {key} but the page {page}: {rows:?}");
    }
    let want = [("Clearance", 25.0), ("Retract", 10.0), ("Top", -2.0), ("Bottom", -22.0)];
    for (name, z) in want {
        assert!(rows.iter().any(|(n, key, _)| n == name && (key - z).abs() < 1e-9), "{name} {z}: {rows:?}");
    }
}

/// #7909 (1): the key names the frame its values are in - the work offset
/// the page's rows name ("= Z ... in G54").
#[test]
fn the_key_names_the_work_offset_of_its_values() {
    let state = block(Some(22.0));
    let setup = crate::interact::shown_setup(&state);
    let wcs = camcraft_app::setup::wcs_name(&state.world, setup.as_deref());
    assert_eq!(super::frame_name(&state).as_deref(), Some(wcs.as_str()));
    let title = super::title_text("C1", super::frame_name(&state).as_deref());
    assert_eq!(title, format!("HEIGHTS \u{b7} C1 \u{b7} {}", wcs.to_uppercase()));
}

/// #7909: the work zero at the model origin, placed or never placed, moves no
/// number: the key shows the model Z it showed before.
#[test]
fn a_work_zero_at_the_model_origin_moves_no_number() {
    for wcs in [Some(0.0), None] {
        let state = block(wcs);
        let rows = key_and_page(&state);
        let want = [("Clearance", 47.0), ("Retract", 32.0), ("Top", 20.0), ("Bottom", 0.0)];
        for (name, z) in want {
            let row = rows.iter().find(|(n, ..)| n == name).unwrap_or_else(|| panic!("{name}: {rows:?}"));
            assert!((row.1 - z).abs() < 1e-9 && (row.2 - z).abs() < 1e-9, "{wcs:?} {name} {z}: {rows:?}");
        }
    }
}

/// The shown key's title, as painted.
fn title(state: &State) -> String {
    super::title_text(&state.op_ui.name, super::frame_name(state).as_deref())
}

/// #7909 (review of #7924): where the page's rows claim no work offset, the
/// key's title names world Z and its values are the world Z those rows show:
/// a WCS turned about Z, a tilted (pitched) WCS, a lathe.
#[test]
fn the_key_names_world_z_where_the_rows_claim_no_work_offset() {
    let turned = |yaw_deg: f64, pitch_deg: f64| {
        let mut state = block(None);
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 22.0], roll_deg: 0.0, pitch_deg, yaw_deg });
        state
    };
    let lathe = {
        let mut state = block(Some(22.0));
        let machine = camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() };
        let load = camcraft_app::commands::LoadMachine::new(&state.world, "lathe.mch".to_owned(), Some(machine)).expect("lathe");
        state.history.execute(&state.world, load);
        state
    };
    for (case, state) in [("yaw", turned(30.0, 0.0)), ("pitch", turned(0.0, 20.0)), ("lathe", lathe)] {
        assert_eq!(super::frame_name(&state).as_deref(), Some("world Z"), "{case}");
        assert_eq!(title(&state), "HEIGHTS \u{b7} C1 \u{b7} WORLD Z", "{case}");
        let rows = key_and_page(&state);
        for (name, key, page) in &rows {
            assert!((key - page).abs() < 0.006, "{case} {name}: {rows:?}");
        }
        assert!(rows.iter().any(|(n, key, _)| n == "Top" && (key - 20.0).abs() < 1e-9), "{case}: world Z {rows:?}");
    }
}

/// #7909: a tilted operation's values are distances along the tool axis and
/// each says so; the title names no frame.
#[test]
fn a_tilted_operation_names_no_frame_in_the_title() {
    let mut state = block(Some(22.0));
    if let OpParams::Contour { tilt, .. } = &mut state.op_ui.params {
        *tilt = Some(camcraft_app::operation::Tilt { a_deg: -90.0, b_deg: 0.0, origin: [0.0, 0.0, 10.0], basis_version: 1 });
    }
    assert_eq!(super::frame_name(&state), None);
    assert_eq!(title(&state), "HEIGHTS \u{b7} C1");
    let rows = super::rows(&state);
    assert!(!rows.is_empty() && rows.iter().all(|r| r.value.ends_with("along tool axis")), "{rows:?}");
}
