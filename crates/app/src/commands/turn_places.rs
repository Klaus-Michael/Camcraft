//! Carry operation coordinates in the same command as their part (#8412).
//! Provenance: our setup alignment law, rigid transforms and hole recognition.
//! Feature IDs, selected heights and guard faces resolve again at generation.

use flecs_ecs::prelude::World;

use super::CommandError;
use crate::geo2d::Point2;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::operation::{OpParams, SrcRef};
use crate::schema::{Location, Operation, OperationMeta};
use crate::setup_align::{alignment, compose, inverse};
use crate::sketch_model::source_profiles;
use crate::{model, setup, sketch};

mod bodies;
pub use bodies::LOOSE;
pub(crate) use bodies::BodyMoves;
use bodies::Part;
mod holes;
pub use holes::{CHECK, REPICK};
mod pattern;
pub use pattern::{DIRECTION, review_notes};
pub(crate) use pattern::{Folders, checked, folders as turned_folders, reviewed, waits, write as write_folders};
pub(crate) use holes::{Review, check_loaded, follows, generation_refusal, held};
mod shapes;
pub use shapes::SHAPE;
#[cfg(test)]
mod frame_table_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod tests;

/// A clipboard must remember the pose and recognised places at Copy.
/// Reading the source setup at Paste would lose any intervening turn.
#[derive(Clone)]
pub struct Places {
    /// `None`: a DXF profile with no face to lie on.
    pose: Option<Location>,
    /// The part of these places. A tag before the paste changes what the
    /// stock shows.
    part: Part,
    /// Where each body lay that the operation can cut.
    lay: bodies::Lay,
    holes: holes::Recognised,
    shapes: shapes::Shapes,
}

/// The frame in which the places of an operation are stated. The turn, the
/// move of the part or of the operation, the paste and the load all ask here.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    /// An indexed plane is defined only on the part as modelled
    /// (`setup_align::generation_problem` refuses it under any alignment).
    /// So its origin is a place of the document, and no alignment moves it.
    Document,
    /// The part as the setup holds it.
    Setup,
    /// The top face of the stock. A DXF profile rides the stock and does not
    /// turn with the part (the laws of `sketch`, which takes no tilted plane).
    Stock,
}

impl Frame {
    fn of(world: &World, op: &Operation) -> Self {
        if op.params.tilt().is_some() {
            Self::Document
        } else if source_profiles(world, &op.src).is_empty() {
            Self::Setup
        } else {
            Self::Stock
        }
    }
}

/// Where the source of the operation lies in its [`Frame`].
fn pose(world: &World, op: &Operation, setup: Option<&str>, part: &Part) -> Option<Location> {
    match Frame::of(world, op) {
        Frame::Document => Some(part_pose(world, part, Location::default())),
        Frame::Setup => Some(part_pose(world, part, alignment(world, setup).unwrap_or_default())),
        Frame::Stock => {
            let profiles = source_profiles(world, &op.src);
            sketch::find(world, profiles.first()?).and_then(|(e, _)| sketch::world_pose(world, &e))
        }
    }
}

fn part_pose(world: &World, part: &Part, a: Location) -> Location {
    let Part::One(name) = part else { return a };
    model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e)).map_or(a, |p| compose(a, p))
}

impl Places {
    #[must_use]
    pub fn copy(world: &World, op: &Operation) -> Self {
        let setup = op.setup.as_deref();
        let part = bodies::part_of(world, op, setup);
        let pose = pose(world, op, setup, &part);
        Self { pose, part, lay: bodies::Lay::of(world, op), holes: holes::Recognised::of(world, op), shapes: shapes::Shapes::of(world, op) }
    }

    /// Re-express a copy before validating it in the target setup.
    pub fn place(&self, world: &World, name: &str, op: &mut Operation, notes: &mut Vec<String>) -> Result<(), CommandError> {
        let part = bodies::part_now(world, op, &self.part);
        // First: a return below must not skip it.
        self.shapes.check(world, op, (&self.part, &part), notes);
        // A body moved since the copy, or the operation goes to another one
        // that nothing names: no list of fields says what went along.
        let asks = self.lay.moved(world) || self.lay.differs(world, op, &self.part, &part);
        // A profile rides its stock: that needs no part.
        if asks && matches!(part, Part::Unknown(_)) && Frame::of(world, op) != Frame::Stock {
            bodies::ask(notes);
            return Ok(());
        }
        let target = pose(world, op, op.setup.as_deref(), &part);
        if self.pose != target {
            if bodies::on_stock_of_fixture(world, op, &part) {
                bodies::ask(notes);
                return Ok(());
            }
            let ride = target.zip(self.pose).map(|(to, from)| compose(to, inverse(from))).ok_or(NO_FACE);
            if let Some(delta) = ridden(op, Some(ride)).map_err(|why| CommandError::Invalid(format!("{name}: {why}")))? {
                carry(name, op, notes, delta, &self.holes)?;
            }
        }
        if asks {
            bodies::ask(notes);
        }
        Ok(())
    }
}

fn carry(name: &str, op: &mut Operation, notes: &mut Vec<String>, delta: Location, found: &holes::Recognised) -> Result<(), CommandError> {
    // The setup has already normalised its absolute pose. Even a small
    // change between two real poses can move a hole far from the pivot.
    if delta == Location::default() {
        return Ok(());
    }
    carry_points(&mut op.params, delta).map_err(|why| CommandError::Invalid(format!("{name}: {why}")))?;
    if !found.carry(&mut op.params, delta) && !held(notes) {
        notes.insert(0, REPICK.to_owned());
    }
    Ok(())
}

/// How the top face of a stock moves with a change: what a DXF profile on it
/// does. An error when the stock has no such face before or after.
pub(super) type Ride = Result<Location, &'static str>;

/// The [`Ride`] from the face before to the face after.
pub(super) fn ride(before: Result<Location, &'static str>, after: Result<Location, &'static str>) -> Ride {
    Ok(compose(after?, inverse(before?)))
}

const NO_FACE: &str = "clear its places before this move: the stock has no flat top face for its DXF profile";

fn ridden(op: &Operation, ride: Option<Ride>) -> Result<Option<Location>, &'static str> {
    match ride {
        Some(Err(_)) if stores_places(&op.params) => Err(NO_FACE),
        Some(Err(_)) | None => Ok(None),
        Some(Ok(delta)) => Ok(Some(delta)),
    }
}

/// Only operations whose values change occupy space in undo history, with
/// the pattern folders that remember the turn.
pub(super) struct Changes(Vec<(String, State, State)>, Folders);
#[derive(PartialEq)]
struct State(Operation, OperationMeta);

impl Changes {
    pub(super) fn setup(world: &World, name: &str, old: Option<Location>, new: Option<Location>, profile: Option<Ride>) -> Result<Self, CommandError> {
        let delta = compose(new.unwrap_or_default(), inverse(old.unwrap_or_default()));
        let folders = pattern::folders(world, Some(name), delta);
        Self::collect(world, folders, |op| {
            if !setup::belongs(world, op.setup.as_deref(), name) {
                return Ok(None);
            }
            match Frame::of(world, op) {
                // A tilted plane stays while its part turns.
                Frame::Document => Ok(None),
                Frame::Setup => Ok(Some(delta)),
                // A turn can put the stock at another place.
                Frame::Stock => ridden(op, profile),
            }
        }, |_| false, false)
    }

    pub(super) fn model(world: &World, name: &str, old: Location, new: Location, ride: impl Fn(&str) -> Option<Ride>) -> Result<Self, CommandError> {
        if new == old {
            return Ok(Self(Vec::new(), Vec::new()));
        }
        let delta = compose(new, inverse(old));
        let fixture = model::find_by_name(world, name).is_some_and(|e| model::is_fixture(world, &e));
        let loose = if fixture { bodies::stocks_of(world, name) } else { bodies::unnamed_stocks(world, name) };
        let stock_moves = |n: &str| ride(n).is_some();
        let follows = |op: &Operation| match &op.src {
            SrcRef::Entity(n) => n == name || stock_moves(n),
            SrcRef::Stock => stock_moves(&bodies::standing_stocks(world, op.setup.as_deref()).0),
            SrcRef::Selection(items) => items.iter().any(|i| i.entity == name || stock_moves(&i.entity)),
        };
        // Only the second stock of the operation goes with the body: the two
        // stocks name different parts, so nothing goes along and the user is asked.
        let disputed = |op: &Operation| op.src == SrcRef::Stock && !follows(op)
            && bodies::standing_stocks(world, op.setup.as_deref()).1.is_some_and(|second| stock_moves(&second));
        // A vise or a plate that no operation cuts turns under no pattern
        // folder. Each other body can be a part: its operation can be on the
        // clipboard now, and come back to the folder.
        let cut = || setup::operation_order(world).iter().filter_map(|(_, e)| model::operation_of(world, e)).any(|op| follows(&op));
        let folders = if fixture && bodies::is_workholding(world, name) && !cut() { Vec::new() } else { pattern::folders(world, None, delta) };
        Self::collect(world, folders, |op| {
            // A profile goes where its stock goes. A square stock that is
            // fitted again moves with no turn, so read its own face.
            let frame = Frame::of(world, op);
            if frame == Frame::Stock {
                return ridden(op, ride(&setup::stock_entity_name(world, op.setup.as_deref())));
            }
            // The move is stated in the document, as a tilted plane is. An
            // alignment turns no fixture (`setup_align::pose_in`).
            let a = if fixture || frame == Frame::Document { None } else { alignment(world, op.setup.as_deref()) }.unwrap_or_default();
            Ok(follows(op).then(|| compose(a, compose(delta, inverse(a)))))
        }, |op| if fixture { bodies::cuts(world, op, name, &loose) } else { disputed(op) || bodies::cuts_unnamed(world, op, &loose) }, true)
    }

    fn collect(world: &World, folders: Folders, change: impl Fn(&Operation) -> Result<Option<Location>, &'static str>, asks: impl Fn(&Operation) -> bool, single_move: bool) -> Result<Self, CommandError> {
        let mut edits = Vec::new();
        for (name, e) in setup::operation_order(world) {
            let Some(op) = model::operation_of(world, &e) else { continue };
            let delta = change(&op).map_err(|why| CommandError::Invalid(format!("{name}: {why}")))?;
            let asks = asks(&op);
            if delta.is_none() && !asks {
                continue;
            }
            let meta = model::operation_meta_of(world, &e);
            if meta.setup_work_offset_probe && finds_its_target(&op.params) {
                continue;
            }
            let mut next = State(op.clone(), meta.clone());
            if let Some(delta) = delta {
                carry(&name, &mut next.0, &mut next.1.needs_review, delta, &holes::Recognised::of(world, &op))?;
            }
            let prev = State(op, meta);
            let carried = prev != next;
            if asks {
                bodies::ask(&mut next.1.needs_review);
            }
            if prev != next {
                if carried && single_move && let SrcRef::Selection(items) = &prev.0.src
                    && items.windows(2).any(|pair| pair[0].entity != pair[1].entity)
                    && source_profiles(world, &prev.0.src).is_empty()
                {
                    return Err(CommandError::Invalid(format!("{name}: these places belong to more than one part")));
                }
                edits.push((name, prev, next));
            }
        }
        Ok(Self(edits, folders))
    }

    pub(super) fn write(&self, world: &World, forward: bool) {
        write_folders(world, &self.1, forward);
        for (name, before, after) in &self.0 {
            if let Some(e) = model::find_by_name(world, name) {
                let State(op, meta) = if forward { after } else { before };
                e.entity_view(world).set(op.clone());
                if before.1 != after.1 {
                    e.entity_view(world).set(meta.clone());
                }
            }
        }
    }
}

/// Whether the operation holds a coordinate that a turn of the setup can
/// change: a turn in the plane changes it, or is refused. A tilted plane is
/// not one here ([`Frame::Document`]). A place on a DXF profile is one: the
/// turn can move the stock, and the profile rides it.
fn stores_places(params: &OpParams) -> bool {
    let quarter = Location { pos: Point3::new(1.0, 2.0, 3.0), rot: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()] };
    let mut moved = params.clone();
    holes::stated(params) || (params.tilt().is_none() && (carry_points(&mut moved, quarter).is_err() || moved != *params))
}

fn vertical(delta: Location) -> Option<bool> {
    let axis = quat_rotate_point(delta.rot, Point3::new(0.0, 0.0, 1.0));
    (axis.x.hypot(axis.y) < 1e-10 && (axis.z.abs() - 1.0).abs() < 1e-10).then_some(axis.z < 0.0)
}

/// #8684: the probe of "Probe work offset" as the setup makes it. Each
/// generation puts its target on the stock top again (`operation::job`), so
/// it has no place to carry. A user can edit the mode and the direction.
fn finds_its_target(params: &OpParams) -> bool {
    use crate::probing::{ProbeDir, ProbeMode};
    matches!(params, OpParams::Probe { mode: ProbeMode::Face, dir: ProbeDir::ZNeg, .. })
}

fn carry_points(params: &mut OpParams, delta: Location) -> Result<(), &'static str> {
    // A stated entry includes the operator's promise that the hole exists
    // to the given depth. Never transfer that promise to a new placement.
    if params.links().is_some_and(|l| l.approach.typed_hole.is_some()) {
        return Err("clear the typed entry hole before moving the part");
    }
    if let Some(Some(tilt)) = params.tilt_slot() {
        // A translation preserves the index and its local coordinates.
        // Never infer new machine angles or remove the aligned-tilt gate.
        let [x, y, z, _] = delta.rot;
        if x.abs().max(y.abs()).max(z.abs()) > 1e-14 {
            return Err("clear the tilted plane before turning the part");
        }
        let [x, y, z] = tilt.origin;
        let mut moved = *tilt;
        moved.origin = [x + delta.pos.x, y + delta.pos.y, z + delta.pos.z];
        if !moved.is_sane() {
            return Err("the tilted plane would be outside the drawing");
        }
        *tilt = moved;
        return Ok(());
    }
    let at = |xy: Point2, z| transform_point(Point3::new(xy.x, xy.y, z), delta.pos, delta.rot);
    let xy = |point: &mut Point2| {
        if vertical(delta).is_none() {
            return Err("a point without a height cannot follow this turn");
        }
        let p = at(*point, 0.0);
        if !p.is_finite() {
            return Err("the point would be outside the drawing");
        }
        *point = Point2::new(p.x, p.y);
        Ok(())
    };
    match params {
        OpParams::Circular { center, .. } => xy(center)?,
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            xy(a)?;
            xy(b)?;
        }
        OpParams::SlotUndercut(s) => {
            xy(&mut s.a)?;
            xy(&mut s.b)?;
            if vertical(delta) == Some(true) {
                s.bulge = -s.bulge;
            }
        }
        OpParams::Probe { .. } => return Err("the probe target and direction need setting again before this move"),
        // Two stations along the rotation axis, read from the work offset.
        OpParams::RotaryGuided { axial_window: Some(_), .. } => return Err("clear the axial window before this move, and set it again after"),
        OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) => return Err("the electrode position cannot follow this move"),
        OpParams::Trace { edge: Some(e), .. } if e.keep.is_some() => return Err("clear the picked ends of the edge before this move"),
        OpParams::Pocket { corner_relief, .. } | OpParams::Offset2D { corner_relief, .. }
        | OpParams::Adaptive2D { corner_relief, .. } if !corner_relief.overrides.is_empty() => {
            return Err("clear the individual corner reliefs before this move");
        }
        OpParams::WireContour(w) if w.tabs.as_ref().is_some_and(|t| !t.at.is_empty())
            || w.four_axis.as_ref().is_some_and(|f| !f.sync.is_empty()) => {
            return Err("clear the wire tabs and matching points before this move");
        }
        // No wildcard: a new kind must say here if it stores a place. These
        // have none, or only the points, tabs and hole lists read below.
        OpParams::Face { .. } | OpParams::Contour { .. } | OpParams::VCarve { .. } | OpParams::Engrave { .. } | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. } | OpParams::Chamfer2D { .. } | OpParams::Pocket { .. } | OpParams::Offset2D { .. }
            | OpParams::Adaptive2D { .. } | OpParams::Trace { .. } | OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. }
            | OpParams::Pocket3D { .. } | OpParams::Finish3D { .. } | OpParams::Deburr { .. } | OpParams::MultiAxisDeburr { .. }
            | OpParams::Contour5D { .. } | OpParams::Parallel5D { .. } | OpParams::Swarf { .. } | OpParams::AdvancedSwarf { .. }
            | OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. } | OpParams::RotaryOffset { .. } | OpParams::MultiAxisRough { .. }
            | OpParams::Flow5D { .. } | OpParams::MultiAxisContour { .. } | OpParams::Facing { .. } | OpParams::ProfileRough { .. }
            | OpParams::ProfileFinish { .. } | OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. }
            | OpParams::Threading { .. } | OpParams::Chamfering { .. } | OpParams::TaperTurning { .. } | OpParams::MultiPassTurning { .. }
            | OpParams::FormTurning { .. } | OpParams::BoringTurning { .. } | OpParams::PlasmaProfile(_) | OpParams::WaterjetProfile(_)
            | OpParams::LaserProfile(_) | OpParams::CenterPunch(_) | OpParams::WireContour(_) => {}
    }
    let tabs = match params {
        OpParams::WaterjetProfile(o) => o.tabs.as_ref(),
        OpParams::LaserProfile(o) => o.tabs.as_ref(),
        OpParams::PlasmaProfile(o) => o.tabs.as_ref(),
        _ => None,
    };
    if tabs.is_some_and(|t| t.carries_xy()) {
        return Err("clear the individual tab positions before this move");
    }
    // #8412: an action point starts a stretch that runs on in the direction
    // of the cut. A flip turns that direction on the part, so the stretch
    // would lie on the other side of the point.
    let actions = match params {
        OpParams::WaterjetProfile(o) => &mut o.rules.actions,
        OpParams::LaserProfile(o) => &mut o.rules.actions,
        OpParams::PlasmaProfile(o) => &mut o.rules.actions,
        _ => &mut Vec::new(),
    };
    if !actions.is_empty() && vertical(delta) == Some(true) {
        return Err("clear the action points before turning the part over");
    }
    for a in actions {
        xy(&mut a.at)?;
    }
    // The start of a wire cut too: its threading hole is in the workpiece.
    if let Some(picks) = params.path_picks_mut() {
        for pick in picks.start.iter_mut().chain(&mut picks.exit).chain(&mut picks.tabs) {
            if let Some(z) = pick.z {
                let p = at(pick.xy, z);
                pick.xy = Point2::new(p.x, p.y);
                pick.z = Some(p.z);
            } else {
                xy(&mut pick.xy)?;
            }
        }
        if picks.refusal().is_some() {
            return Err("a start, exit or tab would be outside the drawing");
        }
    }
    Ok(())
}
