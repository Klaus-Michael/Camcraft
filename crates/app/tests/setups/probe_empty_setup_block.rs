//! #8911: a turned setup with a block of its own and no operation, then a setup
//! in the same hold with another block. What stands there is the lower one, and
//! the setup probe has the height of the simulation.
//! Gate map: covers app::rest::standing_stock and app::stock_sim::route.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::rest::clipped_digest;

/// Setup1 (a block of 20, a Face to 19.5), Setup2 (turned, its own block, no
/// operation), Setup3 (the hold of Setup2, its own block), and Setup4 in the
/// same hold when `source4` is given. The probe is in the last setup.
struct Job {
    block2: [f64; 3],
    /// `None`: the copy of the block of 20 that `CreateSetup` made.
    block3: Option<[f64; 3]>,
    drill3: bool,
    source4: Option<StockSource>,
}

const B20: [f64; 3] = [60.0, 60.0, 20.0];

fn block(world: &World, h: &mut History, setup: &str, [dx, dy, dz]: [f64; 3]) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    box_stock(world, h, dx, dy, dz);
}

impl Job {
    fn last(&self) -> &'static str {
        if self.source4.is_some() { "Setup4" } else { "Setup3" }
    }

    /// The document, with the block of Setup2 still at 20.
    fn before(&self) -> (World, History) {
        let (world, mut h) = two(Some(19.5), StockSource::FromPrevious);
        turned(&world, &mut h, StockSource::Own);
        next(&world, &mut h, "Setup2", "Setup3", None);
        assert_eq!(camcraft_app::setup_stock::effective(&world, "Setup3"), Some(StockSource::Own));
        if let Some(own) = self.block3 {
            block(&world, &mut h, "Setup3", own);
        }
        if self.drill3 {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
            add_tool(&world, &mut h, "DR-0400");
            h.execute(&world, CreateOperation::new(&world, "Drill3", "DR-0400", SrcRef::Stock, one_hole()).expect("drill"));
        }
        if let Some(source) = self.source4 {
            next(&world, &mut h, "Setup3", "Setup4", Some(source));
        }
        h.execute(&world, SetSetupWorkOffset::new(&world, self.last(), Some(2)).expect("G56"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some(self.last()), true).expect("the probe"));
        (world, h)
    }

    fn make(&self) -> (World, History) {
        let (world, mut h) = self.before();
        block(&world, &mut h, "Setup2", self.block2);
        (world, h)
    }

    /// The height that the post expects.
    fn probe(&self, world: &World, h: &mut History) -> Result<f64, String> {
        if self.drill3 {
            h.execute(world, GenerateOperation::new(world, "Drill3").map_err(|e| e.to_string())?);
        }
        expects(world, h)
    }
}

fn high(dz: f64) -> [f64; 3] {
    [60.0, 60.0, dz]
}

/// The four rows of the issue, and the same with the higher block in Setup2: a
/// copy that is smaller than the block it was made of holds the post by name.
#[test]
fn the_probe_has_the_height_of_the_simulation_behind_an_empty_setup() {
    let mut bad = Vec::new();
    for (dz, real) in [(15.0, 15.0), (25.0, 20.0)] {
        for source4 in [StockSource::Own, StockSource::FromPrevious] {
            for block3 in [None, Some(B20)] {
                let job = Job { block2: high(dz), block3, drill3: true, source4: Some(source4) };
                let (world, mut h) = job.make();
                let (probe, sim) = (job.probe(&world, &mut h), top(&world, "Setup4"));
                let as_expected = match &probe {
                    Err(why) => dz > 20.0 && block3.is_none() && why.contains("setup 'Setup3' starts from its own stock, a copy of the stock of setup 'Setup2'"),
                    Ok(z) => *z == real && !(dz > 20.0 && block3.is_none()),
                };
                if !as_expected || (sim - real).abs() > 1e-6 {
                    bad.push(format!("Setup2 {dz}, Setup3 {block3:?}, Setup4 {source4:?}: probe {probe:?}, simulation {sim}, real {real}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The same fault with no cut in the new block at all.
#[test]
fn no_cut_is_necessary_for_the_lower_block_to_stand() {
    let mut bad = Vec::new();
    for source4 in [None, Some(StockSource::Own), Some(StockSource::FromPrevious)] {
        for block3 in [None, Some(B20)] {
            let job = Job { block2: high(15.0), block3, drill3: false, source4 };
            let (world, mut h) = job.make();
            let (probe, sim) = (job.probe(&world, &mut h), top(&world, job.last()));
            if probe != Ok(15.0) || (sim - 15.0).abs() > 1e-6 {
                bad.push(format!("Setup3 {block3:?}, Setup4 {source4:?}: probe {probe:?}, simulation {sim}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The block of the empty setup changes after the probe was generated.
#[test]
fn a_changed_block_of_the_empty_setup_makes_the_probe_stale() {
    for (drill3, source4) in [(true, Some(StockSource::Own)), (true, Some(StockSource::FromPrevious)), (false, None), (false, Some(StockSource::FromPrevious))] {
        let job = Job { block2: B20, block3: None, drill3, source4 };
        let (world, mut h) = job.before();
        assert_eq!(job.probe(&world, &mut h), Ok(20.0));
        assert_eq!(status(&world, "ProbeWCS1"), OpStatus::Ok);
        block(&world, &mut h, "Setup2", high(15.0));
        assert_ne!(status(&world, "ProbeWCS1"), OpStatus::Ok, "drill={drill3}, {source4:?}");
        assert_eq!(job.probe(&world, &mut h), Ok(15.0), "drill={drill3}, {source4:?}");
    }
}

/// With equal blocks nothing stands behind the clip but the block itself, so the
/// stamp of such a document has no term of it.
#[test]
fn equal_blocks_add_nothing_to_the_stamp() {
    let job = Job { block2: B20, block3: None, drill3: false, source4: Some(StockSource::Own) };
    let digest = |world: &World| clipped_digest(world, "ProbeWCS1", Some("Setup4"));
    assert_eq!(digest(&job.make().0), None);
    assert!(digest(&Job { block2: high(15.0), ..job }.make().0).is_some());
}

/// The block of Setup2 stands beside the centre. The block of Setup3 adds no
/// material there, so there is nothing to touch.
#[test]
fn a_block_beside_the_centre_gives_no_height_at_the_centre() {
    for drill3 in [true, false] {
        let job = Job { block2: B20, block3: Some(B20), drill3, source4: Some(StockSource::Own) };
        let (world, mut h) = job.before();
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        let at = camcraft_app::schema::Location { pos: Point3::new(-15.0, 0.0, 0.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: 20.0 }, at).expect("a small block"));
        let why = job.probe(&world, &mut h).expect_err("no stock at the centre");
        assert!(why.contains("no stock stands at the probe center"), "drill={drill3}: {why}");
    }
}

/// The tilted cut of Setup1 is in the block that is gone.
#[test]
fn a_tilted_cut_in_the_block_that_is_gone_holds_nothing() {
    let job = Job { block2: high(15.0), block3: None, drill3: true, source4: Some(StockSource::Own) };
    let (world, mut h) = job.make();
    let mut params = face(18.0, 45.0);
    if let OpParams::Face { tilt, .. } = &mut params {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] });
    }
    h.execute(&world, camcraft_app::commands::EditOperationParams::new(&world, "Face1", params).expect("a tilted face"));
    h.execute(&world, GenerateOperation::new(&world, "Drill3").expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("the probe generates"));
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "ProbeWCS1").expect("the probe")).expect("a path");
    assert!(path.path.moves.iter().any(|m| (m.to.z - 15.0).abs() < 1e-6), "the touch at 15");
}

/// `setup` gets a stock from a model: a block of 60 x 60 x `dz`.
fn model_block(world: &World, h: &mut History, setup: &str, dz: f64) {
    let blank = camcraft_app::geometry::cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, dz));
    h.execute(world, ImportModel::from_mesh("blank", blank));
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    h.execute(world, SetStock::new(world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("a stock from a model"));
}

/// Setup3 has a stock from a model. All of it is inside the block of the empty
/// Setup2, so the model is what stands, and its height is the real one.
#[test]
fn a_model_inside_the_block_of_the_empty_setup_has_its_own_height() {
    let mut bad = Vec::new();
    for dz in [15.0, 20.0, 25.0] {
        for source4 in [None, Some(StockSource::Own), Some(StockSource::FromPrevious)] {
            let (world, mut h) = Job { block2: high(dz), block3: None, drill3: false, source4: None }.make();
            model_block(&world, &mut h, "Setup3", 15.0);
            if let Some(source) = source4 {
                h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
                next(&world, &mut h, "Setup3", "Setup4", Some(source));
                h.execute(&world, SetSetupWorkOffset::new(&world, "Setup4", Some(3)).expect("G57"));
                h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("the probe"));
            }
            let probe = expects(&world, &mut h);
            if probe != Ok(15.0) {
                bad.push(format!("Setup2 {dz}, Setup4 {source4:?}: {probe:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The lowest point of the probe path, after the drill and the probe generate.
fn touch(world: &World, h: &mut History) -> Result<f64, String> {
    for name in ["Drill3", "ProbeWCS1"] {
        h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    }
    let path = model::toolpath_of(world, &model::find_by_name(world, "ProbeWCS1").ok_or("no probe")?).ok_or("no path")?;
    Ok(path.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min))
}

/// The model of 15 in Setup3 is what stands, and Setup4 has a block of its own:
/// the lower of the two is real, with a cut in the model and with none. Setup2
/// has a block of 20, or the same model.
#[test]
fn a_block_after_the_model_that_stands_has_the_lower_height() {
    let mut bad = Vec::new();
    for (same_model, drill3) in [(false, false), (false, true), (true, false), (true, true)] {
        for (dz, real) in [(12.0, 12.0), (15.0, 15.0), (20.0, 15.0)] {
            let job = Job { block2: B20, block3: None, drill3, source4: Some(StockSource::Own) };
            let (world, mut h) = job.before();
            if same_model {
                model_block(&world, &mut h, "Setup2", 15.0);
            }
            model_block(&world, &mut h, "Setup3", 15.0);
            block(&world, &mut h, "Setup4", high(dz));
            if drill3 {
                let mut params = one_hole();
                if let OpParams::Drill { holes, .. } = &mut params {
                    holes[0].entry_z = 15.0; // the top of the model
                }
                h.execute(&world, camcraft_app::commands::EditOperationParams::new(&world, "Drill3", params).expect("the hole starts on the model"));
            }
            // The gouge check holds the post of the drill rows, because the blank
            // is a part too. So these rows read the touch of the path.
            let probe = if drill3 { touch(&world, &mut h) } else { job.probe(&world, &mut h) };
            if !probe.as_ref().is_ok_and(|z| (z - real).abs() < 1e-6) {
                bad.push(format!("same model {same_model}, drill {drill3}, Setup4 {dz}: probe {probe:?}, real {real}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A model that is higher than the block of Setup2: the own stock of the last
/// setup does not say what stands.
#[test]
fn a_height_that_a_model_before_the_clip_can_change_is_not_posted() {
    let refused = "cannot clip to a later setup's from-model stock";
    for dz in [8.0, 10.0, 12.0] {
        let (world, mut h) = Job { block2: high(dz), block3: None, drill3: false, source4: None }.make();
        model_block(&world, &mut h, "Setup3", 15.0);
        let why = expects(&world, &mut h).expect_err("the block is lower than the model of 15");
        assert!(why.contains(refused), "{dz}: {why}");
    }
}

/// The probe against `setup_stock::incoming` for blocks of different heights and
/// widths in the two setups. A row is right, or the post is held: in 16 rows the
/// drill is too short for the block, in 5 the wide block stands in the way.
#[test]
fn the_probe_and_the_simulation_agree_on_each_pair_of_blocks() {
    let sizes = [high(15.0), B20, [80.0, 80.0, 50.0], [40.0, 40.0, 25.0]];
    let sources = [None, Some(StockSource::Own), Some(StockSource::FromPrevious)];
    let (mut bad, mut rows, mut right, mut short) = (Vec::new(), 0, 0, 0);
    for (block2, block3) in sizes.into_iter().flat_map(|a| sizes.map(|b| (a, b))) {
        for (drill3, source4) in [true, false].into_iter().flat_map(|d| sources.map(|s| (d, s))) {
            if drill3 && source4.is_none() {
                continue; // the probe of Setup3 comes before its drill
            }
            rows += 1;
            let job = Job { block2, block3: Some(block3), drill3, source4 };
            let (world, mut h) = job.make();
            let probe = match job.probe(&world, &mut h) {
                Ok(probe) => probe,
                Err(why) => {
                    short += usize::from(why.contains("flute reaches"));
                    continue;
                }
            };
            let real = block2[2].min(block3[2]);
            // A wider block of Setup2 stands to its own top round the one of Setup3.
            let highest = if block2[0] > block3[0] { block2[2] } else { real };
            let sim = incoming(&world, job.last()).map(|b| b.max[2]);
            if (probe - real).abs() > 1e-6 || !sim.as_ref().is_ok_and(|top| (top - highest).abs() < 1e-6) {
                bad.push(format!("Setup2 {block2:?}, Setup3 {block3:?}, drill={drill3}, {source4:?}: probe {probe}, simulation {sim:?}, real {real}"));
            } else {
                right += 1;
            }
        }
    }
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
    assert_eq!((rows, right, short), (80, 59, 16), "the rows, those that post, and those with a short drill");
}
