//! #8412: a DXF profile lies on the stock and does not turn with the part. So
//! the start point of an operation on it stays at its place on the profile: it
//! stands still where the stock does, and it moves where a turn or a move of
//! the part puts the stock at another place. The same holds at a paste.
//! Gate map: covers app::commands::turn_places, app::commands::move_model,
//! app::commands::setup_align, app::sketch.
//! Provenance: our own fixture and the laws of `sketch.rs`.

use super::*;
use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup, ImportModel, MoveModel};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, transform_inverse_point};
use camcraft_app::path_picks::PathPick;
use camcraft_app::schema::Operation;

const START: Point2 = Point2 { x: 60.0, y: 0.0 };

/// A part of 20 mm with its low corner at `corner` on the sheet, and a contour
/// on the outer chain of the profile that starts in the middle of its lower
/// side. `copied`: the stock is a copy of the part, which turns with it.
fn cut(corner: f64, copied: bool) -> (World, History) {
    // One folder for each test: they run at the same time in one process.
    let (_dir, world, mut h) = sheet_world(&format!("profile-stays-{:?}", std::thread::current().id()));
    let (lo, hi) = (Point3::new(corner, corner, 0.0), Point3::new(corner + 20.0, corner + 20.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", cube(lo, hi)));
    if copied {
        run(&world, &mut h, SetStock::new(&world, StockShape::FromModel { source: "part".into() }, Location::default()), "stock");
    }
    run(&world, &mut h, CreateSetup::new(&world, None, None), "setup");
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(plate_ids(&world).outer) }]);
    let mut params = stock_contour_params();
    if let OpParams::Contour { picks, .. } = &mut params {
        picks.start = vec![PathPick::xy(START)];
    }
    run(&world, &mut h, CreateOperation::new(&world, "Cut", TOOL, src, params), "create");
    (world, h)
}

fn start(op: &Operation) -> Point2 {
    let OpParams::Contour { picks, .. } = &op.params else { panic!("a contour") };
    picks.start[0].xy
}

fn stored(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").expect("Cut")).expect("operation")
}

/// Where a point of the setup lies on the profile.
fn on_profile(world: &World, p: Point2) -> Point2 {
    let (e, _) = sketch::find(world, "plate").expect("plate");
    let at = sketch::world_pose(world, &e).expect("on the stock");
    let q = transform_inverse_point(Point3::new(p.x, p.y, at.pos.z), at.pos, at.rot);
    Point2::new(q.x, q.y)
}

fn same(a: Point2, b: Point2, what: &str) {
    assert!((a.x - b.x).hypot(a.y - b.y) < 1e-8, "{what}: {a:?} for {b:?}");
}

fn plunge(world: &World, h: &mut History) -> Point2 {
    run(world, h, GenerateOperation::new(world, "Cut"), "generate");
    let path = model::toolpath_of(world, &model::find_by_name(world, "Cut").expect("Cut")).expect("path").path;
    let to = path.moves.iter().find(|m| m.kind == MoveKind::Plunge).expect("plunge").to;
    Point2::new(to.x, to.y)
}

fn turns() -> [[f64; 3]; 4] {
    [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [90.0, 0.0, 0.0]]
}

/// The part in the middle of its turn: the stock stands still, and so does
/// the start point. A part beside it takes the stock along.
#[test]
fn a_turn_of_the_part_leaves_the_start_point_on_its_profile() {
    for (corner, turn) in [-10.0, 0.0].into_iter().flat_map(|c| turns().map(|t| (c, t))) {
        let what = format!("corner {corner}, turn {turn:?}");
        let (world, mut h) = cut(corner, false);
        let first = plunge(&world, &mut h);
        let first = on_profile(&world, first);
        run(&world, &mut h, AlignPartToSetup::angles(&world, "Setup1", turn), "turn");
        let now = start(&stored(&world));
        same(on_profile(&world, now), START, &what);
        if corner == -10.0 && turn[0] == 0.0 {
            same(now, START, "the stock stands still");
        }
        if turn[0] != 90.0 {
            let cut = plunge(&world, &mut h);
            same(on_profile(&world, cut), first, &format!("{what}: the first cut"));
        }
        // The file states that the places followed, so no review waits.
        let text = project::save_text(&world).expect("save");
        assert!(text.contains("places_follow"), "{what}");
        let again = new_world();
        project::open(&again, &text).expect("load");
        assert_eq!(operation::post_hold(&again, &model::find_by_name(&again, "Cut").expect("Cut")).review, 0, "{what}");
        let steps = if turn[0] == 90.0 { 1 } else { 2 };
        assert!((0..steps).all(|_| h.undo(&world)), "{what}");
        same(start(&stored(&world)), START, "undo takes the turn and the point back");
    }
}

/// A stock that is a copy of the part turns with it, and the profile on it too.
#[test]
fn a_stock_that_turns_takes_the_profile_and_its_start_point_along() {
    for turn in [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0]] {
        let (world, mut h) = cut(0.0, true);
        run(&world, &mut h, AlignPartToSetup::angles(&world, "Setup1", turn), "turn");
        same(on_profile(&world, start(&stored(&world))), START, &format!("{turn:?}"));
    }
}

#[test]
fn a_paste_after_a_turn_keeps_the_start_point_on_its_profile() {
    for (corner, turn) in [-10.0, 0.0].into_iter().flat_map(|c| turns().map(|t| (c, t))) {
        let (world, mut h) = cut(corner, false);
        let mut op = stored(&world);
        let copied = Places::copy(&world, &op);
        run(&world, &mut h, AlignPartToSetup::angles(&world, "Setup1", turn), "turn");
        let mut notes = Vec::new();
        copied.place(&world, "Cut2", &mut op, &mut notes).expect("paste");
        same(on_profile(&world, start(&op)), START, &format!("corner {corner}, turn {turn:?}"));
        assert!(notes.is_empty(), "{notes:?}");
    }
}

/// The stock follows the one part of the document, and the profile rides it.
#[test]
fn a_move_that_takes_the_stock_along_takes_the_start_point_along() {
    let (world, mut h) = cut(0.0, false);
    let first = plunge(&world, &mut h);
    let mut op = stored(&world);
    let copied = Places::copy(&world, &op);
    let to = Location { pos: Point3::new(10.0, 5.0, 0.0), ..Default::default() };
    run(&world, &mut h, MoveModel::new(&world, "part", to), "move");
    same(start(&stored(&world)), Point2::new(70.0, 5.0), "the stored start");
    same(plunge(&world, &mut h), Point2::new(first.x + 10.0, first.y + 5.0), "the first cut");
    copied.place(&world, "Cut2", &mut op, &mut Vec::new()).expect("paste");
    same(start(&op), Point2::new(70.0, 5.0), "the paste");
}

/// A copied stock that tips over with its part has no flat top face, so the
/// profile has no place: the move is refused by name while the operation has
/// a start point.
#[test]
fn a_move_that_leaves_the_profile_no_face_is_refused_by_name() {
    let (world, mut h) = cut(0.0, true);
    let tipped = Location { pos: Point3::ZERO, rot: camcraft_app::geometry::quat_from_euler(90f64.to_radians(), 0.0, 0.0) };
    let why = MoveModel::new(&world, "part", tipped).err().expect("no face").to_string();
    assert!(why.contains("Cut") && why.contains("flat top face"), "{why}");
    let mut op = stored(&world);
    if let OpParams::Contour { picks, .. } = &mut op.params {
        picks.start.clear();
    }
    run(&world, &mut h, EditOperationParams::new(&world, "Cut", op.params), "clear the start point");
    run(&world, &mut h, MoveModel::new(&world, "part", tipped), "nothing is left to follow");
}

/// An older version turned the part, moved the stock with it, and left the
/// start point behind. Its file does not say so: one review waits, and the
/// program is not posted before it.
#[test]
fn an_older_turned_project_on_a_profile_waits_for_one_review() {
    let (world, mut h) = cut(10.0, false);
    run(&world, &mut h, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]), "turn");
    let mut op = stored(&world);
    if let OpParams::Contour { picks, .. } = &mut op.params {
        picks.start = vec![PathPick::xy(START)];
    }
    run(&world, &mut h, EditOperationParams::new(&world, "Cut", op.params), "the place that an older version leaves");
    plunge(&world, &mut h);
    assert!((on_profile(&world, START).x - START.x).abs() > 1.0, "the stock moved, so the old place is off");
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    assert_eq!(drop_key(&mut file, "places_follow"), 1, "one operation states it");
    let again = new_world();
    project::open(&again, &file.to_string()).expect("load");
    assert_eq!(operation::post_hold(&again, &model::find_by_name(&again, "Cut").expect("Cut")).review, 1);
}

/// Takes `key` out of each object of `v`; the number of times it was there.
fn drop_key(v: &mut serde_json::Value, key: &str) -> usize {
    match v {
        serde_json::Value::Object(m) => usize::from(m.remove(key).is_some()) + m.values_mut().map(|v| drop_key(v, key)).sum::<usize>(),
        serde_json::Value::Array(a) => a.iter_mut().map(|v| drop_key(v, key)).sum(),
        _ => 0,
    }
}

/// Review of #8431: a turn of the profile itself turns copy 1 of a pattern
/// folder under the direction of the copies, before a review and after one.
/// A shift does not, and a shift of a turned profile keeps the review.
#[test]
fn a_turn_of_the_profile_asks_for_the_direction_of_its_copies() {
    use camcraft_app::commands::turn_places::{DIRECTION, review_notes};
    use camcraft_app::commands::{CreatePatternFolder, MarkOperationReviewed, MoveSketch};
    use camcraft_app::schema::{PatternKind, PatternOrder};
    let (world, mut h) = cut(0.0, false);
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
    run(&world, &mut h, CreatePatternFolder::new(&world, &row, PatternOrder::ByTool, &["Cut".into()]), "folder");
    let notes = |world: &World| review_notes(world, &model::find_by_name(world, "Cut").expect("Cut"));
    let put = |h: &mut History, x: f64, angle: f64| run(&world, h, MoveSketch::new(&world, "plate", x, 0.0, angle), "place");
    put(&mut h, 5.0, 0.0);
    assert!(notes(&world).is_empty(), "a shift takes the copies with it");
    put(&mut h, 5.0, 90.0);
    assert_eq!(notes(&world), [DIRECTION]);
    run(&world, &mut h, MarkOperationReviewed::new(&world, "Cut"), "review");
    put(&mut h, 8.0, 90.0);
    assert!(notes(&world).is_empty(), "the shift keeps the review");
    put(&mut h, 8.0, 180.0);
    assert_eq!(notes(&world), [DIRECTION], "turned after the review");
    assert!(h.undo(&world) && notes(&world).is_empty(), "undo of the turn");
}
