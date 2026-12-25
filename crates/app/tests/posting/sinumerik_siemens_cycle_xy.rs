//! #7076: end-to-end Drill generation + `posting::post_script_with_script_options`
//! in `sinumerik.cps` `siemens` mode when `ClearancePlane == Top Z` (the R plane),
//! ensuring `X`/`Y` positioning precedes `CYCLE81` in the posted program.
//! Provenance: our own end-to-end posting gate test; no vendor script text.

use super::*;
use camcraft_app::drilling::CycleChoice;
use camcraft_app::post::options::OptionValue;
use std::collections::BTreeMap;

const SINUMERIK_CPS: &str = include_str!("../../../../assets/posts/sinumerik.cps");

#[test]
fn siemens_native_drill_writes_hole_xy_when_clearance_equals_r_plane() {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 40.0, 40.0, 10.5);
    add_tool(&world, &mut history, "DR-0600");
    let mut params = drill_params(hole(12.0, 7.0, 3.0, 10.0, 0.0, true), 12.0, 12.0);
    if let OpParams::Drill { cycle, retract_z, .. } = &mut params {
        *cycle = CycleChoice::Drill;
        *retract_z = Some(Height::fixed(12.0));
    }
    let cmd = CreateOperation::new(&world, "Drill1", "DR-0600", SrcRef::Stock, params);
    history.execute(&world, cmd.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));

    let path = tmp_nc("siemens-cycle-xy");
    let extra = BTreeMap::from([("language".to_string(), OptionValue::Str("siemens".to_string()))]);
    let posted = posting::post_script_with_script_options(&world, &path, SINUMERIK_CPS, Some(&extra))
        .expect("sinumerik siemens drill posts cleanly");
    assert!(posted.warnings.is_empty(), "{:?}", posted.warnings);

    let text = std::fs::read_to_string(&path).expect("written program");
    let _ = std::fs::remove_file(&path);

    let cyc_idx = text.find("CYCLE81(").unwrap_or_else(|| panic!("expected CYCLE81 in:\n{text}"));
    let before_cyc = &text[..cyc_idx];
    assert!(
        before_cyc.contains("X12 Y7"),
        "X12 Y7 must be written before CYCLE81 when Clearance == R:\n{text}"
    );
    assert!(
        before_cyc.contains("G0 Z12"),
        "clearance Z12 must precede X12 Y7:\n{text}"
    );
}
