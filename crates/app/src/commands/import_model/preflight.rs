//! The preflight checks of an import (#8093, stage 1b of #6897): moved out
//! of `import_model.rs` unchanged, to keep that file under the 400-line
//! rule. The child-module pattern is `update_model/stock_restore.rs`
//! (stage 1a of #6897). Provenance: our own import laws; no HSMWorks
//! material consulted.

use std::path::Path;

use super::{import, native, step_budget, CommandError, Unit};

/// A qualified native file (#1873): the external cadmpeg program converts
/// it to STEP, and the STEP importer reads the result.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn converted(path: &Path, budget: usize, units: Option<Unit>) -> Result<import::Graded, CommandError> {
    import::cadmpeg::load_open_within(path, budget, &import::cadmpeg::Settings::from_prefs(), units)
}

/// A browser cannot start a program: refuse by name.
#[cfg(target_arch = "wasm32")]
pub(super) fn converted(path: &Path, _budget: usize, _units: Option<Unit>) -> Result<import::Graded, CommandError> {
    Err(CommandError::Needs(no_converter(path)))
}

/// The refusal of a qualified native file where no converter can run:
/// on the desktop, bytes in hand that are no file on disk.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn no_converter(path: &Path) -> String {
    format!(
        "importing .{} needs the desktop app with cadmpeg and a file on disk; export the part to STEP first",
        native::extension(path)
    )
}

/// The refusal of a qualified native file in the browser (#1876).
#[cfg(target_arch = "wasm32")]
pub(super) fn no_converter(path: &Path) -> String {
    native::browser_refusal_text(&native::extension(path))
}

/// The facet budget an import runs under, checked before any parsing.
/// A native CAD format needs a translation kernel we do not have. One
/// that the shared table (`import::native`) does not qualify - IGES and
/// `.prt` among them - is refused by its extension, not by a failed read,
/// so the user gets the honest diagnostic. STEP imports via the truck
/// tessellator (mesh only). A budget outside `step_budget`'s bounds, or
/// one given for a file that does not become STEP (its mesh is the file;
/// nothing would honour it), is refused by name.
pub(super) fn checked_budget(path: &Path, facet_budget: Option<u64>) -> Result<usize, CommandError> {
    let route = native::route(path);
    if route == native::Route::Unqualified {
        return Err(CommandError::UnsupportedType(native::extension(path).to_ascii_uppercase()));
    }
    match facet_budget {
        None => Ok(import::MAX_FACETS),
        Some(b) => {
            let step = route == native::Route::Converted
                || matches!(import::format_from_path(path), Ok(import::Format::Step));
            if !step {
                return Err(CommandError::Invalid(format!(
                    "a {} applies to STEP files only, not {}",
                    step_budget::NAME,
                    path.display()
                )));
            }
            step_budget::check(b).map_err(CommandError::Invalid)
        }
    }
}

/// A length unit applies to STEP text only (#1874): a STEP file, or a
/// native file that is converted to STEP. Elsewhere it is refused by name,
/// before any parsing: an STL or OBJ mesh has no unit to state.
pub(super) fn checked_units(path: &Path, units: Option<Unit>) -> Result<(), CommandError> {
    let Some(unit) = units else { return Ok(()) };
    let step = native::route(path) == native::Route::Converted
        || matches!(import::format_from_path(path), Ok(import::Format::Step));
    if step {
        return Ok(());
    }
    Err(CommandError::Invalid(format!(
        "a length unit ({}) applies to STEP files only, not {}",
        unit.as_str(),
        path.display()
    )))
}