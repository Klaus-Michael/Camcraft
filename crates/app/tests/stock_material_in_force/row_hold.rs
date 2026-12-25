//! #8143: the machine's spindle maximum holds the row in force, not only the
//! tool's own speed (#6878): the row is what posts. A submodule of
//! `stock_material_in_force`.
//! Provenance: our own tests over our own commands.

use super::*;
use camcraft_app::commands::ChangeTool;

fn rpm_of(t: &Tool, m: WorkMaterial) -> f64 {
    t.cutting.iter().find(|r| r.material == Some(m)).expect("the row").rpm
}

/// A pocket on mild steel with a steel and an aluminium row, on a machine of `max` rpm.
fn job(max: Option<f64>) -> (World, History) {
    let tool = Tool { cutting: vec![STEEL_ROW, ALU_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") };
    let (w, mut h) = doc_with("EM", tool, "2D Pocket", "Pocket1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let mut p = op_of(&w, "Pocket1").params;
    *cutting::feed_mut(&mut p).expect("feed") = 300.0;
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Pocket1", p).expect("feed"));
    let machine = Machine { model: "HoldMill".into(), spindle_max: max, ..Default::default() };
    h.execute(&w, LoadMachine::new(&w, "hold.mch".into(), Some(machine)).expect("machine"));
    state_line(&w, &format!("machine maximum {max:?}"));
    (w, h)
}

/// The edit of the Feeds tab: the row in force for `m` to `rpm`.
fn row_edit(w: &World, m: Option<WorkMaterial>, rpm: f64) -> Result<ChangeTool, camcraft_app::commands::CommandError> {
    ChangeTool::new(w, "EM", cutting_rows::with_row_speed(&read(w, "EM"), m, rpm, None))
}

#[test]
fn a_row_speed_over_the_machine_maximum_is_held_and_named() {
    let steel = Some(WorkMaterial::MildSteel);
    for (typed, want, held) in [(11_999.0, 11_999.0, false), (12_000.0, 12_000.0, false), (12_001.0, 12_000.0, true), (30_000.0, 12_000.0, true)] {
        let (w, mut h) = job(Some(12_000.0));
        let before = read(&w, "EM");
        let cmd = row_edit(&w, steel, typed).expect("edit");
        assert_eq!(cmd.hold_note(), held.then(|| format!("spindle speed {typed:.0} rpm of the Mild steel row held to the machine's maximum 12000")));
        h.execute(&w, cmd);
        let t = read(&w, "EM");
        assert_eq!((rpm_of(&t, WorkMaterial::MildSteel), rpm_of(&t, WorkMaterial::Aluminium6061), t.rpm), (want, 9000.0, before.rpm), "typed {typed}");
        assert_eq!(camcraft_app::posting::posted_rpm_in(&w, &op_of(&w, "Pocket1"), &t), want, "what lands is what posts");
        assert!(h.undo(&w));
        assert_eq!(read(&w, "EM"), before, "one undo restores the tool");
    }
    // No maximum: nothing to hold.
    let (w, _h) = job(None);
    let cmd = row_edit(&w, steel, 30_000.0).expect("edit");
    assert_eq!(cmd.hold_note(), None);
}

#[test]
fn a_row_that_is_in_force_nowhere_stays_as_typed() {
    let (w, mut h) = job(Some(12_000.0));
    let cmd = row_edit(&w, Some(WorkMaterial::Aluminium6061), 30_000.0).expect("edit");
    assert_eq!(cmd.hold_note(), None);
    h.execute(&w, cmd);
    assert_eq!(rpm_of(&read(&w, "EM"), WorkMaterial::Aluminium6061), 30_000.0);
}

#[test]
fn a_stored_unknown_row_in_force_is_held_and_keeps_its_feed() {
    let (w, mut h) = job(Some(12_000.0));
    let unknown = CuttingRow { stepdown: Some(2.0), ..CuttingRow::plain(None, 9500.0, 1800.0) };
    h.execute(&w, ChangeTool::new(&w, "EM", Tool { cutting: vec![unknown, ALU_ROW], ..read(&w, "EM") }).expect("table"));
    let cmd = row_edit(&w, Some(WorkMaterial::MildSteel), 30_000.0).expect("edit");
    assert!(cmd.hold_note().is_some_and(|n| n.contains("30000 rpm of the Unknown row held to the machine's maximum 12000")));
    h.execute(&w, cmd);
    let t = read(&w, "EM");
    let row = t.cutting.iter().find(|r| r.is_unknown()).expect("the stored row");
    assert_eq!((row.rpm, row.feed, row.stepdown), (12_000.0, 1800.0, Some(2.0)));
}

#[test]
fn the_row_of_another_setup_is_held_too() {
    let (w, mut h) = two_setups();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(12_000.0), ..Default::default() };
    h.execute(&w, LoadMachine::new(&w, "hold.mch".into(), Some(machine)).expect("machine"));
    eprintln!("active setup {:?}; Pocket1 {:?}, Pocket2 {:?}", camcraft_app::setup::active(&w), op_of(&w, "Pocket1").setup, op_of(&w, "Pocket2").setup);
    // Setup2 (steel) is active; the aluminium row is in force on Setup1.
    let edited = cutting_rows::with_row_speed(&read(&w, "T"), Some(WorkMaterial::Aluminium6061), 30_000.0, None);
    let cmd = ChangeTool::new(&w, "T", edited).expect("edit");
    assert!(cmd.hold_note().is_some_and(|n| n.contains("Aluminium")), "{:?}", cmd.hold_note());
    h.execute(&w, cmd);
    assert_eq!(rpm_of(&read(&w, "T"), WorkMaterial::Aluminium6061), 12_000.0);
}

#[test]
fn a_held_row_whose_pair_is_over_the_table_refuses_the_edit() {
    // Mild steel, 6 mm carbide: 0.04 mm/tooth. Feed 300 with 4 flutes: 0.0375 at 2000 rpm, 0.0417 at 1800.
    let steel = Some(WorkMaterial::MildSteel);
    let (w, mut h) = job(Some(2_000.0));
    h.execute(&w, row_edit(&w, steel, 30_000.0).expect("0.0375 is inside the table"));
    let (w, _h) = job(Some(1_800.0));
    let before = read(&w, "EM");
    let why = row_edit(&w, steel, 30_000.0).err().expect("0.0417 is over the table").to_string();
    assert!(why.contains("Pocket1 runs 300 at the held 1800 rpm"), "{why}");
    assert_eq!(read(&w, "EM"), before, "the tool stays as it was");
}
