//! ImportModel: parse a mesh file at construction time, spawn a named model
//! entity on apply, remove it on invert.

use std::path::Path;

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::geometry::import::{self, native, step_budget};
use crate::geometry::Mesh;
use crate::model;
use crate::units::Unit;

mod getters;
mod preflight;

pub struct ImportModel {
    name: String,
    mesh: Mesh,
    /// The chord error of a mesh imported coarser than the STEP importer
    /// promises (#864); `None` at full fidelity. It lands with the mesh.
    coarse_mm: Option<f64>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    /// The STEP facet budget the mesh was made under when it is not the
    /// default (#1054); `None` for the default and for STL/OBJ. It lands
    /// with the mesh, so the model says how to import it again.
    facet_budget: Option<u64>,
    /// What the importer changed on the way (`import::Graded::notes`), for
    /// the caller to say: the MCP result and the status line. Not part of
    /// the document; empty for a mesh handed in.
    notes: Vec<String>,
    /// The hole of a STEP closed shell that meshes open (#1610,
    /// `import::Graded::open`): the model lands incomplete, every
    /// operation on it refused at the post by name. `None` for a whole mesh.
    hole: Option<String>,
    /// Raw STEP text kept on entities imported from STEP (#744).
    step_source: Option<String>,
    /// The file the mesh was read from and its SHA-256 (#2463): the link
    /// the UI checks while the project is open. `None` for a mesh handed
    /// in or a browser pick, which have no file to check again.
    source: Option<crate::schema::ModelSource>,
    /// SolidCraft's face names over the facets of a `.sc` design (#3915,
    /// `import::Graded::source_faces`). `None` otherwise.
    source_faces: Option<std::sync::Arc<crate::geometry::source_faces::SourceFaces>>,
    /// The B-rep faces and edges behind a STEP model's facets (#6594,
    /// `import::Graded::brep_faces`). `None` otherwise.
    brep_faces: Option<std::sync::Arc<crate::geometry::brep_faces::BrepFaces>>,
    /// The modeled threads of a STEP file (#6374, `import::Graded::threads`),
    /// matched to the tables at landing. A record only. `None` otherwise.
    threads: Option<std::sync::Arc<crate::modeled_threads::ThreadRecord>>,
}

impl ImportModel {
    /// Parse + validate now; a corrupt file is a construction error and
    /// never reaches the history.
    pub fn new(path: &Path) -> Result<Self, CommandError> {
        Self::within(path, None)
    }

    /// [`ImportModel::new`] with a STEP facet budget (#1054); `None` is the
    /// default. A budget outside `step_budget`'s bounds, or one given for a
    /// file that is not STEP (its mesh is the file; nothing would honour
    /// it), is refused by name here, before any parsing.
    pub fn within(path: &Path, facet_budget: Option<u64>) -> Result<Self, CommandError> {
        Self::within_in(path, facet_budget, None)
    }

    /// #5955: [`ImportModel::within_in`] that stops when `stop` is set: a
    /// STEP or Solidcraft read is cancelled at the kernel's next
    /// cancellation point and refused. A read with no such point (STL,
    /// OBJ) runs to its end; the caller discards its result.
    pub fn within_in_stoppable(
        path: &Path,
        facet_budget: Option<u64>,
        units: Option<Unit>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Self, CommandError> {
        // The browser build has no kernel read to stop (and no worker
        // thread); its import is refused or lands as `within_in` says.
        #[cfg(target_arch = "wasm32")]
        {
            let _ = stop;
            Self::within_in(path, facet_budget, units)
        }
        #[cfg(not(target_arch = "wasm32"))]
        camcraft_geometry::with_user_stop(stop, || Self::within_in(path, facet_budget, units))
    }

    /// [`ImportModel::within`] with the caller's length unit for a STEP
    /// file that states none (#1874). A STEP file that states no unit, with
    /// `None` here, is refused (`ImportError::StepUnitsMissing`): the model
    /// is never read in a guessed unit. A file that states its own unit
    /// keeps it, and the note says that the given unit is not used. A unit
    /// given for a file that is not STEP is refused by name, before any
    /// parsing, as a facet budget is.
    pub fn within_in(path: &Path, facet_budget: Option<u64>, units: Option<Unit>) -> Result<Self, CommandError> {
        let budget = preflight::checked_budget(path, facet_budget)?;
        preflight::checked_units(path, units)?;
        // #1873: a qualified native file is converted to STEP first. The
        // converter reads the file itself, so its digest is read once more
        // after the conversion (the #2463 two-read link): a file that
        // changes in between records the newer digest, and the next change
        // imports again. An unreadable file records no link.
        if native::route(path) == native::Route::Converted {
            let graded = preflight::converted(path, budget, units)?;
            let mut cmd = Self::graded(path, graded, facet_budget);
            cmd.source = crate::model_source::read(path).ok();
            return Ok(cmd);
        }
        // #2689: one read - the link records the digest of the very bytes
        // the parse used, so a file that changes during the import is seen
        // as changed by the next check and imported again.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (graded, sha256) = import::load_model_open_sourced(path, budget, units)?;
            let mut cmd = Self::graded(path, graded, facet_budget);
            cmd.source = Some(crate::schema::ModelSource { path: path.to_string_lossy().into_owned(), sha256, base: None });
            Ok(cmd)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let graded = import::load_model_open_in(path, budget, units)?;
            Ok(Self::graded(path, graded, facet_budget))
        }
    }

    /// [`ImportModel::within`] over bytes already in hand, named by the
    /// file they came from (#31): a browser's file picker hands over a
    /// name and its contents, never a path the importer could open. The
    /// same laws run - IGES and an unknown extension refused by name, the
    /// file-size cap, the STEP budget's bounds, the finite-mesh gate - so
    /// a picked file lands exactly as the same file opened from disk.
    /// A qualified native format (#1873) is refused by name: the external
    /// converter reads a file on disk, and bytes in hand have none (in the
    /// browser, #1876, the refusal names the desktop app as the way out).
    pub fn from_bytes(file_name: &str, data: &[u8], facet_budget: Option<u64>) -> Result<Self, CommandError> {
        Self::from_bytes_in(file_name, data, facet_budget, None)
    }

    /// [`ImportModel::from_bytes`] with the caller's length unit for a STEP
    /// file that states none (#1874), as [`ImportModel::within_in`].
    pub fn from_bytes_in(file_name: &str, data: &[u8], facet_budget: Option<u64>, units: Option<Unit>) -> Result<Self, CommandError> {
        let path = Path::new(file_name);
        let budget = preflight::checked_budget(path, facet_budget)?;
        preflight::checked_units(path, units)?;
        if native::route(path) == native::Route::Converted {
            return Err(CommandError::Needs(preflight::no_converter(path)));
        }
        let format = import::format_from_path(path)?;
        if u64::try_from(data.len()).unwrap_or(u64::MAX) > import::MAX_FILE_BYTES {
            return Err(import::ImportError::TooLarge.into());
        }
        let graded = import::parse_model_open_in(data, format, budget, units)?;
        Ok(Self::graded(path, graded, facet_budget))
    }

    /// The command for a graded mesh, named by its file's stem.
    fn graded(path: &Path, graded: import::Graded, facet_budget: Option<u64>) -> Self {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_string();
        // #1610: a mesh with a hole is of unknown fidelity, on every path
        // its chord rides (an update, a fixture, a stock copy).
        let coarse = if graded.open.is_some() { Some(crate::model_fidelity::UNKNOWN_MM) } else { graded.coarse_mm };
        let mut cmd = Self::from_mesh(&name, graded.mesh).with_fidelity(coarse);
        cmd.file_tolerance = graded.file_tolerance;
        cmd.facet_budget = step_budget::recorded(facet_budget);
        cmd.notes = graded.notes;
        cmd.hole = graded.open;
        cmd.step_source = graded.step_source;
        cmd.source_faces = graded.source_faces;
        cmd.brep_faces = graded.brep_faces;
        cmd.threads = graded.threads.map(|scan| std::sync::Arc::new(crate::modeled_threads::ThreadRecord::of_scan(&scan)));
        cmd
    }

    pub fn from_mesh(name: &str, mesh: Mesh) -> Self {
        ImportModel {
            name: name.to_string(),
            mesh,
            coarse_mm: None,
            file_tolerance: false,
            coarse_cause: crate::schema::CoarseCause::General,
            facet_budget: None,
            notes: Vec::new(),
            hole: None,
            step_source: None,
            source: None,
            source_faces: None,
            brep_faces: None,
            threads: None,
        }
    }

    /// The same import under another name - mesh and fidelity together.
    #[must_use]
    pub fn renamed(self, name: &str) -> Self {
        ImportModel { name: name.to_string(), ..self }
    }

    /// Record that only the file tolerance required a coarser chord.
    #[must_use]
    pub fn with_file_tolerance(mut self, file_tolerance: bool) -> Self {
        self.file_tolerance = file_tolerance;
        self
    }

    /// Record the import cause of a coarser chord (#4670).
    #[must_use]
    pub fn with_coarse_cause(mut self, coarse_cause: crate::schema::CoarseCause) -> Self {
        self.coarse_cause = coarse_cause;
        self
    }

    /// State the fidelity the mesh was imported at (#864).
    #[must_use]
    pub fn with_fidelity(mut self, coarse_mm: Option<f64>) -> Self {
        self.coarse_mm = coarse_mm;
        self.file_tolerance = false;
        self.coarse_cause = crate::schema::CoarseCause::General;
        self
    }

    /// State the hole of a STEP closed shell that meshes open (#1610);
    /// unstated, the mesh is whole.
    #[must_use]
    pub fn with_hole(mut self, hole: Option<String>) -> Self {
        self.hole = hole;
        self
    }

    /// State the STEP facet budget the mesh was made under (#1054);
    /// `None` is the default.
    #[must_use]
    pub fn with_facet_budget(mut self, facet_budget: Option<u64>) -> Self {
        self.facet_budget = facet_budget;
        self
    }

    /// Attach or clear the raw STEP source for STEP-imported geometry (#744).
    #[must_use]
    pub fn with_step_source(mut self, step_source: Option<String>) -> Self {
        self.step_source = step_source;
        self
    }

    /// Record the file the mesh was read from (#2463); unstated, the model
    /// is unlinked.
    #[must_use]
    pub fn with_source(mut self, source: Option<crate::schema::ModelSource>) -> Self {
        self.source = source;
        self
    }

    /// Record SolidCraft's face names over the mesh (#3915); unstated, the
    /// model carries no names.
    #[must_use]
    pub fn with_source_faces(
        mut self,
        source_faces: Option<std::sync::Arc<crate::geometry::source_faces::SourceFaces>>,
    ) -> Self {
        self.source_faces = source_faces;
        self
    }

    /// Record the B-rep face table of the mesh (#6594); unstated, the model
    /// carries no table.
    #[must_use]
    pub fn with_brep_faces(
        mut self,
        brep_faces: Option<std::sync::Arc<crate::geometry::brep_faces::BrepFaces>>,
    ) -> Self {
        self.brep_faces = brep_faces;
        self
    }

    /// Attach the modeled threads a STEP scan found (#6374); unstated, the
    /// model carries no record.
    #[must_use]
    pub fn with_threads(
        mut self,
        threads: Option<std::sync::Arc<crate::modeled_threads::ThreadRecord>>,
    ) -> Self {
        self.threads = threads;
        self
    }
}

impl Command for ImportModel {
    fn apply(&self, world: &World) {
        if model::find_by_name(world, &self.name).is_some() {
            // A redo path: the entity was deleted out from under us or this
            // exact apply is replaying; make it idempotent by re-finding.
            // Fresh-conflict protection lives at construction sites, not
            // here, because construction cannot see the world.
            return;
        }
        let entity = model::spawn(world, &self.name);
        model::set_facets(world, &entity, self.mesh.facets.clone());
        // The first geometry landing is revision 1 (M3.1); UpdateModel
        // counts from there. ImportModel only ever spawns - a same-named
        // re-import is routed to UpdateModel by the caller, never here.
        model::set_rev(world, &entity, 1);
        crate::mesh_solids::set(world, &entity, self.mesh.solid_ranges());
        crate::model_fidelity::set_with_reason(world, &entity, self.coarse_mm, self.file_tolerance, self.coarse_cause);
        crate::model_fidelity::set_budget(world, &entity, self.facet_budget);
        crate::mesh_open::set(world, &entity, self.hole.as_deref());
        crate::step_source::set(world, &entity, self.step_source.as_deref());
        crate::model_source::set(world, &entity, self.source.as_ref());
        crate::source_faces::set(world, &entity, self.source_faces.as_ref());
        crate::brep_faces::set_read(world, &entity, self.brep_faces.as_ref());
        crate::modeled_threads::set(world, &entity, self.threads.as_ref());
    }

    fn invert(&self, world: &World) {
        // Invert is name-keyed, not handle-keyed: after any interleaving of
        // undo/redo the entity to remove is the one that carries this name.
        // Finding nothing (a logic bug elsewhere) must no-op, not crash.
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    /// #1876: on the desktop, bytes in hand of a qualified native file are
    /// refused with the desktop's own reason; the browser's wording ("in
    /// the browser") is for the browser build only.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_refusal_says_a_file_on_disk() {
        let text = preflight::no_converter(Path::new("Bracket.SLDPRT"));
        assert!(text.contains(".sldprt") && text.contains("a file on disk"), "{text}");
        assert!(!text.contains("in the browser"), "{text}");
    }
}
