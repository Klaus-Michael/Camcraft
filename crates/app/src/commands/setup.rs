//! Setup commands: create, activate, and move operations
//! between setups (M3.2 stage A).
//!
//! Provenance: our own design; one clamping = one datum system is
//! standard machine-shop practice, specced from general machining
//! knowledge - no vendor implementation inspected. Like every sibling
//! here, construction reads the world, validates, and snapshots; `apply`
//! and `invert` are pure writes, so undo/redo replay bytes and never
//! re-derive.
//!
//! ## The laws these commands keep
//!
//! - **Materialization, never renaming.** Creating the first setup on a
//!   document that has none points it at the existing `Stock`/`G54`
//!   entities ([`crate::setup`]'s implicit-setup law). Nothing is
//!   renamed: every cached stamp, path and saved file predating setups
//!   keeps resolving, byte for byte.
//! - **Datum transfer = clone, not alias.** Transferring a datum copies
//!   the source setup's stock (parameters, placement, facets) and its
//!   WCS placement into the new setup's OWN entities (#342: one WCS). A shop then
//!   re-places the copy to describe the re-clamp - placement IS the
//!   flip (M3.3 adds the rotated form). `datum_from` records where the
//!   clone came from; it is sheet provenance, inert for every stamp.
//! - **A setup with operations is not deletable.** [`DeleteSetup`]
//!   refuses while any operation belongs to it ([`crate::setup::belongs`],
//!   by declaration or by the first/implicit position), naming the
//!   operation. Furniture the setup alone owns goes with it; names the
//!   legacy world or another setup also points at stay. A setup another
//!   is placed relative to (#316) is refused the same way, naming it.
//! - **Activation is inert data** (AGENTS.md, M1.6): which setup is
//!   ACTIVE changes no path, no stamp, no staleness - it only decides
//!   where NEW things join. Commands write the singleton; readers
//!   (`setup::active`) fall back to the first setup when it names
//!   nothing that exists.
//! - **Moving an operation between setups keeps its stamp.** The
//!   digest covers the RESOLVED heights and the stock's identity, so
//!   the machinery that already exists says Ok when the two setups
//!   place their stock identically, and Stale when they do not - no
//!   forced invalidation either way.

use camcraft_tools::tool_name::{Named, refusal_of};
use flecs_ecs::prelude::World;

pub mod guide;
pub use super::setup_delete::DeleteSetup;
#[path = "setup_op.rs"]
mod setup_op;
pub use setup_op::SetOperationSetup;

use crate::commands::{Command, CommandError, LoadMachine, SetSetupMachine};
use crate::geometry::Triangle;
use crate::machine::library::{self, MachineSource};
use crate::model;
use crate::schema::{Location, SetupDef, StockDef, Wcs, STOCK_NAME, LEGACY_WCS_NAMES};
use crate::setup;
use crate::stock::StockShape;

/// A setup's stock as the transfer copies it: entity name, parameters,
/// placement, and the local facets a `FromModel` stock mirrors.
pub(super) struct StockSnap {
    pub(super) name: String,
    pub(super) shape: StockShape,
    pub(super) location: Location,
    pub(super) facets: std::sync::Arc<[Triangle]>,
    /// The stock's own reduced-fidelity flag (#1056): a clone of a coarse
    /// copy is as coarse as the copy, and an undone delete restores it.
    pub(super) coarse_mm: Option<f64>,
    pub(super) file_tolerance: bool,
    pub(super) coarse_cause: crate::schema::CoarseCause,
    /// #1700: the copy's hole when its model was imported incomplete,
    /// carried with the flag.
    pub(super) hole: Option<String>,
    /// #2015: the stock's workpiece material, cloned and restored with it.
    pub(super) material: Option<crate::tools::WorkMaterial>,
}

/// Create a setup, optionally transferring a datum: cloning the named
/// source setup's stock and WCS placement into the new setup's own
/// entities. With no source the new setup starts with empty
/// furniture (lazily spawned by `SetStock`/`SetWcsOrigin` when used).
pub struct CreateSetup {
    name: String,
    def: SetupDef,
    /// Furniture the datum transfer clones in (owned names only - the
    /// materialization case clones nothing; it points at what exists).
    stock: Option<StockSnap>,
    /// The cloned WCS: name, placement and (#1720) flipped axes - the
    /// datum transfer keeps the frame as it is, a flip included.
    wcs: Option<(String, Location, [bool; 3])>,
    /// The active setup before this command, restored by its inverse.
    prev_active: Option<String>,
    /// #6132: document-level work offset adopted when materializing the first setup.
    prev_doc_work_offset: Option<usize>,
    materializing: bool,
    /// The first setup uses the document mount, like a manual catalogue pick.
    document_mount: Option<Box<LoadMachine>>,
}

/// What happened when a setup was offered the user's default machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultMachineOutcome {
    Kept,
    Applied,
    SkippedExistingOperations,
}

impl CreateSetup {
    /// `name` defaults to the next free `SetupN`. `datum_from` names an
    /// existing setup to clone; `None` means a fresh, empty context -
    /// except on a document with no setups at all, where creation is by
    /// law the MATERIALIZATION and points at the legacy entities.
    pub fn new(
        world: &World,
        name: Option<&str>,
        datum_from: Option<&str>,
    ) -> Result<Self, CommandError> {
        let name = match name {
            Some(n) => {
                if n.trim().is_empty() {
                    return Err(CommandError::Invalid("setup name must not be empty".into()));
                }
                if let Some(why) = refusal_of(Named::Setup, n) {
                    return Err(CommandError::Invalid(why));
                }
                if n.contains('/') {
                    return Err(CommandError::Invalid(
                        "a setup name must not contain '/' - names with '/' are reserved for a setup's own stock and work offset".into(),
                    ));
                }
                n.to_string()
            }
            None => setup::next_setup_name(world).ok_or_else(|| {
                CommandError::Invalid("no free SetupN name - this document is out of setups".into())
            })?,
        };
        if !model::name_is_free(world, &name) {
            return Err(CommandError::NameConflict(name.clone()));
        }
        if STOCK_NAME == name || LEGACY_WCS_NAMES.contains(&name.as_str()) {
            return Err(CommandError::Invalid(format!(
                "'{name}' is a name reserved for a setup's stock and work offsets"
            )));
        }
        let materializing = setup::names(world).is_empty();
        if materializing && datum_from.is_some() {
            return Err(CommandError::Invalid(
                "there is nothing to transfer a datum from yet".into(),
            ));
        }
        let order = setup::next_order(world).ok_or_else(|| {
            CommandError::Invalid("cannot create setup: setup order is exhausted".into())
        })?;
        let prev_doc_work_offset = if materializing {
            setup::document_work_offset(world)
        } else {
            None
        };
        let def = if materializing {
            SetupDef {
                stock: STOCK_NAME.to_string(),
                wcs: LEGACY_WCS_NAMES[0].to_string(),
                datum_from: String::new(),
                work_offset: prev_doc_work_offset,
                part_alignment: None,
                machine: None,
                post: None, post_source: Default::default(),
                relative_to: None,
                stock_source: None,
                post_options: None,
                post_properties: None,
                nose_to_axis: None,
                workholding_max_rpm: None,
                sheet_job: None,
                part_in_spindle: None,
                trunnion_pivot: None,
                work_datum: None,
                wcs_from_pivot: None,
                // #3447: the program order is the creation order.
                order: Some(order),
            }
        } else {
            SetupDef {
                stock: format!("{name}/Stock"),
                wcs: format!("{name}/{}", setup::WCS_SUFFIX),
                datum_from: datum_from.unwrap_or("").to_string(),
                // The datum transfer carries the source's work-offset
                // label with its WCS (#196): the word is part of the
                // datum system being cloned.
                work_offset: datum_from.and_then(|f| setup::work_offset(world, f)),
                // #326: the cloned stock and offsets sit in the source's
                // part frame, so the part alignment rides the transfer.
                part_alignment: datum_from.and_then(|f| crate::setup_align::stored(world, f)),
                // #343: a datum transfer is the same clamping system moved
                // to a new setup - it keeps the source's machine and post.
                machine: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.machine),
                post: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.post), post_source: datum_from.and_then(|f| setup::def_of(world, f)).map(|d| d.post_source).unwrap_or_default(),
                // #316: a datum transfer starts in the source's frame (the
                // transform between them is the identity) but links nothing:
                // the clone does not follow the source's later edits.
                relative_to: None,
                // #320: a new setup takes the default stock source.
                stock_source: None,
                // #389: the post's options ride the post (#343's transfer).
                post_options: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.post_options),
                post_properties: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.post_properties),
                // #821: the stated nose figure rides the machine (#343's
                // transfer: the same clamping system).
                nose_to_axis: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.nose_to_axis),
                // #1031: the same clamping system keeps its chuck's rating -
                // dropping a limit would silently lift a safety ceiling.
                workholding_max_rpm: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.workholding_max_rpm),
                // #3070: a new setup holds other stock - the sheet job's
                // numbers do not describe it.
                sheet_job: None,
                part_in_spindle: None,
                // #3592: the trunnion mount rides the machine with the
                // datum transfer (the same clamping system, the same G54).
                trunnion_pivot: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.trunnion_pivot),
                work_datum: datum_from.and_then(|f| setup::def_of(world, f)).and_then(|d| d.work_datum),
                // #5455: a new clamping states its own WCS-from-pivot figure.
                wcs_from_pivot: None,
                // #3447: a setup added later posts later, whatever its name.
                order: Some(order),
            }
        };
        for child in [&def.stock, &def.wcs] {
            if model::find_by_name(world, child).is_none() && !model::name_is_free(world, child) {
                return Err(CommandError::NameConflict(child.clone()));
            }
        }
        let mut stock = None;
        let mut wcs = None;
        if let Some(from) = datum_from {
            if !setup::exists(world, from) {
                return Err(CommandError::NotFound(from.to_string()));
            }
            if let Some((entity, shape)) = setup::stock_entity(world, Some(from))
                .and_then(|e| model::stock_def_of(world, &e).map(|s| (e, s)))
            {
                stock = Some(StockSnap {
                    name: format!("{name}/Stock"),
                    shape,
                    location: model::transform_of(world, &entity).unwrap_or_default(),
                    facets: model::facets_of(world, &entity).unwrap_or_default(),
                    coarse_mm: crate::model_fidelity::chord_of(world, &entity),
                    file_tolerance: crate::model_fidelity::file_tolerance_of(world, &entity),
                    coarse_cause: crate::model_fidelity::cause_of(world, &entity),
                    hole: crate::mesh_open::hole_of(world, &entity),
                    material: crate::stock_material::of_entity(world, &entity),
                });
            }
            if let Some((loc, flip)) = setup::wcs_entity(world, Some(from)).and_then(|entity| {
                model::transform_of(world, &entity).map(|l| (l, crate::setup_wcs_flip::of_entity(world, &entity)))
            }) {
                wcs = Some((def.wcs.clone(), loc, flip));
            }
        }
        Ok(CreateSetup {
            name,
            def,
            stock,
            wcs,
            prev_active: setup::stored_active(world),
            prev_doc_work_offset,
            materializing,
            document_mount: None,
        })
    }

    /// Prepare an interactive default after normal creation has been validated.
    /// The lookup runs only for an empty setup with no inherited machine.
    pub fn try_default_machine(
        &mut self,
        world: &World,
        find: impl FnOnce() -> Result<MachineSource, CommandError>,
    ) -> Result<DefaultMachineOutcome, CommandError> {
        let (path, machine) = crate::setup_mount::document_machine(world);
        if !self.def.datum_from.is_empty() || self.def.machine.is_some() || !path.is_empty() || machine.is_some() {
            return Ok(DefaultMachineOutcome::Kept);
        }
        // The first setup takes over the implicit operations, even when
        // they are suppressed. Preserve the mount they already use.
        if self.materializing && model::named_entities(world).into_iter().any(|(_, e)| model::is_operation(world, &e)) {
            return Ok(DefaultMachineOutcome::SkippedExistingOperations);
        }
        let (path, machine) = library::read_for_assign(&find()?).map_err(CommandError::Invalid)?;
        if self.materializing {
            self.document_mount = Some(Box::new(LoadMachine::new(world, path, Some(machine))?));
        } else {
            let mount = SetSetupMachine::for_def(world, &self.name, &self.def, Some((path, Some(machine))))?;
            mount.apply_to_def(&mut self.def);
        }
        Ok(DefaultMachineOutcome::Applied)
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Command for CreateSetup {
    fn apply(&self, world: &World) {
        let entity = match model::find_by_name(world, &self.name) {
            Some(e) => e,
            None => model::spawn(world, &self.name),
        };
        entity.entity_view(world).set(self.def.clone());
        if let Some(s) = &self.stock {
            let e = match model::find_by_name(world, &s.name) {
                Some(e) => e,
                None => model::spawn(world, &s.name),
            };
            model::set_transform(world, &e, s.location);
            model::set_facets(world, &e, s.facets.clone());
            crate::model_fidelity::set_with_reason(world, &e, s.coarse_mm, s.file_tolerance, s.coarse_cause);
            crate::mesh_open::set(world, &e, s.hole.as_deref());
            e.entity_view(world).set(StockDef {
                shape: s.shape.clone(),
            });
            e.entity_view(world).add(crate::schema::CopiedStock);
            crate::stock_material::land_entity(world, &e, s.material);
        }
        if let Some((wname, loc, flip)) = &self.wcs {
            let e = match model::find_by_name(world, wname) {
                Some(e) => e,
                None => model::spawn(world, wname),
            };
            e.entity_view(world).add(Wcs);
            model::set_transform(world, &e, *loc);
            crate::setup_wcs_flip::set(world, &e, *flip);
        }
        // The new setup is the one you work in (module header: creation
        // activates; undo restores what was active).
        if self.materializing {
            setup::set_document_work_offset(world, None);
        }
        if let Some(mount) = &self.document_mount {
            mount.apply(world);
        }
        setup::set_active(world, Some(self.name.clone()));
    }

    fn invert(&self, world: &World) {
        setup::set_active(world, self.prev_active.clone());
        if let Some(mount) = &self.document_mount {
            mount.invert(world);
        }
        if self.materializing {
            setup::set_document_work_offset(world, self.prev_doc_work_offset);
        }
        if let Some(s) = &self.stock
            && let Some(e) = model::find_by_name(world, &s.name)
        {
            model::remove(world, &e);
        }
        if let Some((wname, _, _)) = &self.wcs
            && let Some(e) = model::find_by_name(world, wname)
        {
            model::remove(world, &e);
        }
        if let Some(e) = model::find_by_name(world, &self.name) {
            model::remove(world, &e);
        }
    }
}

#[path = "setup_activate.rs"]
mod activate;
pub use activate::ActivateSetup;
