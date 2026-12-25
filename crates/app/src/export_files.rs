//! #6896: the export writers that the UI and MCP share. Each export -
//! setup sheets, tool list, job report, holder file, fixture profile
//! DXF, tool profile DXF, machined stock STL - is derived from the
//! document by the app and written here, so that a button and a tool
//! write the same bytes and refuse by the same reason. A pure read of
//! the document: nothing here goes in the history.
//! Provenance: our own code over our own export formats.

use std::path::Path;

use flecs_ecs::prelude::World;

use crate::fixture_profile::FixtureProfile;
use crate::{fixture, model, setup_sheet, sheet_report, tool_list_export};

/// Write `bytes` to `path`; a refusal names the path and the reason.
pub fn write_to(path: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// Every setup's sheet as one text, a form feed between sheets so any
/// print path paginates as the screen does, and the number of sheets.
pub fn setup_sheets_text(world: &World) -> (String, usize) {
    let sheets = setup_sheet::render_all(world);
    let mut out = String::new();
    for (i, (_title, sheet)) in sheets.iter().enumerate() {
        if i > 0 {
            out.push('\u{0c}');
            out.push('\n');
        }
        out.push_str(sheet);
    }
    (out, sheets.len())
}

/// Write every setup's sheet to `path`; the number of sheets written.
pub fn export_setup_sheets_to(world: &World, path: &Path) -> Result<usize, String> {
    let (text, count) = setup_sheets_text(world);
    write_to(path, text)?;
    Ok(count)
}

/// Write `setup`'s tool list to `path` - CSV for `.csv`, text otherwise;
/// the number of tools written.
pub fn export_tool_list_to(world: &World, setup: Option<&str>, path: &Path) -> Result<usize, String> {
    let text = tool_list_export::for_path(world, setup, path);
    write_to(path, text)?;
    Ok(tool_list_export::rows(world, setup).len())
}

/// Write `setup`'s sheet job report to `path`: CSV, HTML or JSON by its
/// extension (CSV when it has none).
pub fn export_sheet_report_to(world: &World, setup: Option<&str>, path: &Path) -> Result<(), String> {
    let text = sheet_report::render(world, setup, sheet_report::Format::of_path(path));
    write_to(path, text)
}

/// Write the document's user holders to `path` as a holder file; the
/// number of holders written. A document with no user holder is refused.
pub fn export_holders_to(world: &World, path: &Path) -> Result<usize, String> {
    let text = crate::commands::export_holders(world)?;
    crate::data_dir::check_written_size(path, text.len(), crate::data_dir::MAX_LIBRARY_BYTES).map_err(|e| e.to_string())?;
    write_to(path, text)?;
    Ok(crate::commands::holder_file::user_holders(world).len())
}

/// Fixture `name`'s editable profile and its DXF text; refused by name
/// when there is no such fixture or it has no profile.
pub fn fixture_dxf(world: &World, name: &str) -> Result<(FixtureProfile, String), String> {
    let entity = model::find_by_name(world, name).ok_or_else(|| format!("no fixture named '{name}'"))?;
    let profile = fixture::def_of(world, &entity)
        .ok_or_else(|| format!("'{name}' is not a fixture"))?
        .profile
        .ok_or_else(|| format!("fixture '{name}' has no editable profile to export as DXF"))?;
    let dxf = profile.to_dxf()?;
    Ok((profile, dxf))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("camcraft-export-files-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir.join(name)
    }

    #[test]
    fn each_writer_writes_the_bytes_the_app_derives() {
        let world = crate::world::new_world();
        let sheets = scratch("sheets.txt");
        let n = export_setup_sheets_to(&world, &sheets).expect("sheets written");
        assert_eq!(std::fs::read_to_string(&sheets).ok(), Some(setup_sheets_text(&world).0));
        assert_eq!(n, setup_sheets_text(&world).1);

        let list = scratch("tools.csv");
        let count = export_tool_list_to(&world, None, &list).expect("tool list written");
        assert_eq!(std::fs::read_to_string(&list).ok(), Some(tool_list_export::for_path(&world, None, &list)));
        assert_eq!(count, tool_list_export::rows(&world, None).len());

        let report = scratch("report.json");
        export_sheet_report_to(&world, None, &report).expect("report written");
        let json = sheet_report::render(&world, None, sheet_report::Format::of_path(&report));
        assert_eq!(std::fs::read_to_string(&report).ok(), Some(json));
    }

    #[test]
    fn a_refusal_names_the_path_or_the_object_and_writes_nothing() {
        let world = crate::world::new_world();
        let bad = scratch("no-such-folder").join("x.txt");
        let err = write_to(&bad, "x").expect_err("a missing folder is refused");
        assert!(err.contains(&bad.display().to_string()), "{err}");

        let holders = scratch("holders.camcomponents");
        assert!(export_holders_to(&world, &holders).is_err(), "no user holder is refused");
        assert!(!holders.exists(), "a refused export writes no file");

        let err = fixture_dxf(&world, "Ghost").expect_err("unknown fixture");
        assert!(err.contains("Ghost"), "{err}");
    }
}
