//! The conditional project file step of a 2D Contour's stated tab
//! positions (#7882 slice 1). Own design note: the conditional-step pattern
//! of `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::max_chip_load_version::MAX_CHIP_LOAD_PROJECT_VERSION;
use super::{EntityDto, ParamsDto};

/// v104 (#7882), conditional: a 2D Contour states `picks.tabs`. An older
/// reader accepts v103 and below and ignores the unknown key: it would keep
/// the tab count and lay that many tabs evenly, at places nobody stated, and
/// post them without a word. It must refuse the file by its version
/// instead. Files without stated positions keep the version they had. A
/// v104 file has the current PROJECT_VERSION shape plus the key, and may
/// also hold the records of every earlier conditional step.
pub const CONTOUR_TAB_PROJECT_VERSION: u32 = 104;
const _: () = assert!(
    CONTOUR_TAB_PROJECT_VERSION > MAX_CHIP_LOAD_PROJECT_VERSION,
    "the contour tab position step of #7882 must stand above every other conditional step"
);

/// The newer of `prev` and the v104 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if CONTOUR_TAB_PROJECT_VERSION > prev { CONTOUR_TAB_PROJECT_VERSION } else { prev }
}

/// Does any 2D Contour of `entities` state a tab position?
pub(super) fn holds_tab_positions(entities: &[EntityDto]) -> bool {
    entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| matches!(&op.params, ParamsDto::Contour { picks, .. } if !picks.tabs.is_empty()))
}

/// The version a save writes: `below` (the version of every other step),
/// or v104 when a contour states a tab position.
pub(super) fn written(below: u32, holds_tabs: bool) -> u32 {
    if holds_tabs { below.max(CONTOUR_TAB_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v104 step adds `picks.tabs` to
/// the current project shape, so it reads natively. Each other version
/// passes through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == CONTOUR_TAB_PROJECT_VERSION && CONTOUR_TAB_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v104 is not the next ladder number. If PROJECT_VERSION moves, a v104 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v104 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v104 (#7882) reads as the v88 shape: map the contour tab position step again when PROJECT_VERSION moves"
);
