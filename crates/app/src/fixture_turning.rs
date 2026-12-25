//! The turning chain of an operation (#1973): the AC trunnion's lines and
//! the track the post runs the path along, read from the document for the
//! fixture laws (`fixture_struck`) and the index-swing clauses
//! (`posting_swing_chain`). Moved out of `fixture` to keep that module
//! under 400 lines (third review of #5105).
//!
//! Provenance: rigid motion about fixed lines; our own `.mch` grammar and
//! post (`post::trunnion_ik`). Our own design otherwise.

use flecs_ecs::prelude::{Entity, World};

use crate::{machine, model};

/// The turning chain an operation's `path` rides (#1973): Some when the
/// op turns the work (a multi-axis or rotary kind, a 3+2 `Tilt`, a cross
/// drill - `operation::turns_work`) on a machine whose two work-turning
/// rotaries nest (an A cradle carrying a C platter, `fixture_chain`),
/// with the track the post runs the path along ([`chain_posting`]). The
/// fixed steel is then judged where the trunnion puts the tool. None
/// keeps the one-line law of [`crate::fixture::rotary_axis_of`]; so does a chain the
/// machine file cannot state (the index-swing clauses name it).
/// `op_entity` is the op itself, so that its place in program order is
/// its own, never that of an equal op (third review of #5105).
///
/// # Errors
/// A track that this reading cannot match to the post, by name: a
/// simultaneous section whose work offset is not at the world origin
/// ([`off_origin`]), a simultaneous section posted as pattern copies or
/// one that starts after them, or an op that is not in the program and
/// equals another one. Its fixed steel is then not judged, never read as
/// clear.
pub fn turning_chain_of(
    world: &World,
    op_entity: &Entity,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
) -> Result<Option<camcraft_sim::verify::TurningChain>, String> {
    turning_chain_at(world, Some(op_entity), op, path)
}

/// [`turning_chain_of`] with the op's entity when the caller has it; with
/// none, the op is found in program order by value, and an op that equals
/// another one is refused (which one it is cannot be told).
///
/// # Errors
/// As [`turning_chain_of`].
pub fn turning_chain_at(
    world: &World,
    op_entity: Option<&Entity>,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
) -> Result<Option<camcraft_sim::verify::TurningChain>, String> {
    if !crate::operation::turns_work(&op.params) {
        return Ok(None);
    }
    let Some(m) = machine::of_setup(world, op.setup.as_deref()).1 else { return Ok(None) };
    let crate::fixture_chain::ChainRead::Chain(cm) = crate::fixture_chain::chain_of(&m) else { return Ok(None) };
    if let Some(why) = mount_refusal(world, op.setup.as_deref()) {
        return Err(why);
    }
    // #7971 audit: the track reads the work through the chain's lines -
    // the bodies in the setup's frame, the lines of the unturned part
    // from the platter centre. A setup that is not known to be in that
    // frame is refused by name, never tracked as if the frame agreed.
    if let Some(why) = chain_refusal(world, op.setup.as_deref()) {
        return Err(format!("the trunnion track is not judged: {why}"));
    }
    let (_, wcs) = crate::posting::wcs_context(world, op.setup.as_deref());
    let posting = chain_posting(world, op_entity, op, path, &m, &cm)?;
    if let Some(why) = off_origin(posting, wcs) {
        return Err(why);
    }
    Ok(Some(chain_turning(&cm, path, wcs, posting)))
}

/// Why the track is not judged under the setup's trunnion mount (#5007,
/// `setup_trunnion::effective`), or None. A stated pivot and work datum
/// move the whole trunnion and the posted X Y Z, never the work against
/// the A and C lines: the solver picks its branch by the angles alone, so
/// the track and the lines stay as they are. A mount that does not
/// resolve is not judged, by name; so is a part offset from the C centre,
/// which the lines do not read (the app states it zero until #1970).
fn mount_refusal(world: &World, declared: Option<&str>) -> Option<String> {
    match crate::setup_trunnion::effective(world, declared) {
        Err(why) => Some(format!("the trunnion track is not judged: {why}")),
        Ok(Some(m)) if m.wcs_offset != [0.0; 3] => Some(
            "the trunnion track is not judged: the setup states a part offset from the C centre, which the track does not read"
                .to_string(),
        ),
        Ok(_) => None,
    }
}

/// Why the trunnion chain clauses must refuse the setup `declared` by
/// name (audit of #7971), or None. The chain reads its bodies through
/// `setup_align::facets_in`, in the setup's frame with the part as it
/// stands, and its lines through `ChainMachine::lines`, which place the
/// A line at the WCS origin less the C offset and the C line through the
/// origin: lines of the unturned part, with the zero taken for the
/// platter centre. The two agree in one frame only when the part stands
/// as modelled and the zero is the platter centre, so a setup that holds
/// the part turned, or that states a figure the chain's lines never read,
/// is not known to be in that frame: every clause that reads the sweep
/// refuses it by name, never judges it as if the frame agreed.
///
/// The mount's stated pivot and its `APivot`/`PartWcs`/`Machine` datums
/// are not refused here: they move the whole trunnion and the posted X Y
/// Z, never the work against the A and C lines (`mount_refusal`, #5007,
/// whose tests pin the track and the lines as they are under them, and
/// whose machine datum posts on a chain machine - a stated machine point
/// is a position of the mount, not a stated zero), and `PartWcs` resolves
/// to the platter centre while the part offset stays zero (#1970).
#[must_use]
pub fn chain_refusal(world: &World, declared: Option<&str>) -> Option<String> {
    let who = crate::setup::effective(world, declared)
        .map_or_else(|| "the document's setup".to_string(), |n| format!("setup '{n}'"));
    // (1) The part is turned (#326): the bodies are read in the setup's
    // turned frame, the lines are lines of the unturned part.
    if crate::setup_align::alignment(world, declared).is_some_and(|a| !crate::setup_align::is_identity_rot(a.rot)) {
        return Some(format!(
            "{who} holds the part turned (part alignment), and the chain reads its lines of the unturned part \
             with the part turn nowhere in them, so the sweep it would compute is not the work's"
        ));
    }
    // (2) The setup states where its WCS origin stands from the rotary
    // pivot (#5455): the origin less the stated figure is the point the
    // rotaries' lines meet. The chain's lines do not read the figure -
    // they place the A line at the origin less the C offset and the C
    // line through the origin, and their meeting point stands wherever
    // that offset puts it. A figure that is not the meeting point's
    // opposite contradicts the lines the chain places (the audit probe of
    // #7971: the origin on the A B pivot, the figure [0, 0, 0], the
    // lines' meeting point 40 mm above the origin), so the zero is not
    // known to be the platter centre they are placed from and the sweep
    // is not the work's. A figure that is it agrees with the lines and
    // states nothing the lines do not already carry.
    if let Some(v) = crate::posting::swing_pivot::stated(world, declared) {
        let meeting = crate::machine::of_setup(world, declared)
            .1
            .and_then(|m| match crate::fixture_chain::chain_of(&m) {
                crate::fixture_chain::ChainRead::Chain(cm) => Some((cm.root.clone(), cm.child.clone())),
                _ => None,
            })
            .and_then(|(root, child)| crate::fixture_chain::meeting_point(&[root, child], [0.0; 3]))
            .and_then(Result::ok);
        let agreed = meeting.is_some_and(|p| {
            (v[0] + p.x).abs() <= 1e-9 && (v[1] + p.y).abs() <= 1e-9 && (v[2] + p.z).abs() <= 1e-9
        });
        if !agreed {
            return Some(format!(
                "{who} states its WCS origin from the rotary pivot ([{:.3}, {:.3}, {:.3}]), a figure the chain's \
                 lines never read: they place their meeting point elsewhere, so the zero is not known to be the \
                 platter centre and the sweep is not the work's",
                v[0], v[1], v[2]
            ));
        }
    }
    None
}

/// Why a simultaneous section on the chain is not judged when its work
/// offset is not at the world origin (third review of #5105): the
/// non-RTCP AC trunnion pass solves the record's world X, Y and Z, with
/// the part origin at the C centre, and the track solves the program's
/// (world less the origin); the two agree only at the world origin.
#[must_use]
pub fn off_origin(posting: crate::fixture_chain::Posting, wcs: [f64; 3]) -> Option<String> {
    let simultaneous = matches!(posting, crate::fixture_chain::Posting::Simultaneous { .. });
    (simultaneous && wcs != [0.0; 3]).then(|| {
        format!(
            "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion with its work offset at ({:.3}, {:.3}, {:.3}), not at the world origin - the trunnion pass solves world coordinates, so the track cannot be matched to the posted motion",
            wcs[0], wcs[1], wcs[2]
        )
    })
}

/// Whether the post runs `op` through the non-RTCP AC trunnion pass: a
/// simultaneous section (`posting_section_mode::classify`) on a machine
/// whose control states no RTCP.
fn simultaneous(m: &crate::machine::Machine, op: &crate::schema::Operation, path: &crate::cl::Toolpath) -> bool {
    m.controller_rtcp == Some(false)
        && crate::posting::section_mode_of(&op.params, path).is_some_and(crate::post::SectionMode::is_simultaneous)
}

/// How the post runs `op` on the chain `cm` (#1973, review of #5105). A
/// simultaneous section through the non-RTCP pass starts where the
/// section before it in program order left the machine, as the pass
/// carries it: the pose a simultaneous section ended at (solved from
/// its own entry in turn), or the last tip of a section the pass left
/// alone with the tool upright. After a section that ends tilted the
/// pass refuses the next one by name, and the program's start has no
/// entry: none.
pub(crate) fn chain_posting(
    world: &World,
    op_entity: Option<&Entity>,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
    m: &crate::machine::Machine,
    cm: &crate::fixture_chain::ChainMachine,
) -> Result<crate::fixture_chain::Posting, String> {
    use crate::fixture_chain::{Entry, Posting};
    if !simultaneous(m, op, path) {
        return Ok(Posting::Indexed);
    }
    // The post's own predicate (review of #5219): the pass runs only for a
    // script that declares it; any other script writes the section's
    // rotary words itself, which the track does not follow.
    if !pass_declared(world, op.setup.as_deref())? {
        return Err(NO_PASS.to_string());
    }
    let Ok(ops) = crate::posting::program_ops(world) else { return Ok(Posting::Simultaneous { entry: None }) };
    let read = |e: &Entity| model::operation_of(world, e).zip(model::toolpath_of(world, e).map(|t| t.path));
    // The op's own place: by its entity; with none, by value, refused when
    // equal ops make it unknown (third review of #5105).
    let at = match op_entity {
        Some(me) => ops.iter().position(|(_, e)| e == me),
        None => {
            let mut same = ops.iter().enumerate().filter(|(_, (_, e))| read(e).is_some_and(|(o, p)| &o == op && &p == path));
            match (same.next(), same.next()) {
                (Some(_), Some(_)) => {
                    return Err("the trunnion track is not judged: two equal operations, so which section this is cannot be told".to_string())
                }
                (first, _) => first.map(|(i, _)| i),
            }
        }
    };
    let Some(at) = at else {
        return Ok(Posting::Simultaneous { entry: None });
    };
    // A pattern folder posts its members again at each copy (fourth review
    // of #5105): a copy starts where the copy before it left the machine,
    // and the section after the folder where the last copy did. The track
    // follows one section from its own entry, so a simultaneous section
    // posted as copies, or one whose entry is carried from such a section,
    // is not judged, by name.
    let copied = crate::posting::pattern_copied_members(world, &ops);
    if copied.contains(&ops[at].0) {
        return Err(COPIED.to_string());
    }
    let mut entry = None;
    // Whether `entry` was carried from a section posted as copies.
    let mut from_copies = false;
    for (name, e) in &ops[..at] {
        let Some((o, p)) = read(e) else { continue };
        let Some(last) = p.moves.last() else { continue };
        let (_, at_wcs) = crate::posting::wcs_context(world, o.setup.as_deref());
        let carried = simultaneous(m, &o, &p) && pass_declared(world, o.setup.as_deref()).unwrap_or(false);
        entry = if carried {
            cm.track(&p, at_wcs, Posting::Simultaneous { entry }).ok().and_then(|t| t.end).map(Entry::Solved)
        } else if last.axis.is_none_or(|a| a == [0.0, 0.0, 1.0]) {
            // The pass starts from the stream's last tip, in world
            // coordinates (third review of #5105); a section judged on the
            // track has its work offset at the world origin ([`off_origin`]).
            Some(Entry::Upright([last.to.x, last.to.y, last.to.z]))
        } else {
            None
        };
        from_copies = entry.is_some() && (copied.contains(name) || (carried && from_copies));
    }
    if from_copies {
        return Err(AFTER_COPIES.to_string());
    }
    Ok(Posting::Simultaneous { entry })
}

/// The refusal of a simultaneous section whose post does not run the pass.
const NO_PASS: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion whose post script does not run the trunnion pass (it does not declare trunnionInverseKinematics = true) - the script writes the section's rotary words itself, which the track does not follow";

/// The most script texts [`pass_declared`] keeps.
const SEEN_MAX: usize = 32;

/// Whether the setup's post runs the non-RTCP AC trunnion pass
/// (`dialect::runs_trunnion_pass`, the pass's own test), loaded once per
/// script text: the gate asks for every op, and a load runs the script.
///
/// # Errors
/// By name: a post script that cannot be read or does not load.
fn pass_declared(world: &World, declared: Option<&str>) -> Result<bool, String> {
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<u64, bool>>> = OnceLock::new();
    let not_judged = |why: String| format!("the trunnion track is not judged: {why}");
    let (name, text) = crate::posting::script_of(&crate::setup_mount::post_of(world, declared)).map_err(not_judged)?;
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    let key = h.finish();
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(&key).copied()) {
        return Ok(v);
    }
    let v = crate::post::dialect::runs_trunnion_pass(&text)
        .map_err(|e| not_judged(format!("post script {name} does not load: {e}")))?;
    if let Ok(mut m) = seen.lock() {
        // Bounded: each edited user script is one more text.
        if m.len() >= SEEN_MAX {
            m.clear();
        }
        m.insert(key, v);
    }
    Ok(v)
}

/// The refusal of a simultaneous section posted as pattern copies.
const COPIED: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion posted as pattern copies - each copy starts where the copy before it left the machine, which the track does not follow";
/// The refusal of a simultaneous section whose entry is carried from pattern copies.
const AFTER_COPIES: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion that starts after pattern copies - the post carries its entry from the last copy, which the track does not follow";

/// The chain's lines as the fixture laws read them.
#[must_use]
pub fn chain_links(cm: &crate::fixture_chain::ChainMachine, wcs: [f64; 3]) -> Vec<camcraft_sim::verify::ChainLink> {
    cm.lines(wcs)
        .into_iter()
        .map(|l| camcraft_sim::verify::ChainLink {
            name: l.name,
            line: camcraft_sim::verify::RotaryAxis { origin: l.origin, dir: l.dir },
        })
        .collect()
}

/// The chain with the track the post runs `path` (world frame, WCS
/// origin `wcs`) along, posted as `posting` says. A path the solver
/// refuses gets no track (its fixed steel keeps the path-frame verdict -
/// the post refuses that path by name).
#[must_use]
pub fn chain_turning(
    cm: &crate::fixture_chain::ChainMachine,
    path: &crate::cl::Toolpath,
    wcs: [f64; 3],
    posting: crate::fixture_chain::Posting,
) -> camcraft_sim::verify::TurningChain {
    let track = cm.track(path, wcs, posting).map(|t| t.stretches).unwrap_or_default();
    camcraft_sim::verify::TurningChain {
        links: chain_links(cm, wcs),
        track: track
            .into_iter()
            .map(|s| camcraft_sim::verify::ChainSpan {
                at: s.at,
                tip: s.tip,
                axis: s.axis,
                joints: [s.joints[0].to_vec(), s.joints[1].to_vec()],
            })
            .collect(),
    }
}

/// [`turning_chain_of`] for the op at `op_entity` on the chain `cm`.
#[must_use]
pub fn chain_turning_of(
    world: &World,
    op_entity: &Entity,
    path: &crate::cl::Toolpath,
    cm: &crate::fixture_chain::ChainMachine,
    wcs: [f64; 3],
) -> camcraft_sim::verify::TurningChain {
    let posting = model::operation_of(world, op_entity)
        .and_then(|op| machine::of_setup(world, op.setup.as_deref()).1.map(|m| chain_posting(world, Some(op_entity), &op, path, &m, cm)));
    let mounted = || model::operation_of(world, op_entity).is_none_or(|op| mount_refusal(world, op.setup.as_deref()).is_none());
    match posting {
        // A track this reading cannot match to the post is left empty: the
        // caller names its steel not judged.
        Some(Ok(posting)) if off_origin(posting, wcs).is_none() && mounted() => chain_turning(cm, path, wcs, posting),
        Some(Ok(_) | Err(_)) => camcraft_sim::verify::TurningChain { links: chain_links(cm, wcs), track: Vec::new() },
        None => chain_turning(cm, path, wcs, crate::fixture_chain::Posting::Indexed),
    }
}
