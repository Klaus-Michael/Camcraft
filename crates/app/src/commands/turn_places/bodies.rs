//! #8605: a part that is tagged as a fixture moves with the fixture commands
//! (a move, a turn, a place on a plate, an edit of what it stands on). An
//! operation can still cut it: a soft jaw is cut in one setup and holds the
//! part in the next. So these moves carry the places of its operations too.
//!
//! An operation on the stock cuts the body too: its places belong to the part
//! in the stock ([`part_in`]).
//!
//! Only [`BodyMoves`] writes such a pose, and it cannot exist without the
//! carry, so a new fixture command cannot forget it. Provenance: our own
//! fixture and setup frame laws.

use flecs_ecs::prelude::{Entity, World};

use super::{Changes, source_profiles};
use crate::commands::CommandError;
use crate::commands::move_model::aligned_owner;
use crate::fixture_clash::{PENETRATION_MM, place};
use crate::geometry::Triangle;
use crate::model;
use crate::operation::SrcRef;
use crate::plate::RiderMove;
use crate::schema::{Location, Operation};
use crate::setup_align::compose;
use crate::stock::StockShape;

/// The bodies that a fixture command moves, with what goes with them.
pub(crate) struct BodyMoves {
    moves: Vec<RiderMove>,
    places: Vec<Changes>,
}

impl BodyMoves {
    /// Refused by name when a stored place cannot go with its body.
    pub(crate) fn new(world: &World, moves: Vec<RiderMove>) -> Result<Self, CommandError> {
        // A fixture moves no stock, so no DXF profile rides here.
        let places = moves.iter().map(|m| Changes::model(world, &m.name, m.before, m.after, |_| None)).collect::<Result<_, _>>()?;
        Ok(Self { moves, places })
    }

    /// A command that moves no body.
    pub(crate) fn none() -> Self {
        Self { moves: Vec::new(), places: Vec::new() }
    }

    pub(crate) fn list(&self) -> &[RiderMove] {
        &self.moves
    }

    /// Write the poses and the places: after the move, or before it on undo.
    pub(crate) fn write(&self, world: &World, forward: bool) {
        for places in &self.places {
            places.write(world, forward);
        }
        for m in &self.moves {
            if let Some(e) = model::find_by_name(world, &m.name) {
                model::set_transform(world, &e, if forward { m.after } else { m.before });
            }
        }
    }
}

/// A vise or a plate that CamCraft made. An imported vise can be a part too:
/// nothing in the document says which one it is. A soft jaw or a block (an
/// accessory), a mod-vise jaw and an extruded profile are cut to fit a part, so
/// they can be the part too: they are not read here, and their move asks
/// ([`part_in`]).
pub(super) fn is_workholding(world: &World, body: &str) -> bool {
    let def = model::find_by_name(world, body).and_then(|e| crate::fixture::def_of(world, &e));
    def.is_some_and(|d| d.vise.is_some() || d.plate.plate.is_some())
}

/// The part that the places of an operation belong to. The move of a body,
/// the paste and the load all ask here, so a tag hides the part from none.
#[derive(Clone, PartialEq)]
pub(super) enum Part {
    One(String),
    /// Nothing shows which body it is: each tagged body that can be it.
    Unknown(Vec<String>),
}

/// The operation cuts a tagged body, or not: only the user can say it.
pub const LOOSE: &str = "the part of this operation was moved, or it is a different one now: check the places, then confirm the review";

/// It stands beside `REPICK`: a new list of holes answers that note, and says
/// nothing of the other places.
pub(super) fn ask(notes: &mut Vec<String>) {
    if !notes.iter().any(|n| n == LOOSE) {
        notes.insert(0, LOOSE.to_owned());
    }
}

/// The part in a stock: the model it is made from, else the only part of the
/// document (as `MoveModel` reads it).
///
/// A tagged body is a fixture by the word of the user. It is never read as the
/// part from where it stands: a clamp can lie in the block, sink into it or
/// touch it, as a part can. So where no body without a tag lies in the stock
/// and a tagged one is there, the part is unknown: its move carries nothing,
/// and the operations on the stock ask for a check. The same holds for the body
/// that a stock was made from: a fixture command moves no stock.
fn part_in(world: &World, name: &str) -> Part {
    let Some(stock) = model::find_by_name(world, name) else { return Part::Unknown(Vec::new()) };
    if let Some(StockShape::FromModel { source }) = model::stock_def_of(world, &stock) {
        return if tagged_now(world, &source) { Part::Unknown(vec![source]) } else { Part::One(source) };
    }
    let (tagged, parts): (Vec<_>, Vec<_>) = model::model_entities(world).into_iter().partition(|(_, e)| model::is_fixture(world, e));
    let fixtures: Vec<_> = tagged.into_iter().filter(|(n, _)| !is_workholding(world, n)).collect();
    if fixtures.is_empty() || parts.iter().any(|(_, e)| lies_in(world, e, name, &stock)) {
        return match parts.as_slice() {
            [(only, _)] => Part::One(only.clone()),
            _ => Part::Unknown(Vec::new()),
        };
    }
    Part::Unknown(fixtures.into_iter().chain(parts).map(|(n, _)| n).collect())
}

/// The stocks that say which part an operation on `SrcRef::Stock` cuts: the one
/// that names it, and a second one that can disagree.
///
/// A setup that takes what the setup before it leaves cuts the carried stock,
/// and can have no stock entity of its own (#8878). A carry that the simulation
/// refuses still names its stock here, because the places of the operation belong
/// to its part. A carried box can name no part, or the wrong one. The block of the
/// setup itself still can, so it is read too: a move that only the second stock
/// goes with is a question. A DXF profile is different: it lies on the stock of
/// its own setup (`sketch::stock_face`).
pub(super) fn standing_stocks(world: &World, setup: Option<&str>) -> (String, Option<String>) {
    let own = crate::setup::stock_entity_name(world, setup);
    let origin = crate::setup_stock::walk_carried_origin(world, setup, false).map(|(origin, _)| origin);
    let carried = origin.filter(|o| crate::setup::stock_entity(world, Some(o)).is_some());
    let Some(carried) = carried.map(|o| crate::setup::stock_entity_name(world, Some(&o))).filter(|c| *c != own) else {
        return (own, None);
    };
    if crate::setup::stock_entity(world, setup).is_none() {
        return (carried, None);
    }
    if made_from(world, &carried).is_some() || names_none(world, &own) { (carried, Some(own)) } else { (own, Some(carried)) }
}

/// The model that a stock is made from.
fn made_from(world: &World, stock: &str) -> Option<String> {
    match model::stock_def_of(world, &model::find_by_name(world, stock)?)? {
        StockShape::FromModel { source } => Some(source),
        _ => None,
    }
}

/// Whether nothing says which part is in the stock.
fn names_none(world: &World, stock: &str) -> bool {
    matches!(part_in(world, stock), Part::Unknown(list) if list.is_empty())
}

/// The one entity that the operation has as its source: the stock, or the
/// body or the stock that its picks are on. `None` for picks on several.
fn source_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    match &op.src {
        SrcRef::Entity(n) => Some(n.clone()),
        SrcRef::Selection(items) => {
            let first = items.first()?;
            items.iter().all(|i| i.entity == first.entity).then(|| first.entity.clone())
        }
        SrcRef::Stock => Some(standing_stocks(world, setup).0),
    }
}

/// The stock that is the source of the operation, by itself or by a face.
fn stock_of(world: &World, op: &Operation, setup: Option<&str>) -> Option<String> {
    let name = source_of(world, op, setup)?;
    let is_stock = || model::find_by_name(world, &name).is_some_and(|e| model::stock_def_of(world, &e).is_some());
    (op.src == SrcRef::Stock || is_stock()).then_some(name)
}

/// The body that the places of the operation belong to: its one source, or
/// the part in its stock.
pub(super) fn part_of(world: &World, op: &Operation, setup: Option<&str>) -> Part {
    match stock_of(world, op, setup) {
        Some(stock) => part_in(world, &stock),
        None => source_of(world, op, setup).map_or(Part::Unknown(Vec::new()), Part::One),
    }
}

/// The part of a copy at its paste. It is the part of the copy, also when it
/// has a tag now or has left its stock. A stock made from another model names
/// its own.
pub(super) fn part_now(world: &World, op: &Operation, copied: &Part) -> Part {
    let Part::One(name) = copied else { return copied.clone() };
    let setup = op.setup.as_deref();
    let stock = stock_of(world, op, setup);
    let source = stock.as_ref().and_then(|n| made_from(world, n));
    if stock.is_none() || source.is_some_and(|source| &source != name) || model::find_by_name(world, name).is_none() {
        return part_of(world, op, setup);
    }
    copied.clone()
}

/// The bodies that an operation can cut, and where each one lay at the copy. A
/// body that lies elsewhere at the paste asks, with a tag or without one: no
/// place of the operation is read, so none can be forgotten.
#[derive(Clone)]
pub(super) struct Lay {
    bodies: Vec<(String, Option<Location>)>,
    /// The stocks that the operation cuts, as they were: another setup gives
    /// another one, and a stock can change in its setup.
    stocks: Vec<StockNow>,
    /// The bodies that are in these stocks.
    held: Vec<String>,
}

/// A stock by its name, its shape and its place.
type StockNow = (String, StockShape, Location);

fn stock_at(world: &World, name: &str) -> Option<(StockShape, Location)> {
    let e = model::find_by_name(world, name)?;
    Some((model::stock_def_of(world, &e)?, model::transform_of(world, &e).unwrap_or_default()))
}

/// The bodies that an operation can cut: its sources, and for a stock the part
/// in it. With several parts nothing shows which one, so each of them counts.
pub(super) fn can_cut(world: &World, op: &Operation) -> Vec<String> {
    let mut names = Vec::new();
    for source in naming_sources(world, op) {
        if stock_at(world, &source).is_none() {
            names.push(source);
            continue;
        }
        match part_in(world, &source) {
            Part::One(name) => names.push(name),
            Part::Unknown(list) if list.is_empty() => {
                let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
                names.extend(parts.map(|(name, _)| name));
            }
            Part::Unknown(list) => names.extend(list),
        }
    }
    names
}

impl Lay {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let names = can_cut(world, op);
        let stocks: Vec<_> = sources(world, op).into_iter().filter_map(|n| { let (shape, at) = stock_at(world, &n)?; Some((n, shape, at)) }).collect();
        let held = names.iter().filter(|n| in_stocks(world, n, &stocks)).cloned().collect();
        Self { bodies: names.into_iter().map(|n| { let at = lies(world, &n); (n, at) }).collect(), stocks, held }
    }

    pub(super) fn moved(&self, world: &World) -> bool {
        self.bodies.iter().any(|(name, at)| lies(world, name) != *at)
    }

    /// Whether the operation can cut a different body where it goes, and no
    /// part says how its places get there: the part is known on one side only,
    /// or on none, or it is not in the stock that is there now.
    pub(super) fn differs(&self, world: &World, op: &Operation, copied: &Part, now: &Part) -> bool {
        let there = Self::of(world, op);
        // An equal block at the same place is the same one, also in another
        // setup. With no body in the old one, nothing says what the new one is.
        let same = there.stocks.iter().map(|s| (&s.1, &s.2)).eq(self.stocks.iter().map(|s| (&s.1, &s.2)));
        let left = !same && !there.stocks.is_empty() && (self.held.is_empty() || self.held.iter().any(|b| !in_stocks(world, b, &there.stocks)));
        match (copied, now) {
            // The places went from the one part to the other.
            (Part::One(a), Part::One(b)) if a != b => false,
            (Part::One(_), Part::One(_)) => left,
            (Part::One(_), Part::Unknown(_)) => true,
            (Part::Unknown(_), _) => left || !self.bodies.iter().all(|(name, _)| there.bodies.iter().any(|(other, _)| name == other)),
        }
    }
}

fn in_stocks(world: &World, body: &str, stocks: &[StockNow]) -> bool {
    stocks.iter().any(|(name, ..)| in_stock(world, body, name))
}

/// Whether the stock is made from the body, or the body lies in it.
fn in_stock(world: &World, body: &str, name: &str) -> bool {
    let (Some(e), Some(stock)) = (model::find_by_name(world, body), model::find_by_name(world, name)) else { return false };
    match model::stock_def_of(world, &stock) {
        Some(StockShape::FromModel { source }) => source == body,
        _ => lies_in(world, &e, name, &stock),
    }
}

fn lies(world: &World, name: &str) -> Option<Location> {
    model::find_by_name(world, name).map(|e| model::transform_of(world, &e).unwrap_or_default())
}

/// The [`sources`]. Of two stocks under one operation, the one that names a part
/// says it.
fn naming_sources(world: &World, op: &Operation) -> Vec<String> {
    let mut from = sources(world, op);
    if op.src == SrcRef::Stock && !from.iter().all(|s| names_none(world, s)) {
        from.retain(|s| !names_none(world, s));
    }
    from
}

/// Each entity that the operation cuts by its source. A DXF profile lies on
/// the stock of the setup, so its stock is one too.
fn sources(world: &World, op: &Operation) -> Vec<String> {
    let mut names = match &op.src {
        SrcRef::Stock => {
            let (named, second) = standing_stocks(world, op.setup.as_deref());
            std::iter::once(named).chain(second).collect()
        }
        SrcRef::Entity(n) => vec![n.clone()],
        SrcRef::Selection(items) => items.iter().map(|i| i.entity.clone()).collect(),
    };
    if !source_profiles(world, &op.src).is_empty() {
        names.push(crate::setup::stock_entity_name(world, op.setup.as_deref()));
    }
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether the operation cuts the fixture `body`, or one of the stocks that it
/// can be the part of. Its move asks for a check of each such operation, with a
/// stored place or not: the stock, a typed height and the work offset stay.
pub(super) fn cuts(world: &World, op: &Operation, body: &str, stocks: &[String]) -> bool {
    sources(world, op).iter().any(|n| n == body || stocks.contains(n))
}

/// Whether the operation cuts one of `stocks` ([`unnamed_stocks`]), and no other
/// stock under it names its part.
pub(super) fn cuts_unnamed(world: &World, op: &Operation, stocks: &[String]) -> bool {
    naming_sources(world, op).iter().any(|n| stocks.contains(n))
}

/// The stocks that the fixture `body` can be the part of. A vise or a clamp is
/// the part of none while a part without a tag lies in the stock.
pub(super) fn stocks_of(world: &World, body: &str) -> Vec<String> {
    let can_be = |name: &str| matches!(part_in(world, name), Part::Unknown(list) if list.iter().any(|n| n == body));
    let stocks = model::named_entities(world).into_iter().filter(|(_, e)| model::stock_def_of(world, e).is_some());
    stocks.map(|(name, _)| name).filter(|name| can_be(name)).collect()
}

/// The stocks that name no part, and that `body`, which has no tag, can be the
/// part of (#8906): a block with several bodies. `MoveModel` does not move such
/// a block, so the places on it stay behind. A body away from the block is not
/// its part while a different one is there.
pub(super) fn unnamed_stocks(world: &World, body: &str) -> Vec<String> {
    let parts: Vec<_> = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e)).collect();
    let can_be = |name: &str, stock: &Entity| match part_in(world, name) {
        Part::One(_) => false,
        Part::Unknown(list) if !list.is_empty() => list.iter().any(|n| n == body),
        Part::Unknown(_) => {
            let there: Vec<_> = parts.iter().filter(|(_, e)| is_at(world, e, name, stock, meets)).map(|(n, _)| n).collect();
            there.is_empty() || there.into_iter().any(|n| n == body)
        }
    };
    let stocks = model::named_entities(world).into_iter().filter(|(_, e)| model::stock_def_of(world, e).is_some());
    stocks.filter(|(name, e)| can_be(name, e)).map(|(name, _)| name).collect()
}

fn tagged_now(world: &World, body: &str) -> bool {
    model::find_by_name(world, body).is_some_and(|e| model::is_fixture(world, &e))
}

/// Whether the operation is on a stock and its part is a fixture now: a move of
/// it since the copy carries no place.
pub(super) fn on_stock_of_fixture(world: &World, op: &Operation, part: &Part) -> bool {
    matches!(part, Part::One(name) if tagged_now(world, name)) && stock_of(world, op, op.setup.as_deref()).is_some()
}

/// Whether the body lies in the block, as it stands or as a turned setup turns
/// it.
fn lies_in(world: &World, body: &Entity, name: &str, stock: &Entity) -> bool {
    is_at(world, body, name, stock, within)
}

fn is_at(world: &World, body: &Entity, name: &str, stock: &Entity, test: fn(&[Triangle], &[Triangle]) -> bool) -> bool {
    let (Some(raw), Some(block)) = (model::facets_of(world, body), model::world_facets(world, stock)) else { return false };
    let at = model::transform_of(world, body).unwrap_or_default();
    let poses = [Some(at), aligned_owner(world, name).map(|a| compose(a, at))];
    poses.into_iter().flatten().any(|pose| test(&raw.iter().map(|t| place(*t, pose)).collect::<Vec<_>>(), &block))
}

/// The range of the facets along each axis.
fn spans(tris: &[Triangle]) -> [(f64, f64); 3] {
    let axes: [fn(&crate::geometry::Point3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    axes.map(|axis| {
        tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| axis(&p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    })
}

/// Whether the box of `inner` lies in the box of `outer`: a part as large as
/// its stock touches it on each side and sinks nowhere.
fn within(inner: &[Triangle], outer: &[Triangle]) -> bool {
    !inner.is_empty() && spans(inner).into_iter().zip(spans(outer)).all(|(a, b)| a.0 >= b.0 - PENETRATION_MM && a.1 <= b.1 + PENETRATION_MM)
}

/// Whether the body has a share of the block: it lies in it, or it stands out of
/// it. A body that only touches the block has none.
fn meets(body: &[Triangle], block: &[Triangle]) -> bool {
    within(body, block) || spans(body).into_iter().zip(spans(block)).all(|(a, b)| a.0 < b.1 - PENETRATION_MM && a.1 > b.0 + PENETRATION_MM)
}
