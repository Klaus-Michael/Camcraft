//! Document bridge for machine controller tool tables (#2566): routes
//! `.camtools`, PathPilot `.csv`, and Hurco `.TCM` imports and exports
//! through one format-dispatched interface over `camcraft_tools::tool_table`
//! and `crate::tool_library`.
//!
//! Provenance: our own document-layer bridge over `camcraft_tools::tool_table`
//! and `tool_library`; no vendor library source consulted.

use std::path::Path;

use flecs_ecs::prelude::World;

pub use camcraft_tools::tool_table::{RowGauge, ToolTableEntry, ToolTableExportRow, ToolTableFormat, detect_format, parse_unit};

use crate::model;
use crate::tool_body;
use crate::tool_library::{self, LibraryTool};
use crate::tool_numbers;
use crate::tools::Tool;
use crate::units::Unit;

#[path = "tool_table_gauge.rs"]
mod tool_table_gauge;

/// Parse a tool library or controller tool table file into [`LibraryTool`] rows.
pub fn parse_import(
    text: &str,
    explicit_format: Option<ToolTableFormat>,
    path: &Path,
    unit: Unit,
    explicit_unit: bool,
) -> Result<(ToolTableFormat, Vec<LibraryTool>), String> {
    let format = explicit_format
        .or_else(|| detect_format(path, Some(text)))
        .unwrap_or(ToolTableFormat::CamTools);
    match format {
        ToolTableFormat::CamTools => {
            if explicit_unit && unit != Unit::Millimeters {
                return Err("camtools format stores millimetres only, not inch".into());
            }
            let lib = tool_library::parse_tool_library(text)?;
            Ok((ToolTableFormat::CamTools, lib))
        }
        ToolTableFormat::PathPilot | ToolTableFormat::Hurco => {
            let entries = camcraft_tools::tool_table::parse_controller_table(format, text, unit)?;
            let lib = entries
                .into_iter()
                .map(|e| LibraryTool {
                    name: e.name,
                    tool: e.tool,
                    body: None,
                    number: Some(e.number),
                    renumber_on_clash: false,
                    cutter: None,
                    assembly: None,
                })
                .collect();
            Ok((format, lib))
        }
    }
}

/// The unit of an export in `format`: the caller's explicit unit, else
/// millimetres for CamCraft's own format and the document's unit for the
/// machine tables. One rule for `cam.exportTools`, MCP and the UI (#6890).
#[must_use]
pub fn export_unit(format: ToolTableFormat, explicit: Option<Unit>, document: Unit) -> Unit {
    explicit.unwrap_or(match format {
        ToolTableFormat::CamTools => Unit::Millimeters,
        ToolTableFormat::PathPilot | ToolTableFormat::Hurco => document,
    })
}

/// An export: its format and the file's text.
#[derive(Debug, Clone, PartialEq)]
pub struct TableExport {
    pub format: ToolTableFormat,
    pub text: String,
}

/// The library text of the document's tools for a file at `path`: the
/// explicit format, else the one `path` names, else `.camtools`; the unit
/// by [`export_unit`]. Shared by `cam.exportTools`, MCP and the UI.
pub fn export_for_path(
    world: &World,
    path: &Path,
    explicit_format: Option<ToolTableFormat>,
    explicit_unit: Option<Unit>,
) -> Result<TableExport, String> {
    let format = explicit_format
        .or_else(|| detect_format(path, None))
        .unwrap_or(ToolTableFormat::CamTools);
    let unit = export_unit(format, explicit_unit, crate::units::of(world));
    let text = export(world, format, unit)?;
    Ok(TableExport { format, text })
}

/// [`parse_import`] with the document's unit when the caller names none.
/// Shared by `cam.importTools`, MCP and the UI (#6890).
pub fn parse_import_for(
    world: &World,
    text: &str,
    path: &Path,
    explicit_format: Option<ToolTableFormat>,
    explicit_unit: Option<Unit>,
) -> Result<(ToolTableFormat, Vec<LibraryTool>), String> {
    let unit = explicit_unit.unwrap_or_else(|| crate::units::of(world));
    parse_import(text, explicit_format, path, unit, explicit_unit.is_some())
}

/// Export all document tools in `format` (`camtools`, `pathpilot`, or `hurco`).
pub fn export(world: &World, format: ToolTableFormat, unit: Unit) -> Result<String, String> {
    if format == ToolTableFormat::CamTools {
        if unit != Unit::Millimeters {
            return Err("camtools format exports millimetres only, not inch".into());
        }
        return tool_library::export_tool_library(world);
    }
    let assigned = tool_numbers::numbers(world)?;
    if assigned.is_empty() {
        return Err("the document has no tools to export".into());
    }
    struct OwnedRow {
        number: u32,
        name: String,
        tool: Tool,
        gauge: RowGauge,
    }
    let mut items: Vec<OwnedRow> = Vec::with_capacity(assigned.len());
    for (name, number) in assigned {
        let Some(entity) = model::find_by_name(world, &name) else { continue };
        let Some(tool) = model::tool_of(world, &entity) else { continue };
        let (tool, gauge) = match tool_body::body_of(world, &entity) {
            Some(b) => {
                let (judged, _) = tool_body::judged(world, &entity, tool)
                    .map_err(|e| format!("tool '{name}': {e}"))?;
                (judged, tool_table_gauge::row_gauge(&b))
            }
            None => (tool, RowGauge::Stored),
        };
        items.push(OwnedRow { number, name, tool, gauge });
    }
    items.sort_by_key(|r| (r.number, r.name.clone()));
    let rows: Vec<ToolTableExportRow<'_>> = items
        .iter()
        .map(|r| ToolTableExportRow {
            number: r.number,
            name: &r.name,
            tool: &r.tool,
            gauge: r.gauge,
        })
        .collect();
    camcraft_tools::tool_table::export_controller_table(format, &rows, unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::new_world;

    #[test]
    fn export_and_import_share_one_unit_rule() {
        use ToolTableFormat::{CamTools, Hurco, PathPilot};
        assert_eq!(export_unit(CamTools, None, Unit::Inches), Unit::Millimeters);
        assert_eq!(export_unit(PathPilot, None, Unit::Inches), Unit::Inches);
        assert_eq!(export_unit(Hurco, None, Unit::Millimeters), Unit::Millimeters);
        assert_eq!(export_unit(PathPilot, Some(Unit::Millimeters), Unit::Inches), Unit::Millimeters);

        // An inch document still writes its own library format in mm, and
        // reads it back without naming a unit; an explicit inch is refused.
        let w = new_world();
        crate::units::set(&w, Unit::Inches);
        let (name, tool) = crate::tools::catalog().into_iter().next().expect("a catalog tool");
        let mut h = crate::commands::History::default();
        h.execute(&w, crate::commands::AddTool::new(&w, name, tool).expect("tool"));
        let path = Path::new("tools.camtools");
        let TableExport { format, text } = export_for_path(&w, path, None, None).expect("camtools export");
        assert_eq!(format, CamTools);
        assert!(export_for_path(&w, path, None, Some(Unit::Inches)).is_err());
        let (format, _) = parse_import_for(&w, &text, path, None, None).expect("camtools import");
        assert_eq!(format, CamTools);
        assert!(parse_import_for(&w, &text, path, None, Some(Unit::Inches)).is_err());
    }
}
