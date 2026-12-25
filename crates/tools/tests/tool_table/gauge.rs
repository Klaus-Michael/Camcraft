//! #8116: a row whose holder states no gauge length (a drawn profile, an
//! imported body, a component stack) is refused by the Hurco export: what
//! a WinMax control does with a tool that lacks `AbsoluteGaugeLength` is
//! not known, and the file states no length a machine could run at the
//! wrong gauge on. Such a tool exports to `.camtools`, which keeps the
//! holder whole. A row that states a length writes as before (#8035), and
//! a file without the element still reads back as a tool with no holder.
//!
//! Provenance: our own tests over the Hurco writer and reader.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableExportRow, ToolTableFormat, export_controller_table, parse_controller_table,
};
use camcraft_tools::tools::Tool;

const GAUGE_LINE: &str = "      <AbsoluteGaugeLength>38</AbsoluteGaugeLength>\r\n";

/// A 10 mm end mill whose holder is the cylinder the Hurco import infers
/// (20 mm), 38 mm tall: the height of a drawn holder body.
fn held() -> Tool {
    let xml = "<Hurco_Document><Tools><Tool><Name>EM</Name><Number>4</Number><Diameter>10</Diameter>\
<ShankDiameter>10</ShankDiameter><FluteLength>22</FluteLength><ToolLength>62</ToolLength>\
<AbsoluteGaugeLength>38</AbsoluteGaugeLength><ToolType>14</ToolType></Tool></Tools></Hurco_Document>";
    let tool = parse_controller_table(ToolTableFormat::Hurco, xml, Unit::Millimeters).expect("a sane end mill").remove(0).tool;
    assert_eq!((tool.holder_d, tool.holder_len), (20.0, 38.0));
    tool
}

fn export(tool: &Tool, gauge: RowGauge, unit: Unit) -> Result<String, String> {
    export_controller_table(ToolTableFormat::Hurco, &[ToolTableExportRow { number: 4, name: "Drawn EM", tool, gauge }], unit)
}

#[test]
fn an_unknown_gauge_is_refused_by_name() {
    // #8116: the row is refused before any file is written, in every unit.
    for unit in [Unit::Millimeters, Unit::Inches] {
        let err = export(&held(), RowGauge::Unknown, unit).expect_err("a holder that states no gauge length");
        assert!(
            err.contains("Drawn EM") && err.contains("states no gauge length") && err.contains(".camtools"),
            "{unit:?}: {err}"
        );
    }
}

#[test]
fn a_known_gauge_is_written_as_before() {
    let text = export(&held(), RowGauge::Known(60.0), Unit::Millimeters).expect("a library gauge length");
    assert!(text.contains("<AbsoluteGaugeLength>60</AbsoluteGaugeLength>"), "{text}");
}

#[test]
fn a_stored_gauge_writes_the_record_and_a_wide_holder_is_still_refused() {
    // The record's own length writes as it did before #8035.
    let text = export(&held(), RowGauge::Stored, Unit::Millimeters).expect("the record's length");
    assert!(text.contains(GAUGE_LINE), "{text}");
    // A 40 mm wide holder was refused before #8035; it still is.
    let wide = Tool { holder_d: 40.0, ..held() };
    let err = export(&wide, RowGauge::Stored, Unit::Millimeters).expect_err("a holder the file cannot carry");
    assert!(err.contains("Drawn EM") && err.contains("40 mm holder diameter"), "{err}");
}

#[test]
fn an_import_of_a_file_without_the_element_gives_the_tool_no_holder() {
    // Our writer refuses such a row now (#8116), but a file from another
    // source may lack the element: the reader takes it as "no holder" and
    // keeps the cutter, and never invents a length.
    let xml = "<Hurco_Document><Tools><Tool><Name>EM</Name><Number>4</Number><Diameter>10</Diameter>\
<ShankDiameter>10</ShankDiameter><FluteLength>22</FluteLength><ToolLength>62</ToolLength>\
<ToolType>14</ToolType></Tool></Tools></Hurco_Document>";
    let back = parse_controller_table(ToolTableFormat::Hurco, xml, Unit::Millimeters).expect("re-parse").remove(0).tool;
    assert_eq!((back.holder_d, back.holder_len), (0.0, 0.0), "no holder is invented");
    assert!((back.diameter - 10.0).abs() < 1e-4 && (back.flute_len - 22.0).abs() < 1e-4, "the cutter is kept");
}