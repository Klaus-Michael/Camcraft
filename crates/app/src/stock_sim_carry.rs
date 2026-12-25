//! The program sim across setups (#317): the machined body one setup
//! leaves is carried into the next through the transform between the
//! two setups (`setup_relative::transform_between`, #316), so a later
//! setup starts from what the earlier one cut instead of a fresh block.
//!
//! Provenance: our own design per #308's research decision (one body,
//! viewed through each setup's transform, never re-sampled onto each
//! setup's grid); the engine is camcraft-sim's `stock_sim::CarriedStock`
//! (#637: the column `Body`, or the field read back as one). Plain
//! re-clamp practice; no vendor material consulted.
//!
//! ## The laws here
//!
//! - **When the body is carried.** By the entered setup's stock source
//!   (#320, `setup_stock`): "what the setup before leaves behind"
//!   carries; "its own stock" keeps the M3.2 A CLIP in the same hold
//!   (the new block's top lowers what stands; nothing moves) and takes a
//!   NEW BLOCK in a different hold - the gouges of the block left behind
//!   fold into the verdict, never dropped. Unpicked, the #317 rule: a
//!   setup holding the part differently, or placed relative to the one
//!   before it (#316's link, "Same as" included), carries.
//! - **The carried body is the incoming stock.** A carried setup's own
//!   stock entity is not read by the sim: the material the machine
//!   holds is what the previous setup left.
//! - **Refuse what is not verified.** A lathe or mill-turn machine
//!   refuses by name, naming both setups. Lathe, rotary and posed
//!   programs are refused before the walk, as before.
//! - **A side-on or tilted turn keeps the gouges cut before it (#874,
//!   #5435).** Stood on its edge, or leaned at any angle, the body is
//!   read again along the new tool axis (`Body::carry_side`,
//!   `Body::carry_tilted`): never smaller than what stood, cavities
//!   filled. That read can hide a gouge an earlier setup cut, so the
//!   body is judged BEFORE the turn and its gouges fold into the final
//!   verdict, as a block left behind for a new one folds (#320). The
//!   verdict says the stock was turned ([`side_on_note`]).
//! - **One machine (#404).** A carry into a setup whose machine (its own
//!   or the document's, #343) differs from the setup before it refuses
//!   by name ([`CARRY_MACHINE_CHANGE_REFUSAL`]) in [`entry`], so the rest
//!   reading (#318) refuses it too. The program walk refuses every setup
//!   change onto another machine, the clip included: the clip keeps
//!   what the earlier setup left standing. (A rest chain that meets a
//!   clip starts from the setup's own block and reads nothing across, so
//!   it does not refuse.) The machine kind gate reads the two setups'
//!   machine, never the active setup's.

pub(crate) use super::held::{Held, first_carried, first_held};
use super::route::route;
use super::{bores, carry_credits};
use crate::stock_sim::{Body, CarryTurn, Planned, SimOp, stock_grid};

/// The refusal for a program that moves the stock between setups on
/// different machines (#404). The program sim judges one machine's
/// program, the post writes one (#343's one-mount law), so the material
/// is never handed across a machine change on a guess.
pub const CARRY_MACHINE_CHANGE_REFUSAL: &str = "the setups are on different machines - the program sim carries the stock only between setups on one machine; simulate each machine's setups on their own";

/// The refusal for a carry on a machine that is not a mill (#321 decided:
/// the part flip / sub-spindle hand-off is not implemented - the column
/// lattice carries milled bodies only, and a turned body lives in the
/// meridian field). Every reader of the carry - the program sim, the rest
/// and judged stock of generation, and so the post - says this by name.
/// This is the stable prefix; [`carry_machine_refusal`] appends the
/// machine kind's name (#1182).
pub const CARRY_MACHINE_REFUSAL: &str = "a part flip or sub-spindle hand-off is not supported yet on a";

/// The full carry refusal for a setup on a `kind` machine: the stable
/// [`CARRY_MACHINE_REFUSAL`] prefix, then the kind named ("lathe",
/// "sinker EDM", ...) so the reader sees what the setup really is.
#[must_use]
pub fn carry_machine_refusal(kind: crate::machine::Kind) -> String {
    format!("{CARRY_MACHINE_REFUSAL} {} machine", machine_kind_name(kind))
}

/// The name a refusal gives a machine kind ("lathe", "sinker EDM", ...) -
/// the one table every machine-kind refusal reads (#1230 reuses it for the
/// part-alignment refusal in `setup_align`).
#[must_use]
pub fn machine_kind_name(kind: crate::machine::Kind) -> &'static str {
    use crate::machine::Kind;
    match kind {
        Kind::Mill => "mill",
        Kind::Lathe => "lathe",
        Kind::MillTurn => "mill-turn",
        Kind::Plasma => "plasma",
        Kind::Waterjet => "waterjet",
        Kind::Laser => "laser",
        Kind::WireEdm => "wire EDM",
        Kind::SinkerEdm => "sinker EDM",
    }
}

/// How the program enters a setup from the setup before it.
pub(crate) enum Entry {
    /// Its own stock in the same hold: the conservative clip to the new
    /// block.
    Clip,
    /// The body moves through the transform.
    Carry(CarryTurn),
    /// Its own stock in a different hold (#320): a new block.
    NewBlock,
}

/// The rotation matrix of a unit quaternion, row-major (`p' = r p`).
pub(crate) fn matrix_of(rot: [f64; 4]) -> [[f64; 3]; 3] {
    use crate::geometry::{Point3, transform_point};
    let col = |e: Point3| transform_point(e, Point3::ZERO, rot);
    let (x, y, z) = (col(Point3::new(1.0, 0.0, 0.0)), col(Point3::new(0.0, 1.0, 0.0)), col(Point3::new(0.0, 0.0, 1.0)));
    [[x.x, y.x, z.x], [x.y, y.y, z.y], [x.z, y.z, z.z]]
}

fn carry_head(from: &str, to: &str) -> String {
    format!("carrying the machined stock from setup '{from}' into setup '{to}'")
}

/// The machine both setups mount (#343: each its own, else the
/// document's), or [`CARRY_MACHINE_CHANGE_REFUSAL`] naming both setups and both
/// machines when they differ (#404).
///
/// # Errors
/// The two setups mount different machines.
pub(crate) fn one_machine(
    world: &flecs_ecs::prelude::World,
    from: &str,
    to: &str,
) -> Result<(String, Option<crate::machine::Machine>), String> {
    use crate::setup_mount::{machine_label, machine_of};
    let (m_from, m_to) = (machine_of(world, Some(from)), machine_of(world, Some(to)));
    if m_from != m_to {
        return Err(format!(
            "{}: {CARRY_MACHINE_CHANGE_REFUSAL} ('{from}' on {}, '{to}' on {})",
            carry_head(from, to),
            machine_label(&m_from),
            machine_label(&m_to),
        ));
    }
    Ok(m_to)
}

/// The turn that carries the body from setup `from` into setup `to`: a
/// lattice turn, a side-on quarter turn (#874) or a tilt by any angle
/// (#5435).
///
/// # Errors
/// Setups on different machines (#404), a transform that is not a
/// rigid turn, a machine kind the carry is not verified on, or a
/// setup `transform_between` refuses - each named with both setups.
pub(crate) fn carry_turn(world: &flecs_ecs::prelude::World, from: &str, to: &str) -> Result<CarryTurn, String> {
    let head = carry_head(from, to);
    // #404: the machine is the two setups' own (#343), never the active
    // setup's - the body never crosses a machine change. #388: with both
    // ends on that one machine, its kind is both ends' kind - a carry off
    // or onto a machine that is not a mill is the same unverified turn.
    let m_to = one_machine(world, from, to)?;
    let kind = crate::machine::kind(m_to.1.as_ref());
    if kind != crate::machine::Kind::Mill {
        return Err(format!("{head}: {}", carry_machine_refusal(kind)));
    }
    let t = crate::setup_relative::transform_between(world, from, to).map_err(|e| format!("{head}: {e}"))?;
    CarryTurn::from_matrix(matrix_of(t.rot), [t.pos.x, t.pos.y, t.pos.z]).map_err(|e| format!("{head}: {e}"))
}

/// Decide how the program enters setup `to` from setup `from`, by the
/// setup's stock source (#320; `setup_stock::between` - unpicked, the
/// #317 rule).
///
/// # Errors
/// As [`carry_turn`], when the body is to be carried.
pub(crate) fn entry(world: &flecs_ecs::prelude::World, from: Option<&str>, to: Option<&str>) -> Result<Entry, String> {
    use crate::setup_stock::{self, StockSource};
    let (Some(from), Some(to)) = (from, to) else { return Ok(Entry::Clip) };
    match setup_stock::between(world, from, to) {
        StockSource::FromPrevious => carry_turn(world, from, to).map(Entry::Carry),
        StockSource::Own if setup_stock::same_hold(world, from, to) => Ok(Entry::Clip),
        StockSource::Own => Ok(Entry::NewBlock),
    }
}

/// The line a verdict carries when the program turns the carried stock
/// onto a new tool axis - side-on (#874) or tilted (#5435): the first
/// such setup change, named with its turn, and what the verdict then
/// reads. `None` when no setup change reads the carried stock again.
#[must_use]
pub fn side_on_note(world: &flecs_ecs::prelude::World) -> Option<String> {
    let mut frame: Option<Option<String>> = None;
    for (_, e) in crate::setup::operation_order(world) {
        let Some(op) = crate::model::operation_of(world, &e) else { continue };
        let eff = crate::setup::effective(world, op.setup.as_deref());
        let before = frame.replace(eff.clone());
        if before.as_ref() == Some(&eff) {
            continue;
        }
        let mut way = route(world, before.as_ref().and_then(Option::as_deref), eff.as_deref());
        way.splice(0..0, before);
        for step in way.windows(2) {
            if !matches!(entry(world, step[0].as_deref(), step[1].as_deref()), Ok(Entry::Carry(t)) if t.re_read()) {
                continue;
            }
            let (from, to) = (step[0].clone().unwrap_or_default(), step[1].clone().unwrap_or_default());
            let [x, y, z] = crate::setup_align::angles_of(crate::setup_relative::transform_between(world, &from, &to).ok());
            return Some(format!(
                "the stock carried from setup '{from}' into setup '{to}' is turned X {x}°, Y {y}°, Z {z}° and read again along the new tool axis - its turned faces are read up to a cell and a half outside the real stock, never inside it, and a gouge cut before the turn is counted from the setup that cut it"
            ));
        }
    }
    None
}

/// Where the program's walk stands: the stock, the setup frame it is
/// held in, and whether the program crossed into another setup.
pub(crate) struct Walked {
    pub held: Held,
    pub frame: Option<String>,
    pub spanned: bool,
    /// The setup whose stock the plain grid (or the body) was first
    /// built from: the program's first setup, or the last setup that
    /// took a new block (#320).
    pub origin: Option<String>,
    /// Index in `planned` of the first operation cut on the current block.
    pub block_start: usize,
    /// The gouges of blocks left behind for a new block (#320), folded.
    pub left: Option<super::gouge_cell::LeftGouges>,
    pub(super) bore_credits: bores::Credits,
}

/// Walk the program through the stock, carrying or clipping at every
/// setup change. `until`: stop on entering that setup (its first op not
/// cut), returning the stock it starts from. `lead`: the setups that the stock
/// passes up to the first cut of `planned`, for a part of the program that
/// starts on a block with no cut in it (#8911); empty for the program.
pub(crate) fn walk(
    world: &flecs_ecs::prelude::World, planned: &[Planned], lead: Vec<Option<String>>,
    until: Option<&str>, measure: bool,
) -> Result<Walked, String> {
    let min_r = planned.iter().map(|p| p.radius).fold(f64::INFINITY, f64::min);
    let no_cut = planned.is_empty() && !lead.is_empty();
    let mut steps = if no_cut { vec![until.map(str::to_owned)] } else { step_setups(world, planned)? };
    let planned = match until {
        Some(u) if !steps.contains(&Some(u.to_string())) && crate::setup::exists(world, u) => {
            &planned[..crate::setup_stock::not_entered(world, &mut steps, u).min(planned.len())]
        }
        _ => planned,
    };
    // The block the program starts on is the FIRST step's setup stock -
    // the implicit-setup law makes that the legacy `Stock` entity
    // exactly, so a single-setup document walks this identical to before.
    let first_eff = steps.first().cloned().unwrap_or_else(|| crate::setup::effective(world, None));
    // #8770: or of the setup that this one takes its stock from, when its copy
    // of that block is old. An old copy is no stock on the machine.
    let mut lead = lead.into_iter();
    let start = lead.next().unwrap_or_else(|| route(world, None, first_eff.as_deref()).into_iter().next().flatten());
    let first = if start == first_eff { planned.first().map_or(first_eff.as_deref(), |p| p.setup.as_deref()) } else { start.as_deref() };
    let mut held = first_held(world, first, min_r)?;
    let mut frame = start.clone();
    let mut origin = start;
    let mut block_start = 0usize;
    let mut left = None;
    let mut bore_credits = Vec::new();
    let mut spanned = false;
    let of = steps.len();
    for (index, eff) in steps.into_iter().enumerate() {
        if until.is_none() { // #7054: the program's own walk, a stop between two operations
            camcraft_post::watch::enter(camcraft_post::watch::Stage::Stock { at: index + 1, of })?;
        }
        // The ops already cut on the current block when this step is reached.
        let end = index.min(planned.len());
        let way = match lead.len() {
            0 if eff == frame => Vec::new(),
            0 => route(world, frame.as_deref(), eff.as_deref()),
            _ => lead.by_ref().collect(),
        };
        for eff in way {
            let cut = &planned[block_start..end];
            spanned = true;
            match entry(world, frame.as_deref(), eff.as_deref())? {
                Entry::Clip => {
                    // #404: material never crosses a machine change. The
                    // carry refuses in `carry_turn`; the clip keeps what the
                    // earlier setup left standing, so it hands material
                    // across too and refuses here. A new block hands nothing
                    // across, so it may start on another machine.
                    if let (Some(from), Some(to)) = (frame.as_deref(), eff.as_deref()) {
                        one_machine(world, from, to)?;
                    }
                    clip_to_setup_stock(&mut held, world, eff.as_deref(), min_r)?;
                }
                Entry::Carry(turn) => {
                    // #874, #5435: a read along the new tool axis (side-on
                    // or tilted) can hide a gouge cut so far.
                    if turn.re_read() {
                        let verdict = judge(world, &held, &frame, cut, &mut bore_credits, measure)?;
                        super::gouge_cell::keep(&mut left, verdict, &frame, block_start..planned.len());
                    }
                    held = Held::Carried(held.into_carried(world, origin.as_deref())?.carry_through(&turn)?);
                }
                Entry::NewBlock => {
                    let verdict = judge(world, &held, &frame, cut, &mut bore_credits, measure)?;
                    super::gouge_cell::keep(&mut left, verdict, &frame, block_start..end);
                    if let Some(left) = &mut left && left.cell.ops.start == block_start {
                        left.cell.ops.end = end;
                    }
                    held = first_held(world, eff.as_deref(), min_r)?;
                    origin = eff.clone();
                    block_start = end;
                }
            }
            frame = eff;
        }
        if until.is_some() && frame.as_deref() == until {
            return Ok(Walked { held, frame, spanned, origin, block_start, left, bore_credits });
        }
        let Some(p) = planned.get(index) else { continue };
        // #541: a sinker electrode burns its box atom; #1152: a body
        // electrode its outline atom.
        if let Some(e) = &p.electrode {
            let burned = if e.outline.is_empty() {
                held.simulate_box(&p.moves, e.half[0], e.half[1], e.gap)
            } else {
                held.simulate_outline(&p.moves, &e.outline, e.gap)
            };
            burned.map_err(|why| format!("{}: {why}", p.name))?;
            continue;
        }
        let sim_ops = [SimOp { moves: &p.moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner }];
        if p.drill {
            held.simulate_drill(&sim_ops)?;
        } else {
            held.simulate(&sim_ops)?;
        }
    }
    if let Some(u) = until {
        return Err(format!("the program never enters setup '{u}'"));
    }
    Ok(Walked { held, frame, spanned, origin, block_start, left, bore_credits })
}

/// The setup of each step the walk takes, in program order: each cutting
/// op's, or - for a program that cuts nothing (probes or torches only,
/// which the plan skips) - each program op's, so that program is judged
/// on the stock of the setup it runs in, never on the first setup's.
fn step_setups(world: &flecs_ecs::prelude::World, planned: &[Planned]) -> Result<Vec<Option<String>>, String> {
    if planned.is_empty() {
        let ops = crate::posting::program_ops(world)?;
        return Ok(ops.iter().map(|(_, e)| crate::program_entry::effective_setup(world, e)).collect());
    }
    Ok(planned.iter().map(|p| crate::setup::effective(world, p.setup.as_deref())).collect())
}

/// The verdict before leaving `frame`, credited only by operations already
/// cut in that setup. A later setup's declarations cannot excuse this cut.
fn judge(
    world: &flecs_ecs::prelude::World, held: &Held, frame: &Option<String>, ops: &[Planned],
    credited: &mut bores::Credits, measure: bool,
) -> Result<(super::Deviation, super::Overcut), String> {
    let tol = crate::model_fidelity::program_tol(world)?;
    let scope = carry_credits::CreditScope { world, ops, spanned: true, frame, tol };
    carry_credits::snapshot(&scope, held, credited, measure)
}

/// The stock setup `setup` starts from when the program reaches it: the
/// body the setups before it leave, in `setup`'s frame (#317; #320's
/// incoming-stock display and #318's rest read it). The program's first
/// setup starts from its own stock.
///
/// # Errors
/// Every refusal of the program sim, and a setup the program never
/// enters.
pub fn incoming_body(world: &flecs_ecs::prelude::World, setup: &str) -> Result<Body, String> {
    let planned = crate::stock_sim::plan_program(world)?;
    crate::stock_sim::refuse_unjudged(&planned)?;
    let w = walk(world, &planned, Vec::new(), Some(setup), false)?;
    w.held.into_carried(world, w.origin.as_deref())?.into_body()
}

/// Fold a newly-entered setup's stock into the standing grid: inside
/// the new block, no column may stand above that block's top; outside,
/// what the previous setup left stands untouched - the conservative
/// clip for two setups that hold the part alike, not the carry (#317). A setup with no stock entity yet clips
/// nothing; a rotated or from-model stock refuses, per the same law.
pub(crate) fn clip_to_setup_stock(
    held: &mut Held,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    tool_r: f64,
) -> Result<(), String> {
    use crate::model;
    use crate::stock::StockShape;
    let Some(entity) = crate::setup::stock_entity(world, setup) else {
        return Ok(());
    };
    if matches!(model::stock_def_of(world, &entity), Some(StockShape::FromModel { .. })) {
        return Err(
            "the program sim cannot clip to a later setup's from-model stock - choose what the setup before it leaves behind as its stock so the machined stock is carried instead"
                .into(),
        );
    }
    // The column law (`clip_columns_under`); on the field arm the same
    // law as a solid (`FieldBody::clip_under`, #637).
    held.clip_under(&stock_grid(world, setup, tool_r)?)
}
