//! The tool law's gate half (M10.1 B): the world-reading questions the
//! commands and the ribbon ask of the `tool_kinds` table - does the
//! active setup hold a tool that can cut this kind, does this named tool
//! fit it, and would a tool retype strand an operation that uses it.
//!
//! Provenance: our own command-layer design (validate early, AGENTS.md
//! Prime Directive), read against the table in `tool_law`; no vendor
//! material consulted.
//!
//! Every function here is a pure read returning `None` when the door is
//! open and the refusal text when it is shut, so `CreateOperation`,
//! `EditOperationLinks`, `ChangeOperationKind`, `ChangeTool` and the
//! ribbon's darkening all speak one sentence for one fact. Tools are a
//! document-wide library; "the active setup's tools" is that library as
//! seen from the setup new work joins, and the refusal names the setup.
//! Opening or viewing an existing operation is never refused - viewing
//! is not cutting. What an existing op's tool has become since it was
//! made is M10.1 C's after-state: [`tool_problem`] names it, generation
//! and the post refuse on it, the tree and the page show it.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::schema::Operation;
use crate::tools::{CutterHand, Tool, ToolKind};

use super::KindInfo;
use super::OpParams;

#[path = "tool_gate_order.rs"]
mod order;

/// The kinds as one phrase: "drill", "flat end mill or bull-nose",
/// "drill, tap or boring bar".
#[must_use]
pub fn kinds_phrase(kinds: &[ToolKind]) -> String {
    // #3369: a form mill cuts no operation yet, so no refusal offers it
    // beside a kind that does.
    let read: Vec<&ToolKind> = kinds.iter().filter(|k| **k != ToolKind::FormMill).collect();
    let shown = if read.is_empty() { kinds.iter().collect() } else { read };
    let words: Vec<String> = shown.iter().map(ToString::to_string).collect();
    match words.split_last() {
        None => String::from("tool"),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

/// The setup's name as a refusal speaks it: the active setup, or - in a
/// document that declares none (the implicit-setup law) - "the setup",
/// the name the browser's single Setup row wears.
fn setup_words(world: &World) -> String {
    match crate::setup::active(world) {
        Some(name) => format!("{name}'s"),
        None => String::from("the setup's"),
    }
}

/// The tool library, name-sorted, with each tool's kind. #3368: a flat
/// or ball taper tip fits no operation yet, so it is not offered; nor
/// is a form mill (#3369) or a held tool (#4691, #8054).
fn library(world: &World) -> Vec<(String, ToolKind)> {
    model::named_entities(world)
        .into_iter()
        .filter_map(|(name, e)| model::tool_of(world, &e).map(|t| (name, t)))
        .filter(|(_, t)| {
            !camcraft_tools::taper::is_unread_tip(t) && t.kind != ToolKind::FormMill && repair_hold(t).is_none()
        })
        .map(|(name, t)| (name, t.kind))
        .collect()
}

/// The tools the kind's family accepts, sorted by name. For the Slot
/// kind the ball tools come first (a stable sort keeps the name order
/// inside each group).
#[must_use]
pub fn fitting_tools(world: &World, info: &KindInfo) -> Vec<String> {
    let mut fit: Vec<(String, ToolKind)> = library(world).into_iter().filter(|(_, k)| info.accepts(*k)).collect();
    // The quick-add mounts the last name here (#4741, #1531, #5776).
    order::order(info.ty, &mut fit);
    fit.into_iter().map(|(n, _)| n).collect()
}

/// Why a kind cannot be created right now: no tool in the active
/// setup's list belongs to its family. `None` when one does.
#[must_use]
pub fn create_refusal(world: &World, info: &KindInfo) -> Option<String> {
    // #532: a kind that mounts no library tool needs none to exist.
    if !info.mounts_tool() || library(world).iter().any(|(_, k)| info.accepts(*k)) {
        return None;
    }
    let hint = catalog_suggestion(&crate::tools::catalog(), info.tool_kinds)
        .map(|s| format!(" - {s}"))
        .unwrap_or_default();
    Some(format!(
        "No {} in {} tools - a {} operation cuts with one; add it to the tool library{hint}",
        kinds_phrase(info.tool_kinds),
        setup_words(world),
        info.label
    ))
}

/// The everyday size a suggestion aims at when the refusal knows no
/// hole or region size (M13.4): 6 mm, the middle of the starter
/// catalog's drill and end-mill ladders - a common shop size, not the
/// smallest (a 2 mm drill is the breakable one, a poor default).
const SUGGEST_SIZE_MM: f64 = 6.0;

/// The size a tool is bought by: a blade's or insert's ground width
/// (every catalog blade shares one 16 mm toolholder body, so the body
/// says nothing), everything else its cutting diameter.
fn bought_size(t: &Tool) -> f64 {
    match t.kind {
        ToolKind::Groove | ToolKind::Thread | ToolKind::Form if t.width > 0.0 => t.width,
        _ => t.diameter,
    }
}

/// M13.4, the tool law's catalog hint: the starter-catalog entry the
/// refusal suggests - of the family's first kind the catalog stocks
/// (the family lists its primary kind first), the one nearest the
/// everyday size, a tie to the smaller, a full tie to the lower name
/// (#3170: a deterministic rule, so the hint never depends on the
/// catalog's file order). `None` when the catalog holds
/// no tool of any fitting kind: then the refusal says nothing extra
/// rather than suggest a tool that cannot cut the op. Non-finite sizes
/// never win (total ordering on the distance, NaN last).
#[must_use]
pub fn catalog_suggestion(catalog: &[(&str, Tool)], kinds: &[ToolKind]) -> Option<String> {
    let (name, tool) = kinds.iter().find_map(|kind| {
        catalog
            .iter()
            // #3368: never a flat or ball tip the operations refuse.
            .filter(|(_, t)| t.kind == *kind && bought_size(t).is_finite() && t.tip_form.is_sharp())
            .min_by(|(na, a), (nb, b)| {
                let (sa, sb) = (bought_size(a), bought_size(b));
                (sa - SUGGEST_SIZE_MM)
                    .abs()
                    .total_cmp(&(sb - SUGGEST_SIZE_MM).abs())
                    .then(sa.total_cmp(&sb))
                    .then_with(|| na.cmp(nb))
            })
    })?;
    Some(format!(
        "add '{name}' ({} mm {}) from the catalog?",
        bought_size(tool),
        tool.kind
    ))
}

/// #4031: the built-in posts whose spindle word is a bare M3 - no
/// reverse path, so not even a Thread operation that asks to reverse
/// can run a left-hand cutter on them: the ask would reach a post that
/// cannot answer it with M4. The posts that state the
/// `millSpindleReverse` manifest flag (Fanuc, Mazak, Mach4, Siemens
/// 810M, Haas since #1977, Tormach since #4228, grblHAL and Grbl 1.1
/// since #4292) are NOT here, and neither is a post of the user's own
/// (`PostRef::File`) - the post engine refuses a reverse ask its script
/// cannot voice, so for those only the REQUEST below is checked.
const M3_ONLY_POSTS: &[&str] = &[
    "Doosan DNM",
    "FluidNC",
    "Makera Carvera",
    "Heidenhain",
    "Heidenhain Klartext",
];

/// Does the operation ask the spindle to reverse (the M4 ask, #988)?
/// Today only a Thread operation with `spindle_reverse` asks - it is
/// the one path that calls `ask_reverse_spindle` and posts M4. The
/// cutter hand is judged against this REQUEST, never against the post
/// script alone: a permitted post does not make the operation reverse.
#[must_use]
pub fn requests_reverse(params: &OpParams) -> bool {
    matches!(params, OpParams::Thread { passes, .. } if passes.spindle_reverse)
}

/// Why a left-hand cutter cannot cut with `info`'s family on the setup
/// context's post (#4031): a left-hand cutter cuts turning M4, so the
/// OPERATION must ask the spindle to reverse - and the post must be
/// able to answer the ask. Refused by name when the operation does not
/// request reverse rotation (a permitted post reverses nothing on its
/// own), or when the post writes a bare M3 and never M4 even for a
/// Thread op that asks. `None` for a right-hand cutter, and for a
/// left-hand cutter whose operation asks on a post that reverses.
fn left_cutter_refusal(
    world: &World,
    setup: Option<&str>,
    def: &Tool,
    tool: &str,
    info: &KindInfo,
    asks_reverse: bool,
) -> Option<String> {
    if def.cutter_hand != CutterHand::Left {
        return None;
    }
    let post = crate::setup_mount::post_of(world, setup);
    if let Some(name) = crate::posting::post_name(&post)
        && M3_ONLY_POSTS.contains(&name)
    {
        return Some(format!(
            "'{tool}' is a left-hand cutter: the {name} post starts its spindle M3 and never reverses it (no M4) - a {} operation with it would cut backwards; use a right-hand cutter, or post with a spindle that reverses",
            info.label
        ));
    }
    // #4292: the Grbl 1.1 post writes M4 only for a machine that states
    // a spindle direction output; the post refuses the same case by name.
    if asks_reverse
        && crate::posting::post_name(&post) == Some("Grbl 1.1")
        && crate::setup_mount::machine_of(world, setup).1.and_then(|m| m.spindle_direction_output) != Some(true)
    {
        return Some(format!(
            "'{tool}' is a left-hand cutter: the Grbl 1.1 post reverses the spindle (M4) only when the machine file states a spindle direction output (spindle.direction_output: true) - a {} operation with it would cut backwards on a board without that output; state the output in the machine file, or use a right-hand cutter",
            info.label
        ));
    }
    (!asks_reverse).then(|| {
        format!(
            "'{tool}' is a left-hand cutter: a {} operation does not ask the spindle to reverse (no M4), so the cutter would turn backwards - use a right-hand cutter, or a Thread operation with 'spindle reverse' set",
            info.label
        )
    })
}

/// Why the named tool cannot cut this kind. `None` when it can, and
/// also when the name is not a tool - existence is `check_tool`'s door,
/// not this one. When the whole setup holds nothing that fits, the
/// setup-level sentence answers instead (it names the real fix).
#[must_use]
pub fn tool_refusal(world: &World, info: &KindInfo, tool: &str, asks_reverse: bool) -> Option<String> {
    let def = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e))?;
    if let Some(why) = repair_hold(&def) {
        return Some(format!("'{tool}' is held because {why}"));
    }
    let kind = def.kind;
    if info.accepts(kind) {
        return unread_tip_refusal(&def, tool, info).or_else(|| {
            left_cutter_refusal(world, crate::setup::active(world).as_deref(), &def, tool, info, asks_reverse)
        });
    }
    if let Some(none_fit) = create_refusal(world, info) {
        return Some(none_fit);
    }
    Some(format!(
        "'{tool}' is a {kind}; a {} operation cuts with a {}",
        info.label,
        kinds_phrase(info.tool_kinds)
    ))
}

/// #3368: a chamfer mill with a flat or ball tip, refused by name for
/// every operation until its generator, simulation and collision laws
/// read the tip (the consumer sub-issues of #3351). Read as a sharp cone,
/// it is a smaller tool than the real one, and its toolpath can gouge.
/// The creation door ([`tool_refusal`]) and the generation and post door
/// ([`tool_problem`]) both say it, so a tool edited to such a tip after
/// its operations exist is refused too.
fn unread_tip_refusal(def: &Tool, tool: &str, info: &KindInfo) -> Option<String> {
    // #3369: no generator reads a form mill's outline yet. The 2D
    // Chamfer names the edge form work that opens it (#896).
    if def.kind == ToolKind::FormMill {
        let opens = if info.ty == super::OpType::Chamfer2D {
            " - the edge form work (#896) opens the 2D Chamfer to it"
        } else {
            ""
        };
        return Some(format!(
            "'{tool}' is a form mill: a {} operation does not read its form outline yet{opens}",
            info.label
        ));
    }
    camcraft_tools::taper::is_unread_tip(def).then(|| {
        format!(
            "'{tool}' has a {} tip: the tip form is not read by a {} operation yet - use a chamfer mill with a sharp tip",
            def.tip_form, info.label
        )
    })
}

/// Why a tool's definition cannot change kind from `prev` to `next`:
/// an operation that names it would be left holding a tool its family
/// cannot cut with. A kind-keeping edit (diameter, lengths) is never
/// refused here - a mismatch that predates this law is C's after-state,
/// not a lock on the library.
#[must_use]
pub fn retype_refusal(world: &World, tool: &str, prev: ToolKind, next: ToolKind) -> Option<String> {
    if prev == next {
        return None;
    }
    let stranded: Vec<(String, &'static KindInfo)> = model::named_entities(world)
        .into_iter()
        .filter_map(|(name, e)| model::operation_of(world, &e).map(|op| (name, op)))
        .filter(|(_, op)| op.tool == tool)
        .map(|(name, op)| (name, op.params.kind().info()))
        .filter(|(_, info)| !info.accepts(next))
        .collect();
    let (first, info) = stranded.first()?;
    let more = match stranded.len().saturating_sub(1) {
        0 => String::new(),
        1 => String::from(" (and 1 more operation)"),
        n => format!(" (and {n} more operations)"),
    };
    Some(format!(
        "'{tool}' cannot become a {next}: {first}{more} uses it, and a {} operation cuts with a {} - give it another tool first",
        info.label,
        kinds_phrase(info.tool_kinds)
    ))
}

/// The slot door's sentence (#3475): both sizes and the largest tool that
/// fits, in the document's unit, by the slot generator's own rule
/// (`machining2d::slot_centre_band`). `None` when the tool fits, or when
/// the numbers are no slot at all (`is_sane` and the generator name those).
#[must_use]
pub fn slot_fit_refusal(tool: &str, diameter: f64, width: f64, leave: f64, unit: crate::units::Unit) -> Option<String> {
    if !matches!(crate::machining2d::slot_centre_band(width, diameter, leave), Ok(None)) {
        return None;
    }
    let l = |v: f64| {
        let s = crate::units::len(v, unit, 3);
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        format!("{s} {}", unit.suffix())
    };
    let walls = if leave > 0.0 { format!(" with {} left on each wall", l(leave)) } else { String::new() };
    let room = width - 2.0 * leave;
    let fix = if room > 0.0 {
        format!("choose a tool of {} or less", l(room))
    } else {
        String::from("no tool fits - make the stock to leave smaller")
    };
    Some(format!("the tool '{tool}' is {} wide and the slot is {} wide{walls}: {fix}", l(diameter), l(width)))
}

/// Why a tool's diameter cannot change to `diameter` (#3475): a plain
/// Slot that uses the tool would be left with a tool wider than the slot.
#[must_use]
pub fn resize_refusal(world: &World, tool: &str, diameter: f64) -> Option<String> {
    let unit = crate::units::of(world);
    model::named_entities(world)
        .into_iter()
        .filter_map(|(name, e)| model::operation_of(world, &e).map(|op| (name, op)))
        .filter(|(_, op)| op.tool == tool)
        .filter(|(_, op)| super::slot_width_is_stated(world, op.setup.as_deref(), &op.src, &op.params))
        .find_map(|(name, op)| match op.params {
            crate::operation::OpParams::Slot { width, stock_to_leave, .. } => {
                slot_fit_refusal(tool, diameter, width, stock_to_leave, unit).map(|why| format!("{name} uses it: {why}"))
            }
            _ => None,
        })
}

/// #4691, #8054: a project can retain an invalid dovetail, or a diameter off
/// its indexable body, for repair. It reads the law of tool edits: a repair clears it.
fn repair_hold(tool: &Tool) -> Option<String> {
    if tool.kind == ToolKind::Dovetail { tool.why_not_sane() } else { tool.indexable_diameter_refusal() }
}

/// M10.1 C, the honest after-state: why an existing operation cannot be
/// cut with the tool it names - the tool was deleted (or its name now
/// belongs to something that is not a tool), it is held for repair, or
/// its kind is incompatible with the op's family. `None`
/// when the tool fits. A pure read of the live world, so the warning
/// surfaces the moment the op is read and clears the moment the world
/// is mended (an undo of the delete, a reassignment, a retype back) -
/// nothing is stored, nothing in the project file changes.
#[must_use]
pub fn tool_problem(world: &World, op_name: &str, op: &Operation) -> Option<String> {
    let info = op.params.kind().info();
    let wants = format!(
        "a {} operation cuts with a {}",
        info.label,
        kinds_phrase(info.tool_kinds)
    );
    let tool = &op.tool;
    if !info.mounts_tool() {
        return (!tool.is_empty()).then(|| {
            format!("{op_name} names tool '{tool}'; a {} operation mounts none", info.label)
        });
    }
    let Some(entity) = model::find_by_name(world, tool) else {
        return Some(format!("{op_name}'s tool '{tool}' is gone; {wants}"));
    };
    let Some(def) = model::tool_of(world, &entity) else {
        return Some(format!("{op_name}'s tool '{tool}' is no longer a tool; {wants}"));
    };
    if let Some(why) = repair_hold(&def) {
        return Some(format!("{op_name}'s tool '{tool}' is held because {why}"));
    }
    // #3372: control compensation with a tip-formed tool, before the
    // kind fit - it holds whatever the operation learns to read (Wear
    // has no such refusal).
    let control = op.params.links().is_some_and(|l| l.approach.compensation == crate::links::Compensation::Control);
    if control && let Some(why) = camcraft_tools::tip_post::control_comp_refusal(&def) {
        return Some(format!("{op_name}'s tool '{tool}' {why}"));
    }
    if info.accepts(def.kind) {
        return unread_tip_refusal(&def, tool, info)
            .or_else(|| match &op.params {
                // #1531: the pattern the tool cuts; #8072: and the stock to leave.
                OpParams::Finish3D { .. } => super::finish3d_tool::params_refusal(tool, &def, &op.params),
                _ => None,
            })
            .map(|why| format!("{op_name}'s tool {why}"))
            .or_else(|| {
                left_cutter_refusal(
                    world,
                    op.setup.as_deref(),
                    &def,
                    tool,
                    info,
                    requests_reverse(&op.params),
                )
                .map(|why| format!("{op_name}'s tool {why}"))
            });
    }
    Some(format!("{op_name}'s tool '{tool}' is a {}; {wants}", def.kind))
}

/// [`tool_problem`] for an operation entity, as the tree, the page and
/// the post read it. `None` for an entity that is not an operation.
#[must_use]
pub fn tool_problem_of(world: &World, entity: &Entity) -> Option<String> {
    let op = model::operation_of(world, entity)?;
    let name = model::name_of(world, entity).unwrap_or_default();
    tool_problem(world, &name, &op)
}

/// A generation's tool: the tool, its body's envelope, its lathe body,
/// its drawn neck (#852; empty = none).
pub(super) type JobTool = (
    Tool,
    Option<camcraft_tools::holder_profile::HolderProfile>,
    Option<std::sync::Arc<camcraft_tools::lathe_holder::LatheClearance>>,
    Vec<camcraft_tools::holder_profile::HolderBand>,
);

/// The library tool a generation cuts with, as `collect_job` reads it:
/// the tool, its modelled body's envelope (#368), its lathe body's
/// clearance (#369) and its drawn neck (#852) - or the refusal by name.
/// A Face gets its widest sweep (#8826), so its live gate reads it too.
/// Kinds that mount no library tool (#532) never come here.
pub(super) fn job_tool(world: &World, op: &Operation) -> Result<JobTool, crate::machining2d::GenError> {
    use crate::machining2d::GenError;
    let Some(tool_entity) = model::find_by_name(world, &op.tool) else {
        return Err(GenError::Invalid(format!("no tool named '{}'", op.tool)));
    };
    let Some(tool) = model::tool_of(world, &tool_entity) else {
        return Err(GenError::Invalid(format!("'{}' is not a tool", op.tool)));
    };
    if let Some(why) = repair_hold(&tool) {
        return Err(GenError::Invalid(format!("tool '{}' is held because {why}", op.tool)));
    }
    let stored = tool.geom();
    let neck = crate::tool_cutter::neck_of(world, &tool_entity, &tool);
    let (tool, body) = crate::tool_body::judged(world, &tool_entity, tool)
        .map_err(|e| GenError::Invalid(format!("tool '{}': {e}", op.tool)))?;
    // #2199: judge the stated shank (or neck) below a holder foot drawn beside it.
    let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
    // #369: a lathe body is judged only by the turning family's
    // revolved-stock law; on any other op no law could read it, so the
    // op is refused by name rather than cut with it unjudged.
    let lathe_body = crate::tool_body_lathe::clearance_of(world, &tool_entity);
    if lathe_body.is_some() && op.params.kind().info().family() != super::Family::Turn {
        return Err(GenError::Invalid(format!(
            "tool '{}' carries a lathe-frame body, which only a turning operation judges - clear it or place a spindle body for this op",
            op.tool
        )));
    }
    let tool = crate::tools::Tool { rpm: crate::cutting_rows::rpm_in(world, op.setup.as_deref(), &tool), ..tool };
    Ok((super::planned_tool(tool, &op.params), body, lathe_body, neck)) // #8143: the speed is the op's row's (a tap's feed is pitch x it)
}
