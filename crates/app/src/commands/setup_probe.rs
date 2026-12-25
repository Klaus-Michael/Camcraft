//! `SetSetupProbeWorkOffset` (#6645): toggle a setup's "Probe work offset"
//! step. Enabling creates a `Probe` operation as the first operation of that
//! setup with `set_wcs` matching the setup's work offset; disabling removes it.
//! Both directions are a single undoable command.
//!
//! Provenance: our own setup command creating a stock-top face `Probe`
//! operation (`OpParams::Probe`); G54..G59 work-offset semantics per
//! RS-274 / ISO 6983.

use flecs_ecs::prelude::World;

use crate::commands::operation::{CreateOperation, DeleteOperation};
use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::{Height, HeightReference, OpParams, SrcRef};
use crate::probing::{ProbeDir, ProbeMode};
use crate::schema::OperationMeta;
use crate::{setup, setup_stock};
use crate::tools::ToolKind;

enum Action {
    Add {
        create: Box<CreateOperation>,
        op_name: String,
        prev_positions: Vec<(String, Option<u32>)>,
    },
    Remove {
        delete: Box<DeleteOperation>,
    },
}

/// Add or remove a setup's leading Probe work-offset operation in one undo step.
pub struct SetSetupProbeWorkOffset {
    setup: String,
    action: Action,
}

impl std::fmt::Debug for SetSetupProbeWorkOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetSetupProbeWorkOffset")
            .field("setup", &self.setup)
            .finish_non_exhaustive()
    }
}

/// Return the setup's leading work-offset probe created by this command, if any.
/// User-created `Probe` operations (`setup_work_offset_probe == false`) are ignored.
pub(crate) fn find_setup_probe(world: &World, setup_name: &str) -> Option<String> {
    setup::operation_order(world).into_iter().find_map(|(name, e)| {
        if !model::operation_meta_of(world, &e).setup_work_offset_probe {
            return None;
        }
        model::operation_of(world, &e)
            .filter(|op| {
                setup::belongs(world, op.setup.as_deref(), setup_name)
                    && matches!(op.params, OpParams::Probe { .. })
            })
            .map(|_| name)
    })
}

fn first_probe_tool(world: &World) -> Option<String> {
    model::named_entities(world).into_iter().find_map(|(name, e)| {
        model::tool_of(world, &e)
            .filter(|t| t.kind == ToolKind::Probe)
            .map(|_| name)
    })
}

/// Target on the real stock surface at the stock centre (#6645): X and Y
/// sit at the bounding-box centre and Z is the highest stock facet hit by
/// a vertical ray straight down at that point (strictly above `min.z`).
/// Returns `(target, stock_max_z)`.
///
/// #8755: the stock is the one that the setup stands on
/// (`setup_stock::effective_stock_facets`), as its heights and its stamp read
/// it. A setup that takes what the one before it leaves can hold an old copy
/// of the block, and that is no stock on the machine.
pub(crate) fn stock_surface_target(
    world: &World,
    setup: Option<&str>,
) -> Result<([f64; 3], f64), String> {
    let missing = || {
        let refused = setup_stock::uses_carried_stock(world, setup).then(|| setup_stock::carry_refusal_for(world, setup)).flatten();
        refused.unwrap_or_else(|| "no stock: set up stock first".to_owned())
    };
    let stock_box = setup_stock::effective_stock_aabb(world, setup).ok_or_else(missing)?;
    let tris = setup_stock::effective_stock_facets(world, setup).ok_or_else(missing)?;
    let cx = 0.5 * (stock_box.min.x + stock_box.max.x);
    let cy = 0.5 * (stock_box.min.y + stock_box.max.y);
    let hit = crate::pick::soup_hit(&tris, [cx, cy, stock_box.max.z + 1.0], [0.0, 0.0, -1.0])
        .map(|(_, p)| p[2])
        .filter(|z| z.is_finite() && *z > stock_box.min.z + 1e-9)
        .ok_or_else(|| {
            format!("stock has no solid top surface at probe center ({cx:.2}, {cy:.2})")
        })?;
    Ok(([cx, cy, hit], stock_box.max.z))
}

fn next_probe_name(world: &World) -> String {
    (1..100_000)
        .map(|n| format!("ProbeWCS{n}"))
        .find(|n| model::name_is_free(world, n))
        .unwrap_or_else(|| "ProbeWCS".to_owned())
}

impl SetSetupProbeWorkOffset {
    /// Build and execute `SetSetupProbeWorkOffset` in one call, keeping
    /// `history.execute(` outside the front-end boundary ratchet (#6886).
    pub fn run(
        world: &World,
        history: &mut crate::commands::History,
        setup_ctx: Option<&str>,
        enabled: bool,
    ) -> Result<String, CommandError> {
        let cmd = Self::new(world, setup_ctx, enabled)?;
        let setup_name = cmd.setup.clone();
        history.execute(world, cmd);
        Ok(setup_name)
    }

    pub fn new(world: &World, setup_ctx: Option<&str>, enabled: bool) -> Result<Self, CommandError> {
        let setup_name = setup::effective(world, setup_ctx)
            .ok_or_else(|| CommandError::Invalid("no setup in document".to_owned()))?;
        let existing = find_setup_probe(world, &setup_name);
        if enabled {
            if let Some(op) = existing {
                return Err(CommandError::Invalid(format!(
                    "setup '{setup_name}' already has a work-offset probe operation ('{op}')"
                )));
            }
            let tool = first_probe_tool(world).ok_or_else(|| {
                CommandError::Invalid("no probe tool in library - add a probe tool first".to_owned())
            })?;
            let slot = setup::work_offset(world, &setup_name).unwrap_or(0);
            if slot > 5 {
                return Err(CommandError::Invalid(
                    "the work offset to set must be one of G54..G59".to_owned(),
                ));
            }
            let set_wcs_slot = u8::try_from(slot).map_err(|_| {
                CommandError::Invalid("the work offset to set must be one of G54..G59".to_owned())
            })?;
            let (target, _) = stock_surface_target(world, Some(&setup_name))
                .map_err(CommandError::Invalid)?;
            let op_name = next_probe_name(world);
            let params = OpParams::Probe {
                clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
                mode: ProbeMode::Face,
                dir: ProbeDir::ZNeg,
                dir_y: ProbeDir::YPos,
                target,
                radius: 10.0,
                size: [0.0, 0.0],
                approach: 5.0,
                overtravel: crate::operation::probe_op::default_overtravel(0.5),
                backoff: 1.0,
                fast_feed: 300.0,
                slow_feed: 30.0,
                depth: 3.0,
                inset: 5.0,
                set_wcs: Some(set_wcs_slot),
                tolerance: 0.5,
            };
            let create = Box::new(CreateOperation::for_setup(
                world,
                Some(&setup_name),
                &op_name,
                &tool,
                SrcRef::Stock,
                params,
            )?);
            let prev_positions = crate::program_entry::sequence(world)
                .into_iter()
                .filter_map(|(name, e)| {
                    let declared = crate::program_entry::declared_setup(world, &e);
                    let order = model::operation_meta_of(world, &e).order;
                    setup::belongs(world, declared.as_deref(), &setup_name)
                        .then_some((name, order))
                })
                .collect();
            Ok(Self {
                setup: setup_name,
                action: Action::Add { create, op_name, prev_positions },
            })
        } else {
            let op = existing.ok_or_else(|| {
                CommandError::Invalid(format!(
                    "setup '{setup_name}' has no work-offset probe operation"
                ))
            })?;
            let delete = Box::new(DeleteOperation::new(world, &op)?);
            Ok(Self {
                setup: setup_name,
                action: Action::Remove { delete },
            })
        }
    }

    /// Name of the setup this command modifies.
    #[must_use]
    pub fn setup(&self) -> &str {
        &self.setup
    }

    /// Whether `setup_ctx` currently has a setup-managed work-offset probe operation.
    #[must_use]
    pub fn is_enabled(world: &World, setup_ctx: Option<&str>) -> bool {
        setup::effective(world, setup_ctx)
            .and_then(|s| find_setup_probe(world, &s))
            .is_some()
    }
}

fn set_op_meta(world: &World, name: &str, pos: Option<u32>, setup_probe: Option<bool>) {
    let Some(e) = model::find_by_name(world, name) else {
        return;
    };
    let mut meta = model::operation_meta_of(world, &e);
    meta.order = pos;
    if let Some(flag) = setup_probe {
        meta.setup_work_offset_probe = flag;
    }
    e.entity_view(world).set::<OperationMeta>(meta);
}

impl Command for SetSetupProbeWorkOffset {
    fn apply(&self, world: &World) {
        match &self.action {
            Action::Add { create, op_name, prev_positions } => {
                create.apply(world);
                for (i, (name, _)) in prev_positions.iter().enumerate() {
                    set_op_meta(world, name, Some(u32::try_from(i + 1).unwrap_or(u32::MAX)), None);
                }
                set_op_meta(world, op_name, Some(0), Some(true));
            }
            Action::Remove { delete } => delete.apply(world),
        }
    }

    fn invert(&self, world: &World) {
        match &self.action {
            Action::Add { create, prev_positions, .. } => {
                create.invert(world);
                for (name, pos) in prev_positions {
                    set_op_meta(world, name, *pos, None);
                }
            }
            Action::Remove { delete } => delete.invert(world),
        }
    }
}
