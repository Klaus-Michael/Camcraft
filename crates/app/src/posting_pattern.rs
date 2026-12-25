//! Pattern folders at the post (#3012): which sections the program
//! writes for a folder's copies, and the gate that judges each copy
//! against the machine travel and the fixtures.
//!
//! Provenance: linear and grid part patterns as general CAM practice;
//! the link between copies is the clearance-plane rapid of
//! `cl::transform::copies`. Our own law; no vendor material consulted.
//!
//! By tool: each member is one section that cuts every enabled copy,
//! linked at its clearance plane, so the tool changes once. By part:
//! the members cut copy 1, then copy 2, and so on, one section each.
//! Every copy posts in the setup's own WCS; the moves are shifted, the
//! work offset is not.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use flecs_ecs::prelude::{Entity, World};

use crate::cl::transform::copies;
use crate::cl::Toolpath as ClPath;
use crate::machine::{kind, Extent, Kind};
use crate::model;
use crate::pattern_folder::{enabled_offsets, folders, member_problem};
use crate::schema::{PatternDef, PatternOrder};

/// One section of the posted program.
pub(super) struct Unit {
    pub name: String,
    pub entity: Entity,
    /// The copies' shifts; empty for an operation outside a folder (its
    /// own path, untouched).
    pub offsets: Vec<[f64; 3]>,
    /// The operation's last section: its after-action and its setup
    /// change ride this one only.
    pub last: bool,
}

/// The path a unit posts: the cache itself, or its joined copies.
pub(super) fn path_for<'a>(unit: &Unit, path: &'a ClPath, link_z: f64) -> Result<Cow<'a, ClPath>, String> {
    if unit.offsets.is_empty() {
        return Ok(Cow::Borrowed(path));
    }
    copies(path, &unit.offsets, link_z).map(Cow::Owned).map_err(|e| e.to_string())
}

fn label(world: &World, key: &str) -> String {
    model::find_by_name(world, key).map_or_else(|| key.to_owned(), |e| model::operation_label(world, key, &e))
}

/// The folders that make copies (not suppressed, with a posted member),
/// each with its posted members in folder order.
fn active(world: &World, ops: &[(String, Entity)]) -> Vec<Active> {
    folders(world)
        .into_iter()
        .filter(|(_, def)| !def.suppressed)
        .filter_map(|(name, def)| {
            let posted: Vec<String> =
                def.members.iter().filter(|m| ops.iter().any(|(n, _)| n == *m)).cloned().collect();
            (!posted.is_empty()).then_some((name, def, posted))
        })
        .collect()
}

/// One active folder: its key, its pattern and its posted members.
type Active = (String, PatternDef, Vec<String>);

/// A folder the post cannot write, by name. `all` is every active
/// folder: an operation that two of them name has no one shift.
fn refusal(world: &World, (name, def, posted): &Active, all: &[Active], ops: &[(String, Entity)]) -> Option<String> {
    let folder = label(world, name);
    // #8206: the folder's declared setup is read before anything else of
    // the folder - a reference to a gone setup refuses by name.
    if let Some(declared) = def.setup.as_deref()
        && let Some(why) = super::declared_setup_problem(world, &folder, super::DeclaringRow::PatternFolder, declared)
    {
        return Some(why);
    }
    for (other, _, theirs) in all.iter().filter(|(other, _, _)| other != name) {
        if let Some(m) = posted.iter().find(|m| theirs.contains(*m)) {
            return Some(format!(
                "{folder}: member '{}' is also in pattern folder '{}' - an operation belongs to one folder only; set the members of one folder again",
                label(world, m),
                label(world, other)
            ));
        }
    }
    let setup = def.setup.as_deref();
    let square = crate::setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .is_none_or(|loc| matches!(super::wcs_rotation::offset_frame(&loc), super::wcs_rotation::OffsetFrame::Square));
    if !square || crate::setup_wcs_flip::of_setup(world, setup).iter().any(|f| *f) {
        return Some(format!(
            "{folder}: the setup's WCS is turned or flipped - a pattern folder copies along an unturned WCS only"
        ));
    }
    let home = crate::setup::effective(world, setup);
    for m in &def.members {
        let Some(e) = model::find_by_name(world, m) else {
            return Some(format!("{folder}: member '{m}' is gone - set the folder's members again"));
        };
        if let Some(why) = member_problem(world, m, &e) {
            return Some(format!("{folder}: {why}"));
        }
        if crate::program_entry::effective_setup(world, &e) != home {
            return Some(format!("{folder}: member '{}' is in another setup - move it back or take it out", label(world, m)));
        }
    }
    // The posted members stand together, in folder order (the row law).
    let at = ops.iter().position(|(n, _)| *n == posted[0]);
    let together = at.is_some_and(|i| ops.get(i..i + posted.len()).is_some_and(|s| s.iter().map(|(n, _)| n).eq(posted.iter())));
    if !together {
        return Some(format!(
            "{folder}: its member operations must stand directly after it, in folder order - reorder them"
        ));
    }
    None
}

/// The program's sections in order, the folders expanded. A folder the
/// post cannot write refuses the whole program, by name.
pub(super) fn plan(world: &World, ops: &[(String, Entity)]) -> Result<Vec<Unit>, String> {
    let active = active(world, ops);
    let mut owner: HashMap<&str, usize> = HashMap::new();
    for (i, folder) in active.iter().enumerate() {
        if let Some(why) = refusal(world, folder, &active, ops) {
            return Err(why);
        }
        owner.extend(folder.2.iter().map(|m| (m.as_str(), i)));
    }
    let mut out = Vec::with_capacity(ops.len());
    let mut written: HashSet<usize> = HashSet::new();
    for (name, entity) in ops {
        let Some(f) = owner.get(name.as_str()).copied() else {
            out.push(Unit { name: name.clone(), entity: *entity, offsets: Vec::new(), last: true });
            continue;
        };
        // A folder writes all its sections where its first member stands
        // (the row law keeps the members together). The members are taken
        // by name, never by a count of the rows that follow.
        let Some((_, def, posted)) = active.get(f).filter(|_| written.insert(f)) else {
            continue;
        };
        let members: Vec<(String, Entity)> =
            posted.iter().filter_map(|m| ops.iter().find(|(n, _)| n == m).cloned()).collect();
        let shifts: Vec<[f64; 3]> = enabled_offsets(def).into_iter().map(|(_, o)| o).collect();
        match def.order_mode {
            PatternOrder::ByTool => out.extend(
                members.into_iter().map(|(name, entity)| Unit { name, entity, offsets: shifts.clone(), last: true }),
            ),
            PatternOrder::ByPart => {
                for (k, shift) in shifts.iter().enumerate() {
                    let last = k + 1 == shifts.len();
                    out.extend(members.iter().map(|(name, entity)| Unit {
                        name: name.clone(),
                        entity: *entity,
                        offsets: vec![*shift],
                        last,
                    }));
                }
            }
        }
    }
    Ok(out)
}

/// Each section of the program as its operation and the shifts of the copies
/// it cuts: one zero shift outside a folder. A folder that the post refuses
/// ([`pattern_problems`] names it) leaves the members at their own place.
pub(crate) fn placed_sections(world: &World, ops: &[(String, Entity)]) -> Vec<(String, Entity, Vec<[f64; 3]>)> {
    let own = || vec![[0.0; 3]];
    match plan(world, ops) {
        Ok(units) => units.into_iter().map(|u| (u.name, u.entity, if u.offsets.is_empty() { own() } else { u.offsets })).collect(),
        Err(_) => ops.iter().map(|(n, e)| (n.clone(), *e, own())).collect(),
    }
}

/// The pattern clause of the verification gate: each shifted copy of a
/// member is judged against its setup's machine travel and fixtures,
/// as copy 1 is by the program's own clauses, and a 3D Finish copy also
/// by the finish envelope (#7262). A plan refusal blocks.
pub(super) fn pattern_problems(world: &World) -> Vec<String> {
    let Ok(ops) = super::program_ops(world) else {
        return Vec::new(); // the program's own refusal speaks first
    };
    let mut out = Vec::new();
    // #5817: the effective setups (the key of the program's own span
    // clause) that post a copy, each with the extent of its copies.
    let mut spans: Vec<(Option<String>, Extent)> = Vec::new();
    let active = active(world, &ops);
    for folder in &active {
        if let Some(why) = refusal(world, folder, &active, &ops) {
            out.push(why);
            continue;
        }
        let (name, def, posted) = folder;
        let (_, machine) = crate::machine::of_setup(world, def.setup.as_deref());
        let (turning, fixed) = crate::fixture::workholding_for(world, def.setup.as_deref());
        let meshes = crate::fixture::meshes_for(world, def.setup.as_deref());
        for (copy, shift) in enabled_offsets(def).into_iter().filter(|(_, o)| *o != [0.0; 3]) {
            for m in posted {
                let Some(e) = model::find_by_name(world, m) else { continue };
                let (Some(op), Some(cache)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else {
                    continue; // the post's own walk refuses a lost op by name
                };
                let at = format!("{} copy {copy} ({})", label(world, m), label(world, name));
                let path = match copies(&cache.path, &[shift], 0.0) {
                    Ok(p) => p,
                    Err(why) => {
                        out.push(format!("{at}: {why}"));
                        continue;
                    }
                };
                if let Some(machine) = &machine {
                    let (_, origin) = super::wcs_context(world, op.setup.as_deref());
                    let mut check = crate::machine::MachineCheck::default();
                    let source = Some(crate::machine::SourceLocation::Operation(&at));
                    check.check_path(machine, source, &path, origin, [false; 3], true);
                    out.extend(check.problems);
                    let setup = crate::setup::effective(world, op.setup.as_deref());
                    let at = spans.iter().position(|(s, _)| *s == setup).unwrap_or_else(|| {
                        spans.push((setup.clone(), Extent::new()));
                        spans.len() - 1
                    });
                    if let Some((_, extent)) = spans.get_mut(at) {
                        extent.add_path(&path, &op.tool, tool_length(world, &op.tool));
                    }
                }
                match crate::fixture_struck::op_hits_at(world, Some(&e), &op, &path, &turning, &fixed, &meshes) {
                    Ok(hits) if !hits.is_empty() => {
                        let messages = crate::fixture_struck::live_messages(
                            world, (Some(&e), &op), &path, def.setup.as_deref(), (&turning, &fixed), &meshes, &hits,
                        );
                        out.extend(messages.into_iter().map(|message| format!("{at}: {message}")));
                    }
                    Ok(_) => {}
                    Err(why) => out.push(format!("{at}: {why}")),
                }
                out.extend(crate::operation::finish_scope::copy_finish_problems(world, m, &op, &path, shift, &at));
            }
        }
    }
    out.extend(copy_spans(world, &ops, spans));
    out
}

/// #5817: the span of each setup that posts a copy - its program
/// operations (the set that `machine::check_ops` spans) together with the
/// copies - against each stated slide length. A setup without copies is
/// judged by the program's own clause only, so no refusal is said twice.
fn copy_spans(world: &World, ops: &[(String, Entity)], spans: Vec<(Option<String>, Extent)>) -> Vec<String> {
    let mut out = Vec::new();
    for (setup, mut extent) in spans {
        let (_, Some(machine)) = crate::machine::of_setup(world, setup.as_deref()) else { continue };
        // The kinds whose slides `check_ops` does not span (a lathe judges
        // its posted meridian; the sheet and wire kinds have their own walk).
        if matches!(kind(Some(&machine)), Kind::Lathe | Kind::Waterjet | Kind::Laser | Kind::Plasma | Kind::WireEdm) {
            continue;
        }
        for (_, e) in ops {
            let (Some(op), Some(cache)) = (model::operation_of(world, e), model::toolpath_of(world, e)) else { continue };
            if crate::setup::effective(world, op.setup.as_deref()) == setup {
                extent.add_path(&cache.path, &op.tool, tool_length(world, &op.tool));
            }
        }
        let label = setup.as_ref().map_or_else(
            || "the program with its pattern copies".to_owned(),
            |n| format!("setup {n} with its pattern copies"),
        );
        let mut check = crate::machine::MachineCheck::default();
        check.check_span(&machine, &label, &extent);
        out.extend(check.problems);
    }
    out
}

/// The posted members of each folder that makes copies past copy 1, by
/// key: each is posted again at a shift, so the section that follows it
/// starts from where its last copy left the machine, not from its own end
/// (fourth review of #5105).
pub(crate) fn copied_members(world: &World, ops: &[(String, Entity)]) -> HashSet<String> {
    active(world, ops)
        .into_iter()
        .filter(|(_, def, _)| enabled_offsets(def).iter().any(|(_, o)| *o != [0.0; 3]))
        .flat_map(|(_, _, posted)| posted)
        .collect()
}

/// #5903: the length that lifts a path's Z to the gauge line - the whole
/// protrusion of the installed tool `name` (flute + shank + holder, after a
/// modelled body), as `machine::check_ops` reads it. A tool that is lost or
/// whose body cannot be judged gives NaN, so the span check refuses the Z
/// span by the tool's name; it never guesses a length.
fn tool_length(world: &World, name: &str) -> f64 {
    let Some(entity) = model::find_by_name(world, name) else { return f64::NAN };
    let Some(tool) = model::tool_of(world, &entity) else { return f64::NAN };
    crate::tool_body::judged(world, &entity, tool)
        .map_or(f64::NAN, |(t, _)| t.flute_len + t.shank_len + t.holder_len)
}

/// The not-judged line for copies: the stock sim walks each member once,
/// at copy 1, so the stock and model verdicts say nothing of the others
/// (a 3D Finish copy has its own envelope check, #7262).
pub(super) fn not_judged(world: &World) -> Option<String> {
    let ops = super::program_ops(world).ok()?;
    let names: Vec<String> = active(world, &ops)
        .into_iter()
        .filter(|(_, def, _)| enabled_offsets(def).iter().any(|(_, o)| *o != [0.0; 3]))
        .map(|(name, _, _)| label(world, &name))
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "pattern copies ({}): the stock sim judges each member at copy 1 only - the other copies are checked for machine travel and fixtures; a 3D Finish copy is also checked by the finish envelope against model and stock, each other copy not against stock or model",
            names.join(", ")
        )
    })
}
