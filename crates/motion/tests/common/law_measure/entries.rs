//! The entries of a toolpath into the stock, and where each one starts
//! (law L5 of #4023).
//! Provenance: our own design record (#4024, L5 "read the posted CL on an
//! independent stock grid; classify the XY as air, a pre-drilled hole, a
//! cleared column, or material"), on the grid of `stock.rs`. A helix that
//! is posted as chords (#4619) is read with the circle through three
//! points, from plane geometry.

use camcraft_motion::cl::{Move, MoveKind};
use camcraft_motion::geo2d::Point2;

use super::stock::{Stock, points};

/// How the tool goes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A straight vertical feed.
    Plunge,
    /// A straight feed with an XY travel.
    Ramp,
    /// An arc in XY with a Z travel.
    Helix,
    /// A rapid move.
    Rapid,
}

/// Where an entry starts, read on the stock that is left at that time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryStart {
    /// No stock under the tool at the start.
    Air,
    /// A pre-drilled hole under the tool.
    Hole,
    /// Stock that earlier moves cleared to below the entry depth.
    Column,
    /// The tool goes down into material.
    Solid,
}

/// One descent below the stock top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// The index of the first move of the descent.
    pub at_move: usize,
    pub kind: EntryKind,
    pub start: EntryStart,
    /// The XY where the descent ends (or first meets material).
    pub place: Point2,
}

pub(super) fn kind_of(m: &Move) -> EntryKind {
    if m.kind == MoveKind::Rapid {
        EntryKind::Rapid
    } else if m.arc.is_some() {
        EntryKind::Helix
    } else if (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6 {
        EntryKind::Ramp
    } else {
        EntryKind::Plunge
    }
}

/// True if `m` goes down and ends below the stock top.
pub(super) fn descends(m: &Move, top: f64) -> bool {
    m.to.z < m.from.z - 1e-9 && m.to.z < top - super::stock::Z_EPS
}

/// The open entry of a walk: one run of descending moves, and the XY
/// points of the run (its first start, then each move's end).
pub(super) struct Open {
    pub entry: Entry,
    xy: Vec<Point2>,
}

/// How far a point of a chord helix may lie off its circle, in mm.
const ON_CIRCLE: f64 = 1e-3;

/// True if the points `xy` lie on one circle of radius `max_r` or less:
/// three of them span it and each lies on it. A helix posted as straight
/// chords (the kernel posts no arc, #4619) is read as a helix, not as a
/// ramp; its circle fits in the tool's own disc. A straight ramp (its
/// points on a line), a ramp along a ring that is not a circle and a ramp
/// along a circular wall wider than the tool are not.
fn on_one_circle(xy: &[Point2], max_r: f64) -> bool {
    let d = |a: Point2, b: Point2| (a.x - b.x).hypot(a.y - b.y);
    let Some(&a) = xy.first() else { return false };
    let Some(&b) = xy.iter().max_by(|p, q| d(a, **p).total_cmp(&d(a, **q))) else { return false };
    let off = |p: Point2| ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)).abs();
    let Some(&c) = xy.iter().max_by(|p, q| off(**p).total_cmp(&off(**q))) else { return false };
    let det = 2.0 * ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
    if d(a, b) <= ON_CIRCLE || !det.is_finite() || det.abs() <= ON_CIRCLE * d(a, b) {
        return false;
    }
    let (b2, c2) = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2), (c.x - a.x).powi(2) + (c.y - a.y).powi(2));
    let ux = a.x + ((c.y - a.y) * b2 - (b.y - a.y) * c2) / det;
    let uy = a.y + ((b.x - a.x) * c2 - (c.x - a.x) * b2) / det;
    let centre = Point2::new(ux, uy);
    let r = d(centre, a);
    r.is_finite() && r <= max_r + ON_CIRCLE && xy.iter().all(|&p| (d(centre, p) - r).abs() <= ON_CIRCLE)
}

impl Open {
    /// Read one descending move before the stock is cut by it. Material
    /// under any of its points makes the entry an entry into solid.
    pub fn read(open: Option<Open>, i: usize, m: &Move, stock: &Stock) -> Open {
        let mut open = open.unwrap_or(Open {
            entry: Entry {
                at_move: i,
                kind: kind_of(m),
                start: EntryStart::Air,
                place: Point2::new(m.to.x, m.to.y),
            },
            xy: vec![Point2::new(m.from.x, m.from.y)],
        });
        open.xy.push(Point2::new(m.to.x, m.to.y));
        if open.entry.start == EntryStart::Solid {
            return open;
        }
        let hit = points(m, stock.grid.cell)
            .into_iter()
            .skip(1)
            .find(|p| stock.material(Point2::new(p.x, p.y), p.z));
        match hit {
            Some(p) => {
                open.entry.kind = kind_of(m);
                open.entry.start = EntryStart::Solid;
                open.entry.place = Point2::new(p.x, p.y);
            }
            None => {
                open.entry.kind = kind_of(m);
                open.entry.place = Point2::new(m.to.x, m.to.y);
            }
        }
        open
    }

    /// Close the entry: a descent that met no material starts in a hole,
    /// in a cleared column or in air. A run of straight feeds on one circle
    /// no wider than the tool (radius `tool_r`) is a helix.
    pub fn close(mut self, stock: &Stock, tool_r: f64) -> Entry {
        if self.entry.kind == EntryKind::Ramp && on_one_circle(&self.xy, tool_r) {
            self.entry.kind = EntryKind::Helix;
        }
        if self.entry.start != EntryStart::Solid {
            let p = self.entry.place;
            self.entry.start = if stock.in_hole(p) {
                EntryStart::Hole
            } else if stock.was_stock(p) {
                EntryStart::Column
            } else {
                EntryStart::Air
            };
        }
        self.entry
    }
}
