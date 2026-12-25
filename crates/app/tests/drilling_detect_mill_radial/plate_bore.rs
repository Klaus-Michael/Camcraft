//! #7027: Bore the eight underside counterbores of the public interface
//! plate after a second setup flips 180 degrees about X. The bore is the
//! only operation, so the plate's outer contour is not in the program.
//! Each finish-surface warning is read against that counterbore's step
//! and the through opening under it. A move that stays inside the
//! counterbore and on or above the step is not a gouge. A move that
//! crosses the step annulus or the counterbore wall still holds the post.
//!
//! Gate map: covers app::operation::material_holes (detect_holes),
//! app::operation::generate (Bore, contain_into) and sim::verify
//! (Warning::Gouge).
//!
//! Provenance: testdata/models/plate/interface_plate_y.step, the trial's
//! diameter window 5.49 to 5.51 mm, and a 6 mm end mill with 22 mm
//! flutes. No vendor material consulted.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel,
    SetStock,
};
use camcraft_app::drilling::Hole;
use camcraft_app::model;
use camcraft_app::operation::{self, HoleFilter, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::{Warning, WALL_SAG};
use camcraft_app::world::new_world;

const TOOL_R: f64 = 3.0;
/// Below the step by more than the gouge tolerance (0.01 mm). A tip in
/// that band is in the annulus, not on the finish.
const STEP_PAST: f64 = 0.02;

struct Job {
    holes: Vec<Hole>,
    openings: Vec<Hole>,
    notes: Vec<String>,
    moves: Vec<Move>,
    warnings: Vec<Warning>,
}

fn plate() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step")
}

/// The plate job with the eight detected counterbores, each passed
/// through `declare` before the bore is stored.
fn bore_job(declare: impl Fn(usize, &mut Hole)) -> Job {
    let world = new_world();
    let mut h = History::default();
    let imp = ImportModel::new(&plate()).expect("the interface plate imports");
    let name = imp.name().to_string();
    h.execute(&world, imp);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let stock = StockShape::FromModel { source: name.clone() };
    h.execute(&world, SetStock::new(&world, stock.clone(), Location::default()).expect("stock on Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip over X"));
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock on the flipped setup"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("6 mm end mill");
    tool.flute_len = 22.0;
    h.execute(&world, AddTool::new(&world, "EM-6", tool).expect("tool"));
    let src = SrcRef::Entity(name.clone());
    h.execute(&world, CreateOperation::new(&world, "BORE", "EM-6", src.clone(), seed_params(OpType::Bore as usize)).expect("bore"));
    let entity = model::find_by_name(&world, "BORE").expect("bore entity");
    let op = model::operation_of(&world, &entity).expect("bore op");
    let filter = HoleFilter { min_diameter: Some(5.49), max_diameter: Some(5.51), hole_type: None };
    let mut detected = operation::detect_holes_filtered(&world, "BORE", &op.params, op.setup.as_deref(), &op.src, &filter)
        .expect("detect the counterbores");
    let openings = operation::detect_holes_filtered(
        &world,
        "DRILL",
        &seed_params(OpType::Drill as usize),
        Some("Setup2"),
        &src,
        &filter,
    )
    .expect("detect the through openings");
    let OpParams::Bore { holes, .. } = &mut detected.params else { panic!("detect returned a bore"); };
    holes.iter_mut().enumerate().for_each(|(i, h)| declare(i, h));
    let holes = holes.clone();
    let OpParams::Drill { holes: opens, .. } = &openings.params else { panic!("detect returned a drill"); };
    let notes = detected.counterbores.clone();
    h.execute(&world, EditOperationParams::new(&world, "BORE", detected.params).expect("store the holes"));
    h.execute(&world, GenerateOperation::new(&world, "BORE").expect("the counterbore bore generates"));
    let entity = model::find_by_name(&world, "BORE").expect("bore entity");
    let tp = model::toolpath_of(&world, &entity).expect("cached path");
    Job { holes, openings: opens.clone(), notes, moves: tp.path.moves, warnings: tp.warnings }
}

fn dist(x: f64, y: f64, hole: &Hole) -> f64 {
    let (dx, dy) = (x - hole.xy.x, y - hole.xy.y);
    (dx * dx + dy * dy).sqrt()
}

/// Tip samples of one move: the ends, the straight-line eighths, and
/// the arc chords. Z on a chord follows the end-to-end ramp.
fn samples(m: &Move) -> Vec<(f64, f64, f64)> {
    let mut pts = vec![(m.from.x, m.from.y, m.from.z), (m.to.x, m.to.y, m.to.z)];
    if m.arc.is_some() {
        let chords = m.chords(0.25);
        let n = chords.len().max(1) as f64;
        for (i, (a, _)) in chords.iter().enumerate() {
            let z = m.from.z + (m.to.z - m.from.z) * (i as f64 / n);
            pts.push((a.x, a.y, z));
        }
    } else {
        for i in 1..8 {
            let t = i as f64 / 8.0;
            pts.push((
                m.from.x + (m.to.x - m.from.x) * t,
                m.from.y + (m.to.y - m.from.y) * t,
                m.from.z + (m.to.z - m.from.z) * t,
            ));
        }
    }
    pts
}

fn nearest<'a>(holes: &'a [Hole], pts: &[(f64, f64, f64)]) -> &'a Hole {
    holes.iter().min_by(|a, b| {
        let da = pts.iter().map(|p| dist(p.0, p.1, a)).fold(f64::MAX, f64::min);
        let db = pts.iter().map(|p| dist(p.0, p.1, b)).fold(f64::MAX, f64::min);
        da.total_cmp(&db)
    }).expect("a counterbore")
}

fn opening_radius(openings: &[Hole], hole: &Hole) -> Option<f64> {
    openings.iter().find(|o| dist(o.xy.x, o.xy.y, hole) < 1.0).map(|o| o.radius)
}

/// How far the cutter passes the counterbore wall and the step.
/// `past_wall` is the outer edge past the counterbore radius (negative
/// stays inside). `past_step` is the tip below the step where the disc
/// still covers the annulus (negative stays above).
struct Clearance {
    past_wall: f64,
    past_step: f64,
}

fn clearance(hole: &Hole, openings: &[Hole], pts: &[(f64, f64, f64)]) -> Clearance {
    let open_r = opening_radius(openings, hole);
    let mut past_wall = f64::MIN;
    let mut past_step = f64::MIN;
    for p in pts {
        let r = dist(p.0, p.1, hole);
        past_wall = past_wall.max(r + TOOL_R - hole.radius);
        let outer = r + TOOL_R;
        let inner = r - TOOL_R;
        if let Some(open) = open_r {
            // The annulus is material. The through hole inside `open` is air.
            if outer > open && inner < hole.radius {
                past_step = past_step.max(hole.floor_z - p.2);
            }
        } else {
            past_step = past_step.max(hole.floor_z - p.2);
        }
    }
    Clearance { past_wall, past_step }
}

fn flagged(job: &Job) -> Vec<usize> {
    let gouge = |w: &Warning| match w {
        Warning::Gouge { at } => Some(*at),
        _ => None,
    };
    job.warnings.iter().filter_map(gouge).collect()
}

fn row(at: usize, m: &Move, holes: &[Hole], openings: &[Hole], flagged: bool) -> String {
    let pts = samples(m);
    let hole = nearest(holes, &pts);
    let c = clearance(hole, openings, &pts);
    let kind = match m.kind {
        MoveKind::Rapid => "rapid",
        MoveKind::Feed => "feed",
        MoveKind::Plunge => "plunge",
    };
    format!(
        "move {at} {kind} flagged={flagged} crosses={} past_wall={:.3} past_step={:.3} hole=({:.3},{:.3}) floor={:.3} from=({:.3},{:.3},{:.3}) to=({:.3},{:.3},{:.3})",
        c.past_wall > WALL_SAG || c.past_step > STEP_PAST,
        c.past_wall,
        c.past_step,
        hole.xy.x,
        hole.xy.y,
        hole.floor_z,
        m.from.x,
        m.from.y,
        m.from.z,
        m.to.x,
        m.to.y,
        m.to.z,
    )
}

#[test]
fn a_flipped_counterbore_bore_stays_inside_the_step_and_the_opening() {
    let job = bore_job(|_, _| ());
    assert_eq!(job.holes.len(), 8, "eight counterbores, notes {:?}, holes {:?}", job.notes, job.holes);
    assert_eq!(job.openings.len(), 8, "the 5.5 mm openings under them");
    for h in &job.holes {
        let depth = h.entry_z - h.floor_z;
        assert!((h.radius - 4.5).abs() < 0.15, "a 9 mm counterbore: {h:?}");
        assert!((depth - 5.0).abs() < 0.15, "5 mm deep: {h:?}");
        assert!(!h.through, "the ring is blind: {h:?}");
    }
    let flagged = flagged(&job);
    let mut bad = Vec::new();
    for (at, m) in job.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let pts = samples(m);
        let hole = nearest(&job.holes, &pts);
        let c = clearance(hole, &job.openings, &pts);
        let crosses = c.past_wall > WALL_SAG || c.past_step > STEP_PAST;
        if flagged.contains(&at) != crosses {
            bad.push(row(at, m, &job.holes, &job.openings, flagged.contains(&at)));
        }
    }
    assert!(bad.is_empty(), "a flag that is not a crossing, or a crossing with no flag:\n{}", bad.join("\n"));
}

/// The same job with two counterbores declared wrong: one floor 0.5 mm
/// under the step, one radius 0.5 mm past the wall. Each of the two cuts
/// part steel and is flagged; the six true ones stay clean. The solid law
/// and the region law each flag the two, so this is red only when neither
/// does. The unit tests of `hole_wall` and `hole_dips` pin each law alone.
#[test]
fn a_counterbore_declared_past_the_step_or_the_wall_is_flagged() {
    let job = bore_job(|i, h| match i {
        0 => h.floor_z -= 0.5,
        1 => h.radius += 0.5,
        _ => (),
    });
    assert_eq!(job.holes.len(), 8, "eight counterbores");
    let mut hits = [0usize; 8];
    for at in flagged(&job) {
        let hole = nearest(&job.holes, &samples(&job.moves[at]));
        let i = job.holes.iter().position(|h| h == hole).expect("one of the eight");
        hits[i] += 1;
    }
    assert!(hits[0] > 0, "a floor 0.5 mm under the step: {hits:?}");
    assert!(hits[1] > 0, "a radius 0.5 mm past the wall: {hits:?}");
    assert_eq!(hits[2..], [0; 6], "the true counterbores stay clean: {hits:?}");
}
