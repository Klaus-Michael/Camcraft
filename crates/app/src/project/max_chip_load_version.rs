//! The conditional project file step of a tool's stated maximum chip load
//! (#6137 slice 1). Own design note: the conditional-step pattern of
//! `manual_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::manual_load_version::MANUAL_LOAD_PROJECT_VERSION;

/// v103 (#6137), conditional: a tool states `max_chip_load`. An older
/// reader accepts v102 and below and ignores the unknown key: it would drop
/// the limit, and a save from it would lose the limit without a word. It
/// must refuse the file by its version instead. Files without a stated
/// limit keep the version they had. A v103 file has the current
/// PROJECT_VERSION shape plus the key, and may also hold the records of
/// every earlier conditional step. The step stands above v102 (#7127), so
/// each reader of an earlier step refuses it.
pub const MAX_CHIP_LOAD_PROJECT_VERSION: u32 = 103;
const _: () = assert!(
    MAX_CHIP_LOAD_PROJECT_VERSION > MANUAL_LOAD_PROJECT_VERSION,
    "the maximum chip load step of #6137 must stand above every other conditional step"
);

/// The newer of `prev` and the v103 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if MAX_CHIP_LOAD_PROJECT_VERSION > prev { MAX_CHIP_LOAD_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step),
/// or v103 when a tool states a maximum chip load.
pub(super) fn written(below: u32, holds_chip_load: bool) -> u32 {
    if holds_chip_load { below.max(MAX_CHIP_LOAD_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v103 step adds `max_chip_load`
/// to the current project shape, so it reads natively. Each other version
/// passes through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == MAX_CHIP_LOAD_PROJECT_VERSION && MAX_CHIP_LOAD_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v103 is not the next ladder number. If PROJECT_VERSION moves, a v103 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v103 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v103 (#6137) reads as the v88 shape: map the maximum chip load step again when PROJECT_VERSION moves"
);
