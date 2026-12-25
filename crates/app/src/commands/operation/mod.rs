//! Operation commands: create, edit, delete, generate, and clear the generated path.
//!
//! `GenerateOperation` is where this layer's central design choice lives:
//! generation runs in the constructor, while the world is being read
//! anyway and errors can still refuse the command (validate early). The
//! resulting path, warnings and stamp become plain fields, so `apply` and
//! `invert` are pure component writes - an undo of an unrelated edit and
//! a redo of the generation replay the identical bytes, no re-run.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

mod clear;
mod create;
mod do_not_touch;
mod edit;
mod edit_links;
mod field_refusal;
mod gates;
mod gates_heights;
mod generate;
mod geometry;
mod spindle_gate;
mod meta;
mod pick_filter;
// #6883: the params patch of the create and edit doors.
pub(crate) mod params_patch;
mod recipe;
mod record_failure;
mod regenerate;
mod regenerate_program;
mod setup_order;

pub(in crate::commands) use create::append_position;
pub(in crate::commands) use gates::sketch_gate;
pub use clear::ClearToolpath;
pub use create::{CreateOperation, DeleteOperation, PasteOperation};
pub use do_not_touch::SetOperationDoNotTouch;
pub use edit::{ChangeOperationKind, EditOperationParams};
pub use edit_links::EditOperationLinks;
pub use generate::{GenerateOperation, StagedGeneration};
pub use regenerate::{FinishedRound, RegenerateAll, RegenerateBatch, RegenerateRound};
pub use regenerate_program::{FinishedProgramRound, ProgramBatch, ProgramRound, RegenerateProgram};
pub use geometry::SetOperationGeometry;
pub use pick_filter::PickFilter;
pub(crate) use geometry::valid_pick;
pub use record_failure::{record_refusal, GenRead, RecordGenerationFailure};
pub use meta::{MarkOperationReviewed, RenameOperation, ReorderOperation};
pub use recipe::ApplyCutRecipe;
pub use setup_order::ReorderSetup;
