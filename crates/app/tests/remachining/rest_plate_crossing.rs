//! #7122: three 3D Pockets on one plate with bosses, raised and engraved
//! strokes and two pockets: a rough, a rest pass with a mid tool, and a
//! rest pass with a small end mill. The last one generated `ok` and then
//! verify found feeds that cross at one depth, or a cut past the finish
//! surface. The rest pass must come out clean, or name its refusal at
//! generate.
//!
//! Gate map (#7122): covers camcraft_app::operation (generate),
//! camcraft_app::rest, camcraft_motion::machining3d (rest leg),
//! camcraft_sim::verify (crossing, gouge).
//!
//! Provenance: the issue's own made-up part shape and cutters, built as a
//! grid height field here. No vendor material.

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

// #8220: the helices of one rest-rough 3D Pocket on a pyramid.
#[path = "rest_pyramid_helix.rs"]
mod rest_pyramid_helix;
// #7122: the rest leg's restarts against the coarse leg, on a cube.
#[path = "rest_cube_crossing.rs"]
mod rest_cube_crossing;

/// Grid cell of the height field, mm.
const CELL: f64 = 0.508;
const NX: usize = 150;
const NY: usize = 100;
const X0: f64 = -38.1;
const Y0: f64 = -25.4;
/// Plate top, boss top, raised-stroke top, pocket and engraving floor.
const TOP: f64 = 7.62;
const BOSS: f64 = 10.16;
const RAISED: f64 = 9.65;
const SUNK: f64 = 5.08;

fn inside(x: f64, y: f64, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> bool {
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}

/// The part's height at a point: a 76.2 x 50.8 plate (Z0 to TOP) with a
/// round boss D12.7, a 15 x 12 boss, raised strokes of three letters,
/// engraved strokes, a round pocket D10 and a 10 x 10 pocket.
fn height(x: f64, y: f64) -> f64 {
    if (x + 23.0).hypot(y - 10.0) <= 6.35 || inside(x, y, (-5.5, 4.0, 9.5, 16.0)) {
        return BOSS;
    }
    // Strokes of "A", "B" and "C", 1 mm wide and 7.7 mm tall.
    let raised = [
        (15.0, 4.0, 16.0, 11.7),
        (19.0, 4.0, 20.0, 11.7),
        (15.0, 10.7, 20.0, 11.7),
        (15.0, 7.5, 20.0, 8.5),
        (22.5, 4.0, 23.5, 11.7),
        (22.5, 4.0, 26.5, 5.0),
        (22.5, 7.4, 26.5, 8.4),
        (22.5, 10.7, 26.5, 11.7),
        (26.5, 4.0, 27.5, 11.7),
        (30.0, 4.0, 31.0, 11.7),
        (30.0, 4.0, 34.0, 5.0),
        (30.0, 10.7, 34.0, 11.7),
    ];
    if raised.iter().any(|r| inside(x, y, *r)) {
        return RAISED;
    }
    let engraved = [
        (2.0, -20.0, 3.0, -12.0),
        (2.0, -16.5, 7.0, -15.5),
        (7.0, -20.0, 8.0, -12.0),
        (11.0, -20.0, 12.0, -12.0),
        (11.0, -13.0, 16.0, -12.0),
    ];
    if (x + 26.0).hypot(y + 13.0) <= 5.0 || inside(x, y, (-17.0, -18.0, -7.0, -8.0)) || engraved.iter().any(|r| inside(x, y, *r)) {
        return SUNK;
    }
    TOP
}

/// The cell grid's heights; outside the plate the floor of Z0.
fn cell_h(grid: &[f64], i: isize, j: isize) -> f64 {
    if i < 0 || j < 0 || i >= NX as isize || j >= NY as isize {
        return 0.0;
    }
    grid[j as usize * NX + i as usize]
}

fn quad(out: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    out.push(Triangle::new(a, b, c));
    out.push(Triangle::new(a, c, d));
}

/// The plate of [`height`].
fn plate() -> Mesh {
    field(height, &[0.0, SUNK, TOP, RAISED, BOSS])
}

/// A closed height-field solid: one top quad per cell, walls between cells
/// of different heights split at every level (no T-junction on a wall
/// edge), and a fan floor at Z0 through every perimeter grid point. A cell
/// of height 0 is outside the solid; its floor then runs cell by cell.
fn field(height: impl Fn(f64, f64) -> f64, levels: &[f64]) -> Mesh {
    let mut grid = vec![0.0; NX * NY];
    for j in 0..NY {
        for i in 0..NX {
            let (x, y) = (X0 + (i as f64 + 0.5) * CELL, Y0 + (j as f64 + 0.5) * CELL);
            grid[j * NX + i] = height(x, y);
        }
    }
    let hollow = grid.contains(&0.0);
    let px = |i: usize| X0 + i as f64 * CELL;
    let py = |j: usize| Y0 + j as f64 * CELL;
    let mut f = Vec::new();
    for j in 0..NY {
        for i in 0..NX {
            let z = grid[j * NX + i];
            let (x0, x1, y0, y1) = (px(i), px(i + 1), py(j), py(j + 1));
            if z <= 0.0 {
                continue;
            }
            quad(&mut f, Point3::new(x0, y0, z), Point3::new(x1, y0, z), Point3::new(x1, y1, z), Point3::new(x0, y1, z));
            if hollow {
                quad(&mut f, Point3::new(x0, y0, 0.0), Point3::new(x0, y1, 0.0), Point3::new(x1, y1, 0.0), Point3::new(x1, y0, 0.0));
            }
        }
    }
    // Walls on x = const edges: between cell (i-1, j) and (i, j).
    for j in 0..NY {
        for i in 0..=NX {
            let (lo, hi) = (cell_h(&grid, i as isize - 1, j as isize), cell_h(&grid, i as isize, j as isize));
            let (x, y0, y1) = (px(i), py(j), py(j + 1));
            for w in levels.windows(2) {
                let (za, zb) = (w[0], w[1]);
                if lo <= za && hi >= zb {
                    // Solid on +x, faces -x.
                    quad(&mut f, Point3::new(x, y1, za), Point3::new(x, y0, za), Point3::new(x, y0, zb), Point3::new(x, y1, zb));
                } else if hi <= za && lo >= zb {
                    quad(&mut f, Point3::new(x, y0, za), Point3::new(x, y1, za), Point3::new(x, y1, zb), Point3::new(x, y0, zb));
                }
            }
        }
    }
    // Walls on y = const edges: between cell (i, j-1) and (i, j).
    for j in 0..=NY {
        for i in 0..NX {
            let (lo, hi) = (cell_h(&grid, i as isize, j as isize - 1), cell_h(&grid, i as isize, j as isize));
            let (y, x0, x1) = (py(j), px(i), px(i + 1));
            for w in levels.windows(2) {
                let (za, zb) = (w[0], w[1]);
                if lo <= za && hi >= zb {
                    // Solid on +y, faces -y.
                    quad(&mut f, Point3::new(x0, y, za), Point3::new(x1, y, za), Point3::new(x1, y, zb), Point3::new(x0, y, zb));
                } else if hi <= za && lo >= zb {
                    quad(&mut f, Point3::new(x1, y, za), Point3::new(x0, y, za), Point3::new(x0, y, zb), Point3::new(x1, y, zb));
                }
            }
        }
    }
    if hollow {
        return Mesh::from_facets(f);
    }
    // Floor: a fan from the centre through the perimeter, CCW from above.
    let mut rim = Vec::new();
    rim.extend((0..NX).map(|i| (px(i), py(0))));
    rim.extend((0..NY).map(|j| (px(NX), py(j))));
    rim.extend((1..=NX).rev().map(|i| (px(i), py(NY))));
    rim.extend((1..=NY).rev().map(|j| (px(0), py(j))));
    let c = Point3::new(0.0, 0.0, 0.0);
    for k in 0..rim.len() {
        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
        f.push(Triangle::new(c, Point3::new(b.0, b.1, 0.0), Point3::new(a.0, a.1, 0.0)));
    }
    Mesh::from_facets(f)
}

fn cutter(name: &str, kind: ToolKind, d: f64, corner_r: f64) -> camcraft_app::tools::Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry");
    t.kind = kind;
    t.diameter = d;
    t.corner_r = corner_r;
    t.flute_len = 4.0 * d;
    t.shank_d = d;
    t.shank_len = 30.0;
    t
}

/// One of the issue's 3D Pockets, entered by helix (the issue's case).
fn pocket(load: f64, stepdown: f64, leave: f64, bottom: f64, strategy: PocketStrategy, d: f64, rest: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: load * d,
        stock_to_leave: leave,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(BOSS),
        bottom_z: Height::fixed(bottom),
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 0.4 * d,
        rest_rough: rest,
        optimal_load: load,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The issue's three ops; the rest op's path, verdict and notes.
fn run(rest: OpParams) -> (Toolpath, Vec<Warning>, Vec<String>) {
    let world = new_world();
    let mut h = History::default();
    for (name, base, kind, d, cr) in [
        ("BN 12.7 R0.508", "EM-1200-2FL", ToolKind::BullNose, 12.7, 0.508),
        ("BN 6.35 R0.0762", "EM-0800-4FL", ToolKind::BullNose, 6.35, 0.0762),
        ("EM 3.175", "EM-0400-2FL", ToolKind::EndMill, 3.175, 0.0),
    ] {
        h.execute(&world, AddTool::new(&world, name, cutter(base, kind, d, cr)).expect("tool"));
    }
    let stock = SetStock::new(&world, StockShape::Box { dx: 76.2 + 6.35, dy: 50.8 + 6.35, dz: BOSS }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("PLATE", plate()));
    let rough = pocket(0.4, 2.54, 0.254, -0.508, PocketStrategy::OffsetRings, 12.7, false);
    let finish = pocket(0.3, 1.27, 0.0, -0.508, PocketStrategy::OffsetRings, 6.35, true);
    for (name, tool, params) in [("A rough", "BN 12.7 R0.508", rough), ("B finish", "BN 6.35 R0.0762", finish), ("C rest", "EM 3.175", rest)] {
        let cmd = CreateOperation::new(&world, name, tool, SrcRef::Entity("PLATE".into()), params);
        h.execute(&world, cmd.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let e = model::find_by_name(&world, "C rest").expect("rest op");
    let tp = model::toolpath_of(&world, &e).expect("rest toolpath");
    (tp.path.clone(), tp.warnings.clone(), tp.path.notes.clone())
}

fn bad(w: &[Warning]) -> Vec<&Warning> {
    w.iter().filter(|w| matches!(w, Warning::Crossing { .. } | Warning::Gouge { .. })).collect()
}

/// The 3.175 mm rest pass with a helix entry. At stepdown 0.635, before
/// the fix it was held for 4 crossings: its first rest-level ramp, in air
/// over the channel between the 15 x 12 boss and the raised "A", crossed
/// the short side legs of the rough levels' ramps 0.26 to 0.32 mm above
/// or below them at the meeting point.
fn rest_pass_is_clean(strategy: PocketStrategy, stepdown: f64) {
    let rest = pocket(0.3, stepdown, 0.0, 0.0, strategy, 3.175, true);
    let (path, warns, notes) = run(rest);
    assert!(path.moves.len() > 1000, "{strategy:?}: the rest pass cuts ({} moves)", path.moves.len());
    let found = bad(&warns);
    assert!(
        found.is_empty(),
        "{strategy:?} at stepdown {stepdown}: {} crossing/gouge findings on {} moves, first {:#?}; notes {:?}",
        found.len(),
        path.moves.len(),
        found.iter().take(5).map(|w| (w, with_moves(&path, w))).collect::<Vec<_>>(),
        notes
    );
}

/// The two moves of a crossing, each with the move before it (its start).
fn with_moves(path: &Toolpath, w: &Warning) -> Vec<String> {
    let Warning::Crossing { moves } = w else { return Vec::new() };
    moves.iter().map(|&i| format!("{i}: {:?} -> {:?}", path.moves.get(i.wrapping_sub(1)), path.moves.get(i))).collect()
}

#[test]
fn offset_rings_rest_pass_on_the_plate_never_crosses_or_gouges() {
    rest_pass_is_clean(PocketStrategy::OffsetRings, 0.635);
}

/// The same pass at stepdown 0.508, which an early survey of the issue
/// read with 3 crossings and the current laws and planner read with none.
#[test]
fn offset_rings_rest_pass_at_a_fine_stepdown_never_crosses_or_gouges() {
    rest_pass_is_clean(PocketStrategy::OffsetRings, 0.508);
}

#[test]
#[ignore = "heavy lane (#7122 rest crossing): the adaptive rest pass over the plate exceeds its 60 s debug budget (~80 s) - run with --release -- --ignored"]
fn adaptive_rest_pass_on_the_plate_never_crosses_or_gouges() {
    rest_pass_is_clean(PocketStrategy::Adaptive, 0.635);
}
