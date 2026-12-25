//! Operation lifecycle commands: create a new operation entity, delete one with its cache.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath as ClPath;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::{OpParams, SrcRef};
use crate::schema::{Location, Operation, OperationMeta, Toolpath};
use crate::setup;
use crate::verify::Warning;

use super::gates::{area_gate, family_gate, heights_gate, infeed_plan_gate, name_gate, rotary_radial_gate, sinker_gate, slot_gate, tool_door, tool_gate, valid_src, wire_gate};

/// Create an operation entity. Deliberately does not generate: a new
/// operation reads "never generated" until `GenerateOperation` runs, the
/// same lifecycle the tree and status surface are built around.
pub struct CreateOperation {
    name: String,
    operation: Operation,
    /// The op's explicit position: the end of its setup's program order
    /// (#167), so the post and the tree run it after every sibling.
    meta: OperationMeta,
    /// Siblings whose positions were made explicit (before, after).
    reordered: Reordered,
}

/// `(key, before, after)` for each sibling whose position an append pins.
pub(in crate::commands) type Reordered = Vec<(String, OperationMeta, OperationMeta)>;

/// Pin every operation of the setup `context` resolves to at its current
/// program position (0..n) and return those changes with the next free
/// index `n` - so a new op lands last even when an older project's
/// siblings carry no stored order (their name order is kept, made explicit).
pub(in crate::commands) fn append_position(world: &World, context: Option<&str>) -> Result<(Reordered, u32), CommandError> {
    let effective = setup::effective(world, context);
    // #155: the list's Pause / Home entries hold positions too.
    let siblings: Vec<_> = crate::program_entry::sequence(world)
        .into_iter()
        .filter(|(_, entity)| crate::program_entry::effective_setup(world, entity) == effective)
        .collect();
    let mut reordered = Vec::with_capacity(siblings.len());
    for (index, (sibling, entity)) in siblings.into_iter().enumerate() {
        let order = u32::try_from(index)
            .map_err(|_| CommandError::Invalid("too many operations".into()))?;
        let before = model::operation_meta_of(world, &entity);
        let mut after = before.clone();
        after.order = Some(order);
        reordered.push((sibling, before, after));
    }
    let order = u32::try_from(reordered.len())
        .map_err(|_| CommandError::Invalid("too many operations".into()))?;
    Ok((reordered, order))
}

fn set_metas(world: &World, rows: &Reordered, after: bool) {
    for (name, before, next) in rows {
        if let Some(entity) = model::find_by_name(world, name) {
            entity.entity_view(world).set(if after { next.clone() } else { before.clone() });
        }
    }
}

impl CreateOperation {
    pub fn new(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        params: OpParams,
    ) -> Result<Self, CommandError> {
        Self::with_named_entry(world, name, tool, src, params, false)
    }

    /// #3863: create door carrying whether the request explicitly named an entry.
    pub fn with_named_entry(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        params: OpParams,
        named_entry: bool,
    ) -> Result<Self, CommandError> {
        let setup = crate::setup::active(world);
        Self::build(world, setup, name, tool, src, params, false, named_entry, None)
    }

    /// Create an operation bound to an explicit setup (`None` = implicit first
    /// setup, #6645).
    pub(crate) fn for_setup(
        world: &World,
        setup: Option<&str>,
        name: &str,
        tool: &str,
        src: SrcRef,
        params: OpParams,
    ) -> Result<Self, CommandError> {
        Self::build(world, setup.map(str::to_owned), name, tool, src, params, false, false, None)
    }

    /// Create an operation with an optional per-operation spindle speed override (#5172).
    pub fn with_spindle_rpm(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        params: OpParams,
        spindle_rpm: Option<f64>,
        named_entry: bool,
    ) -> Result<Self, CommandError> {
        let setup = crate::setup::active(world);
        Self::build(world, setup, name, tool, src, params, false, named_entry, spindle_rpm)
    }

    /// Create a nominal inspection reference. Its empty condition refuses every machining generation.
    pub fn agie_inspection(
        world: &World,
        name: &str,
        tool: &str,
        drawing: &str,
        chain: crate::geometry::sketch_chains::ChainId,
        start: [f64; 2],
    ) -> Result<Self, CommandError> {
        use crate::operation::{FeatureSel, GeoSel, Height, HeightReference, WireContourOp, WireSide};
        let src = SrcRef::Selection(vec![GeoSel {
            entity: drawing.into(),
            feature: FeatureSel::SketchChain(chain),
        }]);
        let params = OpParams::WireContour(WireContourOp {
            condition: String::new(),
            top_z: Height::of(HeightReference::TopOfStock, 0.0),
            bottom_z: Height::of(HeightReference::BottomOfStock, 0.0),
            side: WireSide::Die,
            picks: crate::path_picks::PathPicks {
                start: vec![crate::path_picks::PathPick::xy(crate::geo2d::Point2::new(start[0], start[1]))],
                exit: Vec::new(), tabs: Vec::new(),
            },
            tabs: None,
            capture: false,
            both_pieces_restrained: false,
            stock_centered_in_xy_travel: false,
            taper_deg: 0.0,
            burnout: None,
            clearance: crate::operation::DEFAULT_CLEARANCE,
            skims: Vec::new(),
            four_axis: None,
            sharp_corners: false,
            overlap: 0.0,
            lead_arc_radius: None,
            compensation: Default::default(),
        });
        let setup = crate::setup::active(world);
        Self::build(world, setup, name, tool, src, params, true, false, None)
    }

    #[expect(clippy::too_many_arguments)]
    fn build(
        world: &World,
        setup: Option<String>,
        name: &str,
        tool: &str,
        src: SrcRef,
        params: OpParams,
        inspection: bool,
        named_entry: bool,
        spindle_rpm: Option<f64>,
    ) -> Result<Self, CommandError> {
        name_gate(name)?;
        if !model::name_is_free(world, name) {
            return Err(CommandError::NameConflict(name.to_string()));
        }
        tool_door(world, &params, tool)?;
        if let Some(rpm) = spindle_rpm {
            super::edit::validate_spindle_rpm(world, tool, &params, rpm)?;
        }
        valid_src(world, setup.as_deref(), &src, &params)?;
        // #1504: a Slot created on picks takes the slot that fills them.
        let params = match &src {
            SrcRef::Selection(items) => crate::operation::slot_from_picks(world, setup.as_deref(), &params, items).unwrap_or(params),
            _ => params,
        };
        // #3863: a 2D Offset created with Inside or Outside takes Arc unless named.
        let seed = crate::operation::seed_params(params.kind().ordinal());
        let params = params.with_start_side_entry(&seed, named_entry);
        infeed_plan_gate(world, &params, tool)?;
        if let Some(why) = params.named_refusal() {
            return Err(CommandError::Invalid(why));
        }
        // #6144: a probed rectangle with no size or no room, by name.
        crate::operation::probe_op::rect_gate(world, &params, tool).map_err(CommandError::Invalid)?;
        // #1445: a dwell that is not a time from 0 to the bound, or a fine
        // bore with no usable shift, by name.
        if let Some(why) = params.dwell_refusal().or_else(|| params.fine_bore_refusal()).or_else(|| params.spot_to_refusal()).or_else(|| params.edge_follow_refusal()).or_else(|| params.deep_peck_refusal(crate::units::of(world))).or_else(|| params.deep_peck_machine_refusal(crate::part_in_spindle::work_kind(world, setup.as_deref()))) {
            return Err(CommandError::Invalid(why));
        }
        sinker_gate(world, setup.as_deref(), &params)?;
        if !params.is_sane() {
            return Err(CommandError::Invalid(super::field_refusal::unusable(&params)));
        }
        // Ordering needs resolved heights, and the world is in hand right
        // here: an operation that would cut upward is refused at creation
        // (AGENTS.md: validate early), not deep in the generator - and
        // so is a From: Selection height its source cannot answer.
        heights_gate(world, setup.as_deref(), &src, &params)?;
        // #2774: a rotary height read as a radius must clear the bar.
        rotary_radial_gate(world, setup.as_deref(), &src, &params)?;
        if let Some(msg) = crate::operation::side_sane(world, &params, &src) {
            return Err(CommandError::Invalid(msg));
        }
        family_gate(world, setup.as_deref(), &params)?;
        tool_gate(world, &params, tool)?;
        slot_gate(world, setup.as_deref(), &src, &params, tool)?;
        if !inspection {
            wire_gate(world, setup.as_deref(), tool, &params)?;
        }
        area_gate(world, setup.as_deref(), &src, &params)?;
        let (reordered, order) = append_position(world, setup.as_deref())?;
        // #869: a new op starts on its machine's default coolant - Air on
        // a machine whose only coolant is an air blast, Flood elsewhere -
        // so its first post never asks for a fluid the machine lacks; a stated default wins (#3124).
        let coolant = crate::setup_mount::machine_of(world, setup.as_deref())
            .1
            .map_or_else(Default::default, |m| crate::operation::CoolantMode::new_operation_default(&m));
        let cmd = CreateOperation {
            name: name.to_string(),
            meta: OperationMeta { order: Some(order), ..Default::default() },
            reordered,
            operation: Operation {
                tool: tool.to_string(),
                src,
                params,
                stamp: None,
                setup,
                area: Default::default(),
                coolant,
                after: Default::default(),
                suppressed: false,
                spindle_rpm,
            },
        };
        if inspection {
            crate::operation::prepare_inspection(world, &cmd.operation).map_err(CommandError::Invalid)?;
        }
        Ok(cmd)
    }
}

impl Command for CreateOperation {
    fn apply(&self, world: &World) {
        set_metas(world, &self.reordered, true);
        let entity = match model::find_by_name(world, &self.name) {
            Some(entity) => entity,
            None => model::spawn(world, &self.name),
        };
        entity.entity_view(world).set(self.operation.clone());
        entity.entity_view(world).set(self.meta.clone());
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
        set_metas(world, &self.reordered, false);
    }
}

/// Paste a copied operation as one undoable change. Existing positions in
/// its setup are made explicit so the new operation lands at the end even
/// when an older project has no stored order indices.
pub struct PasteOperation {
    name: String,
    operation: Operation,
    meta: OperationMeta,
    reordered: Reordered,
}

impl PasteOperation {
    pub fn new(
        world: &World,
        name: &str,
        mut operation: Operation,
        needs_review: Vec<String>,
    ) -> Result<Self, CommandError> {
        if let Some(why) = camcraft_tools::tool_name::refusal_of(camcraft_tools::tool_name::Named::Operation, name) { return Err(CommandError::Invalid(why)); }
        if name.trim().is_empty() || !model::name_is_free(world, name) {
            return Err(CommandError::NameConflict(name.to_owned()));
        }
        if let Some(setup_name) = &operation.setup
            && setup::def_of(world, setup_name).is_none()
        {
            return Err(CommandError::NotFound(setup_name.clone()));
        }
        let context = operation.setup.as_deref();
        tool_door(world, &operation.params, &operation.tool)?;
        if let Some(rpm) = operation.spindle_rpm {
            super::edit::validate_spindle_rpm(world, &operation.tool, &operation.params, rpm)?;
        }
        valid_src(world, context, &operation.src, &operation.params)?;
        infeed_plan_gate(world, &operation.params, &operation.tool)?;
        sinker_gate(world, context, &operation.params)?;
        if let Some(why) = operation.params.named_refusal() {
            return Err(CommandError::Invalid(why));
        }
        if !operation.params.is_sane() {
            return Err(CommandError::Invalid("copied operation parameters are not usable".into()));
        }
        heights_gate(world, context, &operation.src, &operation.params)?;
        // #2774: a rotary height read as a radius must clear the bar.
        rotary_radial_gate(world, context, &operation.src, &operation.params)?;
        if let Some(msg) = crate::operation::side_sane(world, &operation.params, &operation.src) {
            return Err(CommandError::Invalid(msg));
        }
        family_gate(world, context, &operation.params)?;
        tool_gate(world, &operation.params, &operation.tool)?;
        slot_gate(world, context, &operation.src, &operation.params, &operation.tool)?;
        wire_gate(world, context, &operation.tool, &operation.params)?;
        area_gate(world, context, &operation.src, &operation.params)?;
        operation.stamp = None;

        let (reordered, order) = append_position(world, context)?;
        Ok(Self {
            name: name.to_owned(),
            operation,
            meta: OperationMeta { order: Some(order), needs_review, ..Default::default() },
            reordered,
        })
    }
}

impl Command for PasteOperation {
    fn apply(&self, world: &World) {
        set_metas(world, &self.reordered, true);
        if model::find_by_name(world, &self.name).is_none() {
            let entity = model::spawn(world, &self.name);
            entity.entity_view(world).set(self.operation.clone());
            entity.entity_view(world).set(self.meta.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
        set_metas(world, &self.reordered, false);
    }
}

/// Delete an operation with its cached path; the snapshot restores both.
pub struct DeleteOperation {
    name: String,
    operation: Operation,
    cache: Option<(ClPath, Vec<Warning>)>,
    location: Location,
    meta: OperationMeta,
    /// #3012: the operation leaves its pattern folder; undo puts it back.
    member_drop: Option<crate::commands::pattern_folder::MemberDrop>,
    /// #4480: undo brings the failure record back with the operation.
    failure: Option<crate::operation::GenFailure>,
    /// #7729: undo brings the imported probe measurements back with the
    /// operation (the `failure` precedent: the data leaves with it).
    probe_results: Option<crate::operation::ProbeResults>,
}

impl DeleteOperation {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let operation = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        let cache = model::toolpath_of(world, &entity).map(|t| (t.path, t.warnings));
        Ok(DeleteOperation {
            name: name.to_string(),
            operation,
            cache,
            location: model::transform_of(world, &entity).unwrap_or_default(),
            meta: model::operation_meta_of(world, &entity),
            member_drop: crate::commands::pattern_folder::MemberDrop::of(world, name),
            failure: crate::operation::failure_of(world, &entity),
            probe_results: crate::operation::probe_results_of(world, &entity),
        })
    }
}

impl Command for DeleteOperation {
    fn undo_refusal(&self) -> Option<&'static str> {
        self.operation.params.face_floor_stock_refusal()
    }

    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
        if let Some(drop) = &self.member_drop {
            drop.write(world, true);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(drop) = &self.member_drop {
            drop.write(world, false);
        }
        if model::find_by_name(world, &self.name).is_some() {
            return; // already restored (idempotent redo path)
        }
        let entity = model::spawn(world, &self.name);
        model::set_transform(world, &entity, self.location);
        entity.entity_view(world).set(self.operation.clone());
        entity.entity_view(world).set(self.meta.clone());
        if let Some((path, warnings)) = &self.cache {
            entity.entity_view(world).set(Toolpath::new(path.clone(), warnings.clone()));
        }
        if let Some(f) = &self.failure {
            entity.entity_view(world).set(f.clone());
        }
        if let Some(r) = &self.probe_results {
            entity.entity_view(world).set(r.clone());
        }
    }
}
