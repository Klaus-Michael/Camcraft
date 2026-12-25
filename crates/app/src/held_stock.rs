//! The stock that a workholding fit closes on in a later setup (#8305): the
//! body that the setup before it leaves, read where steel meets it. A face
//! that is cut off does not carry the part and a side that is cut off does
//! not touch a jaw, so the raw block's box is the wrong thing to stand a
//! vise under once the setup takes over the machined stock.
//!
//! Provenance: our own reading of this repo's program simulation
//! (`stock_sim::carry`); seating a part on its lowest face and closing the
//! jaws on the width between them is plain vise practice (machine-tool
//! handbooks).
//!
//! ## The laws here
//!
//! - **The incoming body, or a refusal by name.** A setup that takes over
//!   the stock never falls back to the raw block ([`held`]).
//! - **Only the program ahead counts.** An operation of this setup or a
//!   later one that is out of date does not make the stock unknown, and a
//!   suppressed one cut nothing.
//! - **The piece with the part is held.** A frame that is cut free is not
//!   between the jaws of the next setup (`piece`).
//! - **An uncut stock is what it is.** A bar is round and a model stock has its
//!   own shape: the box round it touches where the stock does not.
//! - **Exact faces only.** A body that knows its sides to a grid cell is
//!   refused: a jaw is judged to [`TOL`].
//! - **A film is no material.** A cut that ends exactly on the far face
//!   leaves columns of no height; nothing is held by them ([`TOL`]).
//! - **The jaws close on what stands between them**, not on a wider
//!   section above them ([`Held::faces`]).

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3, Triangle};
use crate::operation::{self, OpStatus};
use crate::setup;
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::{self, Body};
use crate::vise_fit::FitRefusal;

#[path = "held_stock_bar.rs"]
mod bar;
#[path = "held_stock_bodies.rs"]
mod bodies;
#[path = "held_stock_faces.rs"]
mod faces;
#[path = "held_stock_memo.rs"]
mod memo;
#[path = "held_stock_piece.rs"]
mod piece;
#[path = "held_stock_uncut.rs"]
mod uncut_faces;
pub use faces::{ALL, Foot, Plan, Range, overlap};
pub use memo::clear;
pub(crate) use memo::Meshes;

/// Less than this is contact, mm: over the chord error of a contoured wall.
/// The same number says what is a film, so the box here is the one that the pages
/// and the setup sheet show.
pub const TOL: f64 = Body::FILM;

/// The surface of an uncut stock: no column is read for its faces and heights.
pub(crate) enum Uncut {
    Box(Aabb),
    /// A model, or a bar.
    Mesh(Vec<Triangle>),
}

/// The piece that is held, as it was read once ([`memo`]).
pub(crate) struct Kept {
    body: Body,
    /// The material of each column of the held piece.
    columns: Vec<Vec<(f64, f64)>>,
    pieces: usize,
    /// Did an operation cut it?
    cut: bool,
    /// An uncut stock in one piece: its own surface.
    whole: Option<Uncut>,
}

/// The stock that a setup takes over from the setups before it.
pub struct Held {
    kept: Arc<Kept>,
    /// The setup before it.
    pub from: String,
    /// The lowest Z of the box round the stock that no operation cut yet.
    pub raw_low: f64,
    /// In how many pieces it is; the one with the part is held.
    pub pieces: usize,
    /// Less than this is contact, mm: [`TOL`], and one grid cell more for a
    /// stock whose side faces are not exact ([`rough`]).
    pub tol: f64,
}

/// The stock that `declared` takes over; `None` when it starts from a stock
/// of its own (the first setup always does).
///
/// # Errors
/// The stock cannot be carried into the setup, an operation ahead has no
/// current toolpath, or it is in pieces and the one with the part cannot be
/// told: by name, with what to do.
pub fn held(world: &World, declared: Option<&str>) -> Result<Option<Held>, String> {
    // A body with no exact history (the field engine, an open stock mesh)
    // knows its side faces to a grid cell: too coarse to seat steel on.
    rough(world, declared)?.map_or(Ok(None), |h| {
        if h.exact() {
            return Ok(Some(h));
        }
        let name = setup::effective(world, declared).unwrap_or_default();
        Err(format!(
            "'{name}' takes over the stock that '{}' leaves, and that stock is not known: its side faces are read to {:.3} mm only - give '{name}' its own stock",
            h.from, h.cell()
        ))
    })
}

/// [`held`], and also a stock whose side faces are known to one grid cell only:
/// good enough to find steel that is further off than that.
///
/// # Errors
/// As [`held`], but for the side faces.
pub fn rough(world: &World, declared: Option<&str>) -> Result<Option<Held>, String> {
    let Some((name, from)) = taken(world, declared) else { return Ok(None) };
    let unknown = |why: String| {
        format!("'{name}' takes over the stock that '{from}' leaves, and that stock is not known: {why}")
    };
    let Some((origin, raw, turn)) = setup_stock::carried_origin_stock(world, Some(&name)) else {
        let why = setup_stock::carry_refusal(world, &name)
            .unwrap_or_else(|| "no setup before it has a stock - set the stock first (Stock page)".into());
        return Err(unknown(why));
    };
    let ops = ahead(world, Some(&origin), &name);
    if let Some(op) = first_open(world, &ops) {
        return Err(unknown(format!("{op} has no current toolpath - generate it first")));
    }
    let read = || {
        let planned = stock_sim::plan_ops(world, &ops)?;
        if planned.is_empty() {
            let (body, whole) = uncut(world, &origin, &turn)?;
            return piece::keep(world, &name, &from, body, Some(whole));
        }
        stock_sim::refuse_unjudged(&planned)?;
        let w = stock_sim::carry::walk(world, &planned, Vec::new(), Some(&name), false)?;
        piece::keep(world, &name, &from, w.held.into_carried(world, w.origin.as_deref())?.into_body()?, None)
    };
    let kept = memo::or_read(memo::Key::of(world, &origin, &name, &ops), read).map_err(unknown)??;
    Ok(Some(Held { tol: tol_of(&kept.body), pieces: kept.pieces, kept, from, raw_low: raw.min.z }))
}

impl Held {
    /// Are its side faces exact?
    #[must_use]
    pub fn exact(&self) -> bool {
        self.kept.body.has_continuous_history()
    }

    /// Did an operation cut it?
    pub(crate) fn cut(&self) -> bool {
        self.kept.cut
    }

    pub(crate) fn body(&self) -> &Body {
        &self.kept.body
    }

    /// How far its side faces are known, mm.
    #[must_use]
    pub fn cell(&self) -> f64 {
        self.kept.body.dex.cell
    }

    pub(crate) fn columns(&self) -> &[Vec<(f64, f64)>] {
        &self.kept.columns
    }
}

fn tol_of(body: &Body) -> f64 {
    if body.has_continuous_history() { TOL } else { TOL + body.dex.cell }
}

/// Does setup `name` start from a stock that no operation of the program cut?
#[must_use]
pub fn untouched(world: &World, name: &str) -> bool {
    let declared = (!name.is_empty()).then_some(name);
    let Some((name, _)) = taken(world, declared) else { return true };
    let origin = setup_stock::carried_origin_stock(world, Some(&name)).map(|(o, _, _)| o);
    ahead(world, origin.as_deref(), &name).is_empty()
}

/// Two numbers that change with the stock of setup `name` and with all that
/// cuts it before; `None` when that cannot be told.
#[must_use]
pub fn signature(world: &World, name: &str) -> Option<[f64; 2]> {
    let key = if taken(world, Some(name)).is_some() {
        let (origin, _, _) = setup_stock::carried_origin_stock(world, Some(name))?;
        memo::sum(world, &origin, name, &ahead(world, Some(&origin), name))?
    } else {
        memo::sum(world, name, name, &crate::active_program::OpList::default())?
    };
    Some([f64::from((key >> 32) as u32), f64::from(key as u32)])
}

/// The columns along the longer side of an uncut stock, and of one from a model:
/// there each of them is a search in the mesh.
const COLUMNS: f64 = 240.0;
const COLUMNS_OF_A_MODEL: f64 = 120.0;
/// The simulation takes a cell of an eighth of the smallest tool radius.
const CELLS_OF_A_TOOL: f64 = 8.0;

/// The stock of setup `origin` that no operation cut yet, in the frame that
/// `turn` leads to: a box, a bar or a model as it is, never the box round it.
/// With the faces of a box.
fn uncut(world: &World, origin: &str, turn: &crate::schema::Location) -> Result<(Body, Option<Uncut>), String> {
    let turn = stock_sim::CarryTurn::from_matrix(stock_sim::carry::matrix_of(turn.rot), [turn.pos.x, turn.pos.y, turn.pos.z])?;
    let mut facets: Option<Vec<Triangle>> = None;
    let mut build = |tool_r: f64| {
        let first = match bar::lying(world, origin, tool_r)?.filter(|_| stock_sim::carry_engine() == stock_sim::Backend::Column) {
            Some((body, prism)) => {
                facets = Some(prism);
                stock_sim::CarriedStock::Column(body)
            }
            None => stock_sim::held::first_carried(world, Some(origin), tool_r)?,
        };
        first.carry_through(&turn)?.into_body()
    };
    // No tool cut, so none sizes the grid. Its faces are exact between the
    // columns too, and [`COLUMNS`] of them a side find each piece of steel.
    let raw = crate::model::stock_world_aabb_for(world, Some(origin)).ok_or("it has no size")?;
    let e = setup::stock_entity(world, Some(origin)).ok_or("it is not there")?;
    let shape = crate::model::stock_def_of(world, &e);
    let columns = if matches!(shape, Some(crate::stock::StockShape::FromModel { .. })) { COLUMNS_OF_A_MODEL } else { COLUMNS };
    let body = build(CELLS_OF_A_TOOL * (raw.max.x - raw.min.x).max(raw.max.y - raw.min.y) / columns)?;
    if !body.has_continuous_history() {
        // Here the cell is what is known of a face: the finest grid.
        return Ok((build(f64::INFINITY)?, None));
    }
    let whole = match shape {
        Some(crate::stock::StockShape::Box { .. }) => body
            .continuous_bounds()
            .filter(|(lo, hi)| lo.is_finite() && hi.is_finite())
            .map(|(min, max)| Uncut::Box(Aabb { min, max })),
        Some(crate::stock::StockShape::FromModel { .. }) => crate::model::world_facets(world, &e).map(|f| Uncut::Mesh(turned(&f, &turn))),
        _ => facets.or_else(|| bar::prism_of(world, origin).ok().flatten()).map(|f| Uncut::Mesh(turned(&f, &turn))),
    };
    Ok((body, whole))
}

fn turned(facets: &[Triangle], turn: &stock_sim::CarryTurn) -> Vec<Triangle> {
    facets.iter().map(|t| Triangle::new(turn.apply(t.a), turn.apply(t.b), turn.apply(t.c))).collect()
}

/// The box that a fit of `what` ("the vise to", "the shank holder under")
/// stands on in `declared`: the machined stock when the setup takes that
/// over, else the setup's own block. It runs the program simulation for a
/// machined stock, so a page asks it on an edit, never on a frame.
///
/// # Errors
/// There is no stock, or the machined one is not known: never the raw block
/// in its place.
pub fn box_to_hold(world: &World, declared: Option<&str>, what: &str) -> Result<Aabb, FitRefusal> {
    match held(world, declared).map_err(FitRefusal::Refused)? {
        Some(h) => h.whole().map_err(FitRefusal::Refused),
        None => crate::model::stock_world_aabb_for(world, declared)
            .ok_or_else(|| FitRefusal::NoStock(crate::vise_fit::no_stock_message(declared, what))),
    }
}

/// The box that a mod vise pair `tall` mm high closes on, on a plate whose
/// top stands at `top`.
///
/// # Errors
/// There is no stock, the machined one is not known, or the plate does not
/// stand under it.
pub fn box_on_plate(world: &World, declared: Option<&str>, top: f64, tall: f64) -> Result<Aabb, FitRefusal> {
    let Some(h) = held(world, declared).map_err(FitRefusal::Refused)? else {
        return box_to_hold(world, declared, "the mod vise to");
    };
    let all = h.whole().map_err(FitRefusal::Refused)?;
    let gap = all.min.z - top;
    if gap > TOL {
        return Err(FitRefusal::Refused(format!(
            "what '{}' leaves starts {gap:.3} mm higher than the top of the plate: seat the plate on the stock first",
            h.from
        )));
    }
    let nothing = || FitRefusal::Refused(format!("nothing of what '{}' leaves stands between the jaws", h.from));
    let (x, y) = h.section((top, top + tall)).map_err(FitRefusal::Refused)?.ok_or_else(nothing)?;
    Ok(boxed(x, y, (all.min.z, all.max.z)))
}

/// The stock that an edit of placed steel is judged against: the machined
/// one where it is known, else the setup's own block (more material).
#[must_use]
pub fn box_or_block(world: &World, declared: Option<&str>) -> Option<Aabb> {
    let machined = held(world, declared).ok().flatten().and_then(|h| h.whole().ok());
    machined.or_else(|| crate::model::stock_world_aabb_for(world, declared))
}

/// `x`, `y` and `z` as a box.
#[must_use]
pub fn boxed(x: Range, y: Range, z: Range) -> Aabb {
    Aabb { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
}

/// The setup and the one before it, when it takes over that one's stock.
#[must_use]
pub fn taken(world: &World, declared: Option<&str>) -> Option<(String, String)> {
    let name = setup::effective(world, declared)?;
    (setup_stock::effective(world, &name) == Some(StockSource::FromPrevious)).then_some(())?;
    let from = setup_stock::previous(world, &name)?;
    Some((name, from))
}

/// The operations of the program from setup `origin` (the first one when it
/// is not known) up to setup `name`.
fn ahead(world: &World, origin: Option<&str>, name: &str) -> crate::active_program::OpList {
    let order = setup::names(world);
    let (first, end) = (setup::rank(&order, origin), setup::rank(&order, Some(name)));
    let mut ops = crate::active_program::active(world);
    ops.retain(|(_, e)| {
        let at = setup::rank(&order, crate::program_entry::effective_setup(world, e).as_deref());
        (first..end).contains(&at)
    });
    ops
}

fn first_open(world: &World, ops: &crate::active_program::OpList) -> Option<String> {
    ops.iter().find(|(_, e)| operation::status_of(world, e) != OpStatus::Ok).map(|(n, _)| n.clone())
}

/// The operation ahead with no current toolpath that the stock of `name`
/// waits for. The post holds that operation itself, and names it.
#[must_use]
pub fn waits(world: &World, name: &str) -> Option<String> {
    let origin = setup_stock::carried_origin_stock(world, Some(name)).map(|(o, _, _)| o);
    first_open(world, &ahead(world, origin.as_deref(), name))
}
