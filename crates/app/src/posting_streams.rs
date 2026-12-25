//! Prepared post streams (#8435): validate every operation's stream
//! inputs ahead of the verification gate without retaining the
//! operations' `Vec<cnc::Record>` streams while the gate simulates
//! stock. Record streams are built only after the gate passes, one
//! operation at a time, so `post` keeps peak memory close to `verify`
//! while preserving exact refusal order and byte-identical output.
//!
//! Provenance: our own pipeline refactor (issue #8435); no vendor
//! material consulted.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use super::{
    edm_params, laser_params, nose, part_turn, pattern, posted_rpm_in, program_ops, review,
    section_mode, setup_change, stock_shape, wcs_context, wcs_yaw, wire,
};
use crate::model;
use crate::operation::{self, OpParams};
use crate::post::{self, cnc, AfterOperation, Dump};

/// Validated metadata for every section a post will emit. Holds no
/// `Vec<cnc::Record>` streams, so it can stay alive across the
/// verification gate at negligible memory cost.
pub(super) struct PreparedStreams {
    tool_numbers: Vec<(String, u32)>,
    afters: HashMap<String, AfterOperation>,
    changes: HashMap<String, String>,
    plan: Vec<pattern::Unit>,
}

/// Validate all program-level and per-operation stream inputs in the
/// exact order of [`super::op_streams_through`] without retaining any
/// operation's record stream.
pub(super) fn prepare(world: &World, by_post: bool) -> Result<PreparedStreams, String> {
    let ops = review::unheld(world, program_ops(world)?)?;

    // The T../H.. law (#221): a tool's own number (#2442: every file and
    // command gives one; a fixture without one takes the lowest free number,
    // and none free refuses by name, #2517) - and two tools of one machine
    // posting the same number refuse by name.
    let tool_numbers = crate::tool_numbers::numbers(world)?;
    // Judged per machine (#438): two machines are two tool tables.
    if let Some(msg) = crate::tool_numbers::clash_per_machine(world, &ops) {
        return Err(msg);
    }

    // #530: the family door again, at post (`posting_family`), and
    // #532/#533's law on tool-less kinds: only the Wire Contour posts.
    crate::posting_family::family_at_post(world, &ops)?;

    // #155: Pause / Home entries fold into the gap they stand in; #389:
    // "Skip pauses and homes" is read per op, from its own setup.
    let mut afters = crate::program_entry::posted_afters(world, &ops, |e| {
        model::operation_of(world, e)
            .is_some_and(|op| crate::setup_post_options::of(world, op.setup.as_deref()).skip_stops)
    })?;
    // #1532: a setup change stops for the re-clamp (by default).
    let changes = setup_change::fold(world, &ops, &mut afters, by_post)?;
    // #3012: a pattern folder's members post once per copy (by tool: one
    // section each; by part: one section per copy and member).
    let plan = pattern::plan(world, &ops)?;

    for unit in &plan {
        validate_unit(world, unit, &afters)?;
    }

    Ok(PreparedStreams { tool_numbers, afters, changes, plan })
}

fn validate_unit(
    world: &World,
    unit: &pattern::Unit,
    afters: &HashMap<String, AfterOperation>,
) -> Result<(), String> {
    let (name, e) = (&unit.name, &unit.entity);
    let op = model::operation_of(world, e)
        .ok_or_else(|| format!("{name}: lost its operation"))?;
    let cache = model::toolpath_of(world, e)
        .ok_or_else(|| format!("{name}: lost its toolpath"))?;
    if let OpParams::WireContour(p) = &op.params {
        let after = afters.get(name).copied().unwrap_or_default();
        let _records = wire::stream(world, name, e, &op, &cache, p, after)?;
        return Ok(());
    }
    let tool = model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t))
        .ok_or_else(|| format!("{name}: tool {} is not in the library", op.tool))?;
    let setup = op.setup.as_deref();
    let hs = operation::resolve_params(world, setup, Some(&op.src), &op.params)
        .map_err(|err| format!("{name}: {err}"))?;
    let _station = crate::part_in_spindle::station_of(world, setup, &op.tool)
        .transpose()
        .map_err(|e| format!("{name}: {e}"))?;
    let (_, origin) = wcs_context(world, setup);
    let display_name = model::operation_label(world, name, e);
    let path = pattern::path_for(unit, &cache.path, hs.clearance)
        .map_err(|e| format!("{display_name}: {e}"))?;
    let _posted = nose::posted_path(&op.params, &op.tool, &tool, &path, origin)
        .map_err(|e| format!("{display_name}: {e}"))?;
    let _trunnion = crate::setup_trunnion::effective(world, setup)
        .map_err(|e| format!("{display_name}: {e}"))?;
    Ok(())
}

impl PreparedStreams {
    pub(super) fn units(&self) -> &[pattern::Unit] {
        &self.plan
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.plan.iter().map(|u| u.name.as_str())
    }

    /// Build the record stream for one planned section.
    pub(super) fn build_unit(
        &self,
        world: &World,
        unit: &pattern::Unit,
        script: &dyn Fn(Option<&str>) -> Option<String>,
    ) -> Result<Vec<cnc::Record>, String> {
        #[cfg(test)]
        trace::record_stream_built(&unit.name);

        camcraft_post::watch::check()?; // #7054: a stop between two operations
        let (name, e) = (&unit.name, &unit.entity);
        let op = model::operation_of(world, e)
            .ok_or_else(|| format!("{name}: lost its operation"))?;
        let cache = model::toolpath_of(world, e)
            .ok_or_else(|| format!("{name}: lost its toolpath"))?;
        if let OpParams::WireContour(p) = &op.params {
            let after = self.afters.get(name).copied().unwrap_or_default();
            let mut records = wire::stream(world, name, e, &op, &cache, p, after)?;
            setup_change::ask(&self.changes, name, &mut records);
            return Ok(records);
        }
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .ok_or_else(|| format!("{name}: tool {} is not in the library", op.tool))?;
        let setup = op.setup.as_deref();
        let hs = operation::resolve_params(world, setup, Some(&op.src), &op.params)
            .map_err(|err| format!("{name}: {err}"))?;
        let tool_number = self
            .tool_numbers
            .iter()
            .find(|(n, _)| *n == op.tool)
            .map_or(0, |(_, t)| *t);
        let (wcs, origin) = wcs_context(world, setup);
        // #4486: in a part-in-spindle setup the op posts at its tool's
        // table station (the station's own work offset); no station refuses.
        let station = crate::part_in_spindle::station_of(world, setup, &op.tool)
            .transpose()
            .map_err(|e| format!("{name}: {e}"))?;
        let wcs = station
            .as_ref()
            .map_or(wcs, |(_, s)| u32::try_from(s.work_offset).unwrap_or(u32::MAX));
        // The stock box is THIS operation's setup context (M3.2 A): a
        // later setup's block is where and how tall its own stock says.
        let boxz = crate::setup_stock::effective_stock_aabb(world, setup);
        let (stock, stock_top_z) = match &boxz {
            Some(a) => ([a.min.x, a.max.x, a.min.y, a.max.y], a.max.z),
            None => ([0.0; 4], 0.0),
        };
        // An identified controller can describe the complete blank. Preserve legacy
        // streams for installations without controller identity and never infer a bottom.
        let (_, machine) = crate::machine::of_setup(world, setup);
        let stock_bottom_z = machine
            .as_ref()
            .and_then(|m| m.controller_identity.as_ref())
            .and(boxz.as_ref())
            .map(|a| a.min.z);
        // #1666: only turning machines state the swept stock radius.
        let stock_turn_radius = matches!(
            crate::machine::kind(machine.as_ref()),
            crate::machine::Kind::Lathe | crate::machine::Kind::MillTurn
        )
        .then(|| crate::stock_turn::turn_radius_for(world, setup, [origin[0], origin[1]]))
        .flatten();
        let (part_load, part_unload, part_transfer, probe_tol) = match &op.params {
            OpParams::Part {
                bar_load,
                bar_advance,
                bar_unload,
                bar_transfer,
                inspect_tol,
                ..
            } => (
                bar_load.then_some(*bar_advance),
                *bar_unload,
                *bar_transfer,
                (*inspect_tol > 0.0).then_some(*inspect_tol),
            ),
            _ => (None, false, false, None),
        };
        let display_name = model::operation_label(world, name, e);
        let probe_result = match &op.params {
            OpParams::Probe { set_wcs, tolerance, .. } => Some(post::probe_rec::ProbeResult {
                set_wcs: *set_wcs,
                tol_mm: *tolerance,
            }),
            _ => None,
        };
        let rpm = posted_rpm_in(world, &op, &tool);
        let op_kind = op.params.kind().to_string();
        let tool_kind = tool.kind.to_string();
        let tip = camcraft_tools::tip_post::tip_comment(&tool); // #3372
        let setup_name = crate::setup::effective(world, setup).unwrap_or_default();
        // #630: a nose-centre turning path posts as the tool's control
        // point for its orientation (or is refused by name when the
        // orientation cannot cut it); the cache stays the nose truth.
        let path = pattern::path_for(unit, &cache.path, hs.clearance)
            .map_err(|e| format!("{display_name}: {e}"))?;
        let (posted, tool_orientation) = nose::posted_path(&op.params, &op.tool, &tool, &path, origin)
            .map_err(|e| format!("{display_name}: {e}"))?;
        let d = Dump {
            op_kind: &op_kind,
            setup_name: &setup_name,
            tool_kind: &tool_kind,
            tool_corner_r: tool.corner_r,
            tool_tip_form: tip.form,
            tool_tip_diameter: tip.diameter,
            tool_form_preset: tip.preset,
            tool_orientation,
            probe_result,
            op_name: &display_name,
            part_load,
            part_unload,
            part_transfer,
            probe_tol,
            smoothing: if crate::setup_post_options::of(world, op.setup.as_deref()).smoothing {
                crate::smoothing::of(&op.params)
            } else {
                None
            },
            css: if op.spindle_rpm.is_some() {
                None
            } else {
                crate::setup_workholding::css_of(world, setup, crate::cutting_turn::css_of(&op.params, &tool))
            },
            coolant: op.coolant,
            after: if unit.last { self.afters.get(name).copied().unwrap_or_default() } else { Default::default() },
            tool_number,
            tool_name: &op.tool,
            tool_diameter: tool.diameter,
            tool_manual_load: tool.manual_load,
            rpm,
            clearance_z: hs.clearance,
            retract_z: hs.retract.unwrap_or(hs.clearance),
            top_z: stock_top_z,
            wcs,
            origin,
            wcs_yaw: wcs_yaw(world, setup),
            wcs_flip: crate::setup_wcs_flip::of_setup(world, setup),
            part_turn: part_turn(world, setup),
            wcs_rotation_control: wcs_yaw(world, setup).is_some()
                && crate::setup_post_options::of(world, op.setup.as_deref()).wcs_rotation
                    == crate::schema::WcsRotationOutput::Control,
            stock,
            stock_top_z,
            stock_bottom_z,
            stock_turn_radius,
            warnings: crate::operation::first_traverse_post_warnings(
                world,
                name,
                &op,
                &cache.path,
                &cache.warnings,
                script(setup).as_deref(),
            ),
        };
        let mut records = post::dump(&posted, &d);
        edm_params::insert(&op.params, &tool, &mut records);
        laser_params::insert(&op.params, &mut records);
        stock_shape::insert(world, setup, &mut records);
        crate::setup_trunnion::insert(world, setup, &mut records)
            .map_err(|e| format!("{display_name}: {e}"))?;
        if operation::tool_gate::requests_reverse(&op.params) {
            post::ask_reverse_spindle(&mut records);
        }
        if tool.kind == crate::tools::ToolKind::Tap && tool.thread_hand == crate::tools::ThreadHand::Left {
            post::tap_hand::ask_left(&mut records);
        }
        if unit.last {
            setup_change::ask(&self.changes, name, &mut records);
        }
        section_mode::insert(&op.params, &posted, &mut records);
        if let Some((h, s)) = &station {
            post::table_station::state(&mut records, *h, s.side.word(), s.spindle.word());
        }
        Ok(records)
    }

    /// Build every planned section's record stream into a vector.
    pub(super) fn build_all(
        &self,
        world: &World,
        script: &dyn Fn(Option<&str>) -> Option<String>,
    ) -> Result<Vec<(String, Vec<cnc::Record>)>, String> {
        let mut streams = Vec::with_capacity(self.plan.len());
        for unit in &self.plan {
            streams.push((unit.name.clone(), self.build_unit(world, unit, script)?));
        }
        Ok(streams)
    }

    /// Build and join every planned section one at a time, shifting
    /// cycle anchors stream-global without holding a second copy of
    /// all per-operation streams.
    pub(super) fn build_joined(
        &self,
        world: &World,
        script: &dyn Fn(Option<&str>) -> Option<String>,
    ) -> Result<Vec<cnc::Record>, String> {
        let (_, records) = self.build_joined_where(world, script, |_| true)?;
        Ok(records)
    }

    /// Build and join the planned sections matching `keep`, one at a
    /// time, returning the matched operation names and joined records.
    pub(super) fn build_joined_where(
        &self,
        world: &World,
        script: &dyn Fn(Option<&str>) -> Option<String>,
        keep: impl Fn(&str) -> bool,
    ) -> Result<(Vec<String>, Vec<cnc::Record>), String> {
        let mut names = Vec::new();
        let mut records = Vec::new();
        let mut moved = 0usize;
        for unit in &self.plan {
            if !keep(&unit.name) {
                continue;
            }
            let recs = self.build_unit(world, unit, script)?;
            names.push(unit.name.clone());
            append_joined(&mut records, &mut moved, recs);
        }
        Ok((names, records))
    }
}

fn append_joined(records: &mut Vec<cnc::Record>, moved: &mut usize, mut recs: Vec<cnc::Record>) {
    if *moved > 0 {
        for r in &mut recs {
            if let cnc::Record::Cycle(c) = r {
                c.first_move += *moved;
            }
        }
    }
    *moved += recs.iter().filter(|r| matches!(r, cnc::Record::Move(_))).count();
    records.extend(recs);
}

#[cfg(test)]
pub(in crate::posting) mod trace {
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Event {
        GateFinished,
        StreamBuilt(String),
    }

    thread_local! {
        static EVENTS: RefCell<Option<Vec<Event>>> = const { RefCell::new(None) };
    }

    pub(super) fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Event>) {
        EVENTS.with(|cell| *cell.borrow_mut() = Some(Vec::new()));
        let out = f();
        let events = EVENTS.with(|cell| cell.borrow_mut().take().unwrap_or_default());
        (out, events)
    }

    pub(in crate::posting) fn record_gate_finished() {
        EVENTS.with(|cell| {
            if let Some(log) = cell.borrow_mut().as_mut() {
                log.push(Event::GateFinished);
            }
        });
    }

    pub(super) fn record_stream_built(name: &str) {
        EVENTS.with(|cell| {
            if let Some(log) = cell.borrow_mut().as_mut() {
                log.push(Event::StreamBuilt(name.to_owned()));
            }
        });
    }
}

#[cfg(test)]
#[path = "posting_streams_tests.rs"]
mod tests;
