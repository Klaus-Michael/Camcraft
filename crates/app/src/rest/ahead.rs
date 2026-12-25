//! The program ahead of one operation: who machines before it in its
//! setup, and the digest of the paths and tool atoms its rest depends on.
//!
//! Provenance: our own design (M3.1 stage D), split out of `rest.rs` for
//! AGENTS.md's 400-line limit (issue #127); general machining knowledge,
//! no vendor implementation inspected. The laws live in `rest.rs`'s header.

use super::credit;
use crate::cl::Move;
use crate::machining2d::WallPass;
use crate::model;
use crate::stock_sim;
use crate::tools::ToolKind;
use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

/// One operation ahead of the consumer: name and the hash of its
/// recorded path signature (both digest terms), its tool atom (the grid depends
/// on it), and the cached moves themselves when it has cut anything.
pub(super) struct Ahead {
    pub(super) name: String,
    /// The operation's kind: on a lathe only the Facing kind is read
    /// ([`super::prior_plan`], #89 review).
    pub(super) kind: crate::operation::OpType,
    path: u64,
    /// The surely removed radius ([`credit::of`]).
    pub(super) radius: f64,
    /// How far the surely removed column ends above the tool's tip (#7441);
    /// `moves` are raised by it already.
    pub(super) lift: f64,
    pub(super) ball: bool,
    /// Cot of the half-angle, Some for a chamfer mill (M2.4 B) and a
    /// twist drill's point (#89 review: a pilot's cone stands):
    /// the rest grid must sweep the same cone the program sim does, or
    /// a predecessor's chamfer would evaporate a full disc of
    /// material that is really still standing.
    pub(super) cone: Option<f64>,
    /// #2441: true when `cone` is a twist drill with a cylindrical flute above it.
    pub(super) drill: bool,
    /// The credit ends at an explicit flat face (a 180-degree drill or
    /// a face raised above the tool tip).
    pub(super) flat_bottom: bool,
    /// The bull nose's corner radius (M13.1, `stock_sim::bull_corner`):
    /// the rest grid sweeps the same corner the program sim does, so a
    /// bull predecessor's fillet ring reads as the rest it is.
    pub(super) corner: Option<f64>,
    /// #3371: a flat- or ball-tip taper's form and tip diameter. Its atom
    /// rides `ball` and `corner` (`stock_sim::taper_tip`'s pair law), as
    /// the program sim cuts it; a tip that law cannot state keeps the
    /// pointed cone, which lies inside the tool (the inner bound).
    pub(super) tip: Option<(crate::tools::TaperTip, f64)>,
    /// A turning insert's nose radius (issue #89): its moves carry the
    /// nose CENTRE, so the prior plan cuts it as a ball of that radius
    /// (tip = centre - nose) - the insert's real cutting edge, never
    /// the flat disc of its whole size. Only [`super::PriorPlan`] reads it.
    pub(super) nose: Option<f64>,
    /// Half-width of a grooving blade ahead (#2878): credits the relief
    /// groove a prior Groove op cut out of stock.
    pub(super) band: f64,
    /// #5680: the stock to leave the operation keeps on the walls it
    /// finished (0 for none, or a number that is not one).
    pub(super) leave: f64,
    pub(super) cut: bool,
    pub(super) moves: Vec<Move>,
    /// The operation's effective setup (#318: the chain across setups
    /// groups the program by it).
    pub(super) setup: Option<String>,
}

/// The operations in program order ahead of `name` in the consumer's
/// setup. The ordering law is shared with the post BY CALL - both walk
/// [`crate::setup::operation_order`] - and the sequence is cut at the
/// consumer, same-setup filtered (module header). `posting::program_ops`
/// itself is not called: it refuses whole programs over a `Never`
/// operation, and an operation later in the program is nobody's
/// business here.
/// `with_moves` clones each cutting predecessor's moves; the digest and
/// the stale story pass `false` and read only the path signature stored
/// with the cache (#109 review B1: `status_of` asks every frame).
pub(super) fn ahead_of(world: &World, name: &str, consumer_setup: Option<&str>, with_moves: bool) -> Vec<Ahead> {
    let consumer = crate::setup::effective(world, consumer_setup);
    // another setup's cut is not this block's rest
    collect(world, name, with_moves, |s| *s == consumer)
}

/// Every operation ahead of `name` in program order, whatever its setup
/// (#318): the chain across setups (`super::across`) cuts it into
/// per-setup segments.
pub(super) fn all_ahead(world: &World, name: &str, with_moves: bool) -> Vec<Ahead> {
    collect(world, name, with_moves, |_| true)
}

/// The walk both readings share: the program in order up to `name`,
/// keeping the operations whose effective setup `keep` accepts.
fn collect(world: &World, name: &str, with_moves: bool, keep: impl Fn(&Option<String>) -> bool) -> Vec<Ahead> {
    let ops = crate::setup::operation_order(world);
    let Some(self_ix) = ops
        .iter()
        .position(|(n, _)| n == name)
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(self_ix);
    for (n, e) in &ops[..self_ix] {
        let Some(op) = model::operation_of(world, e) else {
            continue; // in the operation list; lost a beat later
        };
        let setup = crate::setup::effective(world, op.setup.as_deref());
        if !keep(&setup) {
            continue;
        }
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t));
        // The cached PATH is the truth for the digest: an edited op's
        // moved parameters are its OWN staleness, and its cache still
        // says exactly what the program would post today. Cutting
        // nothing - never generated, or an empty path - is what
        // contributes no mask.
        // A tool that surely removed nothing a later operation may count on
        // (`credit::of`: a probe, a torch, an undercut head) contributes no
        // mask and no path signature: it is a never-cutting operation here.
        let credit = match &tool {
            Some(t) => credit::of(t, &op.params),
            None => Some(credit::Credit { radius: 0.0, lift: 0.0, flat_bottom: false, corner: None }),
        };
        let lift = credit.map_or(0.0, |c| c.lift);
        let (cut, sig, moves) = if credit.is_none() {
            (false, 0, Vec::new())
        } else {
            e.entity_view(world)
                .try_get::<&crate::schema::Toolpath>(|t| {
                    let cut = !t.path.moves.is_empty();
                    (cut, t.path_sig(), if cut && with_moves { super::stock_state::copy_moves(&credit::raised(&t.path.moves, lift)) } else { Vec::new() })
                })
                .unwrap_or((false, 0, Vec::new()))
        };
        let flat_bottom = credit.is_some_and(|c| c.flat_bottom);
        let cone = tool.as_ref().filter(|_| !flat_bottom).and_then(credit::point_cot);
        let drill = cone.is_some()
            && tool.as_ref().is_some_and(|t| matches!(t.kind, crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill));
        // #3371: a flat or ball tip sweeps its own atom. A tip the pair law
        // cannot state (a flat tip with a rounded corner) falls back to the
        // pointed cone on purpose: it lies inside the tool, so the rest grid
        // credits less removal (the inner bound, the safe side). The program
        // plan refuses that same tool by name (`stock_sim::taper_tip`), so no
        // verdict reads the cone in its place.
        let tip_atom = tool.as_ref().filter(|_| cone.is_some()).and_then(|t| stock_sim::taper_tip(t).ok().flatten());
        out.push(Ahead {
            name: n.clone(),
            kind: op.params.kind(),
            path: if cut { sig } else { 0 },
            radius: credit.map_or(0.0, |c| c.radius),
            lift,
            ball: tool
                .as_ref()
                .is_some_and(|t| t.kind == crate::tools::ToolKind::BallNose)
                || tip_atom.is_some_and(|(ball, _)| ball),
            cone,
            drill,
            flat_bottom,
            // A nonsense corner falls back to the disc: over-reported
            // removal, the side `Tool::is_sane` keeps unreachable.
            corner: tip_atom
                .map(|(_, c)| c)
                .or_else(|| tool.as_ref().and_then(|t| stock_sim::bull_corner(t).ok().flatten()))
                .or(credit.and_then(|c| c.corner)),
            tip: tool
                .as_ref()
                .filter(|t| camcraft_tools::taper::is_unread_tip(t))
                .map(|t| (t.tip_form, t.tip_diameter)),
            nose: tool
                .as_ref()
                // A boring bar's moves carry its nose centre too (#146
                // review B1): the feed law credits its whole nose kerf.
                // Only in a turning operation: an axial Drill or Bore cycle with a boring bar cuts to its
                // programmed bottom (`credit::of`, #7452).
                .filter(|t| match t.kind {
                    crate::tools::ToolKind::Turning => true,
                    crate::tools::ToolKind::Bore => crate::cutting_turn::css_op(&op.params),
                    _ => false,
                })
                .map(|t| t.nose_radius)
                .filter(|n| n.is_finite() && *n > 0.0),
            band: tool
                .as_ref()
                .filter(|t| t.kind == crate::tools::ToolKind::Groove)
                .map(|t| t.width * 0.5)
                .filter(|b| b.is_finite() && *b > 0.0)
                .unwrap_or(0.0),
            leave: Some(crate::operation::stock_to_leave_of(&op.params))
                .filter(|l| l.is_finite() && *l > 0.0)
                .unwrap_or(0.0),
            cut,
            moves,
            setup,
        });
    }
    out
}

/// One predecessor's contribution to the digest: a never-cutting
/// operation contributes nothing (#6551: every reader of the chain
/// filters on `cut`, so its name, kind and tool are inert data - its
/// delete must not make a later operation stale), a cutting one
/// contributes the path it would post and the atom that would carve it.
pub(super) fn digest_of(ahead: &[Ahead]) -> u64 {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-rest-v1");
    for a in ahead.iter().filter(|a| a.cut) {
        h.write(a.name.as_bytes());
        // The kind (review N3): the prior plan and the pilot and turned
        // credits branch on it (Facing, Drill, the turning family).
        h.write_u8(a.kind.info().tag);
        h.write_u8(1);
        h.write_u64(a.path);
        h.write(&a.radius.to_bits().to_le_bytes());
        h.write_u8(u8::from(a.ball));
        // The cone's slope is part of the atom the grid depends
        // on, so a re-coned chamfer mill churns the stamp.
        match a.cone {
            Some(c) => {
                h.write_u8(1);
                h.write(&c.to_bits().to_le_bytes());
            }
            None => h.write_u8(0),
        }
        // The bull's corner (M13.1) is atom too; only a bull
        // writes the byte, so every other stamp hashes unchanged.
        if let Some(c) = a.corner {
            h.write_u8(2);
            h.write(&c.to_bits().to_le_bytes());
        }
        // The insert's nose is atom too (#89 review).
        if let Some(n) = a.nose {
            h.write_u8(3);
            h.write(&n.to_bits().to_le_bytes());
        }
        // A grooving blade's width is atom too (#2878).
        if a.band > 0.0 {
            h.write_u8(4);
            h.write(&a.band.to_bits().to_le_bytes());
        }
        // #3902, #7441: an explicit flat face takes no 118-degree fallback.
        if a.flat_bottom {
            h.write_u8(5);
        }
        // #3371: a flat or ball tip's form and diameter. Only such a tool
        // writes the byte, so every other stamp stands.
        if let Some((form, td)) = a.tip {
            h.write_u8(7);
            h.write(form.word().as_bytes());
            h.write(&td.to_bits().to_le_bytes());
        }
        // #7441: a column that ends above the tip (a pilot, a lead chamfer).
        // Only such a tool writes the byte, so every other stamp stands.
        if a.lift > 0.0 {
            h.write_u8(6);
            h.write(&a.lift.to_bits().to_le_bytes());
        }
    }
    h.finish()
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;

#[path = "prior_cuts.rs"]
mod prior_cuts;
pub use prior_cuts::{prior_cuts, stepdown_digest, FACE_FLOOR_NOTE};
pub(crate) use prior_cuts::posted;

/// #7774: the passes of earlier operations that the V2 path planner reads as
/// the cleared material of a 2D Contour (`docs/decisions/7774-v2-contour.md`).
/// The passes ahead of `name` that can prove a wall of a tool of radius
/// `tool_r` cleared. A suppressed operation is left out (its cut is not
/// made), as is each tool that is not a flat end mill of this diameter,
/// and each operation with no current path on record. Another setup's
/// cuts are not read.
#[must_use]
pub fn wall_passes(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Vec<WallPass> {
    let ahead = ahead_of(world, name, setup, true);
    let flat = |op_name: &str| {
        crate::model::find_by_name(world, op_name)
            .and_then(|e| crate::model::operation_of(world, &e))
            .filter(|op| !op.suppressed)
            .and_then(|op| crate::model::find_by_name(world, &op.tool))
            .and_then(|t| crate::model::tool_of(world, &t))
            .is_some_and(|t| t.kind == ToolKind::EndMill && (t.diameter * 0.5 - tool_r).abs() <= 1e-6)
    };
    ahead
        .into_iter()
        .filter(|a| a.cut && a.nose.is_none() && a.corner.is_none() && !a.ball && !a.drill && flat(&a.name))
        .map(|a| WallPass { moves: a.moves, leave: a.leave })
        .collect()
}
