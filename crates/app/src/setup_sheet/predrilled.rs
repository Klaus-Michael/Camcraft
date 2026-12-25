//! Setup-sheet lines for an operation with pre-drilled entry (#1449): the
//! operator is told to drill the entry holes before the operation runs,
//! with each position the current toolpath plunges down, the level it
//! reaches there, and the drilling operation (and its drill's diameter)
//! that made the hole.
//!
//! The sheet decides nothing about a hole. It reads two cached paths and
//! prints where they agree: an entry is a straight feed descent of this
//! operation at the XY of a straight feed descent of a Drill operation
//! ahead of it in the same setup. The proof that the hole is open stays
//! with the generator (`operation::predrilled_entry`); a toolpath that
//! is not current gives no position at all, said by name, never a guess.
//!
//! Provenance: the shop practice of drilling a start hole and plunging
//! the end mill down it (machine-tool handbooks: pocket milling entry
//! methods); the wording and layout are our own. No vendor material
//! consulted.

use flecs_ecs::prelude::{Entity, World};

use super::mm;
use crate::cl::{Move, MoveKind};
use crate::model;
use crate::operation::{self, OpParams, OpStatus, OpType};
use crate::setup;

/// Two XY positions closer than this (mm) are the same hole - the
/// distance the generator's own proof reads two descents as one hole by.
const SAME_HOLE: f64 = 1e-3;

/// One straight descent position: its XY and the lowest Z reached there.
struct Descent {
    x: f64,
    y: f64,
    z: f64,
}

/// A drilled hole ahead: where, how deep it is open at `diameter`, by
/// which operation, with which drill, and whether that drill is suppressed.
struct Drilled {
    x: f64,
    y: f64,
    bottom: f64,
    /// Cot of the drill's point half angle: below `bottom + r cot` the hole narrows (0: a square floor).
    cot: f64,
    diameter: f64,
    by: String,
    tool: String,
    suppressed: bool,
}

fn same(ax: f64, ay: f64, bx: f64, by: f64) -> bool {
    (ax - bx).hypot(ay - by) <= SAME_HOLE
}

/// The straight feed descents of a path, one per XY, the deepest Z kept.
/// A rapid is not counted: it cuts nothing and enters nothing.
fn descents(moves: &[Move]) -> Vec<Descent> {
    let mut out: Vec<Descent> = Vec::new();
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
        let finite = [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z].iter().all(|v| v.is_finite());
        let vertical = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
        if !(finite && vertical && m.to.z < m.from.z) {
            continue;
        }
        match out.iter_mut().find(|d| same(d.x, d.y, m.to.x, m.to.y)) {
            Some(d) => d.z = d.z.min(m.to.z),
            None => out.push(Descent { x: m.to.x, y: m.to.y, z: m.to.z }),
        }
    }
    out
}

/// Every hole the Drill operations ahead of `name` in the setup `target`
/// made, in program order, each as the column its tool surely removed
/// (`rest::credit`, #7441): a piloted counterbore is open to its face.
fn drilled_ahead(world: &World, name: &str, target: Option<&String>) -> Vec<Drilled> {
    let mut out: Vec<Drilled> = Vec::new();
    for (n, e) in setup::operation_order(world) {
        if n == name {
            break;
        }
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        if op.params.kind() != OpType::Drill || setup::effective(world, op.setup.as_deref()).as_ref() != target {
            continue;
        }
        let Some((diameter, lift, cot)) = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .and_then(|t| crate::rest::credit::of(&t, &op.params).map(|c| (t, c)))
            .map(|(t, c)| {
                let lift = c.lift + c.corner.filter(|&n| n > c.radius * crate::rest::pilots::STANDARD_POINT_COT).unwrap_or(0.0);
                // The generator's point (`rest::pilots::drills_ahead`): the tool's own, else the standard one;
                // a flat face or a nose floor has none here.
                let cot = if c.flat_bottom || c.corner.is_some() { 0.0 } else { crate::rest::credit::point_cot(&t).unwrap_or(crate::rest::pilots::STANDARD_POINT_COT) };
                (c.radius * 2.0, lift, cot)
            })
            .filter(|(d, _, _)| d.is_finite() && *d > 0.0)
        else {
            continue;
        };
        let Some(path) = model::toolpath_of(world, &e) else {
            continue;
        };
        let by = model::operation_label(world, &n, &e);
        for d in descents(&path.path.moves) {
            out.push(Drilled {
                x: d.x,
                y: d.y,
                bottom: d.z + lift,
                cot,
                diameter,
                by: by.clone(),
                tool: op.tool.clone(),
                suppressed: op.suppressed,
            });
        }
    }
    out
}

/// Whether the hole takes a tool of diameter `tool_d` down to the entry's depth: wide enough, and the
/// point cone cleared at the tool's radius - the generator's own limit (`operation::cone_floor`).
fn is_open(h: &Drilled, d: &Descent, tool_d: f64) -> bool {
    let need = tool_d * 0.5 + crate::operation::ENTRY_CLEARANCE;
    h.diameter >= tool_d && crate::operation::cone_floor(h.bottom, need, h.cot) <= d.z + 1e-6
}

/// The hole that the entry `d` of a tool of diameter `tool_d` goes down:
/// the widest active one there that takes the tool and is open to the
/// entry's depth, else a suppressed open one, else the widest active one
/// there, else the widest suppressed one (the first of equals).
fn hole_of<'a>(holes: &'a [Drilled], d: &Descent, tool_d: f64) -> Option<&'a Drilled> {
    let widest = |active_only: bool, open: bool| {
        holes
            .iter()
            .filter(|h| {
                same(h.x, h.y, d.x, d.y)
                    && (!active_only || !h.suppressed)
                    && (!open || is_open(h, d, tool_d))
            })
            .fold(None::<&Drilled>, |best, h| {
                if best.is_some_and(|b| b.diameter >= h.diameter) { best } else { Some(h) }
            })
    };
    widest(true, true)
        .or_else(|| widest(false, true))
        .or_else(|| widest(true, false))
        .or_else(|| widest(false, false))
}

/// The pre-drilled entry lines under one operation row. Silent unless the
/// operation asks for pre-drilled entry (`links.approach.predrilled`) -
/// the kinds that may ask are gated where the parameter is checked, not
/// here.
pub(super) fn render_predrilled(
    world: &World,
    name: &str,
    entity: &Entity,
    target: Option<&String>,
    params: &OpParams,
    out: &mut String,
) {
    if !params.links().is_some_and(|l| l.approach.predrilled) {
        return;
    }
    let current = (operation::status_of(world, entity) == OpStatus::Ok)
        .then(|| model::toolpath_of(world, entity))
        .flatten();
    let Some(path) = current else {
        out.push_str(
            "      PRE-DRILLED ENTRY: drill the entry holes before this operation runs\n      ! the entry positions are not known - the toolpath is not current; generate the operation\n",
        );
        return;
    };
    let holes = drilled_ahead(world, name, target);
    let tool_d = model::operation_of(world, entity)
        .and_then(|op| model::find_by_name(world, &op.tool))
        .and_then(|t| model::tool_of(world, &t))
        .map_or(0.0, |t| t.diameter);
    let entries: Vec<(Descent, &Drilled)> = descents(&path.path.moves)
        .into_iter()
        .filter_map(|d| hole_of(&holes, &d, tool_d).map(|h| (d, h)))
        .collect();
    if entries.is_empty() {
        out.push_str(
            "      PRE-DRILLED ENTRY: asked, but the toolpath goes down no drilled hole - the entry of the operation stands\n",
        );
        return;
    }
    out.push_str("      PRE-DRILLED ENTRY: drill these holes before this operation runs - the tool plunges down them\n");
    for (i, (d, h)) in entries.iter().enumerate() {
        let note = if h.suppressed {
            " - suppressed, not in the program"
        } else {
            ""
        };
        out.push_str(&format!(
            "      entry {:>2}  X {}  Y {}  to Z {}  hole D {} by {} ({}){note}\n",
            i + 1,
            mm(d.x),
            mm(d.y),
            mm(d.z),
            mm(h.diameter),
            h.by,
            h.tool,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::drilling::{CycleChoice, Hole};
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, SrcRef};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::{Tool, ToolKind, catalog};

    fn drill_op(radius: f64, floor_z: f64) -> OpParams {
        OpParams::Drill {
            break_through: None,
            break_through_from: Default::default(),
            clearance_z: Height::fixed(35.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: Some(Height::fixed(floor_z)),
            cycle: CycleChoice::Auto,
            peck: 0.0,
            dwell: 0.0,
            feed: 100.0,
            plunge_feed: 50.0,
            holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: 20.0, floor_z, through: false, stepped: false }],
            cross: vec![],
            picks: Default::default(), deep_peck: None,
        }
    }

    /// #8382: a pointed drill's hole is full width only above `tip + r cot` (the generator's limit); below
    /// that the sheet must pick the hole that is open (a flat-faced drill's), not the wider pointed one.
    #[test]
    fn a_pointed_drills_hole_is_not_open_at_full_width_down_to_its_tip() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("Part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 2.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
        let base = catalog().into_iter().find(|(n, _)| *n == "DR-0800").map(|(_, t)| t).expect("catalog drill");
        let pointed = Tool { diameter: 8.0, shank_d: 8.0, flute_len: 20.0, tip_angle: 118.0, ..base.clone() };
        let flat = Tool { diameter: 6.0, shank_d: 6.0, flute_len: 20.0, tip_angle: 180.0, ..base };
        for (op, name, tool, radius) in [("A", "P8", pointed, 4.0), ("B", "F6", flat, 3.0)] {
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
            h.execute(&world, CreateOperation::new(&world, op, name, SrcRef::Entity("Part".into()), drill_op(radius, 16.0)).expect("create"));
            h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
        }
        let holes = drilled_ahead(&world, "NEXT", None);
        assert_eq!(holes.len(), 2);
        // A D5 tool entering at the tip's own depth: r 2.5 + 0.1 clearance, the cone is clear only from 16 + 2.6 cot 59 deg = 17.56.
        let at = |z: f64| Descent { x: 0.0, y: 0.0, z };
        assert_eq!(hole_of(&holes, &at(16.0), 5.0).map(|h| h.diameter), Some(6.0), "the pointed hole is not open at the tip");
        assert_eq!(hole_of(&holes, &at(17.0), 5.0).map(|h| h.diameter), Some(6.0), "nor inside its cone");
        assert_eq!(hole_of(&holes, &at(17.6), 5.0).map(|h| h.diameter), Some(8.0), "open above the cone");
    }

    #[test]
    fn a_boring_bar_nose_past_the_standard_point_raises_the_predrilled_floor() {
        for (nose, want_bottom) in [(0.0, 16.0), (2.0, 16.0), (3.0, 19.0), (4.0, 20.0), (4.5, 20.5)] {
            let world = crate::world::new_world();
            let mut h = History::default();
            h.execute(&world, ImportModel::from_mesh("Part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 2.0))));
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
            let base = catalog().into_iter().find(|(n, _)| *n == "DR-0800").map(|(_, t)| t).expect("catalog drill");
            // A boring bar needs air on its axis down to its lowest point (#7547): a D1 drill as deep as the
            // bar opens it first. The bar's floor outside r 0.5 is its own.
            let d1 = Tool { diameter: 1.0, shank_d: 1.0, flute_len: 20.0, ..base.clone() };
            h.execute(&world, AddTool::new(&world, "D1", d1).expect("drill tool"));
            let bar = Tool { kind: ToolKind::Bore, nose_radius: nose, tip_angle: 0.0, diameter: 8.0, shank_d: 8.0, flute_len: 20.0, ..base };
            h.execute(&world, AddTool::new(&world, "BAR", bar).expect("bar tool"));
            for (op, tool, radius) in [("A", "D1", 0.5), ("B", "BAR", 4.0)] {
                h.execute(&world, CreateOperation::new(&world, op, tool, SrcRef::Entity("Part".into()), drill_op(radius, 16.0)).expect("create"));
                h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
            }
            let holes = drilled_ahead(&world, "NEXT", None);
            assert_eq!(holes.len(), 2, "nose {nose}");
            assert!((holes[1].diameter - 8.0).abs() < 1e-9, "nose {nose}: the bar's hole comes second");
            assert!((holes[1].bottom - want_bottom).abs() < 1e-9, "nose {nose}: got {}, want {want_bottom}", holes[1].bottom);
        }
    }
}
