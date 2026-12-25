//! Project save text and atomic file replacement.
//!
//! Provenance: our own `.camproj` JSON and standard same-folder atomic
//! replace semantics.

use super::*;

/// The project file's text, exactly what [`save`] writes (#1431): the
/// browser build hands it to a download instead of a path.
pub fn save_text(world: &World) -> Result<String, ProjectError> {
    let mut file = super::wire::collect(world);
    for dto in &file.entities {
        super::validate::validate_kind(dto, dto.kind.unwrap_or(EntityKind::Model))?;
    }
    super::validate_spindle::validate_ops(&file.entities)?; // #5172
    super::model_group_dto::validate_members(&file.entities)?;
    super::shared_geometry_dto::validate_all(&file.entities)?; // #5985
    super::cache_codec::compress_file(&mut file)?;
    serde_json::to_string_pretty(&file).map_err(|error| {
        tracing::warn!("project not saved: {error}");
        corrupt(error.to_string())
    })
}

/// Write the project to `path` through a temp file in the same folder and
/// a rename, so a save that fails keeps the old file whole and no other
/// program reads half a project. A missing folder and a project file that
/// this process cannot write are refused, as the plain write that this
/// replaces refused them.
pub fn save(world: &World, path: &Path) -> Result<(), ProjectError> {
    let text = save_text(world)?;
    if let Err(error) = write_project(path, &text, crate::data_dir::MAX_PROJECT_BYTES) {
        tracing::warn!(file = %crate::logging::file_name(path), "project not saved: {error}");
        return Err(error.into());
    }
    tracing::info!(file = %crate::logging::file_name(path), bytes = text.len(), "project saved");
    Ok(())
}

/// The checks and the atomic write of [`save`]. The shared writer creates
/// a missing folder and, on Linux and macOS, its rename replaces any file
/// that the folder allows, a read-only one included: a project save does
/// neither, so both are checked first. A text over `max_bytes`, the limit
/// of [`load_noted`], is refused before the old file is touched (#8341).
fn write_project(path: &Path, text: &str, max_bytes: u64) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    crate::data_dir::check_written_size(path, text.len(), max_bytes)?;
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if !folder.is_dir() {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("folder {} does not exist", folder.display()),
        ));
    }
    if std::fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly()) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{} is read-only", path.display()),
        ));
    }
    // The mode alone does not say that this process may write the file.
    // On Unix a file that another user owns can have mode 0644 and still
    // refuse a write with EACCES; `rename(2)` would replace it, because
    // the rename needs write permission on the folder only. Open the file
    // for writing, as the plain write that this save replaces did, with
    // no truncate and no create. A path that does not exist is made by
    // the temp file and the rename.
    let unwritable = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .is_err_and(|error| error.kind() != ErrorKind::NotFound);
    if unwritable {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{} is read-only", path.display()),
        ));
    }
    crate::machine::store::write_atomic(path, text).map_err(|error| match error {
        crate::machine::store::SaveError::Io(why) => Error::other(why),
        other => Error::other(other.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::write_project;

    /// #8341: a project that would not open again never replaces the old one.
    #[test]
    fn a_project_over_the_read_limit_keeps_the_old_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("job.camproj");
        write_project(&path, "12345678", 8).expect("a text at the limit is written");
        let err = write_project(&path, "123456789", 8).expect_err("one byte over").to_string();
        assert!(err.contains("job.camproj") && err.contains("8 byte limit"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).expect("old file"), "12345678");
    }
}
