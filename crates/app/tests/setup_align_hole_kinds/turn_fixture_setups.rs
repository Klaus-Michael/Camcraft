//! #8605: an operation that goes to a setup whose stock is made from another
//! body asks for a check when a tag hides the part on one side: nothing says
//! then how its places go along. Provenance: a pre-read of #8726.
use super::*;
use camcraft_app::commands::turn_places::{Places, SHAPE};
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, ImportDxf, SetOperationSetup};
use camcraft_app::operation::{FeatureSel, GeoSel, Tilt};
use camcraft_app::schema::Operation;

fn cut(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap()
}

fn set_cut(world: &World, op: Operation) {
    model::find_by_name(world, "Cut").unwrap().entity_view(world).set(op);
}

/// The part that the stock of a setup names: none (a box with several bodies),
/// or the body that it is made from. `jaw` and `clamp` have a tag: unknown.
/// `BESIDE` is a box around `other` only.
const SEVERAL: &str = "none";
const BESIDE: &str = "none, beside";
const TAGGED: [&str; 2] = ["jaw", "clamp"];
const X: f64 = 30.0;

fn shifted(world: &World, body: &str, by: f64) -> Location {
    let at = model::transform_of(world, &model::find_by_name(world, body).unwrap()).unwrap_or_default();
    Location { pos: Point3::new(at.pos.x + by, at.pos.y, at.pos.z), ..at }
}

fn x_of_body(world: &World, body: &str) -> f64 {
    shifted(world, body, 0.0).pos.x
}

/// The stock of the active setup.
fn set_stock(world: &World, h: &mut History, body: &str) {
    let block = |dx, x| (StockShape::Box { dx, dy: 200.0, dz: 40.0 }, Location { pos: Point3::new(x, 0.0, -20.0), ..Default::default() });
    let (shape, at) = match body {
        SEVERAL => block(400.0, 0.0),
        BESIDE => block(40.0, -30.0),
        _ => (StockShape::FromModel { source: body.into() }, Location::default()),
    };
    h.execute(world, SetStock::new(world, shape, at).expect("the stock"));
}

/// The bodies of a document.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bodies {
    Four,
    Part,
    /// The part, and a plate that CamCraft made.
    PartAndPlate,
    /// A stock only.
    None,
}

/// Four bodies, two setups, and a Slot on the stock of Setup1 that starts at
/// X30. Setup1 has the stock `old`, Setup2 the stock `new`.
fn pair(old: &str, new: &str, tilted: bool) -> (World, History) {
    pair_of(Bodies::Four, old, new, tilted)
}

fn pair_of(bodies: Bodies, old: &str, new: &str, tilted: bool) -> (World, History) {
    let (p, tool) = a_slot();
    let (world, mut h) = document(Case::Baked, tool);
    let four = bodies == Bodies::Four;
    for (name, x) in [("other", -30.0), ("jaw", -90.0), ("clamp", 90.0)].into_iter().filter(|_| four) {
        let cube = camcraft_app::geometry::cube(Point3::new(-10.0, -10.0, -5.0), Point3::new(10.0, 10.0, 5.0));
        h.execute(&world, ImportModel::from_mesh(name, cube));
        h.execute(&world, MoveModel::new(&world, name, shifted(&world, name, x)).expect("move"));
    }
    h.execute(&world, MoveModel::new(&world, "part", shifted(&world, "part", 30.0)).expect("move"));
    if bodies == Bodies::None {
        h.execute(&world, DeleteEntity::new(&world, "part").expect("a stock only"));
    }
    if bodies == Bodies::PartAndPlate {
        let plate = plate::preset("300 x 300 mm").map(plate::PlatePreset::params).expect("preset");
        let at = Location { pos: Point3::new(0.0, 0.0, -80.0), ..Default::default() };
        h.execute(&world, InsertPlate::new(&world, &plate, None, PlatePlacement::At(at)).expect("a plate"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    for (setup, body) in [("Setup2", new), ("Setup1", old)] {
        if camcraft_app::setup::active(&world).as_deref() != Some(setup) {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        }
        set_stock(&world, &mut h, body);
    }
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    let mut op = cut(&world);
    let OpParams::Slot { a, .. } = &mut op.params else { panic!("expected Slot") };
    a.x = X;
    if tilted {
        *op.params.tilt_slot().expect("a slot takes a tilt") = Some(Tilt { a_deg: 90.0, b_deg: 0.0, origin: [X, 4.0, 5.0], basis_version: 1 });
    }
    set_cut(&world, op);
    for body in TAGGED.into_iter().filter(|_| four) {
        h.execute(&world, TagFixture::new(&world, body, Some("Setup1")).expect("tag"));
    }
    assert!(notes(&world, "Cut").is_empty());
    (world, h)
}

/// X of the place that the Slot stores: its start, or its tilted plane.
fn x_of(op: &Operation) -> f64 {
    let mut params = op.params.clone();
    if let Some(Some(tilt)) = params.tilt_slot() {
        return tilt.origin[0];
    }
    let OpParams::Slot { a, .. } = params else { panic!("expected Slot") };
    a.x
}

fn known(body: &str) -> bool {
    body == "part" || body == "other"
}

/// Whether nothing says how a place gets from the one stock to the other. A
/// known part that is in the new box too is still the part.
fn is_open(old: &str, new: &str) -> bool {
    !(old == new || known(old) && (known(new) || new == SEVERAL))
}

/// The questions of a place that goes from `old` to `new`. #8880: "part" and
/// "other" have different shapes, so that way asks for the shape.
fn questions(old: &str, new: &str, loose: bool) -> Vec<&'static str> {
    let shape = old != new && known(old) && known(new);
    [(loose, LOOSE), (shape, SHAPE)].into_iter().filter_map(|(asks, note)| asks.then_some(note)).collect()
}

/// Each pair of an old and a new part, each body that moves in between, each
/// way. The place is right on the new part, or it stays and the user is asked.
#[test]
fn a_place_goes_from_part_to_part_or_stays_and_asks() {
    let (mut bad, mut rows) = (Vec::new(), 0);
    for (old, new) in [SEVERAL, "part", "jaw"].into_iter().flat_map(|o| [SEVERAL, BESIDE, "part", "other", "jaw", "clamp"].map(|n| (o, n))) {
        for (mover, tilted) in [None, Some("part"), Some("other"), Some("jaw"), Some("clamp")].into_iter().flat_map(|m| [(m, false), (m, true)]) {
            let (world, mut h) = pair(old, new, tilted);
            let mut check = |way: &str, got: f64, asked: &[String], from: f64, moved: bool| {
                let to = if known(new) { x_of_body(&world, new) } else { x_of_body(&world, "part") };
                let place = if known(old) && !TAGGED.contains(&new) { X + to - from } else { X };
                let question = moved || is_open(old, new);
                rows += 1;
                if (got - place).abs() > 1e-9 || asked != questions(old, new, question) {
                    bad.push(format!("{old} to {new}, {mover:?} moved, tilted={tilted}, {way}: X{got} for X{place}, {asked:?}, question={question}"));
                }
            };
            let start = if known(old) { x_of_body(&world, old) } else { 0.0 };
            let before = cut(&world);
            let places = Places::copy(&world, &before);
            // The change of the setup is one step: nothing moves in it.
            if mover.is_none() {
                h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("the operation goes there"));
                let (after, asked) = (cut(&world), notes(&world, "Cut"));
                check("setup", x_of(&after), &asked, start, false);
                assert!(h.undo(&world) && cut(&world) == before && notes(&world, "Cut").is_empty(), "{old} to {new}: undo");
                assert!(h.redo(&world) && cut(&world) == after && notes(&world, "Cut") == asked, "{old} to {new}: redo");
            }
            if let Some(body) = mover {
                let to = shifted(&world, body, 8.0);
                if TAGGED.contains(&body) {
                    h.execute(&world, MoveFixture::new(&world, body, to).expect("move the fixture"));
                } else {
                    h.execute(&world, MoveModel::new(&world, body, to).expect("move the part"));
                }
            }
            let (mut pasted, mut said) = (Operation { setup: Some("Setup2".into()), ..before }, Vec::new());
            places.place(&world, "Cut2", &mut pasted, &mut said).expect("a paste");
            let moved = mover.is_some_and(|m| m == old || (old == SEVERAL && known(m)));
            check("paste", x_of(&pasted), &said, start, moved);
        }
    }
    assert_eq!(rows, 18 * 2 * 6);
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
}

/// The stock of the setup changes between the copy and the paste: the name of
/// the stock stays, and it holds another body. By a face of the stock too.
#[test]
fn a_paste_into_a_setup_with_a_new_stock_is_right_or_asks() {
    let (mut bad, mut rows) = (Vec::new(), 0);
    for (old, new) in [SEVERAL, "part", "jaw"].into_iter().flat_map(|o| [SEVERAL, BESIDE, "part", "other", "jaw", "clamp"].map(|n| (o, n))) {
        for (tilted, by_face) in [(false, false), (true, false), (false, true), (true, true)] {
            let (world, mut h) = pair(old, "part", tilted);
            let mut op = cut(&world);
            if by_face {
                op.src = SrcRef::Selection(vec![top_of_stock(&world)]);
            }
            let (places, mut said) = (Places::copy(&world, &op), Vec::new());
            set_stock(&world, &mut h, new);
            places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
            let place = if known(old) && known(new) { X + x_of_body(&world, new) - x_of_body(&world, old) } else { X };
            rows += 1;
            if (x_of(&op) - place).abs() > 1e-9 || said != questions(old, new, is_open(old, new)) {
                bad.push(format!("{old} to {new}, tilted={tilted}, by_face={by_face}: X{} for X{place}, {said:?}", x_of(&op)));
            }
        }
    }
    assert_eq!(rows, 72);
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
}

/// One part or none in the document, by each way to a new stock. The part is
/// the only one, also beside the stock, so the place stays where it is: right
/// when the part is in both stocks, and else the user is asked. With no part an
/// equal block asks nothing.
#[test]
fn an_operation_with_one_part_or_none_asks_when_its_stock_is_another_one() {
    let (mut bad, mut rows) = (Vec::new(), 0);
    for (bodies, stocks) in [(Bodies::Part, vec![SEVERAL, BESIDE, "part"]), (Bodies::PartAndPlate, vec![SEVERAL, BESIDE, "part"]), (Bodies::None, vec![SEVERAL, BESIDE])] {
        for (old, new) in stocks.iter().flat_map(|o| stocks.iter().map(move |n| (*o, *n))) {
            let open = old != new && (bodies == Bodies::None || old == BESIDE || new == BESIDE);
            for (tilted, way) in [false, true].into_iter().flat_map(|t| ["setup", "paste", "stock", "stock, by a face"].map(|w| (t, w))) {
                let (world, mut h) = pair_of(bodies, old, new, tilted);
                let mut op = cut(&world);
                if way == "stock, by a face" {
                    op.src = SrcRef::Selection(vec![top_of_stock(&world)]);
                }
                let (places, mut said) = (Places::copy(&world, &op), Vec::new());
                if way == "setup" {
                    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("the operation goes there"));
                    (op, said) = (cut(&world), notes(&world, "Cut"));
                } else {
                    if way == "paste" { op.setup = Some("Setup2".into()) } else { set_stock(&world, &mut h, new) }
                    places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
                }
                rows += 1;
                if (x_of(&op) - X).abs() > 1e-9 || said != vec![LOOSE; usize::from(open)] {
                    bad.push(format!("{bodies:?}, {old} to {new}, tilted={tilted}, {way}: X{}, {said:?}, question={open}", x_of(&op)));
                }
                if way == "setup" && open && !tilted {
                    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{bodies:?}, {old} to {new}: held");
                }
            }
        }
    }
    assert_eq!(rows, (9 + 9 + 4) * 8);
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
}

/// Each way in which a stock or a body changes between the copy and the paste,
/// and its undo. After the undo all is as it was at the copy: no question. A
/// new tag moves nothing, so the place stays right.
#[test]
fn a_change_that_is_undone_before_the_paste_asks_nothing() {
    for old in [SEVERAL, "part", "jaw"] {
        for way in ["stock", "part", "jaw", "turn", "tag", "untag", "import"] {
            let (world, mut h) = pair(old, "part", false);
            let before = cut(&world);
            let places = Places::copy(&world, &before);
            let paste = || {
                let (mut op, mut said) = (before.clone(), Vec::new());
                places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
                (x_of(&op), said)
            };
            match way {
                "stock" => set_stock(&world, &mut h, BESIDE),
                "part" => h.execute(&world, MoveModel::new(&world, "part", shifted(&world, "part", 8.0)).expect("move")),
                "jaw" => h.execute(&world, MoveFixture::new(&world, "jaw", shifted(&world, "jaw", 8.0)).expect("move")),
                "turn" => h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn")),
                "tag" => h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag")),
                "untag" => h.execute(&world, UntagFixture::new(&world, "jaw").expect("untag")),
                _ => body_beside(&world, &mut h, 0),
            }
            if ["tag", "untag", "import"].contains(&way) {
                assert_eq!(paste().0, X, "{old}, {way}: nothing moved");
            }
            assert!(h.undo(&world), "{old}, {way}");
            assert_eq!(paste(), (X, Vec::new()), "{old}, {way}: undone");
        }
    }
}

/// An older file with a second body beside the stock: nothing names the part,
/// and the holes are on no hole of any body.
#[test]
fn an_older_file_with_two_bodies_asks_for_the_holes_beside_a_turned_part() {
    use camcraft_app::commands::turn_places::{CHECK, DIRECTION};
    use camcraft_app::project::{open, save_text};
    let read = |w: &World| serde_json::from_str::<serde_json::Value>(&save_text(w).unwrap()).unwrap();
    let row_of = |file: &serde_json::Value| file["entities"].as_array().unwrap().iter().position(|e| e["name"] == "part").expect("the part");
    for (by_face, turned) in [(false, true), (true, true), (false, false), (true, false)] {
        let (world, mut h) = on_the_stock_by(false, by_face);
        body_beside(&world, &mut h, 0);
        let mut file = read(&world);
        if turned {
            turn_part(&world, &mut h);
            h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
            let (at, after) = (row_of(&file), read(&world));
            file["entities"][at] = after["entities"][row_of(&after)].clone();
        }
        let old = new_world();
        open(&old, &file.to_string()).unwrap();
        let asked = if turned { vec![CHECK, DIRECTION] } else { Vec::new() };
        assert_eq!(notes(&old, "Cut"), asked, "by_face={by_face} turned={turned}");
        assert_eq!(posts(&old, &mut History::default()).is_err_and(|why| why.contains("review")), turned, "by_face={by_face} turned={turned}");
    }
}

/// The body moves while the operation stays in its setup.
#[test]
fn a_place_goes_with_its_part_or_stays_and_asks() {
    for (old, body, goes, asks) in [
        ("part", "part", true, false), ("part", "jaw", false, false), ("part", "other", false, false),
        ("jaw", "jaw", false, true), ("jaw", "clamp", false, false), ("jaw", "part", false, false),
        (SEVERAL, "jaw", false, false),
    ] {
        let (world, mut h) = pair(old, "part", false);
        let before = cut(&world);
        let to = shifted(&world, body, 8.0);
        if TAGGED.contains(&body) {
            h.execute(&world, MoveFixture::new(&world, body, to).expect("move the fixture"));
        } else {
            h.execute(&world, MoveModel::new(&world, body, to).expect("move the part"));
        }
        let (after, asked) = (cut(&world), notes(&world, "Cut"));
        let place = if goes { X + 8.0 } else { X };
        assert!((x_of(&after) - place).abs() < 1e-9, "{old}, {body} moves: X{} for X{place}", x_of(&after));
        assert_eq!(asked.contains(&LOOSE.to_owned()), asks, "{old}, {body} moves: {asked:?}");
        assert!(h.undo(&world) && cut(&world) == before && notes(&world, "Cut").is_empty(), "{old}, {body}: undo");
        assert!(h.redo(&world) && cut(&world) == after && notes(&world, "Cut") == asked, "{old}, {body}: redo");
    }
}

/// The question holds the post, also when the operation comes from the unknown
/// part.
#[test]
fn the_post_waits_when_the_operation_goes_to_or_from_an_unknown_part() {
    for (old, new) in [("part", "jaw"), ("jaw", "part")] {
        let (world, mut h) = pair(old, new, false);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("the operation goes there"));
        assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{old} to {new}");
    }
}

/// Picks on two DXF profiles name no part, and need none: the profiles ride the
/// stock, and so do the places.
#[test]
fn a_paste_of_picks_on_two_profiles_goes_along_with_the_stock() {
    const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-15\n20\n-15\n10\n15\n20\n-15\n10\n15\n20\n15\n10\n-15\n20\n15\n0\nENDSEC\n0\nEOF\n";
    for profiles in [vec!["one"], vec!["one", "two"]] {
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        let shape = StockShape::FromModel { source: "part".into() };
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("a stock made from the part"));
        for name in &profiles {
            h.execute(&world, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), DXF.as_bytes(), &Default::default()).expect("profile"));
        }
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
        let layer = |n: &&str| GeoSel { entity: (*n).into(), feature: FeatureSel::SketchLayer("cut".into()) };
        let mut op = Operation { src: SrcRef::Selection(profiles.iter().map(layer).collect()), ..cut(&world) };
        let (places, mut said) = (Places::copy(&world, &op), Vec::new());
        let OpParams::Slot { a: before, .. } = op.params else { panic!("expected Slot") };
        let shift = Location { pos: Point3::new(8.0, 0.0, 0.0), ..Default::default() };
        h.execute(&world, MoveModel::new(&world, "part", shift).expect("move the part"));
        places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
        let OpParams::Slot { a, .. } = op.params else { panic!("expected Slot") };
        assert!((a.x - before.x - 8.0).abs() < 1e-9 && said == [LOOSE], "{profiles:?}: {} to {}, {said:?}", before.x, a.x);
    }
}
