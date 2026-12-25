//! The overwrite guard of `cam.save` and the MCP tool `save_project`
//! (#3608): a save to the file that the document was loaded from or last
//! saved to is refused, by name, when that file on disk changed after this
//! session opened or saved it. A script or an agent has nobody to ask, so
//! the caller gives `overwrite: true` to replace the file. The window asks
//! instead (`ui::save_guard`).
//!
//! Provenance: our own refusal over the project file's disk stamp
//! (`project::DiskStamp`), decided by `project::save_document` (#6881).

use super::only_keys;

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The verb's options object (`{ overwrite?: boolean }`): whether the caller
/// replaces a file changed on disk. A bad option is refused even when there
/// is nothing to guard.
pub(super) fn overwrite(options: Option<&Value>) -> Result<bool, String> {
    let given: BTreeMap<String, Value> = match options {
        None | Some(Value::Null) => BTreeMap::new(),
        Some(v) => only_keys(v, &["overwrite"])?,
    };
    match given.get("overwrite") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(format!("\"overwrite\" must be true or false, got {other}")),
    }
}

/// The refusal of a save over a file changed on disk, with the override
/// that a script or an agent gives (the app's `project::save_document`
/// decides; this is the wording).
pub(super) fn changed_refusal(path: &Path) -> String {
    format!(
        "{}: the file on disk changed after this session opened or saved it; nothing was written. \
         Save to a different path, or give overwrite: true to replace the file",
        path.display()
    )
}
