//! One Open and one Save of a project document (#6881) for every front
//! end: the window's File > Open and Save, the MCP tools `open_project` and
//! `save_project`, and the script verbs `cam.load` and `cam.save` (which
//! the CLI's `script` and `process` run). The steps are here once; each
//! front end keeps only its prompts and its wording (the window's
//! unsaved-changes and Overwrite prompts, a script's `overwrite` option).
//!
//! Provenance: our own design over this crate's project file, command
//! history and disk stamp.

use std::fmt;
use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use super::{DiskStamp, ProjectError};
use crate::commands::History;

/// The document a front end holds, lent to [`install_document`] and
/// [`save_document`]: the world, its undo history, the project file it
/// came from or was last saved to, the read-only mark (#3609) and the disk
/// stamp of that file (#3608).
pub struct DocumentSlots<'a> {
    pub world: &'a mut World,
    pub history: &'a mut History,
    pub path: &'a mut Option<PathBuf>,
    pub read_only: &'a mut bool,
    pub stamp: &'a mut Option<DiskStamp>,
}

/// A project read in isolation, not yet the document: a refused read
/// leaves the current document, its history and its file untouched.
#[must_use]
pub struct LoadedDocument {
    world: World,
    notes: Vec<String>,
    path: Option<PathBuf>,
    stamp: Option<DiskStamp>,
}

impl LoadedDocument {
    /// What a migration changed that the user should hear about (#342).
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// File > New's document (#6880): the app's one blank
    /// ([`crate::world::blank_document`]), with no file and no notes. Nothing
    /// carries over from the previous document: the user's preferences live
    /// in the session (#6893), not in a world.
    pub fn blank() -> Self {
        Self {
            world: crate::world::blank_document(),
            notes: Vec::new(),
            path: None,
            stamp: None,
        }
    }
}

/// Read the project file `path` into a fresh world. The file is stamped
/// before the read, so a write during the load is caught at the next save.
pub fn load_document_path(path: &Path) -> Result<LoadedDocument, ProjectError> {
    let world = crate::world::new_world();
    let stamp = DiskStamp::of(path);
    let notes = super::load_noted(&world, path)?;
    Ok(LoadedDocument {
        world,
        notes,
        path: Some(path.to_path_buf()),
        stamp,
    })
}

/// Read project text that has no file (a browser upload, #1613). The
/// document has no path afterwards, so a save asks where.
pub fn load_document_text(text: &str) -> Result<LoadedDocument, ProjectError> {
    let world = crate::world::new_world();
    let notes = super::open_noted(&world, text)?;
    Ok(LoadedDocument {
        world,
        notes,
        path: None,
        stamp: None,
    })
}

/// Make `loaded` the document: the replaced document's named entities are
/// released; the undo history starts again, clean (M1.2, #107); the file,
/// its stamp and a cleared read-only mark follow the new document; and no
/// kept answer names the old meshes (#6629). The user's preferences (theme,
/// colour-vision remap, #877) live in the session (#6893), not in a world:
/// nothing carries over between two documents.
pub fn install_document(slots: DocumentSlots<'_>, loaded: LoadedDocument) {
    let old = std::mem::replace(slots.world, loaded.world);
    crate::model::clear_named(&old);
    drop(old);
    slots.history.clear();
    *slots.path = loaded.path;
    *slots.read_only = false;
    *slots.stamp = loaded.stamp;
    crate::world::forget_closed_document();
}

/// Why a save wrote nothing.
#[derive(Debug)]
pub enum SaveError {
    /// The document is open read-only from the target file (#3609); the
    /// text names the file.
    ReadOnly(String),
    /// The target is the document's own file, and that file on disk changed
    /// after the document was opened or saved (#3608). The front end asks
    /// (the window) or names its override (`overwrite: true`).
    ChangedOnDisk(PathBuf),
    /// The write itself failed (a missing folder, a file that cannot be written).
    Write(ProjectError),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly(why) => f.write_str(why),
            Self::ChangedOnDisk(path) => write!(
                f,
                "{}: the file on disk changed after this document was opened or saved; nothing was written",
                path.display()
            ),
            Self::Write(err) => write!(f, "{err}"),
        }
    }
}

/// A save that wrote the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    /// Relative model links written again for the new folder (#3691), one
    /// history step.
    pub rebased: usize,
}

/// Write the document to `target`: refused over a file open read-only, and
/// over its own file changed on disk unless `overwrite`. A save into another
/// folder keeps relative model links on their files (#3691). After the
/// write the history is clean at this point (#107), the file is stamped
/// again, it becomes the document's file, and read-only ends.
pub fn save_document(
    slots: DocumentSlots<'_>,
    target: &Path,
    overwrite: bool,
) -> Result<Saved, SaveError> {
    super::refuse_read_only_save(slots.path.as_deref(), *slots.read_only, target)
        .map_err(SaveError::ReadOnly)?;
    if !overwrite
        && slots
            .stamp
            .as_ref()
            .is_some_and(|stamp| stamp.changed(target))
    {
        tracing::warn!(file = %crate::logging::file_name(target), "project not saved: changed on disk");
        return Err(SaveError::ChangedOnDisk(target.to_path_buf()));
    }
    let (saved, rebased) = crate::commands::model_link_rebase::save_rebased(
        slots.world,
        slots.history,
        slots.path.as_deref(),
        target,
        |w| super::save(w, target),
    );
    saved.map_err(SaveError::Write)?;
    slots.history.mark_clean();
    *slots.stamp = DiskStamp::of(target);
    *slots.path = Some(target.to_path_buf());
    *slots.read_only = false;
    Ok(Saved { rebased })
}
