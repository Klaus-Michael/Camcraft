//! #8605: a fixture command asks for a check of each operation on the body that
//! it moved, on its stock, or on a DXF profile on that stock. The rule reads no
//! field, so each row here is a field that a list of "the stored places" missed.
//! Provenance: the third review of #8726, and our own list of the fields there.
use super::*;
use camcraft_app::commands::turn_places::Places;
use camcraft_app::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary, GeoSel, Tilt};
use camcraft_app::schema::Operation;

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-15\n20\n-15\n10\n15\n20\n-15\n10\n15\n20\n15\n10\n-15\n20\n15\n0\nENDSEC\n0\nEOF\n";

const FIELDS: [&str; 10] = [
    "nothing at all on the stock", "tilted plane on the stock", "face of the stock", "profile on the stock", "picks on the part and on the stock",
    "nothing at all on the part", "tilted plane on the part", "typed heights on the part", "height from the stock, on the part", "the stock as a boundary, on the part",
];

fn resolved_heights(p: &mut OpParams, top: Height) {
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = p else { panic!("expected Contour") };
    let from = |r, z| Height::of(r, z);
    (*clearance_z, *retract_z) = (from(HeightReference::TopOfModel, 20.0), from(HeightReference::TopOfModel, 10.0));
    (*top_z, *bottom_z) = (top, from(HeightReference::BottomOfModel, 0.0));
}

fn top_of(world: &World, name: &str) -> GeoSel {
    let found = model::features_of(world, &model::find_by_name(world, name).expect("the body")).expect("its faces");
    let up = found.faces.iter().filter(|f| f.normal[2].abs() > 0.9).max_by(|a, b| a.offset.total_cmp(&b.offset)).expect("a top");
    GeoSel { entity: name.into(), feature: operation::FeatureSel::Face(up.id) }
}

/// The document with the operation `Cut`, which holds `field`. The field goes
/// into the stored operation: the table reads the rule, not the doors of a kind.
fn job(field: &str) -> (World, History) {
    let tool = "EM-0400-2FL";
    let (world, mut h) = document(Case::Baked, tool);
    h.execute(&world, camcraft_app::commands::ImportDxf::from_bytes(&world, None, "plate.dxf", DXF.as_bytes(), &Default::default()).expect("profile"));
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Entity("part".into()), contour_params()).expect("create"));
    let e = model::find_by_name(&world, "Cut").unwrap();
    let mut op = model::operation_of(&world, &e).unwrap();
    let top = Height::of(HeightReference::TopOfModel, 0.0);
    if !field.starts_with("typed") {
        resolved_heights(&mut op.params, if field.starts_with("height") { Height::of(HeightReference::TopOfStock, 0.0) } else { top });
    }
    if field.starts_with("tilted") {
        op.params = a_slot().0;
        *op.params.tilt_slot().expect("a slot takes a tilt") = Some(Tilt { a_deg: 90.0, b_deg: 0.0, origin: [3.0, 4.0, 5.0], basis_version: 1 });
    }
    let stock = camcraft_app::setup::stock_entity_name(&world, Some("Setup1"));
    op.src = match field {
        "face of the stock" => SrcRef::Selection(vec![top_of(&world, &stock)]),
        "picks on the part and on the stock" => SrcRef::Selection(vec![top_of(&world, "part"), top_of(&world, &stock)]),
        "profile on the stock" => SrcRef::Entity("plate".into()),
        f if f.ends_with("on the stock") => SrcRef::Stock,
        _ => SrcRef::Entity("part".into()),
    };
    if field.starts_with("the stock as a boundary") {
        op.area = AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock }], ..Default::default() };
    }
    e.entity_view(&world).set(op);
    (world, h)
}

fn cut(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap()
}

fn shifts() -> [(&'static str, Location); 3] {
    let half = setup_align::rotation_from_angles([0.0, 0.0, 180.0]).expect("finite");
    let shift = |x, z| Location { pos: Point3::new(x, 0.0, z), ..Default::default() };
    [("along X", shift(-8.0, 0.0)), ("up", shift(0.0, 5.0)), ("half turn", Location { rot: half, ..Default::default() })]
}

/// A place that cannot go along is refused by name: nothing moves then.
fn refused(field: &str, how: &str) -> bool {
    field == "tilted plane on the part" && how == "half turn"
}

#[test]
fn the_move_of_a_fixture_asks_for_each_operation_on_it_and_on_its_stock() {
    let mut silent = Vec::new();
    for (field, (how, to)) in FIELDS.into_iter().flat_map(|f| shifts().map(|s| (f, s))) {
        let (world, mut h) = job(field);
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        assert!(notes(&world, "Cut").is_empty(), "{field}: a tag moves nothing");
        let before = cut(&world);
        let command = MoveFixture::new(&world, "part", to);
        if refused(field, how) {
            let why = command.err().expect("a tilted plane does not turn").to_string();
            assert!(why.contains("clear the tilted plane"), "{why}");
            continue;
        }
        h.execute(&world, command.unwrap_or_else(|e| panic!("{field}, {how}: {e}")));
        if notes(&world, "Cut") != [LOOSE] {
            silent.push(format!("{field}, {how}: {:?}", notes(&world, "Cut")));
        }
        let after = cut(&world);
        assert_eq!(after != before, field == "tilted plane on the part", "{field}, {how}: only a place on the body goes along");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty() && cut(&world) == before, "{field}, {how}: undo");
        assert!(h.redo(&world) && cut(&world) == after, "{field}, {how}: redo");
    }
    assert!(silent.is_empty(), "{} rows with no question\n{}", silent.len(), silent.join("\n"));
}

#[test]
fn a_paste_after_the_move_of_a_fixture_asks_with_the_tag_and_without_it() {
    let mut silent = Vec::new();
    for (field, (how, to)) in FIELDS.into_iter().flat_map(|f| shifts().map(|s| (f, s))) {
        for (tagged_first, untagged) in [(false, false), (true, false), (false, true), (true, true)] {
            let (world, mut h) = job(field);
            let tag = |h: &mut History| h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
            if tagged_first {
                tag(&mut h);
            }
            let mut op = cut(&world);
            let places = Places::copy(&world, &op);
            h.execute(&world, camcraft_app::commands::DeleteOperation::new(&world, "Cut").expect("cut"));
            if !tagged_first {
                tag(&mut h);
            }
            h.execute(&world, MoveFixture::new(&world, "part", to).expect("no operation is in the document"));
            if untagged {
                h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
            }
            let mut said = Vec::new();
            let result = places.place(&world, "Cut", &mut op, &mut said);
            if result.is_ok() && said != [LOOSE] {
                silent.push(format!("{field}, {how}, tagged_first={tagged_first} untagged={untagged}: {said:?}"));
            }
            // By name, and only for the plane that cannot turn.
            if let Err(why) = result {
                assert!(field.starts_with("tilted") && how == "half turn" && why.to_string().contains("clear the tilted plane"), "{field}, {how}: {why}");
            }
        }
    }
    assert!(silent.is_empty(), "{} rows with no question\n{}", silent.len(), silent.join("\n"));
}

/// The body did not move between the copy and the paste: no question, with a
/// tag or without one.
#[test]
fn a_paste_with_no_move_asks_nothing() {
    for (field, tagged) in FIELDS.into_iter().flat_map(|f| [(f, false), (f, true)]) {
        let (world, mut h) = job(field);
        let mut op = cut(&world);
        let (places, before, mut said) = (Places::copy(&world, &op), op.clone(), Vec::new());
        if tagged {
            h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        }
        places.place(&world, "Cut2", &mut op, &mut said).expect("nothing moved");
        assert!(said.is_empty() && op == before, "{field}, tagged={tagged}: {said:?}");
    }
}

/// A contour of the stock holds no place. Its part goes 8 mm along X, and the
/// contour does not: the post waits for the user, also after the tag is gone.
#[test]
fn the_post_waits_for_the_check_of_an_operation_with_no_stored_place() {
    let (world, mut h) = job("nothing at all on the stock");
    posts(&world, &mut h).expect("a contour of the stock");
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, MoveFixture::new(&world, "part", shifts()[0].1).expect("move"));
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "held");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the user confirms"));
    // The user has checked. The gouge check of this path goes on by itself.
    assert!(!posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "checked");
}

/// One hole of the Drill is on no hole of the part, so the move asks for a new
/// list too. The new list answers that, and not the question on the other places.
#[test]
fn a_new_list_of_holes_does_not_answer_the_question_on_the_other_places() {
    use camcraft_app::commands::turn_places::REPICK;
    let (world, mut h) = upright_drill();
    let e = model::find_by_name(&world, "Cut").unwrap();
    let mut op = cut(&world);
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes[0].xy.x += 3.0;
    e.entity_view(&world).set(op);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, MoveFixture::new(&world, "part", shifts()[0].1).expect("move"));
    assert_eq!(notes(&world, "Cut"), [LOOSE, REPICK]);
    let found = operation::detect_holes(&world, "Cut", &cut(&world).params, Some("Setup1"), &SrcRef::Entity("part".into())).expect("the holes");
    h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).expect("a new list"));
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the holes are right, and nobody looked at the heights");
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "held");
}

/// Two bodies without a tag at the copy: nothing shows which one is the part.
/// One of them gets a tag and moves, so the paste asks.
#[test]
fn a_paste_asks_when_one_of_several_bodies_moved_as_a_fixture() {
    for (field, second) in ["nothing at all on the stock", "profile on the stock", "face of the stock"].into_iter().flat_map(|f| [(f, false), (f, true)]) {
        let (world, mut h) = job(field);
        body_beside(&world, &mut h, 0);
        let mut op = cut(&world);
        let (places, mut said) = (Places::copy(&world, &op), Vec::new());
        let name = if second { "block0" } else { "part" };
        h.execute(&world, TagFixture::new(&world, name, Some("Setup1")).expect("tag"));
        h.execute(&world, MoveFixture::new(&world, name, shifts()[0].1).expect("move"));
        h.execute(&world, UntagFixture::new(&world, name).expect("untag"));
        places.place(&world, "Cut2", &mut op, &mut said).expect("a question");
        assert_eq!(said, [LOOSE], "{field}, {name}");
    }
}

/// A plate that CamCraft made asks nothing of the operations on a stock beside
/// it. An operation that cuts the plate itself is on the body that moved.
#[test]
fn an_operation_that_cuts_a_plate_asks_when_the_plate_moves() {
    for on_plate_itself in [false, true] {
        let (world, mut h) = job("nothing at all on the stock");
        let plate = on_plate(&world, &mut h);
        if on_plate_itself {
            let e = model::find_by_name(&world, "Cut").unwrap();
            e.entity_view(&world).set(Operation { src: SrcRef::Entity(plate.clone()), ..cut(&world) });
        }
        let at = model::transform_of(&world, &model::find_by_name(&world, &plate).unwrap()).unwrap();
        let to = Location { pos: Point3::new(at.pos.x + 7.0, at.pos.y, at.pos.z), ..at };
        h.execute(&world, MoveFixture::new(&world, &plate, to).expect("move"));
        assert_eq!(notes(&world, "Cut").is_empty(), !on_plate_itself, "on the plate: {on_plate_itself}");
    }
}
