//! The sealed field getters of `ImportModel` (#8093, stage 1b of #6897):
//! the fields are private, and every read site outside the defining module
//! goes through these getters. The child-module pattern is
//! `update_model/stock_restore.rs` (stage 1a of #6897); the getters live
//! here so `import_model.rs` keeps its place under the 400-line rule.
//! Provenance: our own command law; no HSMWorks material consulted.

use super::ImportModel;

impl ImportModel {
    /// The name the model entity is spawned under.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The imported mesh.
    pub fn mesh(&self) -> &crate::geometry::Mesh {
        &self.mesh
    }

    /// The chord error of a mesh imported coarser than the STEP importer
    /// promises (#864); `None` at full fidelity.
    pub fn coarse_mm(&self) -> Option<f64> {
        self.coarse_mm
    }

    /// Whether only the file tolerance required the coarser chord.
    pub fn file_tolerance(&self) -> bool {
        self.file_tolerance
    }

    /// The import cause of a coarser chord (#4670).
    pub fn coarse_cause(&self) -> crate::schema::CoarseCause {
        self.coarse_cause
    }

    /// The STEP facet budget the mesh was made under when it is not the
    /// default (#1054); `None` for the default and for STL/OBJ.
    pub fn facet_budget(&self) -> Option<u64> {
        self.facet_budget
    }

    /// What the importer changed on the way (`import::Graded::notes`), for
    /// the caller to say: the MCP result and the status line.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The hole of a STEP closed shell that meshes open (#1610); `None`
    /// for a whole mesh.
    pub fn hole(&self) -> Option<&str> {
        self.hole.as_deref()
    }

    /// The raw STEP text kept on entities imported from STEP (#744).
    pub fn step_source(&self) -> Option<&str> {
        self.step_source.as_deref()
    }

    /// The file the mesh was read from and its SHA-256 (#2463); `None` for
    /// a mesh handed in or a browser pick.
    pub fn source(&self) -> Option<&crate::schema::ModelSource> {
        self.source.as_ref()
    }

    /// SolidCraft's face names over the facets of a `.sc` design (#3915);
    /// `None` otherwise. The record is handed over by an `Arc` clone.
    pub fn source_faces(&self) -> Option<std::sync::Arc<crate::geometry::source_faces::SourceFaces>> {
        self.source_faces.clone()
    }

    /// The B-rep faces and edges behind a STEP model's facets (#6594);
    /// `None` otherwise. The table is handed over by an `Arc` clone.
    pub fn brep_faces(&self) -> Option<std::sync::Arc<crate::geometry::brep_faces::BrepFaces>> {
        self.brep_faces.clone()
    }

    /// The modeled threads of a STEP file (#6374), a record only; `None`
    /// otherwise. The record is handed over by an `Arc` clone.
    pub fn threads(&self) -> Option<std::sync::Arc<crate::modeled_threads::ThreadRecord>> {
        self.threads.clone()
    }
}