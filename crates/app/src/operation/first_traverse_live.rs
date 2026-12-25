//! Live first-traverse clearance recheck against current workholding and
//! geometry without regenerating the cached toolpath (#5769).
//!
//! Provenance: our own post-gate recheck over the existing first-traverse
//! laws (`first_traverse`, `first_traverse_posed`, `carried_stock`); no
//! vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::Toolpath;
use crate::fixture::FixtureBox;
use crate::machine::AxisLimits;
use crate::model;
use crate::post::{PostWarning, WarnInfo};
use crate::verify::Warning;

use super::first_traverse::{
    Over, Turned, answers, judge, local_start_path, mill_order, newly_judged, rides_of,
    rotaries_of, turned_axis,
};
use super::tilted_top::{exact_stock, tilted_stock_top};
use super::{OpFrame, OpParams, Operation, SrcRef};

/// Live first-traverse clearance verdicts for one generated operation
/// against the setup's current workholding and geometry (#5769).
///
/// Returns `None` when live evaluation cannot complete cleanly so callers
/// preserve the cached verdicts instead of failing open.
///
/// `script` is the text of the post script that writes the program, when
/// the caller posts through a given script: the rotary order and the entry
/// order of the first traverse (`first_traverse_entry`) are then that
/// script's, not the mount's (`None`: the setup's mounted post).
fn live_warnings(
    world: &World,
    op_name: &str,
    op: &Operation,
    path: &Toolpath,
    script: Option<&str>,
) -> Option<Live> {
    if path.moves.is_empty() {
        return Some(Live::default());
    }
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)).map(|t| super::planned_tool(t, &op.params))?;
    let lathe_tool = matches!(
        tool.kind,
        crate::tools::ToolKind::Turning
            | crate::tools::ToolKind::Groove
            | crate::tools::ToolKind::Thread
            | crate::tools::ToolKind::Form
    );
    let setup = op.setup.as_deref();
    let machine_kind = crate::part_in_spindle::work_kind(world, setup);
    let mill_order = mill_order(machine_kind, lathe_tool, &op.params)
        || super::rotary_traverse::mill_post_rotary(machine_kind, lathe_tool, &op.params, path);
    let mill_post_cross = machine_kind == crate::machine::Kind::MillTurn
        && !lathe_tool
        && matches!(&op.params, OpParams::Drill { cross, .. } if !cross.is_empty());
    let opframe = OpFrame::of(op);
    let frame = opframe.checked_frame().ok()?;
    let mill = if frame.is_some() { mill_order } else { mill_order || mill_post_cross };
    if !answers(&op.params, mill) {
        return Some(Live::default());
    }
    let hs = super::resolve_params_folded(world, setup, Some(&op.src), &op.params, frame.as_ref()).ok()?;
    let clearance = hs.clearance - frame.as_ref().map_or(0.0, |f| f.origin.z);
    let material = opframe.material_of(world, &op.src).ok()?;
    let carried = super::carried_stock::judged(world, op_name, setup, tool.diameter * 0.5).ok()?;
    let mut stock_facets = (!matches!(op.src, SrcRef::Stock))
        .then(|| crate::setup_stock::effective_stock_facets(world, setup))
        .flatten();
    let mut stock_aabb = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| (b.min, b.max));
    if let Some((facets, aabb)) = carried.stock {
        stock_facets = Some(facets);
        stock_aabb = Some(aabb);
    }
    let stock_top = match frame.as_ref() {
        Some(f) => {
            let is_stock = matches!(op.src, SrcRef::Stock);
            let known = crate::model_fidelity::stock_fidelity_known(world, setup);
            let own = exact_stock(known, stock_facets.as_deref(), is_stock, &material.facets);
            tilted_stock_top(f, stock_aabb, own, is_stock && stock_facets.is_none(), &material.facets)
        }
        None => material.top.max(stock_aabb.map(|(_, b)| b.z).unwrap_or(f64::NEG_INFINITY)),
    };
    let (names, fixtures): (Vec<String>, Vec<FixtureBox>) =
        crate::fixture::named_boxes_for(world, setup).into_iter().unzip();
    let workholding = crate::fixture::workholding_for(world, setup);
    let rotary_axis = crate::fixture::rotary_axis_of(world, op);
    let mounted = crate::machine::of_setup(world, setup).1;
    let machine_rotaries = mounted.as_ref().map(|m| {
        let rot: Vec<_> = m.axes.iter().filter(|a| a.rotary).cloned().collect();
        (m.model.clone(), rot)
    });
    let z_stroke = mounted
        .as_ref()
        .and_then(|m| m.axis(2))
        .and_then(AxisLimits::program_travel)
        .map(|(lo, hi)| (hi - lo).abs())
        .filter(|s| s.is_finite());
    let (_, wcs_origin) = crate::posting::wcs_context(world, setup);
    let turned_axis = turned_axis(&op.params, mill_order, rotary_axis, &material.facets).ok()?;
    let post_order = match script {
        Some(text) => super::first_traverse_posed::post_order_through(world, setup, &op.params, text),
        None => super::first_traverse_posed::post_order(world, setup, &op.params),
    };
    let rots = rotaries_of(machine_rotaries.as_ref());
    let posed_turn = if post_order.first {
        None
    } else {
        super::first_traverse_posed::turn_of_chain(world, setup, &op.params, mill_order, rots, wcs_origin).ok()?
    };
    let rides = if turned_axis.is_some() || posed_turn.is_some() {
        rides_of(stock_facets.as_deref(), stock_aabb, &material.facets)
    } else {
        Vec::new()
    };
    let turned = turned_axis.map(|axis| Turned {
        axis,
        rides: &rides,
        turning: &workholding.0,
        fixed: &workholding.1,
    });
    let local;
    let judged_path = match frame.as_ref() {
        Some(f) => {
            local = local_start_path(path, f);
            &local
        }
        None => path,
    };
    // The entry order of the script that writes the program: where it
    // makes the first X/Y traverse at the top of the tool axis, the
    // clearance height governs only the descent onto the start point, so
    // the upright law reads the steel in that column. Each case that
    // another law reads (a 3+2 plane, a rotary or multi-axis kind, a cross
    // drill, a posed turn, a mill-turn) keeps all the steel.
    let upright_mill = machine_kind == crate::machine::Kind::Mill
        && !lathe_tool
        && frame.is_none()
        && turned.is_none()
        && posed_turn.is_none()
        && !newly_judged(&op.params);
    // #5777: so does a shipped post that indexes an A B trunnion at each
    // section start, lifting to the safe Z before the X/Y traverse.
    let descends = super::first_traverse_entry::at_axis_top(world, setup, script)
        || super::first_traverse_entry::indexes_trunnion(world, setup, mounted.as_ref(), script);
    let column = (upright_mill && descends)
        .then(|| super::first_traverse_entry::in_start_column(judged_path, &tool, &fixtures, &names));
    let (upright_names, upright_fixtures) = match column.as_ref() {
        Some((n, f)) => (n.as_slice(), f.as_slice()),
        None => (names.as_slice(), fixtures.as_slice()),
    };
    let over = Over {
        stock_top,
        fixtures: upright_fixtures,
        names: upright_names,
        rotaries: rots,
        turned,
        clearance,
        z_stroke,
    };
    let mut warns = Vec::new();
    // The note says that the mounted machine gives no table to judge: the
    // live read then has no table verdict, safe or unsafe.
    let table_unjudged = judge(judged_path, &op.params, mill, frame.as_ref(), &over, &mut warns);
    let posed = super::first_traverse_posed::Posed {
        turn: posed_turn,
        rides: &rides,
        fixtures: &fixtures,
        names: &names,
        clearance,
        rotaries: rots,
    };
    super::first_traverse_posed::judge(judged_path, &op.params, frame.as_ref(), &posed, &mut warns);
    Some(Live { warns, table_unjudged })
}

/// What one live read gives: its verdicts, and the note of a machine
/// table that it could not judge (`first_traverse::judge`).
#[derive(Default)]
struct Live {
    warns: Vec<Warning>,
    table_unjudged: Option<String>,
}

/// A cached verdict that can come from the machine table: the table
/// verdict itself, and a steel top (the table's face counts as steel).
fn of_table(w: &Warning) -> bool {
    matches!(w, Warning::FirstTraverseUnderTable { .. } | Warning::FirstTraverseLow { fixture: true, .. })
}

/// The cached verdicts merged with one live read.
struct Merged {
    warnings: Vec<Warning>,
    /// The cached table verdicts that stand because the live read could
    /// not judge the table, and the note that says why.
    held: Option<(Vec<Warning>, String)>,
}

/// Drops the cached `FirstTraverseLow` / `FirstTraverseUnderTable`
/// verdicts when the live read completes, and merges the live verdicts in.
/// A live read that cannot judge the machine table proves nothing about
/// it: the cached table verdicts then stand ([`of_table`]), so a refusal
/// never clears on a machine that states less. An incomplete live read
/// keeps `cached` unchanged.
fn merged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, cached: &[Warning], script: Option<&str>) -> Merged {
    let Some(live) = live_warnings(world, op_name, op, path, script) else {
        return Merged { warnings: cached.to_vec(), held: None };
    };
    let unjudged = live.table_unjudged.is_some();
    let mut kept: Vec<Warning> = Vec::new();
    let mut out: Vec<Warning> = Vec::with_capacity(cached.len() + live.warns.len());
    for w in cached {
        let first_traverse = matches!(w, Warning::FirstTraverseLow { .. } | Warning::FirstTraverseUnderTable { .. });
        if first_traverse && !(unjudged && of_table(w)) {
            continue;
        }
        if first_traverse && !kept.contains(w) {
            kept.push(*w);
        }
        out.push(*w);
    }
    for w in live.warns {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    let held = live.table_unjudged.filter(|_| !kept.is_empty()).map(|note| (kept, note));
    Merged { warnings: out, held }
}

/// Cache-backed operation warnings updated with live first-traverse
/// clearance verdicts against current workholding and geometry (#5769),
/// read with the setup's mounted post ([`merged`]).
#[must_use]
pub fn effective_warnings(
    world: &World,
    op_name: &str,
    op: &Operation,
    path: &Toolpath,
    cached: &[Warning],
) -> Vec<Warning> {
    merged(world, op_name, op, path, cached, None).warnings
}

/// The lines that hold the post of one operation: the blocking verdicts of
/// [`effective_warnings`], read with the rotary order of the script that
/// writes the program (`script`; `None`: the setup's mounted post). A
/// cached table verdict that stands because the mounted machine gives no
/// table to judge says so on its line. Each line carries its finding as
/// data (#5859).
#[must_use]
pub fn post_warnings(
    world: &World,
    op_name: &str,
    op: &Operation,
    path: &Toolpath,
    cached: &[Warning],
    script: Option<&str>,
) -> Vec<PostWarning> {
    let m = merged(world, op_name, op, path, cached, script);
    m.warnings
        .iter()
        .filter(|w| w.blocks_post())
        .map(|w| match &m.held {
            Some((kept, note)) if kept.contains(w) => post_warning(op_name, format!("{op_name}: {w} - this refusal is kept from the last generation, because it cannot be judged again: {note}"), w),
            _ => post_warning(op_name, format!("{op_name}: {w}"), w),
        })
        .collect()
}

/// The post warning `text` of operation `op_name` with the data of its
/// finding `w`: the kind and the move of the verify tool's findings (#5859).
#[must_use]
pub fn post_warning(op_name: &str, text: String, w: &Warning) -> PostWarning {
    let (kind, at) = crate::verify::kind_and_move(w);
    let finding = serde_json::to_value(w).unwrap_or_default();
    PostWarning::found(text, WarnInfo { op: op_name.to_owned(), kind, at: Some(at), blocks_post: w.blocks_post(), finding })
}

/// The operation key and the finding that [`post_warning`] put in `w`.
/// `None`: a post script or the engine wrote `w`, and its text is all
/// there is (also for a finding with a measurement that is not finite).
#[must_use]
pub fn finding_of(w: &PostWarning) -> Option<(&str, Warning)> {
    use serde::Deserialize;
    let info = w.info.as_ref()?;
    Warning::deserialize(&info.finding).ok().map(|finding| (info.op.as_str(), finding))
}

/// [`effective_warnings`] for an operation entity in `world` (#5769).
#[must_use]
pub fn entity_warnings(world: &World, entity: &Entity) -> Vec<Warning> {
    let Some(cache) = model::toolpath_of(world, entity) else {
        return Vec::new();
    };
    let Some(op) = model::operation_of(world, entity) else {
        return cache.warnings;
    };
    let Some(op_name) = model::name_of(world, entity) else {
        return cache.warnings;
    };
    effective_warnings(world, &op_name, &op, &cache.path, &cache.warnings)
}

fn observe_rev<T: flecs_ecs::prelude::ComponentId + flecs_ecs::core::DataComponent>(
    world: &World,
    rev: &std::sync::Arc<std::sync::atomic::AtomicU64>,
) {
    use flecs_ecs::prelude::SystemAPI;
    let rev = rev.clone();
    world
        .observer::<flecs_ecs::prelude::flecs::OnSet, &T>()
        .add_event(flecs_ecs::prelude::flecs::OnRemove)
        .each(move |_| {
            rev.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
}

fn cache_of(world: &World) -> crate::schema::FirstTraverseCache {
    use flecs_ecs::core::WorldGet;
    if let Some(cache) = world.try_get::<&crate::schema::FirstTraverseCache>(Clone::clone) {
        return cache;
    }
    let cache = crate::schema::FirstTraverseCache::default();
    world.set(cache.clone());
    let rev = &cache.rev;
    observe_rev::<crate::schema::SetupDef>(world, rev);
    observe_rev::<crate::schema::ActiveSetup>(world, rev);
    observe_rev::<crate::schema::MachineDef>(world, rev);
    observe_rev::<crate::schema::FixtureDef>(world, rev);
    observe_rev::<crate::schema::Location>(world, rev);
    observe_rev::<crate::schema::Facets>(world, rev);
    observe_rev::<crate::schema::StockDef>(world, rev);
    observe_rev::<crate::schema::WcsFlip>(world, rev);
    // The document's post decides the live recheck (rotary order, axis-top
    // traverse), so a switch of post moves the revision.
    observe_rev::<crate::schema::PostRef>(world, rev);
    observe_rev::<crate::schema::ToolDef>(world, rev);
    observe_rev::<crate::schema::Operation>(world, rev);
    observe_rev::<crate::schema::Toolpath>(world, rev);
    display_revision_inputs::observe(world, rev);
    cache
}

/// World-input revision for derived display reads. The post still judges fresh.
#[must_use]
pub fn cache_revision(world: &World) -> u64 {
    use flecs_ecs::core::WorldGet;
    use std::sync::atomic::Ordering;

    world
        .try_get::<&crate::schema::FirstTraverseCache>(|cache| cache.rev.load(Ordering::Relaxed))
        .unwrap_or_else(|| cache_of(world).rev.load(Ordering::Relaxed))
}

/// Revision-keyed cached [`entity_warnings`] for UI state and banners (#5886).
/// Unchanged frames hit the cache without cloning meshes or re-evaluating `OpFrame::material_of`.
/// The key also carries the digest of the mounted post script (#8490): the
/// axis-top trust reads that text, and an edit outside the app moves no
/// observed component, revision included.
#[must_use]
pub fn entity_warnings_cached(world: &World, entity: &Entity) -> std::sync::Arc<Vec<Warning>> {
    use flecs_ecs::core::EntityViewGet;
    let cache = cache_of(world);
    let rev = cache.rev.load(std::sync::atomic::Ordering::Relaxed);
    let sig = entity
        .entity_view(world)
        .try_get::<&crate::schema::Toolpath>(|tp| tp.path_sig())
        .unwrap_or(0);
    let setup = entity.entity_view(world).try_get::<&crate::schema::Operation>(|o| o.setup.clone()).flatten();
    let key = (entity.0, sig, super::first_traverse_entry::mounted_script_digest(world, setup.as_deref()));
    {
        let slots = match cache.slots.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if slots.0 == rev
            && let Some(hit) = slots.1.get(&key)
        {
            return std::sync::Arc::clone(hit);
        }
    }
    let computed = std::sync::Arc::new(entity_warnings(world, entity));
    let mut slots = match cache.slots.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if slots.0 != rev {
        slots.0 = rev;
        slots.1.clear();
    }
    slots.1.insert(key, std::sync::Arc::clone(&computed));
    computed
}

#[path = "display_revision_inputs.rs"]
mod display_revision_inputs;
