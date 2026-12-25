//! Operation edit commands: parameter edits, kind changes, and tool/source link retargeting.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::{self, OpParams, SrcRef};
use crate::schema::Operation;

pub(super) use super::spindle_gate::validate_spindle_rpm;
use super::gates::{
    area_gate, chamfer_pick_source_gate, family_gate, heights_gate, infeed_plan_gate, rotary_radial_gate,
    sinker_gate, slot_gate, tool_door, tool_gate, valid_boundary_src, wire_gate,
};

/// Replace an operation's parameters. The cache is left alone and the
/// stamp is dropped, so the operation reads Stale immediately: the old
/// path stays on screen, visibly marked as not matching its definition.
pub struct EditOperationParams {
    name: String,
    prev: Operation,
    next: Operation,
    review: crate::commands::turn_places::Review,
}

impl EditOperationParams {
    pub fn new(world: &World, name: &str, params: OpParams) -> Result<Self, CommandError> {
        Self::with_named_entry(world, name, params, false)
    }

    /// #7642: edit parameters and switch the operation's source in one undo step.
    pub fn with_source(
        world: &World, name: &str, params: OpParams,
        src: crate::operation::SrcRef,
    ) -> Result<Self, CommandError> {
        let mut cmd = Self::new(world, name, params)?;
        let setup = cmd.next.setup.as_deref();
        super::gates::valid_src(world, setup, &src, &cmd.next.params)?;
        heights_gate(world, setup, &src, &cmd.next.params)?;
        cmd.next.src = src;
        cmd.review = crate::commands::turn_places::Review::edit(world, name, &cmd.prev, &cmd.next);
        Ok(cmd)
    }

    /// #3863: edit door carrying whether the request explicitly named an entry.
    pub fn with_named_entry(
        world: &World, name: &str, params: OpParams,
        named_entry: bool,
    ) -> Result<Self, CommandError> {
        Self::edit(world, name, params, None, None, named_entry)
    }

    /// Edit both parameters and the per-operation spindle speed override in one undo step (#5172).
    pub fn with_params_and_spindle_rpm(
        world: &World, name: &str, params: OpParams,
        spindle_rpm: Option<f64>,
        named_entry: bool,
    ) -> Result<Self, CommandError> {
        Self::edit(world, name, params, None, Some(spindle_rpm), named_entry)
    }

    /// The same edit carrying the area controls too (M11.5): one undo
    /// unit for the page's Apply, whichever half the user touched.
    pub fn with_area(
        world: &World,
        name: &str,
        params: OpParams,
        area: operation::AreaControls,
    ) -> Result<Self, CommandError> {
        Self::edit(world, name, params, Some(area), None, false)
    }

    /// Change only the per-operation spindle speed override (#5172): one
    /// undo unit. Changing RPM shapes the post's S word and machine/power
    /// checks without changing the cut geometry, so the stamp survives.
    pub fn with_spindle_rpm(
        world: &World,
        name: &str,
        spindle_rpm: Option<f64>,
    ) -> Result<Self, CommandError> {
        let prev = Self::current(world, name)?;
        if let Some(rpm) = spindle_rpm {
            validate_spindle_rpm(world, &prev.tool, &prev.params, rpm)?;
        }
        let next = Operation { spindle_rpm, ..prev.clone() };
        Ok(EditOperationParams { name: name.to_string(), review: Default::default(), prev, next })
    }

    /// Change only the coolant (#112): one undo unit, the parameters and
    /// the area as they stand. The coolant shapes the post's M words and
    /// nothing the generator cuts, so the stamp survives - the cached
    /// path is still exactly what this operation would generate.
    pub fn with_coolant(
        world: &World,
        name: &str,
        coolant: operation::CoolantMode,
    ) -> Result<Self, CommandError> {
        let prev = Self::current(world, name)?;
        if let Some(why) = prev.params.face_floor_stock_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        let next = Operation { coolant, ..prev.clone() };
        Ok(EditOperationParams { name: name.to_string(), review: Default::default(), prev, next })
    }

    /// Change only the after-operation action (#110): one undo unit,
    /// the stamp survives (a stop or a trip home is post output, not
    /// geometry - the coolant's law).
    pub fn with_after(
        world: &World,
        name: &str,
        after: operation::AfterOperation,
    ) -> Result<Self, CommandError> {
        let prev = Self::current(world, name)?;
        if let Some(why) = prev.params.face_floor_stock_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        let next = Operation { after, ..prev.clone() };
        Ok(EditOperationParams { name: name.to_string(), review: Default::default(), prev, next })
    }

    /// Suppress the operation, or bring it back (#110): one undo unit.
    /// The toolpath and the stamp stay - a suppressed op still
    /// generates and is simply left out of the posted program.
    pub fn with_suppressed(world: &World, name: &str, suppressed: bool) -> Result<Self, CommandError> {
        let prev = Self::current(world, name)?;
        let next = Operation { suppressed, ..prev.clone() };
        Ok(EditOperationParams { name: name.to_string(), review: Default::default(), prev, next })
    }

    fn current(world: &World, name: &str) -> Result<Operation, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))
    }

    fn edit(
        world: &World,
        name: &str,
        params: OpParams,
        area: Option<operation::AreaControls>,
        spindle_rpm: Option<Option<f64>>,
        named_entry: bool,
    ) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let prev = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        // The `OpParams` variant IS the operation's kind, so an edit that
        // carries a different variant would retype the operation in place -
        // replacing one kind's work with another's and reading as the op
        // vanishing from the list. The page carries no kind control at
        // all (M9.1); this is the defense-in-depth refusal behind it, and
        // it names the real door: ChangeOperationKind, the row's menu.
        if params.kind() != prev.params.kind() {
            return Err(CommandError::Invalid(format!(
                "'{name}' is a {} operation; change its kind with the retype menu on its browser row",
                prev.params.kind()
            )));
        }
        // #2599: new angles on a legacy tilt take the current frame basis.
        let params = params.with_stepped_tilt_basis(&prev.params);
        // #3843 / #3863: a 2D Offset moved off Auto with the seed Helix takes Arc.
        let params = params.with_start_side_entry(&prev.params, named_entry);
        infeed_plan_gate(world, &params, &prev.tool)?;
        if let Some(why) = params.named_refusal() {
            return Err(CommandError::Invalid(why));
        }
        // #6144: a probed rectangle with no size or no room, by name.
        crate::operation::probe_op::rect_gate(world, &params, &prev.tool).map_err(CommandError::Invalid)?;
        // #6645: a setup's Probe work-offset op stays bound to its setup's offset.
        if model::operation_meta_of(world, &entity).setup_work_offset_probe
            && let OpParams::Probe { set_wcs, .. } = &params
        {
            let expected = u8::try_from(crate::setup::wcs_slot(world, prev.setup.as_deref())).ok();
            if *set_wcs != expected {
                return Err(CommandError::Invalid(
                    "cannot change set_wcs on the setup's work-offset probe operation - change the setup's work offset or disable 'Probe work offset'"
                        .to_owned(),
                ));
            }
        }
        chamfer_pick_source_gate(world, &prev.src, &params)?;
        // #1445: a dwell that is not a time from 0 to the bound, or a fine
        // bore with no usable shift, by name.
        if let Some(why) = params.dwell_refusal().or_else(|| params.fine_bore_refusal()).or_else(|| params.spot_to_refusal()).or_else(|| params.edge_follow_refusal()).or_else(|| params.deep_peck_refusal(crate::units::of(world))).or_else(|| params.deep_peck_machine_refusal(crate::part_in_spindle::work_kind(world, prev.setup.as_deref()))) {
            return Err(CommandError::Invalid(why));
        }
        sinker_gate(world, prev.setup.as_deref(), &params)?;
        if !params.is_sane() {
            return Err(CommandError::Invalid(super::field_refusal::unusable(&params)));
        }
        heights_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        // #2774: a rotary height read as a radius must clear the bar.
        rotary_radial_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        // #894: a thread's pitch, infeed and holes against the mounted thread mill.
        super::gates::thread_gate(world, &params, &prev.tool)?;
        crate::operation::plasma_op::torch_gate(world, &params, &prev.tool).map_err(CommandError::Invalid)?;
        crate::operation::waterjet_op::sheet_leads_gate(world, &params, &prev.tool).map_err(CommandError::Invalid)?;
        // #1489: the rest group's previous tool, #7434: the wall stock, against the mounted tool.
        super::gates::rest_and_wall_gate(world, &params, &prev.tool)?;
        // #3631: a Slot width or wall stock edit that leaves the mounted
        // tool wider than the slot, by the #3475 door. Other edits keep
        // an older document editable.
        // #4741: a floor radius edit asks the floor law by the same door.
        if let (
            OpParams::Slot { width, stock_to_leave, floor_radius, .. },
            OpParams::Slot { width: w0, stock_to_leave: l0, floor_radius: f0, .. },
        ) = (&params, &prev.params)
            && (width != w0 || stock_to_leave != l0 || floor_radius != f0)
        {
            slot_gate(world, prev.setup.as_deref(), &prev.src, &params, &prev.tool)?;
        }
        // #1531: a pattern edit meets the 3D Finish pattern law for the
        // mounted tool; #8072: so does an edit of the stock to leave.
        if let (OpParams::Finish3D { pattern, stock_to_leave, .. }, OpParams::Finish3D { pattern: p0, stock_to_leave: l0, .. }) = (&params, &prev.params)
            && (pattern != p0 || stock_to_leave != l0)
            && let Some(msg) = crate::operation::finish3d_tool::door(world, &params, &prev.tool)
        {
            return Err(CommandError::Invalid(msg));
        }
        if let Some(msg) = crate::operation::side_edit_sane(world, &params, &prev.params, &prev.src) {
            return Err(CommandError::Invalid(msg));
        }
        // #532 / #2011: an edited wire cut still agrees with its wire tool
        // and states a condition with spark gap < wire radius.
        wire_gate(world, prev.setup.as_deref(), &prev.tool, &params)?;
        let area = area.unwrap_or_else(|| prev.area.clone());
        if !area.do_not_touch.is_default() {
            super::do_not_touch::validate_do_not_touch(
                world,
                params.kind(),
                &area.do_not_touch,
                Some(&prev.src),
                &area,
            )?;
        }
        if area.has_limit()
            && let Some(why) = operation::limit_unsupported(params.kind())
        {
            return Err(CommandError::Invalid(why));
        }
        if !area.is_sane_for(&params) {
            return Err(CommandError::Invalid(match operation::area_unsupported(params.kind()) {
                None => "the Boundary settings are not usable - distances must be finite, within 10 m, the extension not negative, and every boundary must name its picks".to_string(),
                Some(why) => format!("{why}; its Boundary settings stay at their defaults"),
            }));
        }
        let picks: Vec<_> = area.picks().cloned().collect();
        if !picks.is_empty() {
            valid_boundary_src(world, prev.setup.as_deref(), &SrcRef::Selection(picks), &params)?;
        }
        // The Apply door for the boundary shapes (M11.5 UX): an include /
        // exclude spelling an open chain is refused here, by name, never
        // first at Generate. Only a moved Boundary group is judged - a
        // plain parameter edit of an older document keeps working.
        if area != prev.area
            && let Some(msg) = operation::area_pick_issue(world, prev.setup.as_deref(), &area, &params)
        {
            return Err(CommandError::Invalid(msg));
        }
        let spindle_rpm = match spindle_rpm {
            Some(next_rpm) => {
                if let Some(rpm) = next_rpm {
                    validate_spindle_rpm(world, &prev.tool, &params, rpm)?;
                }
                next_rpm
            }
            None => {
                // A kept override is judged against the new parameters.
                super::spindle_gate::kept_override_gate(world, &prev, &params)?;
                prev.spindle_rpm
            }
        };
        let next = Operation {
            params,
            stamp: None,
            area,
            spindle_rpm,
            ..prev.clone()
        };
        let review = crate::commands::turn_places::Review::edit(world, name, &prev, &next);
        Ok(EditOperationParams { name: name.to_string(), prev, next, review })
    }
}

impl Command for EditOperationParams {
    fn undo_refusal(&self) -> Option<&'static str> {
        if self.next.params.face_floor_stock_refusal().is_none() {
            return self.prev.params.face_floor_stock_refusal();
        }
        None
    }

    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
            self.review.write(world, &entity, true);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
            self.review.write(world, &entity, false);
        }
    }
}

/// Change an operation's kind in place (M9.1): the retype the page's
/// Type combo used to do as a draft edit plus an Apply, now one honest
/// command from the op's context menu. The numbers ride
/// `operation::retype_params` - the SAME carry law a ribbon quick-add
/// and the old combo used, so re-typing never throws away feeds and
/// heights - and the result passes every door a creation passes:
/// family against the mounted machine, sanity, depth, side. The stamp
/// drops (the work definition changed; the cached path is another
/// kind's answer), and undo puts the whole old operation back.
pub struct ChangeOperationKind {
    name: String,
    prev: Operation,
    next: Operation,
}

impl ChangeOperationKind {
    pub fn new(world: &World, name: &str, kind: usize) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let prev = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        let mut params = operation::retype_params(&prev.params, kind);
        // #7910: a Face made by the retype finishes at the part top too.
        operation::seed_face_plane(world, prev.setup.as_deref(), &mut params);
        // #3475: a Slot made by the retype holds the op's own tool.
        if let Some(t) = model::find_by_name(world, &prev.tool).and_then(|e| model::tool_of(world, &e)) {
            operation::seed_slot_for_tool(&mut params, t.diameter);
        }
        if params.kind() == prev.params.kind() {
            return Err(CommandError::Invalid(format!(
                "'{name}' is already a {} operation",
                prev.params.kind()
            )));
        }
        family_gate(world, prev.setup.as_deref(), &params)?;
        // #1862: the new kind on the source the operation keeps.
        super::gates::sketch_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        infeed_plan_gate(world, &params, &prev.tool)?;
        sinker_gate(world, prev.setup.as_deref(), &params)?;
        tool_door(world, &params, &prev.tool)?;
        if let Some(why) = params.named_refusal() {
            return Err(CommandError::Invalid(why));
        }
        if !params.is_sane() {
            return Err(CommandError::Invalid(super::field_refusal::unusable(&params)));
        }
        heights_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        // #2774: a rotary height read as a radius must clear the bar.
        rotary_radial_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        if let Some(msg) = crate::operation::side_sane(world, &params, &prev.src) {
            return Err(CommandError::Invalid(msg));
        }
        // The retype is a creation of the new kind against the op's
        // current tool: the same tool-law door (M10.1 B).
        tool_gate(world, &params, &prev.tool)?;
        slot_gate(world, prev.setup.as_deref(), &prev.src, &params, &prev.tool)?;
        wire_gate(world, prev.setup.as_deref(), &prev.tool, &params)?;
        area_gate(world, prev.setup.as_deref(), &prev.src, &params)?;
        // The area controls ride the retype when the new kind has an
        // area (M11.5); a kind without one keeps the identity, never
        // controls it cannot honor.
        if !prev.area.do_not_touch.is_default()
            && let Some(why) = crate::operation::do_not_touch_unsupported(params.kind())
        {
            return Err(CommandError::Invalid(why));
        }
        // #5370, #5371: a kind without an area that honors "Do not touch"
        // (a Slot, a 2D Chamfer) keeps the protected items alone.
        let area = if operation::area_applies(params.kind()) {
            prev.area.clone()
        } else if operation::do_not_touch_applies(params.kind()) {
            operation::AreaControls { do_not_touch: prev.area.do_not_touch.clone(), ..Default::default() }
        } else {
            operation::AreaControls::default()
        };
        super::spindle_gate::kept_override_gate(world, &prev, &params)?;
        let next = Operation { params, stamp: None, area, ..prev.clone() };
        Ok(ChangeOperationKind { name: name.to_string(), prev, next })
    }
}

impl Command for ChangeOperationKind {
    fn undo_refusal(&self) -> Option<&'static str> {
        self.prev.params.face_floor_stock_refusal()
    }

    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
        }
    }
}
