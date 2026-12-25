//! #8879: an older file whose part was turned by its own transform (the
//! setup stays unaligned) lost the direction statement of #8412, so the
//! folder of a non-hole operation never asked and copy 2 posted outside
//! the turned part with no note. #8927: a fixture tag hid such a turned
//! part from the scan the same way, so the rows also pin that the tag hides
//! no turned part, that a turned imported fixture asks as the live turn
//! asks, that an uncut turned vise or plate of CamCraft asks nothing, and
//! that a cut one asks. The rows
//! pin the load-time question for `SrcRef::Entity`, `SrcRef::Stock` and
//! `SrcRef::Selection`, the folder that was empty at the load, the review
//! that survives the next save, and the states that ask nothing.
//! Provenance: the probe of the #8412 review, over the plate of the parent suite.
use super::turn_pattern::{notes, regroup, row};
use super::*;
use camcraft_app::commands::turn_places::DIRECTION;
use camcraft_app::commands::{CreatePatternFolder, InsertVise, MarkOperationReviewed, MoveModel, TagFixture, TurnFixture, VisePlacement};
use camcraft_app::vise;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::project::{open, save_text};
use camcraft_app::schema::PatternOrder;

const MILL: &str = "EM-0600-4FL";

/// The Contour on `src` in a folder of two, then the turn of the part by
/// its own transform: the setup stays unaligned and only the model's
/// transform holds the turn.
fn turned_part(src: SrcRef) -> (World, History, String) {
    let (world, mut h) = document(Case::Baked, MILL);
    h.execute(&world, CreateOperation::new(&world, "Cut", MILL, src, contour_params()).expect("a contour"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    let key = folder.name().to_owned();
    h.execute(&world, folder);
    let rot = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
    h.execute(&world, MoveModel::new(&world, "part", Location { rot, ..Default::default() }).expect("turn of the part"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "the live turn holds");
    (world, h, key)
}

/// The file of a version before #8412: the direction statement is out, the
/// turned transform of the part stays.
fn older(text: &str) -> String {
    let mut file: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut rows = file["entities"].as_array_mut().unwrap().iter_mut().filter_map(|e| e.get_mut("pattern")?.as_object_mut());
    assert!(rows.any(|p| p.remove("direction").is_some()), "the current save states the turn");
    file.to_string()
}

/// The file of a version before #8412 when the current save states no turn:
/// every direction key is out, and none need have been there (an exempt vise
/// of CamCraft marks no folder, so its save states nothing).
fn older_quiet(text: &str) -> String {
    let mut file: serde_json::Value = serde_json::from_str(text).unwrap();
    let rows = file["entities"].as_array_mut().unwrap().iter_mut().filter_map(|e| e.get_mut("pattern")?.as_object_mut());
    for p in rows {
        p.remove("direction");
    }
    file.to_string()
}

fn opened(text: &str) -> World {
    let world = new_world();
    open(&world, text).unwrap();
    world
}

/// The post of a loaded world: copy 1 generates, and the post refuses while
/// the copies wait for the direction.
fn held_post(world: &World) -> String {
    let mut h = History::default();
    h.execute(world, GenerateOperation::new(world, "Cut").expect("copy 1 generates"));
    posting::post_setup_unwritten(world).expect_err("the copies are not on the part").to_string()
}

/// #8879 row 1: the older file with the turned part and the Contour on the
/// part entity. Copy 2 posted outside the turned part with no note.
#[test]
fn an_older_file_with_a_turned_part_holds_the_contour_on_the_part() {
    let (world, _h, _folder) = turned_part(SrcRef::Entity("part".into()));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the copies are not on the turned part");
    let why = held_post(&old);
    assert!(why.contains("direction of the copies"), "{why}");
}

/// #8879 row 2: the same older file with the Contour on the stock. The
/// stock names no model, so only the document's turned part speaks.
#[test]
fn an_older_file_with_a_turned_part_holds_the_contour_on_the_stock() {
    let (world, _h, _folder) = turned_part(SrcRef::Stock);
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the copies are not on the turned part");
    let why = held_post(&old);
    assert!(why.contains("direction of the copies"), "{why}");
}

/// #8879 row 3: the same older file with the Contour on a selected face of
/// the part. The selection names the turned model too.
#[test]
fn an_older_file_with_a_turned_part_holds_the_contour_on_a_selection() {
    let face = GeoSel { entity: "part".into(), feature: FeatureSel::Face(0) };
    let (world, _h, _folder) = turned_part(SrcRef::Selection(vec![face]));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the copies are not on the turned part");
}

/// #8927 pre-check (mkinney): the part was turned and still holds a fixture
/// tag. The tag does not make it a vise or a plate of CamCraft, and the live
/// turn marks the folder of such a body (an imported or tagged body can be
/// the part), so the older file asks too. The scan of #8879 left every
/// tagged body out, and this file loaded with no question.
#[test]
fn an_older_file_with_a_turned_part_that_has_a_fixture_tag_asks() {
    let (world, mut h, _folder) = turned_part(SrcRef::Entity("part".into()));
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the tag hides no turned part");
}

/// #8927 pre-check (mkinney), the second row: the same tagged turned part
/// with the Contour on the stock, and the tag names no setup. The stock names
/// no model, so only the document scan speaks, and the tag hides the turned
/// part in no source.
#[test]
fn an_older_file_with_a_tagged_turned_part_asks_on_the_stock_too() {
    let (world, mut h, _folder) = turned_part(SrcRef::Stock);
    h.execute(&world, TagFixture::new(&world, "part", None).expect("tag"));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the tag hides no turned part");
}

/// #8879 row 4: the folder was empty when the older file loaded, and the
/// member joins after it. The question is the folder's, not the member's.
#[test]
fn an_older_file_asks_the_folder_that_was_empty_at_the_load() {
    let (world, mut h, folder) = turned_part(SrcRef::Entity("part".into()));
    regroup(&world, &mut h, &folder, &[]);
    let old = opened(&older(&save_text(&world).unwrap()));
    regroup(&old, &mut History::default(), &folder, &["Cut"]);
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the folder turned while it was empty");
}

/// #8879 row 5, rewritten by #8927: a part that only moved and a turned vise
/// of CamCraft are not the turn of a part. The live turn marks no folder of
/// an uncut vise or plate (`Changes::model`), the load scan exempts it the
/// same way, and the older file (the statements out) asks nothing. The row
/// this replaces pinned an imported body, which #8927 turns: the live turn
/// asks for such a body, so the scan asks too (the row below).
#[test]
fn a_moved_part_and_a_turned_vise_ask_nothing() {
    let (world, mut h) = document(Case::Baked, MILL);
    h.execute(&world, CreateOperation::new(&world, "Cut", MILL, SrcRef::Entity("part".into()), contour_params()).expect("a contour"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    let vp = vise::size("6 in").map(vise::ViseSize::half_open).expect("6 in");
    let at = VisePlacement::At(Location { pos: Point3::new(200.0, 0.0, 0.0), ..Default::default() });
    h.execute(&world, InsertVise::new(&world, &vp, None, at).expect("vise"));
    let shift = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", shift).expect("move"));
    h.execute(&world, TurnFixture::new(&world, &vp.base_name(), 2, -90.0).expect("turn of the vise"));
    let old = opened(&older_quiet(&save_text(&world).unwrap()));
    assert!(!notes(&old, "Cut").iter().any(|n| n == DIRECTION), "an uncut vise of CamCraft is no part");
}

/// #8927: a turned vise that an operation cuts is no uncut vise of CamCraft.
/// The exemption of the live turn (`Changes::model`) covers only the uncut
/// vise and plate, and the load scan reads the same cut check (`bodies::cuts`
/// over `bodies::stocks_of`). No operation names the vise as its source (the
/// source gate refuses workholding), so the cut reads through the stock: a
/// stock made from the vise's model holds the vise among the bodies it can be
/// the part of, and a contour on that stock cuts the vise. This row is the
/// pair of `a_moved_part_and_a_turned_vise_ask_nothing`: the same document
/// with one cut of the vise added, and the part still only moved.
#[test]
fn an_older_file_with_a_cut_turned_vise_asks() {
    let (world, mut h) = document(Case::Baked, MILL);
    h.execute(&world, CreateOperation::new(&world, "Cut", MILL, SrcRef::Entity("part".into()), contour_params()).expect("a contour"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    let vp = vise::size("6 in").map(vise::ViseSize::half_open).expect("6 in");
    let at = VisePlacement::At(Location { pos: Point3::new(200.0, 0.0, 0.0), ..Default::default() });
    h.execute(&world, InsertVise::new(&world, &vp, None, at).expect("vise"));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: vp.base_name() }, Location::default()).expect("stock from the vise"));
    h.execute(&world, CreateOperation::new(&world, "CutStock", MILL, SrcRef::Stock, contour_params()).expect("a contour on the stock"));
    let shift = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", shift).expect("move"));
    h.execute(&world, TurnFixture::new(&world, &vp.base_name(), 2, -90.0).expect("turn of the vise"));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "a cut turned vise is a part, not an exempt vise");
}

/// #8927: a turned imported fixture asks like the live turn asks. The live
/// turn marks each folder of a body that is no vise or plate of CamCraft (the
/// exemption of `Changes::model` covers only those), and the load scan reads
/// the same exemption, so the older file asks for this body too.
#[test]
fn an_older_file_with_a_turned_imported_fixture_asks() {
    let (world, mut h) = document(Case::Baked, MILL);
    h.execute(&world, CreateOperation::new(&world, "Cut", MILL, SrcRef::Entity("part".into()), contour_params()).expect("a contour"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    let plug = moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(plug)));
    let shift = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", shift).expect("move"));
    h.execute(&world, TagFixture::new(&world, "other", Some("Setup1")).expect("tag"));
    h.execute(&world, TurnFixture::new(&world, "other", 2, -90.0).expect("turn of the fixture"));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the live turn marks a turned imported fixture");
}

/// #8879 row 6: one review of the held older file is enough, also after the
/// next save and load.
#[test]
fn one_review_of_the_older_file_survives_the_next_save() {
    let (world, _h, _folder) = turned_part(SrcRef::Entity("part".into()));
    let old = opened(&older(&save_text(&world).unwrap()));
    assert_eq!(notes(&old, "Cut"), [DIRECTION], "the older file holds");
    History::default().execute(&old, MarkOperationReviewed::new(&old, "Cut").expect("one review"));
    let done = new_world();
    open(&done, &save_text(&old).unwrap()).unwrap();
    assert!(notes(&done, "Cut").is_empty(), "one review is enough");
}

/// #8879 row 7: a folder made after the turn states its own direction. The
/// load asks nothing of it.
#[test]
fn a_folder_made_after_the_turn_does_not_ask() {
    let (world, mut h) = document(Case::Baked, MILL);
    h.execute(&world, CreateOperation::new(&world, "Cut", MILL, SrcRef::Entity("part".into()), contour_params()).expect("a contour"));
    let rot = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
    h.execute(&world, MoveModel::new(&world, "part", Location { rot, ..Default::default() }).expect("turn of the part"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    let own = new_world();
    open(&own, &save_text(&world).unwrap()).unwrap();
    assert!(!notes(&own, "Cut").iter().any(|n| n == DIRECTION), "the folder states its own direction");
}