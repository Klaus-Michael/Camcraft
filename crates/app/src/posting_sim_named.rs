//! Names the program ops whose cached moves reach a program-gouge cell (#6545).
//! Provenance: our own design - a point-to-segment distance test of each op's
//! tool atom against the cell the program sim convicts; nothing from vendor
//! material.
//!
//! The program sim judges the whole program as one stock, so its refusal
//! carries a position and a depth but no operation. This reads the same
//! plan the sim walked ([`crate::stock_sim::plan_program`]) and lists, in
//! program order, each op that has a feed or plunge move within the tool
//! radius of the cell's XY with its tip at or below the cell's sim height.
//! It only ADDS words to a refusal that already blocks: it never decides
//! whether the program is safe. For a program across setups it carries
//! the cell into each operation's frame and tests its cutter on that column.

use flecs_ecs::prelude::World;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{self, Dexel, GougeCell, Planned, SimOp};

/// Slack for the tip test and the radius test, mm (a micron lattice).
const EPS: f64 = 1e-4;

/// The distance from `(x, y)` to the XY segment `a..b`.
fn seg_dist(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

/// Largest chord sag allowed when an arc is read as segments, mm.
const ARC_SAG: f64 = 0.005;
/// Most chords one arc is cut into (a bound on time, not on accuracy).
const MAX_CHORDS: usize = 4096;
/// Most op names a refusal lists before it says "and N more".
const MAX_NAMES: usize = 5;

/// Points along the move's XY path: its ends, and for an XY arc enough
/// chords that the sag stays within [`ARC_SAG`]. `None` for an arc in
/// another plane (G18/G19): its centre is in that plane's word order, so
/// it is not read here and nothing is named (when unsure, name nothing).
fn path_points(m: &Move) -> Option<Vec<(f64, f64)>> {
    let (a, b) = ((m.from.x, m.from.y), (m.to.x, m.to.y));
    let Some(arc) = m.arc else { return Some(vec![a, b]) };
    if !arc.plane.is_xy() {
        return None;
    }
    let (c, r0) = ((arc.center.x, arc.center.y), (a.0 - arc.center.x).hypot(a.1 - arc.center.y));
    let a0 = (a.1 - c.1).atan2(a.0 - c.0);
    let mut sweep = (b.1 - c.1).atan2(b.0 - c.0) - a0;
    if arc.ccw && sweep <= 0.0 {
        sweep += std::f64::consts::TAU;
    }
    if !arc.ccw && sweep >= 0.0 {
        sweep -= std::f64::consts::TAU;
    }
    if !(r0.is_finite() && sweep.is_finite()) {
        return None;
    }
    let step = if r0 > ARC_SAG { 2.0 * (1.0 - ARC_SAG / r0).clamp(-1.0, 1.0).acos() } else { std::f64::consts::PI };
    let n = ((sweep.abs() / step.max(1e-6)).ceil() as usize).clamp(1, MAX_CHORDS);
    Some((0..=n).map(|i| a0 + sweep * i as f64 / n as f64).map(|t| (c.0 + r0 * t.cos(), c.1 + r0 * t.sin())).collect())
}

/// Whether `moves`, swept by a tool of `radius`, reach the cell `at`.
/// `None`: a move could not be read (an arc off the XY plane).
/// The tool is taken at its full radius at every height, so a ball, cone or
/// taper tool that only just touches the cell height may be over-named;
/// the clause therefore says "reached by", never "caused by".
fn reaches(moves: &[Move], radius: f64, at: Point3) -> Option<bool> {
    if !(radius.is_finite() && at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return Some(false);
    }
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        if m.from.z.min(m.to.z) > at.z + EPS {
            continue;
        }
        let pts = path_points(m)?;
        if pts.windows(2).any(|w| seg_dist(w[0], w[1], (at.x, at.y)) <= radius + ARC_SAG + EPS) {
            return Some(true);
        }
    }
    Some(false)
}

/// One planned op as the naming reads it.
pub(super) struct Entry<'a> {
    pub name: &'a str,
    pub moves: &'a [Move],
    pub radius: f64,
}

/// The ops that reach `at`, in program order, when the verdict has one
/// setup frame: `None` when none does or when a move could not be read.
pub(super) fn reaching<'a>(entries: &[Entry<'a>], at: Point3) -> Option<Vec<&'a str>> {
    let mut names: Vec<&str> = Vec::new();
    for e in entries {
        if reaches(e.moves, e.radius, at)? {
            names.push(e.name);
        }
    }
    (!names.is_empty()).then_some(names)
}

/// `reached by <ops>` text for the ops that reach `at` (see [`reaching`]).
#[cfg(test)]
fn names_for(entries: &[Entry], at: Point3) -> Option<String> {
    listed(&reaching(entries, at)?)
}

/// The `reached by <ops>` words for `names`, capped at [`MAX_NAMES`].
pub(super) fn listed<S: std::borrow::Borrow<str>>(names: &[S]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let more = names.len().saturating_sub(MAX_NAMES);
    let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
    Some(format!("reached by {}{tail}", names[..names.len().min(MAX_NAMES)].join(", ")))
}

/// The ops whose moves reach `at` in the program in `world`, read from the
/// plan the sim walked, in program order (#4812: the MCP finding carries
/// them; the clause text is [`listed`] of the same list).
pub(super) fn gouge_ops(world: &World, at: Option<Point3>) -> Option<Vec<String>> {
    let at = at?;
    let planned = crate::stock_sim::plan_program(world).ok()?;
    let entries: Vec<Entry> =
        planned.iter().map(|p| Entry { name: &p.name, moves: &p.moves, radius: p.radius }).collect();
    reaching(&entries, at).map(|names| names.into_iter().map(str::to_owned).collect())
}

/// One stock column at the cell's centre, in the operation's own frame.
/// Run the same cutter atoms the column verdict uses, including each
/// move's depth along its path and the tool's profile at the cell.
fn reaches_carried(op: &Planned, at: Point3, size: f64) -> bool {
    let half = size * 0.5;
    let Ok(mut dex) = Dexel::block(at.x - half, at.y - half, at.x + half, at.y + half, at.z + 1.0, size) else {
        return false;
    };
    if dex.nx != 1 || dex.ny != 1 || dex.stock_z <= at.z + EPS {
        return false;
    }
    // This probe has no stock to carry. Setting its top drops the carry history.
    dex.set(0, dex.stock_z);
    let cut = if let Some(e) = &op.electrode {
        if e.outline.is_empty() {
            stock_sim::simulate_box(&mut dex, &op.moves, e.half[0], e.half[1], e.gap)
        } else {
            stock_sim::simulate_outline(&mut dex, &op.moves, &e.outline, e.gap)
        }
    } else {
        stock_sim::simulate(&mut dex, &[SimOp {
            moves: &op.moves, radius: op.radius, ball: op.ball, cone: op.cone, corner: op.corner,
        }])
    };
    cut.is_ok() && dex.top_at(0) <= at.z + EPS
}

/// Keep the stable key for selection only if the cell identifies one op.
pub(super) fn carried_gouge_ops(world: &World, cell: &GougeCell) -> (String, Option<String>) {
    carried_matches(world, cell).unwrap_or_else(|| ("no operation could be identified at this cell".to_owned(), None))
}

fn carried_matches(world: &World, cell: &GougeCell) -> Option<(String, Option<String>)> {
    let at = cell.at?;
    let frame = cell.frame.as_deref()?;
    let planned = stock_sim::plan_program(world).ok()?;
    let mut keys = Vec::new();
    let mut names = Vec::new();
    for op in planned.get(cell.ops.clone())? {
        let Some(setup) = crate::setup::effective(world, op.setup.as_deref()) else { continue };
        let Ok(at) = crate::setup_relative::carry_point(world, frame, &setup, at) else { continue };
        if reaches_carried(op, at, cell.size) {
            let label = crate::model::find_by_name(world, &op.name)
                .map_or_else(|| op.name.clone(), |e| crate::model::operation_label(world, &op.name, &e));
            // A semicolon followed by a space separates post problems.
            names.push(format!("{label} (setup {setup})").replace("; ", ";\u{a0}"));
            keys.push(op.name.clone());
        }
    }
    let one = (keys.len() == 1).then(|| keys.remove(0));
    Some((listed(&names)?, one))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ArcPlane;

    fn feed(from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
        Move::new(MoveKind::Feed, Point3::new(from.0, from.1, from.2), Point3::new(to.0, to.1, to.2), Some(100.0))
    }

    fn plunge() -> Vec<Move> {
        vec![feed((0.0, 0.0, 10.0), (0.0, 0.0, -1.0))]
    }

    #[test]
    fn a_plunge_reaches_a_cell_within_the_radius_and_below_its_height() {
        let m = plunge();
        let at = Point3::new(2.0, 0.0, -1.0);
        assert_eq!(reaches(&m, 2.75, at), Some(true), "inside the radius, tip at the cell");
        assert_eq!(reaches(&m, 1.9, at), Some(false), "outside the radius");
        assert_eq!(reaches(&m, 2.75, Point3::new(2.0, 0.0, -2.0)), Some(false), "the tip stopped above the cell");
        let rapid = [Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, -1.0), None)];
        assert_eq!(reaches(&rapid, 2.75, at), Some(false), "a rapid cuts nothing");
        assert_eq!(reaches(&m, f64::NAN, at), Some(false), "a non-finite radius reaches nothing");
    }

    #[test]
    fn an_xy_arc_is_read_by_true_distance_and_an_xz_arc_is_not_read() {
        // A quarter circle of radius 50 about the origin, z -1 throughout.
        let arc = Move::new(MoveKind::Feed, Point3::new(50.0, 0.0, -1.0), Point3::new(0.0, 50.0, -1.0), Some(100.0)).with_arc(crate::geo2d::Point2::new(0.0, 0.0), true);
        let on = Point3::new(50.0 * 0.5f64.sqrt(), 50.0 * 0.5f64.sqrt(), -1.0);
        assert_eq!(reaches(&[arc], 0.5, on), Some(true), "the arc's middle is on the path");
        let off = Point3::new(50.0 * 0.5f64.sqrt() + 2.0, 50.0 * 0.5f64.sqrt() + 2.0, -1.0);
        assert_eq!(reaches(&[arc], 0.5, off), Some(false), "2.8 mm off the arc");
        let xz = arc.with_arc_in(crate::geo2d::Point2::new(0.0, 0.0), true, ArcPlane::Xz);
        assert_eq!(reaches(&[xz], 0.5, on), None, "an arc in another plane is not read");
        let e = [Entry { name: "A", moves: &[xz], radius: 0.5 }];
        assert_eq!(names_for(&e, on), None, "so nothing is named");
    }

    #[test]
    fn names_for_a_single_frame_stay_in_program_order() {
        let m = plunge();
        let at = Point3::new(0.0, 0.0, -1.0);
        let one = [Entry { name: "A", moves: &m, radius: 2.0 }, Entry { name: "B", moves: &m, radius: 2.0 }];
        assert_eq!(names_for(&one, at).as_deref(), Some("reached by A, B"));
        assert_eq!(names_for(&[], at), None, "an empty plan names nothing");
    }

    #[test]
    fn a_long_list_is_capped() {
        let m = plunge();
        let names: Vec<String> = (0..8).map(|i| format!("Op{i}")).collect();
        let e: Vec<Entry> = names.iter().map(|n| Entry { name: n, moves: &m, radius: 2.0 }).collect();
        let at = Point3::new(0.0, 0.0, -1.0);
        assert_eq!(names_for(&e[..4], at).as_deref(), Some("reached by Op0, Op1, Op2, Op3"));
        assert_eq!(names_for(&e[..5], at).as_deref(), Some("reached by Op0, Op1, Op2, Op3, Op4"));
        assert_eq!(names_for(&e[..6], at).as_deref(), Some("reached by Op0, Op1, Op2, Op3, Op4 and 1 more"));
        assert_eq!(names_for(&e, at).as_deref(), Some("reached by Op0, Op1, Op2, Op3, Op4 and 3 more"));
    }

    #[test]
    fn carried_reach_checks_depth_where_the_cutter_covers_the_cell() {
        let mut op = Planned {
            name: "mill".into(),
            moves: vec![feed((0.0, 0.0, 5.0), (10.0, 0.0, 0.0))],
            radius: 2.0,
            ball: false, cone: None, corner: None, setup: None, rotary: None, lathe: None,
            breaks: Vec::new(), walled: false, auto_edges: false, mark: None, electrode: None,
            drill: false, undercut: None, corner_reliefs: Vec::new(), insert_bores: Vec::new(),
        };
        let at = |z| Point3::new(0.0, 0.0, z);
        // The descending end mill is at Z 4 when its rim leaves this cell.
        assert!(!reaches_carried(&op, at(3.999), 0.25));
        assert!(reaches_carried(&op, at(4.0), 0.25));
        assert!(reaches_carried(&op, at(4.001), 0.25));

        op.moves = vec![feed((1.0, 0.0, 5.0), (1.0, 0.0, 0.0))];
        op.cone = Some(1.0);
        // The 45-degree cone stands 1 mm above its tip at the cell.
        assert!(!reaches_carried(&op, at(0.999), 0.25));
        assert!(reaches_carried(&op, at(1.0), 0.25));
        assert!(reaches_carried(&op, at(1.001), 0.25));
    }
}
