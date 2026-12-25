//! Part alignment per setup (#326): how the part sits on the machine for
//! one setup - which face is up, which edge runs along X - as a rigid
//! transform from the document frame into that setup's frame.
//!
//! Provenance: our own design; re-clamping a workpiece face-down or
//! turned on the table between operations is plain shop practice, and
//! the transform algebra is standard rigid-body math (unit quaternions,
//! R = Rz * Ry * Rx). No vendor implementation inspected.
//!
//! ## The laws here
//!
//! - **Two frames, kept apart.** The setup frame is where the part sits
//!   on the table; the work offset (`G54`..`G59`, [`crate::setup::wcs_slot`])
//!   is a plain translation placed in that frame. This module never
//!   touches the offset, and a rotated offset stays refused at the post.
//! - **Only parts move.** The stock, the work offsets and the fixtures
//!   of a setup are setup furniture: they are placed IN the setup frame
//!   already, so they read their own `Location` unchanged. A part (a
//!   model that is not a fixture) in an aligned setup reads
//!   `alignment * Location`.
//! - **Identity is absence.** `None` is "as modelled": every read below
//!   then calls the very function it called before #326, so an untouched
//!   setup is byte-identical (paths, stamps, posts and saved files).
//! - **Refuse what is not verified.** Generation in an aligned setup is
//!   wired for the 18 verified 2D/3D/hole mill kinds (`Face`, `Contour`,
//!   `Pocket`, `Adaptive2D`, `Offset2D`, `Trace`, `Engrave`, `Chamfer2D`,
//!   `Circular`, `Slot`, `TrochoidalSlot`, `Drill`, `Bore`, `Thread`,
//!   `Deburr`, `Pocket3D`, `Finish3D`, `Probe` - area controls and
//!   `Detect holes` included: #1743, #2210, #2276; the probe's pick
//!   reads the setup frame: #2285) on `Mill` and `MillTurn`, the 10
//!   5-axis and rotary kinds (`Contour5D`, `Parallel5D`, `Swarf`,
//!   `AdvancedSwarf`, `RotaryContour`, `RotaryParallel`, `RotaryOffset`,
//!   `MultiAxisRough`, `Flow5D`, `MultiAxisContour`; `drive_chains` and
//!   `rotary_axis_of` read the setup frame: #2286) on `Mill` only, all 12
//!   turning kinds on `MillTurn`, all 12 turning kinds and `Drill` on
//!   `Lathe`, `PlasmaProfile` on `Plasma`, `WireContour` (including 4-axis
//!   ruled picks) on `WireEdm`, and `SinkerBurn` (including
//!   `electrode_from_faces`) on `SinkerEdm`. 5-axis/rotary on
//!   non-`Mill` machines, a tilted plane and `Waterjet` are refused by
//!   name ([`generation_problem`]).

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Aabb, Point3, Triangle, quat_conjugate, quat_mul, quat_rotate_point, transform_point};
use crate::model;
use crate::schema::{Location, SetupDef};

/// The alignment STORED on a named setup (`None` = as modelled, or the
/// name wears no setup).
#[must_use]
pub fn stored(world: &World, setup: &str) -> Option<Location> {
    model::find_by_name(world, setup)
        .and_then(|e| e.entity_view(world).try_get::<&SetupDef>(|d| d.part_alignment))
        .flatten().and_then(crate::setup_relative::normalised) // a saved record of float dust turns nothing
}

/// The alignment of a declared setup context: the effective setup's
/// stored transform. A document without setups has none.
#[must_use]
pub fn alignment(world: &World, declared: Option<&str>) -> Option<Location> {
    crate::setup::effective(world, declared).and_then(|s| stored(world, &s))
}

/// The least share of the part's turning axis that must lie along the
/// document Z (to count as modelled standing) and along the spindle (to
/// count as held up it): a clear limit, never a decision at 0.
pub const PART_OFF_UP: f64 = 0.5;

/// Why this setup cannot say which end of the part is free (#3452).
/// The Part arm refuses with it only where the model goes on past the
/// parting plane on both sides: there the chuck-side rule decides which
/// piece is the part, and that rule means "the piece at the free end, as
/// modelled". At an end of the model the model itself is the part, and
/// no setup can turn that wrong.
///
/// What fixes the sign: the part AS MODELLED is the as-modelled setup
/// (no alignment), which holds the document +Z up the spindle. The
/// part's own turning axis is fitted on `facets` (the setup frame) and
/// read back into the document frame:
/// - modelled standing (the axis at least [`PART_OFF_UP`] along the
///   document Z): the setup holds it as modelled when the document-up end
///   of the axis points up the spindle by [`PART_OFF_UP`] or more; end
///   for end when it points down by as much; anything between is no
///   clear hold;
/// - modelled lying down (along X or Y): no setup is "as modelled", so
///   nothing says which end the user means as free.
///
/// `None` with no alignment (as modelled), or where no axis can be
/// fitted (the kernel refuses that by name).
#[must_use]
pub fn part_off_problem(facets: &[Triangle], a: Option<Location>) -> Option<String> {
    let a = a?;
    let d = crate::multiaxis::axis::fit(facets).ok()?.dir;
    let n = d.dot(d).sqrt();
    if !n.is_finite() || n <= 0.0 {
        return None;
    }
    let doc = quat_rotate_point(quat_conjugate(a.rot), d);
    let why = if doc.z.abs() / n < PART_OFF_UP {
        "the part is modelled lying down, so the setup cannot say which end of it is the free end"
    } else {
        let up = doc.z.signum() * d.z / n;
        if up >= PART_OFF_UP {
            return None;
        }
        if up <= -PART_OFF_UP {
            "the setup holds the part end for end, so the chuck holds the end that is free as modelled"
        } else {
            "the setup does not stand the part's axis along the spindle, so its free end cannot be read"
        }
    };
    Some(format!(
        "a part-off cannot run here: the model goes on past the parting plane on both sides, and {why}. \
         Which piece to keep cannot be chosen yet - put the parting plane at an end of the model, or part \
         off in a setup that holds the part as modelled"
    ))
}

/// Does any setup of the document hold the part aligned?
#[must_use]
pub fn any_aligned(world: &World) -> bool {
    crate::setup::names(world).iter().any(|s| stored(world, s).is_some())
}

/// A part: a model that is not workholding. The only entities an
/// alignment moves.
#[must_use]
pub fn is_part(world: &World, entity: &Entity) -> bool {
    model::is_model(world, entity) && !model::is_fixture(world, entity)
}

/// `a` applied after `l`: the pose of something placed at `l`, seen
/// through the rigid transform `a`.
#[must_use]
pub fn compose(a: Location, l: Location) -> Location {
    Location { pos: transform_point(l.pos, a.pos, a.rot), rot: quat_mul(a.rot, l.rot) }
}

/// The inverse rigid transform (unit rotation assumed - every stored
/// alignment passed `check_location`).
#[must_use]
pub fn inverse(a: Location) -> Location {
    let rot = quat_conjugate(a.rot);
    let p = quat_rotate_point(rot, a.pos);
    Location { pos: Point3::new(-p.x, -p.y, -p.z), rot }
}

/// An entity's pose in a setup's frame: a part reads the setup's
/// alignment composed onto its document `Location`; everything else -
/// and every part of an unaligned setup - reads `transform_of` as is.
#[must_use]
pub fn pose_in(world: &World, entity: &Entity, declared: Option<&str>) -> Option<Location> {
    let loc = model::transform_of(world, entity)?;
    match alignment(world, declared) {
        Some(a) if is_part(world, entity) => Some(compose(a, loc)),
        _ => Some(loc),
    }
}

/// The pose the viewport draws and picks in: the ACTIVE setup's frame.
#[must_use]
pub fn view_pose(world: &World, entity: &Entity) -> Option<Location> {
    pose_in(world, entity, crate::setup::active(world).as_deref())
}

/// An entity's facets in a setup's frame ([`model::world_facets`] when
/// nothing is aligned).
#[must_use]
pub fn facets_in(world: &World, entity: &Entity, declared: Option<&str>) -> Option<Vec<Triangle>> {
    let Some(a) = alignment(world, declared).filter(|_| is_part(world, entity)) else {
        return model::world_facets(world, entity);
    };
    let tris = model::facets_of(world, entity)?;
    let loc = compose(a, model::transform_of(world, entity).unwrap_or_default());
    Some(
        tris.iter()
            .map(|t| Triangle::new(
                transform_point(t.a, loc.pos, loc.rot),
                transform_point(t.b, loc.pos, loc.rot),
                transform_point(t.c, loc.pos, loc.rot),
            ))
            .collect(),
    )
}

pub(crate) fn bounds(points: impl Iterator<Item = Point3>) -> Option<Aabb> {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    let mut any = false;
    for p in points {
        for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            if v.is_finite() {
                min[axis] = min[axis].min(v);
                max[axis] = max[axis].max(v);
                any = true;
            }
        }
    }
    any.then(|| Aabb {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(max[0], max[1], max[2]),
    })
}

/// One entity's bounds in a setup's frame.
#[must_use]
pub fn entity_aabb_in(world: &World, entity: &Entity, declared: Option<&str>) -> Option<Aabb> {
    memo::entity_aabb_in(world, entity, declared)
}

/// [`model::solid_world_aabb`] in a setup's frame: the same entity set
/// (every model), the parts aligned.
#[must_use]
pub fn solid_aabb_in(world: &World, declared: Option<&str>) -> Option<Aabb> {
    if alignment(world, declared).is_none() {
        return model::solid_world_aabb(world);
    }
    models_aabb_in(world, declared, Kept::Every, |_| true)
}

/// The PARTS' bounds in a setup's frame - every model but the fixtures
/// (vises, accessories, plates, tagged meshes) of any setup: what the
/// Top/Bottom of Model heights stand for (#1529). Fixtures are judged
/// by the collision laws, never measured as the part.
#[must_use]
pub fn part_aabb_in(world: &World, declared: Option<&str>) -> Option<Aabb> {
    models_aabb_in(world, declared, Kept::Parts, |e| !model::is_fixture(world, e))
}

use memo::{Kept, models_aabb_in};
pub(crate) use memo::{holds as bounds_memo_holds, prune as prune_bounds_memo};

#[path = "setup_align_memo.rs"]
mod memo;

#[cfg(test)]
#[path = "setup_align_bounds_tests.rs"]
mod bounds_tests;

/// [`model::solid_world_radius_about`] in a setup's frame.
#[must_use]
pub fn solid_radius_about_in(world: &World, declared: Option<&str>, c: [f64; 2]) -> Option<f64> {
    if alignment(world, declared).is_none() {
        return model::solid_world_radius_about(world, c);
    }
    model::model_entities(world)
        .into_iter()
        .filter_map(|(_, e)| facets_in(world, &e, declared))
        .flatten()
        .flat_map(|t| [t.a, t.b, t.c])
        .map(|p| (p.x - c[0]).hypot(p.y - c[1]))
        .filter(|r| r.is_finite())
        .reduce(f64::max)
}

/// The parts (fixtures left out) as the machine must leave them, in a
/// setup's frame - the program sim's gouge target. A model that is only
/// the stock's source is stock, not part (#1094, `stock_source`).
#[must_use]
pub fn parts_facets_in(world: &World, declared: Option<&str>) -> Vec<Triangle> {
    let skip = crate::stock_source::stock_only_model(world);
    model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| crate::stock_source::judged(world, e, skip))
        .filter_map(|(_, e)| facets_in(world, &e, declared))
        .flatten()
        .collect()
}

/// The quick choices the Setups page offers. Absolute: each one REPLACES
/// the setup's alignment (they do not stack), turning the part about the
/// centre of its bounds so it stays where it was on the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignPreset {
    AsModelled,
    FlipX,
    FlipY,
    TurnZ90,
    TurnZ180,
    TurnZ270,
}

impl AlignPreset {
    pub const ALL: [AlignPreset; 6] = [
        AlignPreset::AsModelled,
        AlignPreset::FlipX,
        AlignPreset::FlipY,
        AlignPreset::TurnZ90,
        AlignPreset::TurnZ180,
        AlignPreset::TurnZ270,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            AlignPreset::AsModelled => "As modelled",
            AlignPreset::FlipX => "Flip over X",
            AlignPreset::FlipY => "Flip over Y",
            AlignPreset::TurnZ90 => "Turn 90° about Z",
            AlignPreset::TurnZ180 => "Turn 180° about Z",
            AlignPreset::TurnZ270 => "Turn 270° about Z",
        }
    }

    /// The preset as (about X, about Y, about Z) degrees.
    #[must_use]
    pub fn angles(self) -> [f64; 3] {
        match self {
            AlignPreset::AsModelled => [0.0, 0.0, 0.0],
            AlignPreset::FlipX => [180.0, 0.0, 0.0],
            AlignPreset::FlipY => [0.0, 180.0, 0.0],
            AlignPreset::TurnZ90 => [0.0, 0.0, 90.0],
            AlignPreset::TurnZ180 => [0.0, 0.0, 180.0],
            AlignPreset::TurnZ270 => [0.0, 0.0, 270.0],
        }
    }
}

/// A rotation about one axis (0 = X, 1 = Y, 2 = Z) by `deg` degrees,
/// exact for the quarter turns (a preset flip moves vertices by exact
/// sign changes, not by a 1e-16 cosine). `None` for a non-finite angle.
#[must_use]
pub fn axis_quat(axis: usize, deg: f64) -> Option<[f64; 4]> {
    if !deg.is_finite() || axis > 2 {
        return None;
    }
    let turn = deg.rem_euclid(360.0);
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let (s, c) = if turn == 0.0 {
        (0.0, 1.0)
    } else if turn == 90.0 {
        (h, h)
    } else if turn == 180.0 {
        (1.0, 0.0)
    } else if turn == 270.0 {
        (h, -h)
    } else {
        (0.5 * turn.to_radians()).sin_cos()
    };
    let mut q = [0.0, 0.0, 0.0, c];
    q[axis] = s;
    Some(q)
}

/// The rotation for (about X, about Y, about Z) degrees, applied X first,
/// then Y, then Z (R = Rz * Ry * Rx, `quat_from_euler`'s order).
#[must_use]
pub fn rotation_from_angles(deg: [f64; 3]) -> Option<[f64; 4]> {
    let [x, y, z] = [axis_quat(0, deg[0])?, axis_quat(1, deg[1])?, axis_quat(2, deg[2])?];
    Some(quat_mul(z, quat_mul(y, x)))
}

/// Is this rotation the identity (within a micro-radian)?
#[must_use]
pub fn is_identity_rot(q: [f64; 4]) -> bool {
    q[3].abs() >= 1.0 - 1e-12
}

/// The preset a stored rotation is, if any (a quaternion and its negation
/// are one rotation).
#[must_use]
pub fn preset_of(rot: [f64; 4]) -> Option<AlignPreset> {
    AlignPreset::ALL.into_iter().find(|p| {
        // q^-1 * rot is the identity when they are the same turn.
        rotation_from_angles(p.angles()).is_some_and(|q| is_identity_rot(quat_mul(quat_conjugate(q), rot)))
    })
}

/// A stored alignment as (about X, about Y, about Z) degrees, rounded to
/// a millionth so a quarter turn reads 90, not 89.99999999.
#[must_use]
pub fn angles_of(a: Option<Location>) -> [f64; 3] {
    let Some(a) = a else { return [0.0; 3] };
    let (r, p, y) = crate::geometry::quat_to_euler(a.rot);
    [r, p, y].map(|v| {
        let d = (v.to_degrees() * 1e6).round() / 1e6;
        if d == 0.0 { 0.0 } else { d } // no "-0"
    })
}

/// The plain words for a setup's alignment - a preset's name, or the
/// three angles - shared by the Setups page and the setup sheet.
#[must_use]
pub fn describe(a: Option<Location>) -> String {
    let Some(loc) = a else { return AlignPreset::AsModelled.label().to_owned() };
    if let Some(p) = preset_of(loc.rot) {
        return p.label().to_owned();
    }
    let [x, y, z] = angles_of(a);
    format!("turned X {x}°, Y {y}°, Z {z}°")
}

/// The parts' bounds centre in the DOCUMENT frame - the pivot every
/// preset turns about (typed angles pivot on the WCS origin by default,
/// #606, [`crate::setup_turn`]). `None` with no part geometry.
#[must_use]
pub fn part_centre(world: &World) -> Option<Point3> {
    let tris: Vec<Triangle> = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| !model::is_fixture(world, e))
        .filter_map(|(_, e)| model::world_facets(world, &e))
        .flatten()
        .collect();
    let b = bounds(tris.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(Point3::new(
        0.5 * (b.min.x + b.max.x),
        0.5 * (b.min.y + b.max.y),
        0.5 * (b.min.z + b.max.z),
    ))
}

/// The alignment that turns the parts by `rot` about their bounds centre
/// `c`: p' = R (p - c) + c. The identity rotation is `None` (as modelled).
#[must_use]
pub fn about_centre(rot: [f64; 4], c: Point3) -> Option<Location> {
    if is_identity_rot(rot) {
        return None;
    }
    let rc = quat_rotate_point(rot, c);
    Some(Location { pos: Point3::new(c.x - rc.x, c.y - rc.y, c.z - rc.z), rot })
}

/// The op kinds whose every world read is wired through this module's
/// setup-frame helpers, and pinned by tests in an aligned setup.
fn verified_mill(params: &crate::operation::OpParams) -> bool {
    use crate::operation::OpParams;
    matches!(
        params,
        OpParams::Face { .. } | OpParams::Pocket { .. } | OpParams::Contour { .. } | OpParams::Adaptive2D { .. }
            | OpParams::Offset2D { .. } | OpParams::Trace { .. } | OpParams::Engrave { .. }
            | OpParams::Chamfer2D { .. } | OpParams::Circular { .. } | OpParams::TrochoidalSlot { .. } | OpParams::Slot { .. }
            | OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. } | OpParams::Deburr { .. }
            | OpParams::Pocket3D { .. } | OpParams::Finish3D { .. } | OpParams::Probe { .. }
    )
}

fn verified_multiaxis(params: &crate::operation::OpParams) -> bool {
    use crate::operation::OpParams;
    matches!(
        params,
        OpParams::Contour5D { .. } | OpParams::Parallel5D { .. } | OpParams::Swarf { .. }
            | OpParams::AdvancedSwarf { .. } | OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. }
            | OpParams::RotaryOffset { .. } | OpParams::MultiAxisRough { .. } | OpParams::Flow5D { .. }
            | OpParams::MultiAxisContour { .. } | OpParams::MultiAxisDeburr { .. }
            // The flow band verifies under the same radial law
            // (#2826).
            | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. }
    )
}

fn verified_turn(params: &crate::operation::OpParams) -> bool {
    use crate::operation::OpParams;
    matches!(
        params,
        OpParams::Facing { .. } | OpParams::ProfileRough { .. } | OpParams::ProfileFinish { .. }
            | OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. }
            | OpParams::Threading { .. } | OpParams::Chamfering { .. } | OpParams::TaperTurning { .. }
            | OpParams::MultiPassTurning { .. } | OpParams::FormTurning { .. } | OpParams::BoringTurning { .. }
    )
}

fn verified_for_machine(kind: crate::machine::Kind, params: &crate::operation::OpParams) -> bool {
    use crate::machine::Kind;
    use crate::operation::OpParams;
    match kind {
        Kind::Mill => verified_mill(params) || verified_multiaxis(params),
        Kind::MillTurn => verified_mill(params) || verified_turn(params),
        Kind::Lathe => verified_turn(params) || matches!(params, OpParams::Drill { .. }),
        Kind::Plasma => matches!(params, OpParams::PlasmaProfile(_)),
        Kind::WireEdm => matches!(params, OpParams::WireContour(_)),
        Kind::SinkerEdm => matches!(params, OpParams::SinkerBurn(_)),
        Kind::Waterjet | Kind::Laser => false,
    }
}

/// Why an operation may not be generated in its setup's aligned frame
/// yet - `None` when the setup is unaligned (nothing changes) or the
/// machine/op pair is verified. Read at the door of every generation
/// (`collect_job`), so an unverified op or machine is refused by name.
#[must_use]
pub fn generation_problem(world: &World, op: &crate::schema::Operation) -> Option<String> {
    let setup = crate::setup::effective(world, op.setup.as_deref())?;
    stored(world, &setup)?;
    let head = format!("setup '{setup}' holds the part turned (part alignment)");
    let kind = crate::machine::kind_of_setup(world, Some(&setup));
    let name = crate::stock_sim::machine_kind_name(kind);
    if kind == crate::machine::Kind::Waterjet {
        return Some(format!("{head} - an aligned part is not supported yet on a {name} machine"));
    }
    if !verified_for_machine(kind, &op.params) {
        let label = op.params.kind().info().label;
        if kind == crate::machine::Kind::Mill {
            return Some(format!(
                "{head} - {label} is not supported yet in an aligned setup (Face, 2D Contour, 2D Pocket, \
                 2D Adaptive, 2D Offset, Trace, Engrave, 2D Chamfer, Circular, Slot, Trochoidal Slot, Drill, Bore, Thread, Probe, Deburr, 3D Pocket, 3D Finish, 5-Axis Contour, 5-Axis Parallel, Swarf, Advanced Swarf, Rotary Contour, Rotary Parallel, Rotary Offset, Multi-Axis Rough, 5-Axis Flow and Multi-Axis Contour are); set the setup's part alignment back to As modelled, or machine it in another setup"
            ));
        }
        return Some(format!(
            "{head} - {label} is not supported yet in an aligned setup on a {name} machine; set the setup's part alignment back to As modelled, or machine it in another setup"
        ));
    }
    if op.params.tilt().is_some() {
        return Some(format!("{head} - a tilted plane is not supported yet in an aligned setup"));
    }
    // #1743 (3D) / #2210 (2D): the area controls of every verified kind
    // resolve in the setup frame - `boundary_ctx` reads the picks
    // (`selection_geometry_in` -> `OpFrame::pose_in_setup`), the part
    // material and heights (`setup_align::facets_in`) through the very
    // transform the model reads, and the stock outline as furniture.
    None
}
