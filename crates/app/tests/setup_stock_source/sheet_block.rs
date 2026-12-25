//! #8682: the STOCK section of a setup that takes over the stock has the block that
//! comes in, in the frame of that setup, and never the old copy.
//! Provenance: our own fixtures over plain re-clamp practice.

use super::*;

use camcraft_app::geometry::quat_from_euler;

#[path = "sheet_oracle.rs"]
mod sheet_oracle;
#[path = "sheet_way.rs"]
mod sheet_way;

const PLATE: StockShape = StockShape::Box { dx: 90.0, dy: 70.0, dz: 20.0 };
const BAR: StockShape = StockShape::Cylinder { diameter: 90.0, height: 20.0 };

fn put(world: &World, h: &mut History, setup: &str, shape: StockShape, x: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    let at = Location { pos: Point3::new(x, 0.0, -2.0), ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

/// Setup1 on `shape`, with a Face when `cut`; Setup2 is made from it, turned by `deg`
/// and takes the stock over.
///
/// A bar is set after the turn: the copy of Setup2 refuses to lie on its side.
fn turned(shape: StockShape, deg: [f64; 3], cut: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 16.0))));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, PLATE, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if deg != [0.0; 3] {
        let [x, y, z] = deg.map(f64::to_radians);
        let to = Location { rot: quat_from_euler(x, y, z), ..Default::default() };
        h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(to)).expect("turn"));
    }
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        pick(&world, &mut h, StockSource::FromPrevious);
    }
    if shape != PLATE {
        put(&world, &mut h, "Setup1", shape, 10.0);
    }
    if cut {
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        add_face(&world, &mut h, "Face1", 17.5);
    }
    (world, h)
}

fn stock_of(world: &World, setup: &str) -> String {
    let sheet = camcraft_app::setup_sheet::render(world, Some(setup)).expect("sheet");
    sheet.split("STOCK\n").nth(1).and_then(|s| s.split("\n\n").next()).expect("a stock section").to_owned()
}

/// The numbers of the one line of `stock` that starts with `word`.
fn numbers(stock: &str, word: &str) -> Vec<f64> {
    let lines: Vec<&str> = stock.lines().filter(|l| l.trim_start().starts_with(word)).collect();
    assert_eq!(lines.len(), 1, "one line '{word}': {stock}");
    lines[0].split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|t| t.parse().ok()).collect()
}

/// The box line and the ends agree with each other and with `lo` and `hi`.
fn reads(stock: &str, ends: &str, lo: [f64; 3], hi: [f64; 3]) {
    let (size, ends) = (numbers(stock, "box "), numbers(stock, ends));
    for k in 0..3 {
        let ok = near(size[k], hi[k] - lo[k], 2e-3) && near(ends[k], lo[k], 1e-3) && near(ends[k + 3], hi[k], 1e-3);
        assert!(ok, "axis {k}, {lo:?} to {hi:?}: {stock}");
    }
}

/// The size alone, for a block that is not square: nothing is old here, only the turn.
#[test]
fn a_turned_setup_has_the_sizes_of_the_block_as_it_lies_there() {
    let mut wrong = Vec::new();
    for (deg, size) in [
        ([-90.0, 0.0, 0.0], "X 90.000  Y 20.000  Z 70.000"),
        ([0.0, 0.0, 90.0], "X 70.000  Y 90.000  Z 20.000"),
        ([180.0, 0.0, 0.0], "X 90.000  Y 70.000  Z 20.000"),
    ] {
        let stock = stock_of(&turned(PLATE, deg, false).0, "Setup2");
        if !stock.contains(size) {
            wrong.push(format!("{deg:?}, not {size}: {stock}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_number_is_in_the_frame_of_the_setup_of_the_sheet() {
    for shape in [PLATE, BAR] {
        for deg in [[0.0; 3], [-90.0, 0.0, 0.0], [0.0, 90.0, 0.0], [0.0, 0.0, 90.0], [180.0, 0.0, 0.0]] {
            for cut in [false, true] {
                let (world, _) = turned(shape.clone(), deg, cut);
                let stock = stock_of(&world, "Setup2");
                let b = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("carried");
                let (lo, hi) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
                if cut {
                    let i = setup_stock::incoming(&world, "Setup2").expect("known");
                    reads(&stock, "incoming min", i.min, i.max);
                    // The Face takes 0.5 off one side; nothing else moves.
                    let off: f64 = (0..3).map(|k| (i.min[k] - lo[k]).abs() + (i.max[k] - hi[k]).abs()).sum();
                    assert!(near(off, 0.5, 0.01), "{deg:?}: {i:?} in {b:?}");
                } else {
                    reads(&stock, "uncut    min", lo, hi);
                }
                assert!(stock.contains("the block of Setup1") && !stock.contains("leans"), "{deg:?}: {stock}");
                assert!(!stock.contains("placed") && !stock.contains("Setup2/Stock"), "{deg:?}: {stock}");
                if shape == BAR {
                    let along = if deg[0] == -90.0 { "Y" } else if deg[1] == 90.0 { "X" } else { "Z" };
                    assert!(stock.contains(&format!("DIA 90.000  LENGTH 20.000 along {along}")), "{deg:?}: {stock}");
                }
            }
        }
    }
}

/// A bar DIA 90 x 20 in the middle; Setup2 is turned by `deg` about its axis.
fn middle_bar(deg: f64) -> World {
    let (world, mut h) = turned(PLATE, [0.0, 0.0, deg], false);
    put(&world, &mut h, "Setup1", BAR, 0.0);
    world
}

/// A box that leans in Setup1, and Setup2 turns it back: 90 x 70 again.
#[test]
fn a_block_that_is_turned_back_has_its_own_size() {
    let (world, mut h) = turned(PLATE, [0.0, 0.0, -30.0], false);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: quat_from_euler(0.0, 0.0, 30f64.to_radians()) };
    h.execute(&world, SetStock::new(&world, PLATE, at).expect("stock"));
    let stock = stock_of(&world, "Setup2");
    reads(&stock, "uncut    min", [-45.0, -35.0, -2.0], [45.0, 35.0, 18.0]);
    assert!(!stock.contains("leans"), "{stock}");
}

/// Setup1 is empty, Setup2 faces to Z 17, Setup3 takes that over (review of #8683).
/// With an old copy in Setup2 the simulation starts on the block of Setup1 (#8770); the
/// Face is old then, and the sheet says so.
#[test]
fn a_cut_in_the_second_setup_is_on_the_sheet_of_the_third() {
    let (world, mut h) = turned(PLATE, [0.0; 3], false);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    add_face(&world, &mut h, "Face2", 17.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("takes it over"));
    let stock = stock_of(&world, "Setup3");
    reads(&stock, "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 17.0]);
    put(&world, &mut h, "Setup1", StockShape::Box { dx: 90.0, dy: 70.0, dz: 25.0 }, 10.0);
    let stock = stock_of(&world, "Setup3");
    assert!(stock.contains("incoming not known") && !stock.contains("reads the copy"), "{stock}");
    reads(&stock, "uncut    min", [-35.0, -35.0, -2.0], [55.0, 35.0, 23.0]);
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("again"));
    reads(&stock_of(&world, "Setup3"), "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 17.0]);
}

/// A cut that the simulation leaves out (a torch, a wire, a jet) is not passed over.
#[test]
fn a_cut_that_the_simulation_leaves_out_is_said() {
    let (world, mut h) = turned(PLATE, [0.0; 3], true);
    h.execute(&world, AddTool::new(&world, "TORCH", camcraft_app::tools::torch_tool(1.5)).expect("torch"));
    let e = camcraft_app::model::find_by_name(&world, "Face1").expect("Face1");
    let mut op = camcraft_app::model::operation_of(&world, &e).expect("operation");
    op.tool = "TORCH".into();
    e.entity_view(&world).set(op);
    let stock = stock_of(&world, "Setup2");
    assert!(stock.contains("incoming not known: 'Face1' cuts the block") && stock.contains("uncut    min"), "{stock}");
}

/// A block that leans has no square box in the setup: the sheet says what the box is.
#[test]
fn a_block_that_leans_says_that_its_box_is_the_room_it_takes() {
    for (shape, deg, leans) in [
        (PLATE, [0.0, 0.0, 30.0], true),
        (PLATE, [30.0, 0.0, 0.0], true),
    ] {
        let (world, _) = turned(shape.clone(), deg, false);
        let stock = stock_of(&world, "Setup2");
        let b = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("carried");
        reads(&stock, "uncut    min", [b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
        assert_eq!(stock.contains("the block leans in this setup"), leans, "{shape:?} {deg:?}: {stock}");
    }
    // A bar: turned about its own axis it is as wide as before (review of #8683).
    for deg in [30.0, 45.0] {
        let world = middle_bar(deg);
        let stock = stock_of(&world, "Setup2");
        reads(&stock, "uncut    min", [-45.0, -45.0, -2.0], [45.0, 45.0, 18.0]);
        assert!(!stock.contains("leans") && stock.contains("DIA 90.000  LENGTH 20.000 along Z"), "{stock}");
    }
}

/// The bar DIA 90, Z -2 to 18 round X 10, turned about X or Y. Each point of its two
/// rims is written out here: 45 is the radius, and -2 and 18 are the ends of the axis.
#[test]
fn a_bar_that_is_turned_about_x_or_y_takes_the_room_of_its_two_rims() {
    for deg in [30.0, 45.0, 90.0] {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let about_x = ([-35.0, -45.0 * c - 18.0 * s, -45.0 * s - 2.0 * c], [55.0, 45.0 * c + 2.0 * s, 45.0 * s + 18.0 * c]);
        let about_y = ([-35.0 * c - 2.0 * s, -45.0, -55.0 * s - 2.0 * c], [55.0 * c + 18.0 * s, 45.0, 35.0 * s + 18.0 * c]);
        for (turn, (lo, hi), axis) in [([deg, 0.0, 0.0], about_x, "Y"), ([0.0, deg, 0.0], about_y, "X")] {
            let stock = stock_of(&turned(BAR, turn, false).0, "Setup2");
            reads(&stock, "uncut    min", lo, hi);
            let square = deg == 90.0;
            assert_eq!(stock.contains(&format!("LENGTH 20.000 along {axis}")), square, "{turn:?}: {stock}");
            assert_eq!(stock.contains("leans"), !square, "{turn:?}: {stock}");
        }
    }
}

/// The block of Setup1 is corrected after Setup2 got its copy of 20 high.
#[test]
fn the_sheet_has_the_block_that_is_taken_over_and_not_the_old_copy() {
    let high = |dz: f64| StockShape::Box { dx: 90.0, dy: 70.0, dz };
    for dz in [19.0, 25.0] {
        // The Face is old after the change: what comes in is not known then.
        // With no operation at all, and with one in Setup2 only (#8681), too.
        for (cut, second) in [(true, false), (false, false), (false, true)] {
            let (world, mut h) = turned(PLATE, [0.0; 3], cut);
            put(&world, &mut h, "Setup1", high(dz), 10.0);
            if second {
                h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
                add_face(&world, &mut h, "Face2", 16.5);
            }
            reads(&stock_of(&world, "Setup2"), "uncut    min", [-35.0, -35.0, -2.0], [55.0, 35.0, dz - 2.0]);
        }
    }
    // A setup that starts from its own stock has that stock on its sheet, as before.
    let (world, mut h) = turned(PLATE, [0.0; 3], false);
    pick(&world, &mut h, StockSource::Own);
    put(&world, &mut h, "Setup1", high(19.0), 10.0);
    let own = stock_of(&world, "Setup2");
    assert!(own.contains("entity   Setup2/Stock\n") && own.contains("Z 20.000") && own.contains("placed at"), "{own}");
}

/// An empty setup between, with an own older block: the simulation reads its top, and the
/// sheet has the box of the simulation and says what it took from that block.
#[test]
fn an_empty_setup_between_has_its_block_read_as_the_simulation_does() {
    let small = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let (world, mut h) = turned(PLATE, [0.0; 3], true);
    pick(&world, &mut h, StockSource::Own);
    put(&world, &mut h, "Setup2", small, 10.0);
    put(&world, &mut h, "Setup1", StockShape::Box { dx: 90.0, dy: 70.0, dz: 21.0 }, 10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup3"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup3", AlignPreset::FlipX).expect("flip"));
    let old = stock_of(&world, "Setup3");
    assert!(old.contains("incoming not known: Face1"), "the Face is old: {old}");
    reads(&old, "uncut    min", [-35.0, -35.0, -3.0], [55.0, 35.0, 18.0]);
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("again"));
    let i = setup_stock::incoming(&world, "Setup3").expect("known");
    let stock = stock_of(&world, "Setup3");
    reads(&stock, "incoming min", i.min, i.max);
    assert!(near(i.max[0] - i.min[0], 90.0, 1e-3) && stock.contains("of the block of Setup2 only the top counts"), "{stock}");
}
