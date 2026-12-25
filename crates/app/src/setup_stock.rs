//! Where a setup's stock comes from (#320): its own stock, or what the
//! setup before it leaves behind (the machined body #317 carries).
//!
//! Provenance: our own design; "stock from the preceding setup" is a
//! plain CAM workflow described in public CAM documentation (behaviour
//! only). No vendor implementation inspected.
//!
//! ## The laws here
//!
//! - **A user parameter with a default.** `SetupDef::stock_source` is
//!   `None` until the user picks (every file before v57). `None` reads
//!   as #317's implicit rule ([`implicit`]): a setup that holds the part
//!   differently from the one before it, or is placed relative to it,
//!   takes what that setup leaves; otherwise its own stock. So an
//!   untouched document simulates exactly as it did.
//! - **Own in the same hold is the clip.** "Its own stock" in a setup
//!   holding the part the same way as the one before keeps the M3.2 A
//!   clip (the block bounds what stands; earlier cuts inside it stay
//!   cut). In a different hold it is a new block: the machine holds the
//!   setup's own stock, not the earlier body.
//! - **The first setup has nothing before it.** It always uses its own
//!   stock; no choice is stored or offered.
//! - **A carry that cannot be verified is refused by name** before it can
//!   be chosen ([`carry_refusal`]).

use flecs_ecs::core::EntityViewGet; // not in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::model;
use crate::schema::{Location, SetupDef};
use crate::setup;
use crate::setup_align;
use crate::setup_relative;

/// The stock a setup starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockSource {
    /// The setup's own stock (its Stock node).
    Own,
    /// The machined stock the previous setup leaves behind.
    FromPrevious,
}

impl StockSource {
    /// The file word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            StockSource::Own => "own",
            StockSource::FromPrevious => "from_previous",
        }
    }

    /// The file word read back; `None` for a word this build does not know.
    #[must_use]
    pub fn from_word(w: &str) -> Option<Self> {
        match w {
            "own" => Some(StockSource::Own),
            "from_previous" => Some(StockSource::FromPrevious),
            _ => None,
        }
    }
}

/// The setup before `name` in setup order (`None`: the first setup, or
/// no such setup).
#[must_use]
pub fn previous(world: &World, name: &str) -> Option<String> {
    let names = setup::names(world);
    let i = names.iter().position(|n| n == name)?;
    names.get(i.checked_sub(1)?).cloned()
}

/// The source the user picked for `name` (`None`: never picked).
#[must_use]
pub fn stored(world: &World, name: &str) -> Option<StockSource> {
    setup::def_of(world, name).and_then(|d| d.stock_source)
}

/// #317's implicit rule for entering `to` from `from`: linked to it, or
/// holding the part differently, takes what `from` leaves; else own.
#[must_use]
pub fn implicit(world: &World, from: &str, to: &str) -> StockSource {
    let linked = setup_relative::relative_to(world, to).as_deref() == Some(from);
    if linked || !same_hold(world, from, to) {
        StockSource::FromPrevious
    } else {
        StockSource::Own
    }
}

/// Do two setups hold the part the same way?
#[must_use]
pub fn same_hold(world: &World, from: &str, to: &str) -> bool {
    setup_relative::same(setup_align::stored(world, from), setup_align::stored(world, to))
}

/// The source the program uses entering `to` from `from`: the stored
/// pick, else the implicit rule.
#[must_use]
pub fn between(world: &World, from: &str, to: &str) -> StockSource {
    stored(world, to).unwrap_or_else(|| implicit(world, from, to))
}

/// #6300: what a setup's stock carry reads of its own record - its stock
/// pick, its alignment and the setup it is placed relative to - without
/// cloning its machine. The Issues card keys a cache by it each frame.
#[must_use]
pub fn carry_inputs(world: &World, name: &str) -> Option<(Option<StockSource>, Option<Location>, Option<String>)> {
    model::find_by_name(world, name)
        .and_then(|e| e.entity_view(world).try_get::<&SetupDef>(|d| (d.stock_source, d.part_alignment, d.relative_to.clone())))
}

/// The source `name` uses against the setup before it; `None` for the
/// first setup (always its own stock) or a name that is no setup.
#[must_use]
pub fn effective(world: &World, name: &str) -> Option<StockSource> {
    let prev = previous(world, name)?;
    Some(between(world, &prev, name))
}

/// Why `name` cannot take the stock the setup before it leaves, if it
/// cannot: the first setup, or a carry the sim refuses (a turn the
/// lattice cannot carry exactly, or a machine that is not a mill, named by
/// its kind) - named with both setups.
#[must_use]
pub fn carry_refusal(world: &World, name: &str) -> Option<String> {
    let limit = setup::names(world).len().max(1);
    let mut cur = name.to_string();
    for _ in 0..limit {
        let Some(prev) = previous(world, &cur) else {
            return Some(format!(
                "'{cur}' is the first setup - there is no setup before it to take stock from"
            ));
        };
        if let Err(err) = crate::stock_sim::carry::carry_turn(world, &prev, &cur) {
            return Some(err);
        }
        cur = prev;
        if effective(world, &cur) != Some(StockSource::FromPrevious) {
            return None;
        }
    }
    None
}

/// The plain words for a setup's stock source: "Its own stock" or
/// "What Setup1 leaves behind". `None` for the first setup.
#[must_use]
pub fn describe(world: &World, name: &str) -> Option<String> {
    let prev = previous(world, name)?;
    Some(match between(world, &prev, name) {
        StockSource::Own => "Its own stock".to_owned(),
        StockSource::FromPrevious => format!("What {prev} leaves behind"),
    })
}

pub(crate) fn walk_carried_origin(
    world: &World,
    setup: Option<&str>,
    require_valid_carry: bool,
) -> Option<(String, String)> {
    let target = setup::effective(world, setup)?;
    if effective(world, &target) != Some(StockSource::FromPrevious) {
        return None;
    }
    let limit = setup::names(world).len();
    let mut cur = target.clone();
    for _ in 0..limit {
        let prev = previous(world, &cur)?;
        if require_valid_carry {
            match crate::stock_sim::carry::entry(world, Some(&prev), Some(&cur)) {
                Ok(crate::stock_sim::carry::Entry::Carry(_)) => {}
                _ => return None,
            }
        }
        cur = prev;
        if effective(world, &cur) != Some(StockSource::FromPrevious) {
            break;
        }
    }
    if cur == target || effective(world, &cur) == Some(StockSource::FromPrevious) {
        return None;
    }
    Some((cur, target))
}

/// Whether the carried origin setup for a `StockSource::FromPrevious` setup
/// holds a stock entity, even when `carry::entry` refuses the carry itself
/// (so operation creation still succeeds and generation surfaces the carry refusal).
#[must_use]
pub fn carried_origin_has_stock(world: &World, setup: Option<&str>) -> bool {
    walk_carried_origin(world, setup, false)
        .is_some_and(|(origin, _)| setup::stock_entity(world, Some(&origin)).is_some())
}

/// The origin setup's stock box carried into `setup` when `setup` takes what
/// the preceding setup leaves behind (`StockSource::FromPrevious`), transformed
/// into `setup`'s frame via `setup_relative::transform_between`. Returns the
/// origin setup name, the transformed uncut AABB, and the transform between
/// them. `None` when `setup` uses its own stock or no origin stock exists.
#[must_use]
pub fn carried_origin_stock(
    world: &World,
    setup: Option<&str>,
) -> Option<(String, crate::geometry::Aabb, crate::schema::Location)> {
    let (cur, target) = walk_carried_origin(world, setup, true)?;
    let b = crate::model::stock_world_aabb_for(world, Some(&cur))?;
    let t = setup_relative::transform_between(world, &cur, &target).ok()?;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for i in 0..8usize {
        let c = crate::geometry::Point3::new(
            [b.min.x, b.max.x][(i >> 2) & 1],
            [b.min.y, b.max.y][(i >> 1) & 1],
            [b.min.z, b.max.z][i & 1],
        );
        let p = crate::geometry::transform_point(c, t.pos, t.rot);
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return None;
        }
        min[0] = min[0].min(p.x);
        min[1] = min[1].min(p.y);
        min[2] = min[2].min(p.z);
        max[0] = max[0].max(p.x);
        max[1] = max[1].max(p.y);
        max[2] = max[2].max(p.z);
    }
    let aabb = crate::geometry::Aabb {
        min: crate::geometry::Point3::new(min[0], min[1], min[2]),
        max: crate::geometry::Point3::new(max[0], max[1], max[2]),
    };
    Some((cur, aabb, t))
}

/// True when `setup` (or the active setup) reads its stock from the setup
/// before it (`StockSource::FromPrevious`) rather than its own stock block.
#[must_use]
pub fn uses_carried_stock(world: &World, setup: Option<&str>) -> bool {
    setup::effective(world, setup)
        .and_then(|target| effective(world, &target))
        == Some(StockSource::FromPrevious)
}

/// The carry refusal reason for `setup` (or the active setup), if any.
#[must_use]
pub fn carry_refusal_for(world: &World, setup: Option<&str>) -> Option<String> {
    setup::effective(world, setup).and_then(|s| carry_refusal(world, &s))
}

/// The stock box a setup's height references, stock-sourced ops, and reports
/// stand on: the carried origin stock box when the setup uses
/// `StockSource::FromPrevious`, or the setup's own stock when it uses its own.
#[must_use]
pub fn effective_stock_aabb(world: &World, setup: Option<&str>) -> Option<crate::geometry::Aabb> {
    // #7859/#7741: the origin box, never the own block; a refused carry gives none.
    if uses_carried_stock(world, setup) {
        carried_origin_stock(world, setup).map(|(_, b, _)| b)
    } else {
        crate::model::stock_world_aabb_for(world, setup)
    }
}

/// Whether `setup` holds an explicitly declared stock (not an un-edited
/// datum clone created by `CreateSetup`).
#[must_use]
pub fn has_declared_stock(world: &World, setup: Option<&str>) -> bool {
    setup::stock_entity(world, setup)
        .is_some_and(|e| !e.entity_view(world).has(crate::schema::CopiedStock))
}

/// The setup whose stock definition `setup` stands on: the carried origin
/// setup when `setup` uses `StockSource::FromPrevious` (failing closed on a
/// refused carry), or `setup` itself when it uses its own stock.
#[must_use]
pub fn effective_stock_setup(world: &World, setup: Option<&str>) -> Option<String> {
    if uses_carried_stock(world, setup) {
        carried_origin_stock(world, setup).map(|(origin, _, _)| origin)
    } else {
        setup::effective(world, setup)
    }
}

/// The stock entity `setup` stands on: the carried origin setup's stock when
/// `setup` uses `StockSource::FromPrevious` (failing closed on a refused carry),
/// or `setup`'s own stock when it uses its own.
#[must_use]
pub fn effective_stock_entity(world: &World, setup: Option<&str>) -> Option<flecs_ecs::prelude::Entity> {
    if uses_carried_stock(world, setup) {
        let (origin, _, _) = carried_origin_stock(world, setup)?;
        return setup::stock_entity(world, Some(&origin));
    }
    setup::stock_entity(world, setup)
}

/// The name of the stock entity `setup` stands on (failing closed on a refused carry).
#[must_use]
pub fn effective_stock_entity_name(world: &World, setup: Option<&str>) -> Option<String> {
    if uses_carried_stock(world, setup) {
        let (origin, _, _) = carried_origin_stock(world, setup)?;
        return Some(setup::stock_entity_name(world, Some(&origin)));
    }
    Some(setup::stock_entity_name(world, setup))
}

/// World-space facets of the stock `setup` stands on: the carried origin
/// stock's facets transformed into `setup`'s coordinates when `setup` uses
/// `StockSource::FromPrevious` (failing closed on a refused carry), or
/// `setup`'s own stock facets when it uses its own.
#[must_use]
pub fn effective_stock_facets(world: &World, setup: Option<&str>) -> Option<Vec<crate::geometry::Triangle>> {
    if uses_carried_stock(world, setup) {
        let (origin, _, t) = carried_origin_stock(world, setup)?;
        let e = setup::stock_entity(world, Some(&origin))?;
        let tris = crate::model::world_facets(world, &e)?;
        return Some(
            tris.into_iter()
                .map(|tri| {
                    crate::geometry::Triangle::new(
                        crate::geometry::transform_point(tri.a, t.pos, t.rot),
                        crate::geometry::transform_point(tri.b, t.pos, t.rot),
                        crate::geometry::transform_point(tri.c, t.pos, t.rot),
                    )
                })
                .collect(),
        );
    }
    let e = setup::stock_entity(world, setup)?;
    crate::model::world_facets(world, &e)
}

/// What a setup starts from, measured: the box that holds the incoming
/// body (`Body::holding_bounds`: never inside a face, #7396)
/// (min, max) and its volume (mm³).
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub volume: f64,
}

/// The incoming stock of `name` as the program sim reaches it
/// (`stock_sim::incoming_body`), measured.
///
/// # Errors
/// Every refusal of the program sim and a body with no material left. A
/// setup with no operation yet reads what the setups before it leave
/// ([`not_entered`]).
pub fn incoming(world: &World, name: &str) -> Result<Incoming, String> {
    let body = crate::stock_sim::incoming_body(world, name)?;
    let (lo, hi) = body.holding_bounds().ok_or_else(|| format!("no material reaches setup '{name}'"))?;
    Ok(Incoming { min: [lo.x, lo.y, lo.z], max: [hi.x, hi.y, hi.z], volume: body.volume() })
}

/// #7379: a setup the program does not enter yet (placed, no operation)
/// is entered after the program steps (`steps`, each step's setup in
/// program order) of the setups before it in setup order, so the program
/// sim reads what they leave, carried or clipped into it: the stock the
/// setup sheet prints once the setup has an operation. Before any such
/// step the walk starts on the first setup's stock. Returns how many of
/// the program's steps are kept.
pub(crate) fn not_entered(world: &World, steps: &mut Vec<Option<String>>, name: &str) -> usize {
    let order = crate::setup::names(world);
    let at = crate::setup::rank(&order, Some(name));
    let n = steps.iter().take_while(|s| crate::setup::rank(&order, s.as_deref()) < at).count();
    steps.truncate(n);
    if steps.is_empty() {
        steps.push(crate::setup::first(world));
    }
    steps.push(Some(name.to_string()));
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, CreateSetup, History, ImportModel, SetSetupMachine, SetSetupStockSource, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::stock::StockShape;
    use crate::world::new_world;

    #[test]
    fn carried_origin_has_stock_ignores_carry_refusal_but_requires_origin_stock() {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));
        assert!(!carried_origin_has_stock(&world, Some("Setup2")));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
        let stock = SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 }, Default::default()).expect("stock");
        h.execute(&world, stock);
        assert!(carried_origin_has_stock(&world, Some("Setup2")));
        h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("a machine change: refused (#404)"));
        assert!(carried_origin_stock(&world, Some("Setup2")).is_none());
        assert!(carried_origin_has_stock(&world, Some("Setup2")));
    }
}
