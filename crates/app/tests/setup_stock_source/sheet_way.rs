//! #8682 over #8770: the STOCK section has the block that the simulation comes to on its
//! way, also through a setup with no operation. Each number is worked out by hand here,
//! and a table compares each sheet with the simulation.
//! Provenance: our own fixtures over plain re-clamp practice.

use super::sheet_oracle::{WIDE, probe};
use super::*;

fn plate(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

fn turn(deg: [f64; 3]) -> Location {
    let [x, y, z] = deg.map(f64::to_radians);
    Location { rot: quat_from_euler(x, y, z), ..Default::default() }
}

/// What Setup2 stands on, often in a program that has no operation there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Second {
    /// Nothing is picked or set: the copy that `CreateSetup` made.
    Copy,
    /// "Its own stock", with a block that the user set, `dx`, `dy`, `dz`.
    Own([f64; 3]),
    /// What Setup1 leaves.
    Taken,
}

/// The operations: a Face 1 mm into the block of that setup, or a touch.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    Cut(&'static str),
    Touch(&'static str),
}

fn add(world: &World, h: &mut History, at: &At) -> Option<()> {
    let (setup, name) = match *at {
        At::Cut(s) => (s, format!("Cut{s}")),
        At::Touch(s) => (s, format!("Touch{s}")),
    };
    h.execute(world, ActivateSetup::new(world, Some(setup)).ok()?);
    let (tool, params) = match at {
        At::Touch(_) => ("PROBE-4", probe()),
        At::Cut(_) => {
            let z = setup_stock::effective_stock_aabb(world, Some(setup))?.max.z - 1.0;
            let mut params = face(z);
            if let OpParams::Face { clearance_z, .. } = &mut params {
                *clearance_z = Height::fixed(z + 40.0);
            }
            (WIDE, params)
        }
    };
    h.execute(world, CreateOperation::new(world, &name, tool, SrcRef::Stock, params).ok()?);
    h.execute(world, GenerateOperation::new(world, &name).ok()?);
    Some(())
}

/// Setup1 on PLATE (90 x 70 x 20, Z -2 to 18), Setup2 with `second`, turned by `t2`;
/// Setup3 takes the stock, turned by `t3`. Then Setup1 gets `later`, and then come the
/// operations. `None`: the application refuses to make it.
fn job(second: Second, t2: [f64; 3], t3: [f64; 3], later: Option<StockShape>, ops: &[At]) -> Option<(World, History)> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, PLATE, at).expect("stock"));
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
    }
    let source = |h: &mut History, setup: &str, s: StockSource| {
        // The command refuses the source that a setup has already.
        if setup_stock::effective(&world, setup) != Some(s) {
            h.execute(&world, SetSetupStockSource::new(&world, setup, s).ok()?);
        }
        Some(())
    };
    match second {
        Second::Copy => {}
        Second::Taken => source(&mut h, "Setup2", StockSource::FromPrevious)?,
        Second::Own([dx, dy, dz]) => {
            source(&mut h, "Setup2", StockSource::Own)?;
            put(&world, &mut h, "Setup2", plate(dx, dy, dz), 10.0);
        }
    }
    source(&mut h, "Setup3", StockSource::FromPrevious)?;
    if let Some(shape) = later {
        put(&world, &mut h, "Setup1", shape, 10.0);
    }
    for op in ops {
        add(&world, &mut h, op)?;
    }
    Some((world, h))
}

const CUT1: At = At::Cut("Setup1");
const FLAT: [f64; 3] = [0.0; 3];
const SIDE: [f64; 3] = [90.0, 0.0, 0.0];
const ROUND: [f64; 3] = [0.0, 0.0, 90.0];
const LEANS: [f64; 3] = [0.0, 0.0, 30.0];
const LOW: Second = Second::Own([60.0, 40.0, 15.0]);

fn sheet(second: Second, t2: [f64; 3], t3: [f64; 3], later: Option<StockShape>, ops: &[At]) -> (World, String) {
    let (world, _) = job(second, t2, t3, later, ops).expect("made");
    let stock = stock_of(&world, "Setup3");
    println!("{second:?} {t2:?} {t3:?} {ops:?}\n{stock}");
    (world, stock)
}

/// The ends are `real` within the figure that the sheet says, which is `most` or less.
fn within(stock: &str, real: [f64; 6], most: f64) -> f64 {
    let (tol, ends) = (numbers(stock, "these numbers")[0], numbers(stock, "incoming min"));
    assert!(tol <= most && (0..6).all(|k| near(ends[k], real[k], tol)), "{real:?} within {tol}: {stock}");
    tol
}

/// The same hold: the simulation keeps the plate of Setup1, and takes off what stands
/// higher than the block of Setup2, over that block.
#[test]
fn a_block_of_its_own_in_the_same_hold_lowers_what_comes_in() {
    let (_, stock) = sheet(Second::Own([90.0, 70.0, 15.0]), FLAT, FLAT, None, &[CUT1]);
    reads(&stock, "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 13.0]);
    // A smaller one: a rim of Setup1 stays, 17 high.
    let (_, stock) = sheet(Second::Own([60.0, 40.0, 15.0]), FLAT, FLAT, None, &[CUT1]);
    reads(&stock, "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 17.0]);
    let volume = numbers(&stock, "incoming min")[6];
    let real = 90.0 * 70.0 * 19.0 - 60.0 * 40.0 * 4.0;
    assert!(near(volume, real, 0.02 * real), "{volume} for {real}: {stock}");
    assert!(stock.contains("the block of Setup1: a box") && stock.contains("of the block of Setup2 only the top counts"), "{stock}");
}

/// A different hold: it is a new block, and the cut in Setup1 is not in it.
#[test]
fn a_block_of_its_own_in_a_different_hold_is_what_comes_in() {
    for (t2, t3) in [(ROUND, ROUND), (SIDE, SIDE), (ROUND, FLAT)] {
        let (_, stock) = sheet(Second::Own([60.0, 40.0, 15.0]), t2, t3, None, &[CUT1]);
        let (lo, hi) = if t3 == t2 {
            ([-20.0, -20.0, -2.0], [40.0, 20.0, 13.0])
        } else {
            // Turned back by 90 degrees about Z.
            ([-20.0, -40.0, -2.0], [20.0, 20.0, 13.0])
        };
        reads(&stock, "uncut    min", lo, hi);
        assert!(stock.contains("the block of Setup2: a box") && !stock.contains("not known") && !stock.contains("Setup1"), "{stock}");
    }
}

/// A copy that nobody set, in the same hold, is still passed by.
#[test]
fn a_copy_that_nobody_set_is_not_counted() {
    let (_, stock) = sheet(Second::Copy, FLAT, FLAT, Some(plate(96.0, 70.0, 20.0)), &[CUT1]);
    reads(&stock, "incoming min", [-38.0, -35.0, -2.0], [58.0, 35.0, 17.0]);
    assert!(stock.contains("the block of Setup1: a box") && stock.contains("the block of Setup2 is not counted"), "{stock}");
    // Right copies, set or not, give no word.
    for second in [Second::Copy, Second::Own([90.0, 70.0, 20.0])] {
        let (_, stock) = sheet(second, FLAT, FLAT, None, &[CUT1]);
        reads(&stock, "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 17.0]);
        assert!(!stock.contains("not counted") && !stock.contains("only the top"), "{stock}");
    }
    // Nor does a right copy that a cut in Setup2 makes the simulation read.
    let (_, stock) = sheet(Second::Copy, FLAT, FLAT, None, &[CUT1, At::Cut("Setup2")]);
    assert!(stock.contains("incoming min") && !stock.contains("only the top"), "{stock}");
}

/// An old copy in Setup2, where the first cut is: the simulation starts on the plate that
/// Setup1 has now, smaller or larger.
#[test]
fn the_simulation_starts_on_the_block_of_now_and_the_sheet_too() {
    for (dx, dz) in [(80.0, 19.0), (96.0, 25.0)] {
        let (_, stock) = sheet(Second::Taken, FLAT, FLAT, Some(plate(dx, 70.0, dz)), &[At::Cut("Setup2")]);
        reads(&stock, "incoming min", [10.0 - 0.5 * dx, -35.0, -2.0], [10.0 + 0.5 * dx, 35.0, dz - 3.0]);
        assert!(stock.contains("the block of Setup1: a box") && !stock.contains("not known"), "{stock}");
    }
    // Setup2 lies on its side, and the block is read again there: that is said.
    let (_, stock) = sheet(Second::Taken, SIDE, SIDE, Some(plate(96.0, 70.0, 20.0)), &[At::Cut("Setup2")]);
    assert!(stock.contains("incoming min") && stock.contains("known to"), "{stock}");
    // Changed after the cut: the path is old, and only the block is known.
    let (world, mut h) = job(Second::Taken, FLAT, FLAT, None, &[At::Cut("Setup2")]).expect("made");
    put(&world, &mut h, "Setup1", plate(90.0, 70.0, 25.0), 10.0);
    let stock = stock_of(&world, "Setup3");
    assert!(stock.contains("incoming not known"), "{stock}");
    reads(&stock, "uncut    min", [-35.0, -35.0, -2.0], [55.0, 35.0, 23.0]);
}

/// The copy of Setup3 is old, so the way goes through Setup2, which lies on its side:
/// the cut top is read to a grid cell there, and the sheet says so.
#[test]
fn a_top_that_was_read_on_its_side_is_known_to_a_cell_only() {
    let (world, stock) = sheet(Second::Copy, SIDE, FLAT, Some(plate(96.0, 70.0, 20.0)), &[CUT1]);
    let tol = within(&stock, [-38.0, -35.0, -2.0, 58.0, 35.0, 17.0], 5.0);
    // Onto its side and back: a cell and a half, two times.
    let cell = incoming_body(&world, "Setup3").expect("known").dex.cell;
    assert!(near(tol, 3.0 * cell, 1e-3), "{tol} for a cell of {cell}");
}

/// Nothing is cut, and a setup before has a touch. A lower block is known. For a higher
/// one the simulation and the heights of the setup disagree: no size at all.
#[test]
fn an_uncut_block_that_the_simulation_does_not_read_has_no_size() {
    let touch = [At::Touch("Setup1")];
    let (_, stock) = sheet(Second::Own([90.0, 70.0, 15.0]), FLAT, FLAT, None, &touch);
    reads(&stock, "incoming min", [-35.0, -35.0, -2.0], [55.0, 35.0, 13.0]);
    // Turned by 30 degrees: the simulation has a hull, and it is that same block.
    let (_, stock) = sheet(Second::Own([90.0, 70.0, 15.0]), FLAT, LEANS, None, &touch);
    let (s, c) = 30f64.to_radians().sin_cos();
    let real = [-35.0 * (c + s), -35.0 * (c + s), -2.0, 55.0 * c + 35.0 * s, 55.0 * s + 35.0 * c, 13.0];
    within(&stock, real, 0.15);
    let high = Second::Own([90.0, 70.0, 25.0]);
    for (second, t3, later) in [(high, FLAT, None), (high, LEANS, None), (LOW, LEANS, None), (Second::Copy, FLAT, Some(plate(90.0, 70.0, 25.0)))] {
        let (_, stock) = sheet(second, FLAT, t3, later, &touch);
        assert!(stock.contains("incoming not known: nothing is cut yet") && !stock.contains("box ") && !stock.contains(" min"), "{stock}");
    }
    // The same when the touch is old, and the simulation refuses.
    let (world, mut h) = job(Second::Own([90.0, 70.0, 25.0]), FLAT, FLAT, None, &touch).expect("made");
    put(&world, &mut h, "Setup1", plate(90.0, 70.0, 21.0), 10.0);
    let stock = stock_of(&world, "Setup3");
    assert!(stock.contains("incoming not known: TouchSetup1") && !stock.contains("box "), "{stock}");
    // The same room, and less of it: a bar in Setup2, and a square plate in Setup1.
    let (world, mut h) = job(LOW, FLAT, FLAT, Some(plate(90.0, 90.0, 20.0)), &[]).expect("made");
    put(&world, &mut h, "Setup2", BAR, 10.0);
    add(&world, &mut h, &touch[0]).expect("a touch");
    let stock = stock_of(&world, "Setup3");
    assert!(stock.contains("incoming not known: nothing is cut yet") && !stock.contains("box "), "{stock}");
    // The first cut is after Setup3: the simulation comes there from Setup1.
    let (world, mut h) = job(Second::Own([90.0, 70.0, 25.0]), FLAT, FLAT, None, &[]).expect("made");
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup4"));
    add(&world, &mut h, &At::Cut("Setup4")).expect("a cut");
    let stock = stock_of(&world, "Setup3");
    assert!(stock.contains("incoming not known: nothing is cut yet") && !stock.contains("box "), "{stock}");
    // With no operation at all the setup stands on its block.
    let (_, stock) = sheet(Second::Own([90.0, 70.0, 25.0]), FLAT, FLAT, None, &[]);
    reads(&stock, "uncut    min", [-35.0, -35.0, -2.0], [55.0, 35.0, 23.0]);
}

/// A torch cut in Setup1 stays in the plate, also below a lower block of Setup2. It is
/// not in a new block.
#[test]
fn a_left_out_cut_is_said_for_the_block_that_it_is_in() {
    let with_second = [CUT1, At::Cut("Setup2")];
    for (t2, ops, said) in [(FLAT, &[CUT1][..], true), (FLAT, &with_second, true), (ROUND, &[CUT1], false)] {
        let (world, mut h) = job(Second::Own([90.0, 70.0, 15.0]), t2, t2, None, ops).expect("made");
        h.execute(&world, AddTool::new(&world, "TORCH", camcraft_app::tools::torch_tool(1.5)).expect("torch"));
        let e = camcraft_app::model::find_by_name(&world, "CutSetup1").expect("cut");
        let mut op = camcraft_app::model::operation_of(&world, &e).expect("operation");
        op.tool = "TORCH".into();
        e.entity_view(&world).set(op);
        let stock = stock_of(&world, "Setup3");
        assert_eq!(stock.contains("incoming not known: 'CutSetup1' cuts the block"), said, "{t2:?}: {stock}");
    }
}

/// A suppressed cut is not in the program, so it is not in the block.
#[test]
fn a_suppressed_cut_in_the_same_hold_is_not_counted() {
    for (high, own) in [(20.0, true), (15.0, true), (20.0, false)] {
        let second = if own { Second::Own([90.0, 70.0, high]) } else { Second::Copy };
        for ops in [&[CUT1][..], &[CUT1, At::Touch("Setup1")]] {
            let (world, _) = job(second, FLAT, FLAT, None, ops).expect("made");
            let e = camcraft_app::model::find_by_name(&world, "CutSetup1").expect("cut");
            let mut op = camcraft_app::model::operation_of(&world, &e).expect("operation");
            op.suppressed = true;
            e.entity_view(&world).set(op);
            let stock = stock_of(&world, "Setup3");
            let word = if stock.contains("incoming min") { "incoming min" } else { "uncut    min" };
            reads(&stock, word, [-35.0, -35.0, -2.0], [55.0, 35.0, high - 2.0]);
            assert!(!stock.contains("not known"), "{stock}");
        }
    }
}

/// Setup1 is on another machine, and its cut does not come over: the simulation refuses
/// that, and the sheet has the refusal and the uncut block of Setup2.
#[test]
fn a_cut_on_another_machine_is_refused_by_name() {
    for (second, high) in [(Second::Own([90.0, 70.0, 15.0]), 15.0), (Second::Own([90.0, 70.0, 25.0]), 25.0), (Second::Copy, 20.0)] {
        let (world, mut h) = job(second, FLAT, FLAT, None, &[]).expect("made");
        h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770M").expect("a machine"));
        add(&world, &mut h, &CUT1).expect("a cut");
        let stock = stock_of(&world, "Setup3");
        assert!(stock.contains("incoming not known: ") && stock.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{second:?}: {stock}");
        reads(&stock, "uncut    min", [-35.0, -35.0, -2.0], [55.0, 35.0, high - 2.0]);
        assert!(stock.contains("the block of Setup2: a box") && !stock.contains("the block of Setup1"), "{second:?}: {stock}");
    }
}

/// Is the sheet of `setup` what the simulation says? `true`: with a number.
fn agrees(world: &World, setup: &str) -> Result<bool, String> {
    let stock = stock_of(world, setup);
    let has = |w: &str| stock.lines().any(|l| l.trim_start().starts_with(w));
    let body = incoming_body(world, setup);
    let real = setup_stock::incoming(world, setup);
    let word = if has("incoming min") { "incoming min" } else { "uncut    min" };
    let off = |ends: &[f64], i: &setup_stock::Incoming, tol: f64| {
        (0..3).any(|k| !near(ends[k], i.min[k], tol) || !near(ends[k + 3], i.max[k], tol))
    };
    if has("incoming not known") {
        return match (&real, has("uncut    min")) {
            (Err(_), _) => Ok(false),
            // A size beside a simulation that has one: only with its reason.
            (Ok(_), true) if stock.contains("only a hull") || stock.contains("exactly after this turn") => Ok(false),
            (Ok(i), false) if stock.contains("nothing is cut yet") => {
                let b = setup_stock::effective_stock_aabb(world, Some(setup)).ok_or("no block")?;
                let block = [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
                if off(&block, i, 0.1) { Ok(false) } else { Err(format!("known, and it is not said: {i:?}\n{stock}")) }
            }
            _ => Err(format!("known, and it is not said: {real:?}\n{stock}")),
        };
    }
    if !has(word) {
        return Err(format!("no box and no word\n{stock}"));
    }
    let (Ok(i), Ok(body)) = (&real, &body) else {
        // The whole block needs no simulation.
        return if word == "uncut    min" { Ok(true) } else { Err(format!("a number, and {real:?}\n{stock}")) };
    };
    let tol = if has("these numbers") { numbers(&stock, "these numbers")[0] } else { 0.0 };
    // The grid reads the side of a turned block to a cell and a half.
    let grid = 1.5 * body.dex.cell + 2e-3;
    if off(&numbers(&stock, word), i, tol.max(grid)) {
        return Err(format!("the simulation has {i:?}\n{stock}"));
    }
    Ok(true)
}

/// (sheets with a number, sheets that say it is not known, documents that are refused).
fn table(seconds: &[Second], turns: &[[[f64; 3]; 2]], laters: &[Option<StockShape>], programs: &[&[At]]) -> (usize, usize, usize) {
    let (mut right, mut said, mut refused, mut wrong) = (0, 0, 0, Vec::new());
    for second in seconds {
        for [t2, t3] in turns {
            for later in laters {
                for ops in programs {
                    let Some((world, _)) = job(*second, *t2, *t3, later.clone(), ops) else {
                        refused += 1;
                        continue;
                    };
                    for setup in ["Setup2", "Setup3"] {
                        if setup_stock::effective(&world, setup) != Some(StockSource::FromPrevious) {
                            continue;
                        }
                        match agrees(&world, setup) {
                            Ok(true) => right += 1,
                            Ok(false) => said += 1,
                            Err(why) => wrong.push(format!("{second:?} {t2:?} {t3:?} {later:?} {ops:?} {setup}: {why}")),
                        }
                    }
                }
            }
        }
    }
    println!("ORACLE way: right {right}, not known {said}, refused {refused}, wrong {}", wrong.len());
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
    (right, said, refused)
}

const EACH: [Second; 6] =
    [Second::Copy, Second::Taken, LOW, Second::Own([90.0, 70.0, 15.0]), Second::Own([90.0, 70.0, 20.0]), Second::Own([90.0, 70.0, 25.0])];

fn laters() -> [Option<StockShape>; 3] {
    [None, Some(plate(80.0, 70.0, 19.0)), Some(plate(96.0, 70.0, 25.0))]
}

#[test]
fn the_sheet_and_the_simulation_have_one_way() {
    let (right, ..) = table(&[Second::Copy, LOW], &[[FLAT, FLAT], [ROUND, FLAT]], &[None, Some(plate(96.0, 70.0, 25.0))], &[&[CUT1]]);
    assert!(right >= 8, "{right} with a number");
    // Nothing is cut, and the last setup leans: the simulation has only hulls.
    table(&EACH, &[[FLAT, LEANS]], &laters(), &[&[At::Touch("Setup1")]]);
}

#[test]
#[ignore = "heavy lane (#8682): 1000 jobs with their simulations exceed the 60 s debug budget - run with --release -- --ignored"]
fn the_sheet_and_the_simulation_have_one_way_in_each_document() {
    const FLIP: [f64; 3] = [180.0, 0.0, 0.0];
    let turns: Vec<_> = [FLAT, FLIP, SIDE, ROUND, LEANS].into_iter().flat_map(|t| [[t, t], [t, FLAT], [FLAT, t]]).skip(2).collect();
    let (two, three, touch) = (At::Cut("Setup2"), At::Cut("Setup3"), At::Touch("Setup1"));
    let (right, said, _) = table(&EACH, &turns, &laters(), &[&[], &[CUT1], &[two], &[three], &[CUT1, two], &[CUT1, three], &[touch]]);
    assert!(right > said, "right {right}, not known {said}");
}
