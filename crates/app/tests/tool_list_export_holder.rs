//! #8036: the Holder column of the exported tool list (CSV and plain text)
//! says what holder the tool really has: a library holder by name with
//! its gauge length, a drawn profile, an imported body, a component stack,
//! the plain holder cylinder, or `none`. Lengths are mm. A tool name or a
//! holder name with a comma and a quote is quoted in the CSV and whole in
//! the text. A document whose tools have no body reads as it always did.
//!
//! Provenance: our own tests over our own tool records.
//!
//! Gate map (#8036): covers app::tool_holder_read, app::tool_list_export.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::holder_library::HolderRef;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::ToolBody;
use camcraft_app::spun::{SpunPoint, SpunProfile};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_assembly::ASSEMBLY_SOURCE;
use camcraft_app::tool_body::{build_library, build_spun, set_body};
use camcraft_app::tool_holder_read::{self, ToolHolder};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, tool_list_export};

const BASE: &str = "EM-0400-2FL";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn drawn() -> ToolBody {
    let points = [(60.0, 0.0), (60.0, 15.0), (95.0, 22.0), (95.0, 0.0)].map(|(z, r)| SpunPoint::line(z, r)).to_vec();
    build_spun(SpunProfile::new(points).expect("profile"))
}

fn library(entry: &str) -> ToolBody {
    let e = camcraft_app::holder_library::find(entry).expect("entry");
    build_library(&HolderRef::to(&e, 70.0, 45.0)).expect("library body")
}

/// A world with one face operation per tool; `tools` are (name, body).
fn doc(tools: &[(&str, Option<ToolBody>)]) -> World {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let base = catalog().into_iter().find(|(n, _)| *n == BASE).map(|(_, t)| t).expect("tool");
    for (i, (name, body)) in tools.iter().enumerate() {
        h.execute(&world, AddTool::new(&world, name, base.clone()).expect("add tool"));
        if let Some(b) = body {
            let e = model::find_by_name(&world, name).expect("tool entity");
            set_body(&world, &e, Some(b));
        }
        let op = CreateOperation::new(&world, &format!("Face{i}"), name, SrcRef::Stock, face());
        h.execute(&world, op.expect("operation"));
    }
    world
}

/// One CSV line of the list, split at the cells' own commas outside quotes.
fn holder_cells(csv: &str) -> Vec<String> {
    csv.split("\r\n")
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (mut cells, mut cur, mut quoted) = (Vec::new(), String::new(), false);
            let mut it = l.chars().peekable();
            while let Some(c) = it.next() {
                match c {
                    '"' if quoted && it.peek() == Some(&'"') => {
                        cur.push('"');
                        it.next();
                    }
                    '"' => quoted = !quoted,
                    ',' if !quoted => cells.push(std::mem::take(&mut cur)),
                    c => cur.push(c),
                }
            }
            cells.push(cur);
            cells[4].clone()
        })
        .collect()
}

fn kinds() -> Vec<(&'static str, Option<ToolBody>)> {
    let mut assembly = drawn();
    assembly.source = ASSEMBLY_SOURCE.to_owned();
    let mut mesh = drawn();
    mesh.spun = None;
    mesh.source = "my,\"vise\" holder.stl".to_owned();
    vec![
        ("A-LIB", Some(library("BT40 ER32"))),
        ("B-DRAWN", Some(drawn())),
        ("C-MESH", Some(mesh)),
        ("D-STACK", Some(assembly)),
        ("E-CYL", None),
    ]
}

#[test]
fn each_kind_of_holder_reads_in_csv_and_in_text() {
    let world = doc(&kinds());
    let want = ["BT40 ER32 x 115.000", "Drawn", "\"Body my,\"\"vise\"\" holder.stl\"", "Assembly"];
    let csv = tool_list_export::csv(&world, None);
    let cells = holder_cells(&csv);
    let plain: Vec<String> = want.iter().map(|w| w.trim_matches('"').replace("\"\"", "\"")).collect();
    assert_eq!(&cells[..4], &plain[..], "{csv}");
    assert!(csv.contains(want[2]), "a holder name with a comma and a quote is quoted: {csv}");
    let cylinder = cells[4].clone();
    assert!(cylinder == "none" || cylinder.contains(" x "), "{cylinder}");
    let text = tool_list_export::text(&world, None);
    for cell in &plain {
        assert!(text.contains(cell.as_str()), "the text has {cell} whole: {text}");
    }
}

#[test]
fn the_text_column_grows_to_the_longest_holder_and_no_cell_is_cut() {
    let world = doc(&kinds());
    let text = tool_list_export::text(&world, None);
    // Every line puts the Operations cell at the same column.
    let at = |l: &str, key: &str| l.find(key).expect("column");
    let head = text.lines().nth(1).expect("header");
    let ops = at(head, "Operations");
    for (i, line) in text.lines().skip(2).take(5).enumerate() {
        assert_eq!(at(line, &format!("Face{i}")), ops, "{text}");
    }
}

#[test]
fn the_reading_names_each_kind() {
    let world = doc(&kinds());
    let read = |name: &str| {
        let e = model::find_by_name(&world, name).expect("entity");
        let t = model::tool_of(&world, &e).expect("tool");
        tool_holder_read::of(&world, &e, &t)
    };
    assert_eq!(read("A-LIB"), ToolHolder::Library { entry: "BT40 ER32".to_owned(), gauge: Some(115.0) });
    assert_eq!(read("B-DRAWN"), ToolHolder::Drawn);
    assert_eq!(read("C-MESH"), ToolHolder::Body { source: "my,\"vise\" holder.stl".to_owned() });
    assert_eq!(read("D-STACK"), ToolHolder::Assembly);
    assert!(matches!(read("E-CYL"), ToolHolder::Cylinder { .. } | ToolHolder::None));
}

#[test]
fn a_tool_name_with_a_comma_and_a_quote_is_quoted_and_a_bodyless_tool_reads_as_before() {
    let name = "T,\"6\"";
    let world = doc(&[(name, None)]);
    let base = catalog().into_iter().find(|(n, _)| *n == BASE).map(|(_, t)| t).expect("tool");
    let holder = if base.holder_d > 0.0 && base.holder_len > 0.0 {
        format!("{:.3} x {:.3}", base.holder_d, base.holder_len)
    } else {
        "none".to_owned()
    };
    let want = format!("1,\"T,\"\"6\"\"\",{:.3},{},{holder},Face0\r\n", base.diameter, base.kind);
    let csv = tool_list_export::csv(&world, None);
    assert_eq!(csv, format!("T,Tool,Diameter mm,Kind,Holder,Operations\r\n{want}"));
    let text = tool_list_export::text(&world, None);
    assert!(text.contains(&format!("{holder:<20} Face0\n")), "{text}");
}

/// The bodies as the app builds them: a component stack by
/// `SetToolAssembly`, an imported mesh by `SetToolBody::from_file`, a
/// library holder by `SetToolHolder`'s own builder. The list says
/// `Assembly`, `Body <file name>` and the library holder's name.
#[test]
fn bodies_the_app_builds_read_in_the_exported_list() {
    use camcraft_app::commands::{SetToolAssembly, SetToolBody, UpsertDocumentComponent};
    use camcraft_app::schema::AssemblyLink;
    use camcraft_app::tools::{Tool, ToolKind};
    use camcraft_tools::component::{ComponentKind, CuttingItem, InsertSeat, ToolComponent};
    use camcraft_tools::component_geometry::{ComponentBody, ComponentGeometry};
    use camcraft_tools::connection_code::ConnectionCode;
    use camcraft_tools::frame::Frame;
    use camcraft_tools::insert_iso1832::InsertSpec;
    use camcraft_tools::insert_seat::HolderDesignation;
    use camcraft_tools::tool_assembly::Mount;

    let code = |t: &str| ConnectionCode::parse(t).expect("connection code");
    let p = SpunPoint::line;
    let hbody = ComponentBody::new(vec![p(0.0, 0.0), p(0.0, 25.0), p(50.0, 25.0), p(50.0, 0.0)], -50.0).expect("body");
    let holder = ToolComponent::new("bt40-cyl20", "BT40 CYL 20", ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("CYL 20") })
        .expect("holder");
    let hgeo = ComponentGeometry::axial("CSW", 50.0, Some(hbody)).expect("geometry");
    let seat = HolderDesignation::parse("SCLCR2020K09").expect("holder code").seat;
    let fly = ToolComponent::new(
        "fly-25",
        "fly-25",
        ComponentKind::ToolItem { mcs: code("CYL 20"), seats: vec![InsertSeat { port: "CSW1".into(), spec: seat }] },
    )
    .expect("cutter body");
    let frame = Frame::new([12.5, 0.0, -60.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("frame");
    let fgeo = ComponentGeometry::new(vec![("CSW1".into(), frame)], None, None).expect("geometry");
    let spec = InsertSpec::parse("CCMT09T304").expect("insert");
    let insert = ToolComponent::new("insert-cc", "CCMT09T304", ComponentKind::CuttingItem(CuttingItem::Insert(spec))).expect("insert");

    let world = doc(&[("A-LIB", None), ("B-MESH", None)]);
    let mut h = History::default();
    for (c, g) in [(holder, hgeo), (fly, fgeo), (insert, ComponentGeometry::default())] {
        h.execute(&world, UpsertDocumentComponent::new(&world, c, g).expect("component"));
    }
    let cutter = Tool { kind: ToolKind::BullNose, diameter: 20.0, corner_r: 0.2, flute_len: 5.0, shank_d: 20.0, ..catalog().into_iter().find(|(n, _)| *n == "EM-1200-2FL").map(|(_, t)| t).expect("catalog") };
    h.execute(&world, AddTool::new(&world, "D-FLY", cutter).expect("tool"));
    let link = |id: &str, parent: Option<(usize, Option<&str>)>| AssemblyLink {
        component: id.into(),
        mount: parent.map(|(parent, port)| Mount { parent, port: port.map(str::to_owned), z_rot_deg: 0.0, projection_mm: None }),
    };
    let links = vec![link("bt40-cyl20", None), link("fly-25", Some((0, None))), link("insert-cc", Some((1, Some("CSW1"))))];
    h.execute(&world, SetToolAssembly::new(&world, "D-FLY", links).expect("assembly"));
    let op = CreateOperation::new(&world, "FaceFly", "D-FLY", SrcRef::Stock, face());
    h.execute(&world, op.expect("operation"));

    let e = model::find_by_name(&world, "A-LIB").expect("tool");
    set_body(&world, &e, Some(&library("BT30 ER20")));
    let file = box_stl();
    let mesh = SetToolBody::from_file(&world, "B-MESH", &file, [0.0, 0.0, 1.0], 0.0);
    let _ = std::fs::remove_file(&file);
    h.execute(&world, mesh.expect("the mesh lands as a holder body"));

    let csv = tool_list_export::csv(&world, None);
    let cells = holder_cells(&csv);
    assert!(cells[0].starts_with("BT30 ER20 x "), "{csv}");
    assert_eq!(cells[1], "Body vise,\"holder\".stl", "{csv}");
    assert!(csv.contains("\"Body vise,\"\"holder\"\".stl\""), "{csv}");
    assert_eq!(cells[2], "Assembly", "{csv}");
    let text = tool_list_export::text(&world, None);
    assert!(text.contains("Body vise,\"holder\".stl") && text.contains("Assembly"), "{text}");
}

/// An ASCII STL box around the tool axis, z 20 to 60, in a file whose
/// name has a comma and a quotes pair.
fn box_stl() -> std::path::PathBuf {
    let (lo, hi) = ([-12.0, -12.0, 20.0], [12.0, 12.0, 60.0]);
    let p = |i: usize| [0, 1, 2].map(|k| if (i >> k) & 1 == 1 { hi[k] } else { lo[k] });
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut out = String::from("solid box\n");
    for q in quads {
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            out.push_str("facet normal 0 0 0\n outer loop\n");
            for i in t {
                let v = p(i);
                out.push_str(&format!("  vertex {} {} {}\n", v[0], v[1], v[2]));
            }
            out.push_str(" endloop\nendfacet\n");
        }
    }
    out.push_str("endsolid box\n");
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-8036-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("vise,\"holder\".stl");
    std::fs::write(&path, out).expect("write stl");
    path
}

#[test]
fn a_body_less_cylinder_needs_both_a_diameter_and_a_length() {
    let base = catalog().into_iter().find(|(n, _)| *n == BASE).map(|(_, t)| t).expect("tool");
    let with = |d: f64, len: f64| {
        let mut t = base.clone();
        t.holder_d = d;
        t.holder_len = len;
        tool_holder_read::read(&t, None)
    };
    assert_eq!(with(30.0, 25.0), ToolHolder::Cylinder { d: 30.0, len: 25.0 });
    assert_eq!(with(0.0, 25.0), ToolHolder::None);
    assert_eq!(with(30.0, 0.0), ToolHolder::None);
    assert_eq!(with(f64::NAN, 25.0), ToolHolder::None);
    assert_eq!(with(30.0, f64::INFINITY), ToolHolder::None);
    assert_eq!(with(30.0, 25.0).cell(), "30.000 x 25.000");
    assert_eq!(with(0.0, 25.0).cell(), "none");
}
