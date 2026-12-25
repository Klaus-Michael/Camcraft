//! The STOCK section of a setup that takes over the stock (#8682). Its own copy does
//! not follow the block that it was copied from, so the copy is never printed.
//!
//! - **One frame.** Each size and place is in the frame of the setup of the sheet:
//!   the operator clamps by it, and PART ALIGNMENT says so.
//! - **The real extent, or a word.** The box is that of the body itself, never the box
//!   round a turned box. Where what comes in is not known, or is known to a grid cell
//!   only, the section says so.
//! - **What comes in is the program simulation** (`stock_sim::incoming_body`). Which
//!   block that is, and what it is clipped to, is asked from its own way of the stock
//!   ([`Way`], #8770), and never worked out here a second time. A block that nothing
//!   cut is read by itself.
//!
//! Provenance: our own text over `setup_stock`; the extent of a turned box and of a
//! turned cylinder is plain vector geometry.

use flecs_ecs::prelude::World;

use super::mm;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::carry::{Entry, entry, one_machine};
use crate::stock_sim::route::route;
use crate::stock_sim::{self, Cut};
use crate::{active_program, model, program_entry, setup, setup_align, setup_relative, setup_stock, stock_follow};

/// The room that a body takes, and its volume.
struct Room {
    lo: [f64; 3],
    hi: [f64; 3],
    volume: f64,
    /// A model: its sides can end in a point.
    model: bool,
    /// How far it is known, mm, where that is no exact reading.
    cell: Option<f64>,
}

/// How the program simulation gets to a setup (`stock_sim::carry::walk`).
struct Way {
    /// The setup whose block it cuts.
    block: String,
    /// The setups with a different block that it clips to: only what stands higher than
    /// that block, over it, goes.
    clips: Vec<String>,
    /// How often it reads that block again along a new tool axis.
    read_again: usize,
    /// One of these is after a cut or a clip, on this block or on one before it.
    cut_read_again: bool,
}

/// The way into setup `here` over the operations in the setups `ranks`, in program order
/// (`setup_stock::not_entered` where none is in `here`).
fn way(world: &World, order: &[String], ranks: &[usize], here: usize) -> Result<Way, String> {
    let mut steps: Vec<usize> = ranks.iter().copied().take_while(|r| *r < here).collect();
    if steps.is_empty() && !ranks.is_empty() && !ranks.contains(&here) {
        steps.push(0);
    }
    steps.push(here);
    let start = route(world, None, Some(&order[steps[0]])).into_iter().next().flatten();
    let mut frame = start.ok_or("the program has no setup to start in")?;
    let mut way = Way { block: frame.clone(), clips: Vec::new(), read_again: 0, cut_read_again: false };
    let mut cut = false;
    for step in steps {
        let next = if frame == order[step] { Vec::new() } else { route(world, Some(&frame), Some(&order[step])) };
        for to in next.into_iter().flatten() {
            match entry(world, Some(&frame), Some(&to))? {
                Entry::Clip => {
                    // The simulation refuses a clip here too, and a new block not.
                    one_machine(world, &frame, &to)?;
                    way.clips.push(to.clone());
                    cut = true;
                }
                Entry::Carry(turn) if turn.re_read() => {
                    way.read_again += 1;
                    way.cut_read_again |= cut;
                }
                Entry::Carry(_) => {}
                Entry::NewBlock => {
                    way = Way { block: to.clone(), clips: Vec::new(), read_again: 0, cut_read_again: false };
                }
            }
            frame = to;
        }
        cut = true;
    }
    // A copy that is not old is the block that it was copied from.
    if let Some(origin) = setup_stock::effective_stock_setup(world, Some(&way.block)) {
        way.block = origin;
    }
    way.clips.retain(|c| !same_block(world, &way.block, c));
    Ok(way)
}

/// The lines for setup `name`; false when the carry is refused, and nothing is said.
pub(super) fn render(world: &World, name: &str, out: &mut String) -> bool {
    let Some((origin, _, _)) = setup_stock::carried_origin_stock(world, Some(name)) else { return false };
    let order = setup::names(world);
    let here = setup::rank(&order, Some(name));
    let ops: Vec<(String, usize, Cut)> = active_program::active(world)
        .into_iter()
        .filter_map(|(op_name, e)| {
            let rank = setup::rank(&order, program_entry::effective_setup(world, &e).as_deref());
            Some((op_name, rank, stock_sim::cut_of(world, &model::operation_of(world, &e)?)))
        })
        .collect();
    let ranks = |of: &[Cut]| -> Vec<usize> { ops.iter().filter(|(_, _, c)| of.contains(c)).map(|(_, r, _)| *r).collect() };
    let counted = ranks(&[Cut::Counted]);
    // A program that cuts nothing goes over each operation, as the simulation does.
    let walked = if counted.is_empty() { ranks(&[Cut::Nothing, Cut::NotCounted]) } else { counted.clone() };
    let from = |w: &Result<Way, String>| w.as_ref().map_or(0, |w| setup::rank(&order, Some(&w.block)));
    // The cuts that are left out are in the block too: this is the way with them.
    let whole = from(&way(world, &order, &ranks(&[Cut::Counted, Cut::NotCounted]), here));
    let left_out = ops.iter().find(|(_, r, c)| *c == Cut::NotCounted && (whole..here).contains(r));
    let way = way(world, &order, &walked, here);
    let start = from(&way);
    let cut = counted.iter().any(|r| (start..here).contains(r));
    let (base, clips) = way.as_ref().map_or((&origin, &[][..]), |w| (&w.block, &w.clips[..]));
    let turn = setup_relative::transform_between(world, base, name);
    let mut block = turn.as_ref().ok().and_then(|t| room(world, base, *t));
    let own = *base == origin || same_block(world, base, &origin);
    let comes_in = match &way {
        _ if left_out.is_some() => {
            left_out.map(|(op, ..)| Err(format!("'{op}' cuts the block, and the simulation does not count that cut")))
        }
        Err(why) => Some(Err(why.clone())),
        Ok(w) if !cut && own && w.clips.is_empty() => None,
        // The cuts in a mesh are not all read along a new tool axis.
        Ok(w) if w.cut_read_again && block.as_ref().is_none_or(|b| b.model) => {
            Some(Err("the block is from a model, and the simulation does not read its cuts exactly after this turn".into()))
        }
        Ok(w) => {
            let r = incoming(world, name, block.as_ref(), w.read_again, cut);
            // The heights of this setup stand on the block of `origin`.
            if cut || r.as_ref().is_ok_and(|r| is_whole(world, r, &origin, name)) {
                Some(r)
            } else {
                block = None;
                Some(r.and(Err(format!("nothing is cut yet, and the simulation starts on the block of '{base}', not on the one of '{origin}'"))))
            }
        }
    };
    match (&comes_in, &block) {
        (Some(Ok(r)), _) => {
            size(r, out);
            out.push_str(&format!("  incoming {}  volume {} mm3\n", ends(r), mm(r.volume)));
            if let Some(cell) = r.cell {
                out.push_str(&format!("  these numbers are known to {} mm only: the grid of the simulation\n", mm(cell)));
            }
        }
        (no, block) => {
            if let Some(Err(why)) = no {
                out.push_str(&format!("  incoming not known: {why}\n"));
            }
            let Some(r) = block else { return true };
            size(r, out);
            out.push_str(&format!("  uncut    {}\n", ends(r)));
        }
    }
    if let Ok(turn) = turn {
        words(world, base, turn, out);
    }
    for c in clips {
        out.push_str(&format!("  of the block of {c} only the top counts: what stands higher over it is taken off\n"));
    }
    if !own && !clips.contains(&origin) {
        out.push_str(&format!("  the block of {origin} is not counted: the simulation goes past it\n"));
    }
    true
}

/// Is `r` the whole block of `origin`, as it lies in setup `name`?
fn is_whole(world: &World, r: &Room, origin: &str, name: &str) -> bool {
    let turn = setup_relative::transform_between(world, origin, name).ok();
    let Some(b) = turn.and_then(|t| room(world, origin, t)) else { return false };
    let tol = 1e-3 + r.cell.unwrap_or(0.0);
    let near = |k: usize| (r.lo[k] - b.lo[k]).abs() <= tol && (r.hi[k] - b.hi[k]).abs() <= tol;
    (0..3).all(near) && (r.volume - b.volume).abs() <= 0.01 * b.volume.abs()
}

/// What the program simulation leaves for `name`: never past the `block` that it is
/// cut from, which it read again along a new axis `read_again` times.
fn incoming(world: &World, name: &str, block: Option<&Room>, read_again: usize, cut: bool) -> Result<Room, String> {
    let body = stock_sim::incoming_body(world, name)?;
    // A hull is too large, by up to the whole cut. With no cut the caller takes only a
    // body that is a whole block.
    if cut && body.is_hull() {
        return Err("after this turn, or with an open mesh, the simulation has only a hull of it".into());
    }
    let (lo, hi) = body.holding_bounds().ok_or_else(|| format!("no material reaches setup '{name}'"))?;
    let (mut lo, mut hi) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
    // The grid reads the sides on its lines: a point of a side between two of them is
    // not seen. A top is exact until the block is read again. A side that nothing cut
    // is the one of the block.
    let mut rough = block.is_none_or(|b| b.model);
    if let Some(b) = block {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].max(b.lo[k]), hi[k].min(b.hi[k]));
            rough |= (k < 2 || read_again > 0) && (lo[k] - b.lo[k] > 1e-6 || b.hi[k] - hi[k] > 1e-6);
        }
    }
    // The next line can be a cell off, and a turned face half a cell more
    // (`carry::side_on_note`).
    let cell = rough.then_some(1.5 * body.dex.cell * read_again.max(1) as f64);
    Ok(Room { lo, hi, volume: body.volume(), model: false, cell })
}

/// Is the own copy of `setup` still the block of `origin`: the same room and volume?
fn same_block(world: &World, origin: &str, setup: &str) -> bool {
    let Ok(turn) = setup_relative::transform_between(world, origin, setup) else { return false };
    let (Some(a), Some(b)) = (room(world, origin, turn), room(world, setup, Location::default())) else { return false };
    let near = |k: usize| (a.lo[k] - b.lo[k]).abs() < 1e-6 && (a.hi[k] - b.hi[k]).abs() < 1e-6;
    (0..3).all(near) && (a.volume - b.volume).abs() < 1e-3
}

/// The real extent of the uncut block of `setup`, seen through `turn`.
fn room(world: &World, setup: &str, turn: Location) -> Option<Room> {
    let e = setup::stock_entity(world, Some(setup))?;
    let to = setup_align::compose(turn, model::transform_of(world, &e).unwrap_or_default());
    let axis = |x: f64, y: f64, z: f64| {
        let v = quat_rotate_point(to.rot, Point3::new(x, y, z));
        [v.x, v.y, v.z]
    };
    let (x, y, z) = (axis(1.0, 0.0, 0.0), axis(0.0, 1.0, 0.0), axis(0.0, 0.0, 1.0));
    // Half the room on each axis, round the middle of the body.
    let round = |high: f64, half: [f64; 3], volume: f64| {
        let c = transform_point(Point3::new(0.0, 0.0, 0.5 * high), to.pos, to.rot);
        let c = [c.x, c.y, c.z];
        Room { lo: std::array::from_fn(|k| c[k] - half[k]), hi: std::array::from_fn(|k| c[k] + half[k]), volume, model: false, cell: None }
    };
    let room = match model::stock_def_of(world, &e)? {
        StockShape::Box { dx, dy, dz } => {
            let half = std::array::from_fn(|k| 0.5 * (x[k].abs() * dx + y[k].abs() * dy + z[k].abs() * dz));
            round(dz, half, dx * dy * dz)
        }
        StockShape::Cylinder { diameter, height } => {
            let half = std::array::from_fn(|k| 0.5 * (z[k].abs() * height + (1.0 - z[k] * z[k]).max(0.0).sqrt() * diameter));
            round(height, half, std::f64::consts::FRAC_PI_4 * diameter * diameter * height)
        }
        StockShape::FromModel { .. } => {
            let mut r = Room { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3], volume: 0.0, model: true, cell: None };
            for t in model::facets_of(world, &e)?.iter() {
                let [a, b, c] = [t.a, t.b, t.c].map(|p| {
                    let p = transform_point(p, to.pos, to.rot);
                    [p.x, p.y, p.z]
                });
                for (k, v) in [a, b, c].into_iter().flat_map(|p| p.into_iter().enumerate()) {
                    (r.lo[k], r.hi[k]) = (r.lo[k].min(v), r.hi[k].max(v));
                }
                let n = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
                r.volume += (a[0] * n[0] + a[1] * n[1] + a[2] * n[2]) / 6.0;
            }
            r
        }
    };
    (0..3).all(|k| room.lo[k].is_finite() && room.hi[k].is_finite()).then_some(room)
}

/// What the block was before any cut, and if its box is only the room that it takes.
fn words(world: &World, origin: &str, turn: Location, out: &mut String) {
    let Some(e) = setup::stock_entity(world, Some(origin)) else { return };
    let rot = setup_align::compose(turn, model::transform_of(world, &e).unwrap_or_default()).rot;
    let (what, square) = match model::stock_def_of(world, &e) {
        Some(StockShape::Cylinder { diameter, height }) => {
            let v = quat_rotate_point(rot, Point3::new(0.0, 0.0, 1.0));
            let along = [("X", v.x), ("Y", v.y), ("Z", v.z)].into_iter().find(|(_, c)| c.abs() > 1.0 - 1e-9);
            let lies = along.map_or_else(String::new, |(axis, _)| format!(" along {axis}"));
            (format!("a round bar, DIA {}  LENGTH {}{lies}", mm(diameter), mm(height)), along.is_some())
        }
        Some(StockShape::FromModel { source }) => (format!("from model '{source}'"), stock_follow::is_square(rot)),
        _ => ("a box".to_owned(), stock_follow::is_square(rot)),
    };
    out.push_str(&format!("  uncut it is the block of {origin}: {what}\n"));
    if !square {
        out.push_str("  the block leans in this setup: the box is the room that it takes, not its size\n");
    }
}

fn size(r: &Room, out: &mut String) {
    let d = |k: usize| tidy(r.hi[k] - r.lo[k]);
    out.push_str(&format!("  box      X {}  Y {}  Z {}\n", d(0), d(1), d(2)));
}

fn ends(r: &Room) -> String {
    let p = |v: [f64; 3]| v.map(tidy).join(", ");
    format!("min ({})  max ({})", p(r.lo), p(r.hi))
}

/// A turn leaves its last digits: no "-0.000" on the sheet.
fn tidy(v: f64) -> String {
    mm(if v.abs() < 5e-4 { 0.0 } else { v })
}
