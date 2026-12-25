//! Document stock: the world-facing half of `stock_sim`. The engine
//! (dexel grid, sweeps, measures, deviation, traverse timing) lives
//! in camcraft-sim (crates/sim/src/stock_sim.rs, M4.1 R4); what stays
//! here is exactly the part that walks the world - building the stock
//! solid from the `Stock`/`Setup` entities and driving a whole
//! document through the sim: the tuple seam the design note promised,
//! the engine consumes (facets, stock, tool) data, this module hands
//! it over.

pub use camcraft_sim::stock_sim::*;

// The rotary clause (M13.1): the eye's chord law, the verdict's
// refusal, the per-kind lift.
#[path = "stock_sim_rotary.rs"]
pub mod rotary;
pub use rotary::{
    rotary_kind_lift, rotary_pose_tol, simulate_rotary_slice, ROTARY_KIND_UNMEASURED, ROTARY_VERDICT_REFUSAL,
};

// The lathe clause (#19): the nose and the spindle in the plan, the
// blade's refusal, the verdict's refusal.
#[path = "stock_sim_lathe.rs"]
pub mod lathe;
pub use lathe::{LathePlan, LATHE_HELIX_REFUSAL, LATHE_THREAD_REFUSAL, LATHE_VERDICT_REFUSAL};

// The carry across setups (#317): the machined body moved into the
// next setup's frame through the transform between the two.
#[path = "stock_sim_carry.rs"]
pub mod carry;
// The setups that the stock passes on its way into a setup (#8770).
#[path = "stock_sim_route.rs"]
pub(crate) mod route;
// The stock as the walk holds it, and the engine that carries it (#637).
#[path = "stock_sim_held.rs"]
pub mod held;
#[path = "stock_sim_breaks.rs"]
pub mod breaks;
#[path = "stock_sim_bores.rs"]
mod bores;
// #2846: the wall cells judged again on a finer lattice, and when.
#[path = "stock_sim_refine.rs"]
mod refine;
// Carried declared-cut credits across setup transforms.
#[path = "stock_sim_carry_credits.rs"]
mod carry_credits;
// The wire clause (#1110): a wire cut stays out of the plan, by name.
#[path = "stock_sim_wire.rs"]
pub mod wire;
#[path = "stock_sim_waterjet.rs"]
pub mod waterjet;
pub use carry::{
    CARRY_MACHINE_CHANGE_REFUSAL, CARRY_MACHINE_REFUSAL, carry_machine_refusal, incoming_body, machine_kind_name,
};
pub use held::{CARRY_ENGINE_ENV, CARRY_ENGINE_SWITCH_HONOURED, FIELD_CARRY_SHAPE_REFUSAL, engine as carry_engine};
pub use held::{engine_from_switch as carry_engine_from_switch, engine_note as carry_engine_note, with_engine as with_carry_engine};

use crate::geometry::Triangle;

#[path = "stock_sim_gouge_cell.rs"]
mod gouge_cell;
pub(crate) use gouge_cell::GougeCell;

#[path = "stock_grid.rs"]
mod grid;
#[path = "stock_sim_incoming.rs"]
mod incoming;
pub use grid::{stock_bounds, stock_box_xy, stock_grid};

// The plan both the verdict and the field eye walk (#2528 split).
#[path = "stock_sim_plan.rs"]
mod plan;
pub(crate) use plan::{Cut, bull_corner, cut_of, pilot_pass, plan_ops, plan_program, plan_program_until_ungenerated, taper_tip, Planned};

/// Simulate the whole document's program: the operations in posting
/// order (through [`crate::posting::program_ops`] - so what the sim
/// judges IS what would post, one law shared, not two agreeing), each
/// op's CACHED moves through its tool's atom, against the stock as the
/// setup defines it. Move coordinates are pre-origin-shift world
/// millimeters, the same numbers the viewport draws and the post
/// shifts; the stock grid is built on that same frame. Refusals name
/// their reason (an op that never generated, a rotated stock, a grid
/// too fine) and change nothing.
pub fn simulate_document(
    world: &flecs_ecs::prelude::World,
) -> Result<ProgramSim, String> {
    let ProgramRead { dev, display, off, floor: stock_floor, .. } = simulate_program(world, false)?;
    let surface = display.surface(&color_classes(&dev));
    let off_part = off.ok_or("the off-part measure was not taken")?;
    Ok(ProgramSim { dev, surface, off_part, stock_floor })
}

/// Check the program against the part, reporting explicitly acknowledged
/// incoming stock deficits separately when their columns are unchanged.
/// #7192: with the worst convicted column's reach into the part, so the
/// refusal states the overcut, not only the height of the column cut.
/// #2846: with the wall refinement's refusal by name, when it could not
/// run; the column verdict beside it is whole.
pub(crate) fn simulate_for_post(
    world: &flecs_ecs::prelude::World,
) -> Result<(Deviation, Option<String>, PostGouge, Option<String>), String> {
    let ProgramRead { dev, inherited, gouge, unrefined, .. } = simulate_program(world, true)?;
    Ok((dev, inherited, gouge, unrefined))
}

pub(crate) struct PostGouge {
    pub reach: Overcut,
    pub cell: Option<GougeCell>,
}

/// What one walk of the program reads: the verdict, the grid it was read
/// on, the incoming-stock note (post only), the off-part measure
/// (document only), the overcut (post only, #7192), the wall refinement's
/// refusal (#2846), and the bottom of the stock the verdict reads (#7379).
struct ProgramRead {
    dev: Deviation,
    display: Dexel,
    inherited: Option<String>,
    off: Option<OffPart>,
    gouge: PostGouge,
    unrefined: Option<String>,
    floor: Option<f64>,
}

fn simulate_program(
    world: &flecs_ecs::prelude::World,
    for_post: bool,
) -> Result<ProgramRead, String> {
    let planned = plan_program(world)?;
    wire::refuse_wire_cuts(world)?;
    waterjet::refuse_waterjet_cuts(world)?;
    refuse_unjudged(&planned)?;
    // #864: a part imported coarser than promised tightens the verdict by
    // its excess; one too coarse for that is refused by name, not judged -
    // and so is a program with an op the gate refuses for it (#1056).
    let tol = crate::model_fidelity::program_tol(world)?;

    // Setup changes (#317): a setup that holds the part differently, or
    // is placed relative to the one before it, starts from the body the
    // earlier setups left, carried through the transform between them
    // (`carry`); two setups holding it alike keep the M3.2 A clip. The
    // verdict is read in the frame of the setup the program ends in.
    let mut walked = carry::walk(world, &planned, Vec::new(), None, for_post)?;
    let model_facets = if walked.spanned {
        crate::setup_align::parts_facets_in(world, walked.frame.as_deref())
    } else {
        part_facets(world)?
    };
    let scope = carry_credits::CreditScope {
        world,
        ops: &planned[walked.block_start..],
        spanned: walked.spanned,
        frame: &walked.frame,
        tol,
    };
    let plain = !walked.spanned && walked.left.is_none() && walked.held.is_plain_column();
    let trace_cell = for_post && walked.spanned;
    let mut underside = gouge_cell::Underside::default();
    let mut bottom_credits = Vec::new();
    let (mut dev, display, floor) = walked.held.verdict_with_credits(
        &model_facets,
        tol,
        |d, dex| carry_credits::credit_face(&scope, false, d, dex, &model_facets, &mut walked.bore_credits),
        |d, dex, flipped| {
            carry_credits::credit_face(&scope, true, d, dex, flipped, &mut bottom_credits);
            if trace_cell {
                underside.record(d, dex);
            }
        },
    )?;
    // #7379: the bottom of the stock this verdict reads - the carried
    // body's, else the stock of the block the plain grid was built from
    // (`origin`: a clip changes `frame` and keeps the grid's bottom).
    let floor = floor.or_else(|| crate::model::stock_world_aabb_for(world, walked.origin.as_deref()).map(|b| b.min.z));
    // #2846: a cut past a wall narrower than one cell, judged on a finer
    // lattice where the facets are the surface (`refine`'s law). Its
    // refusal keeps the column verdict, and is said by name (#7583).
    let unrefined = if plain { refine::refine(world, &planned, &mut dev, &display, &model_facets) } else { None };
    walked.bore_credits.extend(bottom_credits);
    // Keep the #7091 single-setup check on the verdict's display lattice.
    if !walked.spanned {
        bores::credit_face(&mut dev, &display, &model_facets, &mut walked.bore_credits);
    }
    // #320: a gouge on a block a later setup set aside for a new one.
    let left_wins = walked.left.as_ref().is_some_and(|left| left.fold_into(&mut dev));
    let inherited = if for_post && !walked.spanned && carry_engine() == Backend::Column {
        incoming::report(world, walked.frame.as_deref(), &planned, &display, &mut dev)
    } else {
        None
    };
    // #7052: what stands where the model has no surface, judged against
    // the model's lowest point - the document verdict only.
    let off = if for_post { None } else { Some(off_part(&display, &model_facets, tol).map_err(|e| e.to_string())?) };
    // #7192: the gate's refusal states how far its worst column reaches.
    let mut reach = if for_post { overcut(&dev, display.x0, display.y0, &model_facets) } else { Overcut { depth: 0.0, at: None } };
    let cell = (trace_cell && dev.gouge_cells > 0).then(|| {
        if let Some(left) = walked.left && (left.reach.depth > reach.depth || (reach.at.is_none() && left_wins)) {
            reach = left.reach;
            return left.cell;
        }
        let at = reach.at.map(|p| underside.point(p, &dev, &display)).or(dev.max_gouge_at);
        GougeCell { at, frame: walked.frame, ops: walked.block_start..planned.len(), size: dev.cell }
    });
    let inherited = bores::join(inherited, bores::credit_note(world, &walked.bore_credits));
    Ok(ProgramRead { dev, display, inherited, off, gouge: PostGouge { reach, cell }, unrefined, floor })
}

/// The kinds the column verdict cannot judge, refused by name before
/// any material is cut.
///
/// The posed clause (M13.1 follow-up): the verdict is the COLUMN
/// engine, whose atoms stand upright - a 5-axis lean or a 3+2 frame's
/// tilted moves would be cut as if vertical, a silent wrong verdict.
/// The field arm does cut a posed move exactly, but its verdict reads
/// heights marched from above, and a tilted tool is precisely the tool
/// that can reach UNDER an overhang. So neither arm's height verdict
/// judges a posed program - refusal by name, which the post gate shows
/// as "not judged".
pub(crate) fn refuse_unjudged(planned: &[Planned]) -> Result<(), String> {
    for p in planned {
        // The lathe clause (#19): a turning program is the field
        // eye's to cut (`stock_sim::lathe`), never this height
        // field's to judge.
        if p.lathe.is_some() {
            return Err(format!("{}: {LATHE_VERDICT_REFUSAL}", p.name));
        }
        // The rotary clause (M13.1): named before the posed one, so
        // the gate says WHY this posed program is not judged here.
        if p.rotary.is_some() {
            return Err(format!("{}: {ROTARY_VERDICT_REFUSAL}", p.name));
        }
        if let Some(k) = first_posed(&p.moves) {
            return Err(format!("{}: move {k}: {POSED_REFUSAL}", p.name));
        }
    }
    Ok(())
}

/// The field eye's refusal of a sinker electrode (#541), said once.
pub const ELECTRODE_FIELD_REFUSAL: &str = "the stock view has no sinker electrode atom yet - the program verdict (the column engine's box atom) judges the burn";

/// The part as the machine must leave it: every model's facets in
/// world, minus the stock (setup furniture, not design intent) - and
/// minus the workholding, which M3.2 B made models too. A vise is
/// steel the program must dodge, never a promise it must leave
/// standing at height: its facets belong to the collision gate, not
/// to the gouge verdict (counting them here would read a clamped job
/// as a part with a vise-shaped hole in it). Visibility is a display
/// choice; the verdict judges all the rest.
///
/// #326: in a document where a setup holds the part turned, the part is
/// read in the frame of the one setup the program machines in; a program
/// spanning setups that hold it differently is refused by name here - the
/// field view draws one setup's frame. The program verdict
/// (`simulate_document`) carries the body across such setups (#317) and
/// reads the part in the frame the program ends in instead.
pub(crate) fn part_facets(world: &flecs_ecs::prelude::World) -> Result<Vec<Triangle>, String> {
    if !crate::setup_align::any_aligned(world) {
        return Ok(part_facets_as_modelled(world));
    }
    let mut setups: Vec<Option<String>> = Vec::new();
    for (_, e) in crate::setup::operation_order(world) {
        let Some(op) = crate::model::operation_of(world, &e) else { continue };
        if op.suppressed {
            continue;
        }
        let eff = crate::setup::effective(world, op.setup.as_deref());
        if !setups.contains(&eff) {
            setups.push(eff);
        }
    }
    match setups.as_slice() {
        [] => Ok(crate::setup_align::parts_facets_in(world, crate::setup::active(world).as_deref())),
        [one] => Ok(crate::setup_align::parts_facets_in(world, one.as_deref())),
        many if many.iter().any(|s| crate::setup_align::alignment(world, s.as_deref()).is_some()) => Err(
            "the program spans setups that hold the part differently (part alignment) - the field view draws one setup's frame; the program verdict carries the stock between them"
                .into(),
        ),
        _ => Ok(part_facets_as_modelled(world)),
    }
}

fn part_facets_as_modelled(world: &flecs_ecs::prelude::World) -> Vec<Triangle> {
    use crate::geometry::transform_point;
    use crate::model;

    let mut model_facets: Vec<Triangle> = Vec::new();
    let skip = crate::stock_source::stock_only_model(world); // #1094
    for (_, e) in model::model_entities(world) {
        if !crate::stock_source::judged(world, &e, skip) {
            continue;
        }
        let tris = model::facets_of(world, &e).unwrap_or_default();
        let l = model::transform_of(world, &e).unwrap_or_default();
        model_facets.extend(tris.iter().map(|t| Triangle::new(
            transform_point(t.a, l.pos, l.rot),
            transform_point(t.b, l.pos, l.rot),
            transform_point(t.c, l.pos, l.rot),
        )));
    }
    model_facets
}

// The engine-law unit tests (the ball atom, the reach law, the
// envelope gate), split out by the 400-line law (M13.1).
#[cfg(test)]
#[path = "stock_sim_tests.rs"]
mod tests;

/// #7052: the [`OffPart`] measure as one clause for a status line or a
/// setup sheet: empty when clear, else the material's count, volume,
/// highest point above the model's lowest point and where it stands.
#[must_use]
pub fn off_part_readout(o: &OffPart, unit: crate::units::Unit) -> String {
    use crate::units::{len, vol};
    if o.is_clear() {
        return String::new();
    }
    if o.floor.is_none() {
        return String::from(" OFF-PART not judged: the model has no surface");
    }
    let at = o.max_at.map_or_else(String::new, |q| {
        format!(" at ({}, {}, z {})", len(q.x, unit, 2), len(q.y, unit, 2), len(q.z, unit, 2))
    });
    format!(
        " OFF-PART {} cells where the model has no surface ({} {}, up to {} {} above the model bottom{at})",
        o.cells,
        vol(o.volume, unit, 2),
        unit.vol_suffix(),
        len(o.max, unit, 2),
        unit.suffix(),
    )
}
