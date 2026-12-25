//! #8152: a staged finish Face after a rough Face reads the stock under its
//! tool's swept disc. Raw stock beyond that disc (by more than the stock
//! grid's cell) does not refuse it; a Face of the stock reads the stock that
//! the rough left; a finish on the floor that the rough's own cuts cleared
//! is not refused by the raw wall at its tool's edge. A finish whose tool
//! does meet raw stock over its Top Z is still refused.
//!
//! The sizes are those of the report: box stock 101.6 x 63.5 x 25.4 mm,
//! model top 1.397 mm under the stock top, a 10 mm end mill.
//!
//! Provenance: our own fixtures; the depth-of-cut ladder is general
//! machining knowledge.
//!
//! Gate map (#8152): covers app::operation (generate, top_stock::face_top,
//! top_stock::face_floor), app::rest (prior_cuts),
//! motion::machining2d (face_stage).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, ReshapeTool, SetPostOptions, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{quat_from_euler, Point3};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostOptions};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const STOCK_TOP: f64 = 25.4;
const MODEL_TOP: f64 = 25.4 - 1.397;
const LEAVE: f64 = 0.127;

fn face(top: Option<f64>, cut: f64, floor_stock: f64, step: f64) -> OpParams {
    OpParams::Face {
        floor_stock,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(cut),
        top_z: top.map(Height::fixed),
        stepdown: Some(step),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A rough Face of `rough_src` (Top Z the stock top, Cut Z the model top,
/// 0.127 mm floor stock, 1.3 mm stepdown), then a finish Face of
/// `finish_src` (Top Z on the rough floor, Cut Z the model top, 0.2 mm
/// stepdown). A 90 x 50 mm model `part` under the stock, and the model
/// `other` of half sizes `(hx, hy)` when given. Gives the finish's feed
/// Zs, highest first, or its refusal.
fn finish(rough_src: SrcRef, finish_src: SrcRef, other: Option<(&str, f64, f64)>) -> Result<Vec<f64>, String> {
    let mut models = vec![("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP)];
    models.extend(other.map(|(name, hx, hy)| (name, (0.0, 0.0), (hx, hy), MODEL_TOP)));
    let rough = face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3);
    let fin = face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2);
    faces((101.6, 63.5), &models, (rough_src, rough), (finish_src, fin))
}

/// A model: its name, centre, half sizes and top.
type Block<'a> = (&'a str, (f64, f64), (f64, f64), f64);

/// The rough Face `rough`, then the finish Face `fin`, on box stock of
/// `size` with its top at [`STOCK_TOP`]. Gives the finish's feed Zs,
/// highest first, or its refusal.
fn faces(size: (f64, f64), models: &[Block], rough: (SrcRef, OpParams), fin: (SrcRef, OpParams)) -> Result<Vec<f64>, String> {
    faces_in(&new_world(), size, models, rough, fin)
}

/// [`faces`] in `world`.
fn faces_in(world: &World, size: (f64, f64), models: &[Block], rough: (SrcRef, OpParams), fin: (SrcRef, OpParams)) -> Result<Vec<f64>, String> {
    faces_after(world, size, models, None, rough, fin)
}

/// [`faces_in`], under the work offset `wcs` when given.
fn faces_after(world: &World, size: (f64, f64), models: &[Block], wcs: Option<Location>, (rough_src, rough): (SrcRef, OpParams), (finish_src, fin): (SrcRef, OpParams)) -> Result<Vec<f64>, String> {
    let mut h = History::default();
    for &(name, (x, y), (hx, hy), top) in models {
        let m = camcraft_app::geometry::cube(Point3::new(x - hx, y - hy, 0.0), Point3::new(x + hx, y + hy, top));
        h.execute(world, ImportModel::from_mesh(name, m));
    }
    h.execute(world, SetStock::new(world, StockShape::Box { dx: size.0, dy: size.1, dz: STOCK_TOP }, Location::default()).expect("stock"));
    if let Some(at) = wcs {
        h.execute(world, SetWcsOrigin::new(world, at).expect("work offset"));
    }
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    h.execute(world, AddTool::new(world, "Mill", mill.clone()).expect("tool"));
    // The same tool under its own name for the rough: an edit of it is an
    // edit of the cuts ahead of the finish only.
    h.execute(world, AddTool::new(world, "Rough mill", mill).expect("rough tool"));
    h.execute(world, CreateOperation::new(world, "Rough", "Rough mill", rough_src, rough).expect("rough"));
    h.execute(world, CreateOperation::new(world, "Finish", "Mill", finish_src, fin).expect("finish"));
    h.execute(world, GenerateOperation::new(world, "Rough").expect("generate rough"));
    let r = model::find_by_name(world, "Rough").expect("rough op");
    if let Some(f) = operation::failure_of(world, &r) {
        return Err(format!("the rough failed: {}", f.message));
    }
    // A refused generation is refused when the command is made.
    h.execute(world, GenerateOperation::new(world, "Finish").map_err(|e| format!("{e:?}"))?);
    let e = model::find_by_name(world, "Finish").expect("finish op");
    if let Some(f) = operation::failure_of(world, &e) {
        return Err(f.message);
    }
    let t = model::toolpath_of(world, &e).ok_or("no finish path")?.path;
    let mut zs: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    Ok(zs)
}

fn one_level_at_cut_z(zs: &Result<Vec<f64>, String>) {
    let zs = zs.as_ref().expect("the finish generates");
    assert!(zs.first().is_some_and(|&z| z <= MODEL_TOP + 1e-6), "no feed over Cut Z: {zs:?}");
    assert!(zs.last().is_some_and(|&z| (z - MODEL_TOP).abs() < 1e-6), "the level is at Cut Z: {zs:?}");
}

/// The rough faced a 94 x 58 mm model round the part, so the raw stock
/// stands from 4 mm beyond the finish's reach in Y. Read over the box of
/// the path grown by more than a tool radius, that stock refused the finish.
#[test]
fn a_finish_face_reads_no_raw_stock_beyond_its_tool() {
    one_level_at_cut_z(&finish(SrcRef::Entity("wide".into()), SrcRef::Entity("part".into()), Some(("wide", 47.0, 29.0))));
}

/// The issue's first row: the rough and the finish face the 90 x 50 mm part
/// along the same rows, so the tool's edge ends on the part edge and the
/// rough leaves the raw stock as a wall that starts there. The stock grid
/// read pads by a cell and reads that wall; the floor the rough's own cuts
/// cleared holds the finish's tool.
#[test]
fn a_finish_face_on_the_floor_of_the_rough_beside_its_raw_wall_is_one_level() {
    one_level_at_cut_z(&finish(SrcRef::Entity("part".into()), SrcRef::Entity("part".into()), None));
}

/// The finish faces a part 2 mm taller in Y than the rough did: its outer
/// rows reach 1 mm into the raw wall that the rough left, so the floor the
/// rough cleared does not hold its tool and the refusal stands.
#[test]
fn a_finish_face_whose_rows_run_past_the_floor_of_the_rough_is_still_refused() {
    let out = finish(SrcRef::Entity("part".into()), SrcRef::Entity("taller".into()), Some(("taller", 45.0, 26.0)));
    let msg = out.expect_err("the finish meets the raw wall: it must refuse");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}

/// The finish reads the rough's flat, so the cuts it reads are an input of
/// its stamp, and its path says that it was staged from that floor.
#[test]
fn a_finish_on_the_floor_of_the_rough_says_so_and_digests_the_cuts() {
    let world = new_world();
    let models = [("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP)];
    let rough = (SrcRef::Entity("part".into()), face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3));
    let fin = (SrcRef::Entity("part".into()), face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2));
    one_level_at_cut_z(&faces_in(&world, (101.6, 63.5), &models, rough, fin));
    let op = |n: &str| model::find_by_name(&world, n).expect("op");
    let notes = model::toolpath_of(&world, &op("Finish")).expect("finish path").path.notes;
    assert!(notes.iter().any(|n| n.starts_with("Stock at start: staged from the floor that earlier operations cut")), "{notes:?}");
    let mill = model::tool_of(&world, &model::find_by_name(&world, "Rough mill").expect("tool")).expect("mill");
    History::default().execute(&world, ReshapeTool::new(&world, "Rough mill", Tool { flute_len: mill.flute_len + 5.0, ..mill }, None).expect("reshape"));
    History::default().execute(&world, GenerateOperation::new(&world, "Rough").expect("generate rough"));
    assert_eq!(operation::status_of(&world, &op("Rough")), OpStatus::Ok, "the rough generates again");
    assert_eq!(operation::status_of(&world, &op("Finish")), OpStatus::Stale, "the flute it was read with is not");
}

/// The floor is read within 0.03 mm of the rough's cached path: a control
/// that smooths the path may leave it by more, so the program does not post
/// with smoothing on. It posts with smoothing off.
#[test]
fn a_finish_on_the_floor_of_the_rough_does_not_post_with_smoothing_on() {
    let world = new_world();
    let models = [("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP)];
    let rough = (SrcRef::Entity("part".into()), face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3));
    let fin = (SrcRef::Entity("part".into()), face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2));
    one_level_at_cut_z(&faces_in(&world, (101.6, 63.5), &models, rough, fin));
    posting::post_setup_unwritten(&world).map_err(|e| format!("{e:?}")).expect("it posts with smoothing off");
    let on = PostOptions { smoothing: true, ..posting::post_options(&world) };
    History::default().execute(&world, SetPostOptions::new(&world, on).expect("options"));
    let msg = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err("smoothing refuses it");
    assert!(msg.contains("Finish: it is staged from the floor that earlier operations cut"), "{msg}");
}

#[test]
fn a_finish_face_of_the_stock_reads_the_stock_the_rough_left() {
    one_level_at_cut_z(&finish(SrcRef::Stock, SrcRef::Stock, None));
}

#[test]
fn a_finish_face_whose_tool_meets_raw_stock_over_top_z_is_still_refused() {
    // The rough faced only a 20 x 20 patch: the finish of the whole part
    // meets the raw stock top, 1.27 mm over its Top Z with a 0.2 mm stepdown.
    let out = finish(SrcRef::Entity("patch".into()), SrcRef::Entity("part".into()), Some(("patch", 10.0, 10.0)));
    let msg = out.expect_err("the finish meets raw stock: it must refuse");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}

/// Only the flank of the tool meets raw stock here, never its centre, and
/// beyond the region that the first read covers. So this pins the radius of
/// the swept read: read under the centre line alone, the first level bites
/// 1.65 mm with a 0.25 mm stepdown.
#[test]
fn a_finish_face_whose_flank_alone_meets_raw_stock_stages_from_the_raw_top() {
    let step = 0.25;
    let with_stepover = |mut p: OpParams, over: f64| {
        if let OpParams::Face { stepover, .. } = &mut p {
            *stepover = over;
        }
        p
    };
    let zs = faces(
        (100.0, 64.0),
        &[("roughed", (-2.0, 0.25), (14.5, 23.75), 24.0), ("part", (-6.0, 4.25), (14.25, 15.0), 23.5)],
        (SrcRef::Entity("roughed".into()), with_stepover(face(None, 24.0, 0.0, 2.0), 4.0)),
        (SrcRef::Entity("part".into()), with_stepover(face(None, 23.5, 0.0, step), 5.5)),
    )
    .expect("the finish generates");
    let first = zs.iter().copied().find(|&z| z < STOCK_TOP).expect("a level under the raw top");
    assert!(STOCK_TOP - first <= step + 1e-6, "the first level bites {} mm: {zs:?}", STOCK_TOP - first);
    assert!(zs.windows(2).all(|w| w[0] - w[1] <= step + 1e-6), "no level is deeper than the stepdown: {zs:?}");
}


/// The rough and the finish of the issue's row (see
/// [`a_finish_face_on_the_floor_of_the_rough_beside_its_raw_wall_is_one_level`])
/// with `rough` in place of the rough's parameters.
fn issue_row(world: &World, wcs: Option<Location>, rough: OpParams) -> Result<Vec<f64>, String> {
    let models = [("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP)];
    let fin = face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2);
    faces_after(world, (101.6, 63.5), &models, wcs, (SrcRef::Entity("part".into()), rough), (SrcRef::Entity("part".into()), fin))
}

/// A Face under a turned work offset plans in its turned frame, while the
/// cuts ahead are stated in the setup's: the floor is not read there, and
/// the issue's row stays refused as on `main`. Turned half a turn about the
/// part's centre, the rows of both frames coincide, so a read of the floor
/// in the wrong frame would prove it.
#[test]
fn a_finish_face_under_a_turned_work_offset_does_not_read_the_floor() {
    let turned = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_euler(0.0, 0.0, 180f64.to_radians()) };
    let out = issue_row(&new_world(), Some(turned), face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3));
    let msg = out.expect_err("no floor is read under a turned work offset: it must refuse");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}

/// The rough of the issue's row in a 3+2 frame: the upright one, stated as
/// a tilt.
fn tilted_rough() -> OpParams {
    let mut p = face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3);
    if let OpParams::Face { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    p
}

/// A rough in a 3+2 frame states its moves in its own frame: a Face does
/// not read its cuts, so the issue's row stays refused as on `main`.
#[test]
fn a_finish_face_after_a_rough_in_a_3_2_frame_does_not_read_its_cuts() {
    let out = issue_row(&new_world(), None, tilted_rough());
    let msg = out.expect_err("no cut of a 3+2 rough is read: it must refuse");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}

/// Nor does the stamp of such a Face digest a 3+2 rough's tool: a flute
/// edit of it (the same path) leaves the finish as it was.
#[test]
fn a_finish_face_after_a_rough_in_a_3_2_frame_does_not_digest_its_tool() {
    let world = new_world();
    let models = [("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP), ("wide", (0.0, 0.0), (47.0, 29.0), MODEL_TOP)];
    let fin = face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2);
    one_level_at_cut_z(&faces_in(&world, (101.6, 63.5), &models, (SrcRef::Entity("wide".into()), tilted_rough()), (SrcRef::Entity("part".into()), fin)));
    let op = |n: &str| model::find_by_name(&world, n).expect("op");
    let mill = model::tool_of(&world, &model::find_by_name(&world, "Rough mill").expect("tool")).expect("mill");
    History::default().execute(&world, ReshapeTool::new(&world, "Rough mill", Tool { flute_len: mill.flute_len + 5.0, ..mill }, None).expect("reshape"));
    History::default().execute(&world, GenerateOperation::new(&world, "Rough").expect("generate rough"));
    assert_eq!(operation::status_of(&world, &op("Rough")), OpStatus::Ok, "the rough generates again");
    assert_eq!(operation::status_of(&world, &op("Finish")), OpStatus::Ok, "the 3+2 rough's flute is not read");
}

/// The floor read never compares the wall beside the floor with the
/// finish's flute: a finish whose flute (1 mm) is shorter than the raw wall
/// beside it (1.397 mm) generates, and verify's shank law refuses it at post.
#[test]
fn a_finish_on_the_floor_whose_flute_is_shorter_than_the_wall_beside_it_does_not_post() {
    let world = new_world();
    one_level_at_cut_z(&issue_row(&world, None, face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3)));
    let mill = model::tool_of(&world, &model::find_by_name(&world, "Mill").expect("tool")).expect("mill");
    History::default().execute(&world, ReshapeTool::new(&world, "Mill", Tool { flute_len: 1.0, ..mill }, None).expect("reshape"));
    History::default().execute(&world, GenerateOperation::new(&world, "Finish").expect("generate finish"));
    assert_eq!(operation::status_of(&world, &model::find_by_name(&world, "Finish").expect("op")), OpStatus::Ok, "it generates");
    let msg = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err("the shank meets the wall: it must not post");
    assert!(msg.contains("Finish: shank/holder") && msg.contains("collides with the uncut stock"), "{msg}");
}

/// The floor holds the part, but a wider finish tool runs past its ends into
/// the raw wall of a longer stock: the final path is not proved, so the
/// refusal stands.
#[test]
fn a_wider_finish_tool_that_runs_past_the_floor_of_the_rough_is_still_refused() {
    let world = new_world();
    let models = [("part", (0.0, 0.0), (45.0, 25.0), MODEL_TOP)];
    let part = || SrcRef::Entity("part".into());
    let rough = (part(), face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3));
    one_level_at_cut_z(&faces_in(&world, (160.0, 63.5), &models, rough, (part(), face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2))));
    let mill = model::tool_of(&world, &model::find_by_name(&world, "Mill").expect("tool")).expect("mill");
    History::default().execute(&world, ReshapeTool::new(&world, "Mill", Tool { diameter: 20.0, ..mill }, None).expect("reshape"));
    let msg = GenerateOperation::new(&world, "Finish").map(|_| ()).map_err(|e| format!("{e:?}")).expect_err("its end meets the raw wall");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}
