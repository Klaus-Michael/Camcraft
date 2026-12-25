//! #3372: the controller tool tables, the control compensation refusal
//! and the program comment data of the tip-formed tools - a chamfer mill
//! with a flat or ball tip, and a form mill.
//!
//! Provenance: our own tests over the documented PathPilot CSV and
//! Hurco WinMax .TCM formats.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::form_mill::{FormPreset, FormSpec};
use camcraft_tools::taper::TaperTip;
use camcraft_tools::tip_post::{TipComment, control_comp_refusal, tip_comment};
use camcraft_tools::tool_table::{
    RowGauge, ToolTableExportRow, ToolTableFormat, export_controller_table, parse_controller_table,
};
use camcraft_tools::tools::{Tool, ToolKind};

/// A 12 mm 90-degree chamfer mill with the given tip.
fn chamfer(tip_form: TaperTip, corner_r: f64, tip_diameter: f64) -> Tool {
    Tool {
        kind: ToolKind::Taper,
        diameter: 12.0,
        corner_r,
        tip_angle: 90.0,
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        thread_form: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 8.0,
        shank_d: 12.0,
        shank_len: 40.0,
        holder_d: 0.0,
        holder_len: 0.0,
        material_group: "aluminum".into(),
        rpm: 8000.0,
        feed: 600.0,
        tool_material: None,
        flutes: Some(2),
        center_cutting: true,
        orientation: None,
        catalog: Default::default(),
        cutting: vec![],
        outline: vec![],
        turning: None,
        tip_form,
        tip_diameter,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

fn form_mill(preset: Option<FormPreset>) -> Tool {
    // A drawn outline (no preset) states no points here: only the preset
    // name is read by the comment, and the exports refuse the kind first.
    let form = Some(FormSpec { preset, ..FormSpec::default() });
    Tool { kind: ToolKind::FormMill, tip_angle: 0.0, form, ..chamfer(TaperTip::Sharp, 0.0, 0.0) }
}

fn export(format: ToolTableFormat, name: &str, tool: &Tool) -> Result<String, String> {
    export_controller_table(
        format,
        &[ToolTableExportRow { number: 5, name, tool, gauge: RowGauge::Stored }],
        Unit::Millimeters,
    )
}

#[test]
fn control_compensation_is_refused_by_name_for_tip_formed_tools_only() {
    let ball = control_comp_refusal(&chamfer(TaperTip::Ball, 1.0, 0.0)).expect("ball tip refused");
    assert!(ball.starts_with("has a ball tip: control cutter compensation"), "{ball}");
    assert!(ball.contains("Wear"), "the refusal names the open way: {ball}");
    let flat = control_comp_refusal(&chamfer(TaperTip::Flat, 0.0, 2.0)).expect("flat tip refused");
    assert!(flat.starts_with("has a flat tip: control cutter compensation"), "{flat}");
    let form = control_comp_refusal(&form_mill(Some(FormPreset::starter(0)))).expect("form mill refused");
    assert!(form.starts_with("is a form mill: control cutter compensation"), "{form}");
    // A sharp chamfer mill keeps its inert corner and posts as before.
    assert_eq!(control_comp_refusal(&chamfer(TaperTip::Sharp, 0.5, 0.0)), None);
    assert_eq!(control_comp_refusal(&Tool { kind: ToolKind::EndMill, ..chamfer(TaperTip::Sharp, 0.0, 0.0) }), None);
}

#[test]
fn the_tip_comment_carries_the_tip_form_diameter_and_preset() {
    assert_eq!(
        tip_comment(&chamfer(TaperTip::Flat, 0.5, 2.0)),
        TipComment { form: "flat", diameter: 2.0, preset: "" }
    );
    assert_eq!(tip_comment(&chamfer(TaperTip::Ball, 1.0, 0.0)), TipComment { form: "ball", diameter: 0.0, preset: "" });
    assert_eq!(tip_comment(&form_mill(Some(FormPreset::starter(1)))).preset, "Cove");
    assert_eq!(tip_comment(&form_mill(None)).preset, "drawn");
    // Every old kind writes nothing new.
    assert_eq!(tip_comment(&chamfer(TaperTip::Sharp, 0.5, 3.0)), TipComment::default());
}

#[test]
fn pathpilot_refuses_tip_formed_chamfer_mills_and_form_mills_by_name() {
    for tip in [TaperTip::Flat, TaperTip::Ball] {
        let err = export(ToolTableFormat::PathPilot, "chamfer 90", &chamfer(tip, 0.5, 2.0)).unwrap_err();
        assert!(
            err.contains("'chamfer 90'") && err.contains(&format!("{tip} tip")) && err.contains("PathPilot"),
            "{err}"
        );
    }
    let err = export(ToolTableFormat::PathPilot, "roundover", &form_mill(Some(FormPreset::starter(0)))).unwrap_err();
    assert!(err.contains("'roundover'") && err.contains("form mill cannot be exported to a PathPilot"), "{err}");
}

#[test]
fn hurco_maps_a_tip_formed_chamfer_mill_to_the_chamfer_type_with_its_tip_radius() {
    let ball = export(ToolTableFormat::Hurco, "ball chamfer", &chamfer(TaperTip::Ball, 1.0, 0.0)).expect("ball tip");
    assert!(ball.contains("<ToolType>2</ToolType>") && ball.contains("<Angle>90</Angle>"), "{ball}");
    assert!(ball.contains("<TipRadius>1</TipRadius>"), "{ball}");
    let flat = export(ToolTableFormat::Hurco, "flat chamfer", &chamfer(TaperTip::Flat, 0.5, 2.0)).expect("flat tip");
    assert!(flat.contains("<ToolType>2</ToolType>") && flat.contains("<TipRadius>0.5</TipRadius>"), "{flat}");
    let square = export(ToolTableFormat::Hurco, "flat chamfer", &chamfer(TaperTip::Flat, 0.0, 2.0)).expect("square flat");
    assert!(!square.contains("TipRadius"), "a square flat tip has no tip radius: {square}");
    // The reader takes the type back as a sharp chamfer mill.
    let back = parse_controller_table(ToolTableFormat::Hurco, &ball, Unit::Millimeters).expect("re-parse");
    assert_eq!((back[0].tool.kind, back[0].tool.tip_form), (ToolKind::Taper, TaperTip::Sharp));
    // A sharp chamfer mill's inert corner is not written, as before.
    let sharp = export(ToolTableFormat::Hurco, "chamfer", &chamfer(TaperTip::Sharp, 0.5, 0.0)).expect("sharp");
    assert!(!sharp.contains("TipRadius"), "{sharp}");
}

#[test]
fn hurco_leaves_out_a_form_mill_by_name() {
    let err = export(ToolTableFormat::Hurco, "roundover", &form_mill(Some(FormPreset::starter(0)))).unwrap_err();
    assert!(err.contains("'roundover'") && err.contains("form mill cannot be exported to a Hurco .TCM"), "{err}");
}
