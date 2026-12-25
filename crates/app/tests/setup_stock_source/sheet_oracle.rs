//! #8682: the STOCK section against an oracle that reads nothing of the application:
//! the facets of the block, turned and cut here. For each case the sheet has the real
//! extent within 0.001 mm, or it says that what comes in is not known.
//! Provenance: a facet clipped by a plane is the plain Sutherland-Hodgman method (1974).

use super::*;

use camcraft_app::geometry::{Mesh, Triangle, transform_point};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::probing::{ProbeDir, ProbeMode};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Block {
    Plate,
    Bar,
    /// A wedge, imported and used as its own stock.
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ops {
    None,
    First,
    Second,
    Probe,
    ProbeAndSecond,
}

/// A coarse tool: the simulation takes its cell from it.
pub(super) const WIDE: &str = "EM-1000-4FL";

/// A cut: all over `z` in the frame of a setup is air.
type Cut = (Location, f64);

fn turn(deg: [f64; 3]) -> Location {
    let [x, y, z] = deg.map(f64::to_radians);
    Location { rot: quat_from_euler(x, y, z), ..Default::default() }
}

/// The surface of the block in Setup1.
fn surface(b: Block) -> Vec<[Point3; 3]> {
    let tri = |t: &Triangle| [t.a, t.b, t.c];
    match b {
        Block::Plate => cube(Point3::new(-35.0, -35.0, -2.0), Point3::new(55.0, 35.0, 18.0)).facets.iter().map(tri).collect(),
        Block::Bar => {
            let at = |k: usize, z: f64| {
                let (s, c) = (std::f64::consts::TAU * k as f64 / 7200.0).sin_cos();
                Point3::new(10.0 + 45.0 * c, 45.0 * s, z)
            };
            (0..7200)
                .flat_map(|k| [[at(k, -2.0), at(k + 1, -2.0), at(k + 1, 18.0)], [at(k, -2.0), at(k + 1, 18.0), at(k, 18.0)]])
                .collect()
        }
        Block::Model => wedge().facets.iter().map(tri).collect(),
    }
}

fn wedge() -> Mesh {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (a, b, c) = (p(-20.0, -20.0, 0.0), p(20.0, -20.0, 0.0), p(-20.0, 20.0, 0.0));
    let up = |q: Point3| p(q.x, q.y, 18.0);
    let mut t = vec![Triangle::new(a, c, b), Triangle::new(up(a), up(b), up(c))];
    for (q, r) in [(a, b), (b, c), (c, a)] {
        t.push(Triangle::new(q, r, up(r)));
        t.push(Triangle::new(q, up(r), up(q)));
    }
    Mesh::from_facets(t)
}

/// The extent in the frame `to` of what the cuts leave of the facets `surface`.
fn extent_of(surface: &[[Point3; 3]], cuts: &[Cut], to: Location) -> ([f64; 3], [f64; 3]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in surface {
        let mut poly = t.to_vec();
        for (frame, z) in cuts {
            let under = |p: &Point3| z - transform_point(*p, frame.pos, frame.rot).z;
            let mut left = Vec::new();
            for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                let (dp, dq) = (under(p), under(q));
                if dp >= 0.0 {
                    left.push(*p);
                }
                if (dp >= 0.0) != (dq >= 0.0) {
                    let s = dp / (dp - dq);
                    left.push(Point3::new(p.x + s * (q.x - p.x), p.y + s * (q.y - p.y), p.z + s * (q.z - p.z)));
                }
            }
            poly = left;
        }
        for p in poly {
            let p = transform_point(p, to.pos, to.rot);
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                (lo[k], hi[k]) = (lo[k].min(v), hi[k].max(v));
            }
        }
    }
    (lo, hi)
}

/// The extent in the frame `to` of what the cuts leave of `b`.
fn extent(b: Block, cuts: &[Cut], to: Location) -> ([f64; 3], [f64; 3]) {
    extent_of(&surface(b), cuts, to)
}

pub(super) fn probe() -> OpParams {
    OpParams::Probe {
        clearance_z: Height::fixed(60.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [-10.0, -10.0, 18.0],
        radius: 0.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    }
}

/// Three setups; the last two take the stock over, turned by `t2` and `t3`. `None`:
/// the application refuses to make it. With the cuts that are really made.
fn job(b: Block, t2: [f64; 3], t3: [f64; 3], ops: Ops, older: bool) -> Option<(World, Vec<Cut>)> {
    let world = new_world();
    let mut h = History::default();
    let mesh = if b == Block::Model { wedge() } else { cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 16.0)) };
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let shape = match b {
        Block::Plate => PLATE,
        Block::Bar => BAR,
        Block::Model => StockShape::FromModel { source: "part".into() },
    };
    let at = if b == Block::Model { Location::default() } else { Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() } };
    let first = if older { StockShape::Box { dx: 90.0, dy: 70.0, dz: 15.0 } } else { shape.clone() };
    h.execute(&world, SetStock::new(&world, first, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == WIDE).map(|(_, t)| t).expect("tool");
    for (name, t) in [(WIDE, tool), ("PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0))] {
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    for (name, deg) in [("Setup2", t2), ("Setup3", t3)] {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("setup"));
        if deg != [0.0; 3] {
            h.execute(&world, AlignPartToSetup::new(&world, name, Some(turn(deg))).ok()?);
        }
        if setup_stock::effective(&world, name) != Some(StockSource::FromPrevious) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::FromPrevious).ok()?);
        }
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    if older {
        h.execute(&world, SetStock::new(&world, shape, at).expect("corrected"));
    }
    let mut cuts = Vec::new();
    if matches!(ops, Ops::Probe | Ops::ProbeAndSecond) {
        h.execute(&world, CreateOperation::new(&world, "Touch", "PROBE-4", SrcRef::Stock, probe()).expect("probe"));
        h.execute(&world, GenerateOperation::new(&world, "Touch").expect("probe"));
    }
    let on = match ops {
        Ops::First => ("Setup1", [0.0; 3]),
        Ops::Second | Ops::ProbeAndSecond => ("Setup2", t2),
        _ => return Some((world, cuts)),
    };
    let z = extent(b, &[], turn(on.1)).1[2] - 1.0;
    let mut params = face(z);
    if let OpParams::Face { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(z + 40.0);
    }
    h.execute(&world, ActivateSetup::new(&world, Some(on.0)).expect("activate"));
    h.execute(&world, CreateOperation::new(&world, "Cut", WIDE, SrcRef::Stock, params).ok()?);
    h.execute(&world, GenerateOperation::new(&world, "Cut").ok()?);
    cuts.push((turn(on.1), z));
    Some((world, cuts))
}

/// What is wrong on the sheet, or if it is the number (`true`) or the word that it is
/// not known.
fn judge(stock: &str, b: Block, cuts: &[Cut], to: Location) -> Result<bool, String> {
    let has = |w: &str| stock.lines().any(|l| l.trim_start().starts_with(w));
    let unknown = stock.contains("incoming not known") || stock.contains("known to");
    let (word, body) = if has("incoming min") { ("incoming min", cuts) } else { ("uncut    min", &[][..]) };
    if !has(word) {
        return if unknown { Ok(false) } else { Err("no box and no word".into()) };
    }
    let (lo, hi) = extent(b, body, to);
    let (size, ends) = (numbers(stock, "box "), numbers(stock, word));
    // "known to" a figure: never further off than it says.
    let tol = if stock.contains("known to") { numbers(stock, "these numbers")[0] } else { 1.01e-3 };
    for k in 0..3 {
        if !(near(ends[k], lo[k], tol) && near(ends[k + 3], hi[k], tol) && near(size[k], ends[k + 3] - ends[k], 2e-3)) {
            return Err(format!("axis {k}: really {:.3} to {:.3}", lo[k], hi[k]));
        }
    }
    if word == "uncut    min" && !cuts.is_empty() && !unknown {
        return Err("a setup before cuts it, and nothing says so".into());
    }
    Ok(!unknown)
}

/// Each case of `b` for the turns `turns` of Setup2 and Setup3: how many are right, how many say
/// that it is not known.
fn table(b: Block, turns: &[[[f64; 3]; 2]], ops: &[Ops]) -> (usize, usize) {
    let (mut cut, mut right, mut said, mut refused, mut wrong) = (0, 0, 0, 0, Vec::new());
    for &[t2, t3] in turns {
        for (&ops, older) in ops.iter().flat_map(|o| [(o, false), (o, true)]) {
            let Some((world, cuts)) = job(b, t2, t3, ops, older) else {
                refused += 1;
                continue;
            };
            for (name, to) in [("Setup2", t2), ("Setup3", t3)] {
                let before = if name == "Setup2" && ops != Ops::First { &[][..] } else { &cuts[..] };
                cut += usize::from(!before.is_empty());
                let stock = stock_of(&world, name);
                match judge(&stock, b, before, turn(to)) {
                    Ok(true) => right += 1,
                    // A block that nothing cut has its size, whatever the turn.
                    Ok(false) if before.is_empty() => wrong.push(format!("{b:?} {t2:?} {t3:?} {ops:?} older {older} {name}: uncut\n{stock}")),
                    Ok(false) => said += 1,
                    Err(why) => wrong.push(format!("{b:?} {t2:?} {t3:?} {ops:?} older {older} {name}: {why}\n{stock}")),
                }
            }
        }
    }
    println!("ORACLE {b:?}: cut {cut}, right {right}, not known {said}, refused {refused}, wrong {}", wrong.len());
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
    (right, said)
}

/// The full table: 0, 30, 45 and 90 degrees about each axis in Setup2, and Setup3 lies
/// as Setup2 does or turns it back.
fn every_turn() -> Vec<[[f64; 3]; 2]> {
    let about = |axis: usize| [30.0, 45.0, 90.0].map(|a| std::array::from_fn(|k| if k == axis { a } else { 0.0 }));
    std::iter::once([0.0; 3]).chain((0..3).flat_map(about)).flat_map(|t| [[t, t], [t, [0.0; 3]]]).collect()
}

const EACH: [Ops; 5] = [Ops::None, Ops::First, Ops::Second, Ops::Probe, Ops::ProbeAndSecond];

#[test]
fn a_plate_is_right_or_not_known() {
    table(Block::Plate, &[[[0.0, 45.0, 0.0], [0.0; 3]]], &EACH);
}

#[test]
fn a_bar_is_right_or_not_known() {
    table(Block::Bar, &[[[0.0, 0.0, 30.0], [0.0; 3]]], &EACH);
    // Turned over, each uncut bar has its number: Setup2 and Setup3, about X and about Y.
    let over = [[[30.0, 0.0, 0.0]; 2], [[0.0, 45.0, 0.0]; 2]];
    assert_eq!(table(Block::Bar, &over, &[Ops::None]), (4, 0));
}

#[test]
fn a_stock_from_a_model_is_right_or_not_known() {
    table(Block::Model, &[[[0.0, 0.0, 30.0]; 2]], &[Ops::None, Ops::Second]);
    // On its side after a cut: the simulation has a hull only.
    let (right, said) = table(Block::Model, &[[[90.0, 0.0, 0.0]; 2]], &[Ops::First]);
    assert_eq!((right, said), (0, 4));
}

/// #8842: the repro of the issue. A prism (X -20..20, Y -20..20, Z 0..16) ends in an
/// upright edge 1 mm inside the block (X -20..21, Y -20..20, Z -2..18). Setup1 has a
/// Contour round the prism down to Z -2; Setup2 takes the stock over, turned -90 about
/// Y, so the contoured side stands up in Z.
fn side_job() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, -2.0), Point3::new(20.0, 20.0, 18.0))));
    let at = Location { pos: Point3::new(0.5, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 41.0, dy: 40.0, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == WIDE).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, WIDE, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let wall = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Height::fixed(30.0),
        top_z: Height::fixed(18.0),
        bottom_z: Height::fixed(-2.0),
        stepdown: 8.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Side", WIDE, SrcRef::Entity("part".into()), wall).expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Side").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(turn([0.0, -90.0, 0.0]))).expect("turn"));
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        pick(&world, &mut h, StockSource::FromPrevious);
    }
    world
}

/// The body the side cut leaves, clipped here and turned: the block less the half-space
/// of the contour (keep the old X at 20 or less), in the frame of Setup2.
fn side_body(to: Location) -> ([f64; 3], [f64; 3]) {
    let surface: Vec<[Point3; 3]> =
        cube(Point3::new(-20.0, -20.0, -2.0), Point3::new(21.0, 20.0, 18.0)).facets.iter().map(|t| [t.a, t.b, t.c]).collect();
    let cuts = [(turn([0.0, -90.0, 0.0]), 20.0)];
    extent_of(&surface, &cuts, to)
}

/// #8842: a side cut in Setup1, and Setup2 turned so that the cut side stands up in Z.
/// The height that comes in is a grid read; the sheet must say so, and its numbers must
/// hold within the figure it states.
#[test]
fn a_side_cut_turned_up_into_z_says_the_height_is_not_exact() {
    let world = side_job();
    let stock = stock_of(&world, "Setup2");
    println!("STOCK of Setup2:\n{stock}");
    // The bug of the issue: a counted cut moved Z after the turn, and the sheet says nothing.
    assert!(stock.contains("known to"), "the sheet must say the height is not exact: {stock}");
    let (lo, hi) = side_body(turn([0.0, -90.0, 0.0]));
    let (size, ends) = (numbers(&stock, "box "), numbers(&stock, "incoming min"));
    // Every number is judged by the figure the sheet states.
    let tol = numbers(&stock, "these numbers")[0];
    for k in 0..3 {
        assert!(
            near(ends[k], lo[k], tol) && near(ends[k + 3], hi[k], tol) && near(size[k], ends[k + 3] - ends[k], 2e-3),
            "axis {k}: really {:.3} to {:.3}: {stock}",
            lo[k],
            hi[k],
        );
    }
}

#[test]
#[ignore = "heavy lane (#8682): 600 jobs with their simulations exceed the 60 s debug budget - run with --release -- --ignored"]
fn each_block_and_each_turn_is_right_or_not_known() {
    for b in [Block::Plate, Block::Bar, Block::Model] {
        table(b, &every_turn(), &EACH);
    }
}
