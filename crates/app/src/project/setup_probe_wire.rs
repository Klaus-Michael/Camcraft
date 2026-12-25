//! Conditional project-file version step (`v110`) for setup-managed
//! `"Probe work offset"` operations (#6645).
//! Provenance: our own `.camproj` compatibility format (`project/mod.rs`).

use super::*;

/// v110 (#6645), conditional: at least one operation carries
/// `setup_work_offset_probe: true`. An older reader (up to v109) must refuse
/// the file rather than ignore the unknown key, drop the binding on resave, and
/// post a mismatched `G10` work-offset write without warning. Documents without
/// a managed setup probe keep their existing version.
pub const SETUP_PROBE_PROJECT_VERSION: u32 = 110;
const _: () = assert!(
    SETUP_PROBE_PROJECT_VERSION > super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::max_chip_load_version::MAX_CHIP_LOAD_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::manual_load_version::MANUAL_LOAD_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::op_spindle_version::OP_SPINDLE_RPM_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::edge_follow_dto::EDGE_FOLLOW_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::wcs_pick::DOC_WORK_OFFSET_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::floor_stock_version::FLOOR_STOCK_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::file::WCS_FROM_PIVOT_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::deep_peck_version::DEEP_PECK_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::thread_callouts_dto::THREAD_CALLOUT_PROJECT_VERSION,
    "the setup work-offset probe step of #6645 must stand above every other conditional step"
);
// v110 is not the next ladder number. If PROJECT_VERSION moves, a v110 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v110 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v110 (#6645) reads as the v88 shape: map the setup work-offset probe step again when PROJECT_VERSION moves"
);

/// Whether any operation in the file carries `setup_work_offset_probe: true`.
pub(super) fn holds_setup_probe(entities: &[EntityDto]) -> bool {
    entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| op.setup_work_offset_probe)
}

/// The newest version a file can carry over `prev`, adding v110 (#6645)
/// above the version of every other step.
pub(super) const fn newest_above(prev: u32) -> u32 {
    if SETUP_PROBE_PROJECT_VERSION > prev {
        SETUP_PROBE_PROJECT_VERSION
    } else {
        prev
    }
}

/// Read a v110 setup-probe file as the v88 shape natively (`OperationDto`
/// reads `setup_work_offset_probe`).
pub(super) fn read_natively(version: u32) -> u32 {
    if version == SETUP_PROBE_PROJECT_VERSION
        && SETUP_PROBE_PROJECT_VERSION > super::PROJECT_VERSION
    {
        super::PROJECT_VERSION
    } else {
        version
    }
}

/// Reject corrupt files that mark `setup_work_offset_probe: true` on a
/// non-`Probe` operation or without a `G54..G59` `set_wcs` (`0..=5`).
pub(super) fn check(file: &ProjectFile) -> Result<(), ProjectError> {
    for dto in &file.entities {
        let Some(op) = &dto.operation else { continue };
        if !op.setup_work_offset_probe {
            continue;
        }
        match &op.params {
            ParamsDto::Probe(probe) if matches!(probe.set_wcs, Some(slot) if slot <= 5) => {}
            ParamsDto::Probe(_) => {
                return Err(corrupt(format!(
                    "'{}' is marked as a setup work-offset probe without a G54..G59 set_wcs",
                    dto.name
                )));
            }
            _ => {
                return Err(corrupt(format!(
                    "'{}' marks setup_work_offset_probe but is not a Probe operation",
                    dto.name
                )));
            }
        }
    }
    Ok(())
}
