//! #2588: what the sim job cannot state is refused by its cause, and nothing
//! is written.
//! Provenance: the documents of `../sim_job.rs`, each changed by one command
//! or by one edit of the saved project.
//!
//! Gate map (#2588): covers app::sim_job.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, History, ImportModel, SetPartInSpindle, SetSetupMachine,
    SetSetupPost, SetSetupTrunnion, SetSetupWorkOffset, SetStock, SetToolCutter, SetWcsFlip,
    SetWcsOrigin,
    TagFixture,
};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Mesh, Point3, cube, cylinder};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::Lead;
use camcraft_app::milling_cutter::{DiameterBasis, IndexableFacts};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::part_in_spindle::Holding;
use camcraft_app::post::trunnion_mount::WorkDatum;
use camcraft_app::schema::{Location, PatternKind, PatternOrder, PostRef};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::sim_job::export_sim_job;
use camcraft_app::spun::SpunPoint;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::ToolKind;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_fidelity, project};

use super::drill::first_part;
use super::machine::{mount, vmc_text};
use super::{EM, Tmp, add_op, add_tool, catalog_tool, contour, document, generate, stock};

/// The export of `world` names `cause` and writes nothing.
fn refuses(tag: &str, cause: &str, setup: Option<&str>, world: &World) {
    let tmp = Tmp::new(tag);
    let why = export_sim_job(world, setup, &tmp.join("job")).expect_err(tag);
    assert!(why.contains(cause), "{tag}: {why}");
    assert!(tmp.names().is_empty(), "{tag} wrote {:?}", tmp.names());
}

/// [`refuses`] after `change` on the shared document.
fn refused(tag: &str, cause: &str, setup: Option<&str>, change: impl FnOnce(&World, &mut History)) {
    let (world, mut h) = document();
    change(&world, &mut h);
    refuses(tag, cause, setup, &world);
}

fn regenerate(world: &World, h: &mut History) {
    generate(world, h, "Outline");
    generate(world, h, "Again");
}

/// Add one more contour, with `tool`, and generate it.
fn more(world: &World, h: &mut History, tool: &str, params: OpParams) {
    add_op(world, h, "More", tool, params);
    generate(world, h, "More");
}

#[test]
fn a_setup_or_frame_the_job_cannot_state_is_refused() {
    refused("unknown", "no setup named 'Nope'", Some("Nope"), |_, _| {});
    refused("several", "has 2 setups (Setup1, Setup2)", None, |w, h| {
        h.execute(w, CreateSetup::new(w, None, None).expect("Setup2"));
    });
    refused("rotated", "a rotated work offset", None, |w, h| {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let at = Location { pos: Point3::new(0.0, 0.0, 22.0), rot: [0.0, 0.0, s, s] };
        h.execute(w, SetWcsOrigin::for_setup(w, Some("Setup1"), at).expect("turned"));
    });
    refused("flipped", "a flipped work offset", None, |w, h| {
        h.execute(w, SetWcsFlip::for_setup(w, Some("Setup1"), [true, false, false]).expect("flip"));
    });
    refused("lathe", "its machine is no mill", None, |w, h| {
        h.execute(w, SetSetupMachine::builtin(w, "Setup1", "Lathe").expect("lathe"));
    });
    refused("inverted", "the machine inverts axis X", None, |w, h| {
        let text = vmc_text().replace(r#""name": "X", "type": "linear","#, r#""name": "X", "type": "linear", "direction": -1,"#);
        assert_ne!(text, vmc_text());
        mount(w, h, &text);
    });
    refused("pivot", "a trunnion setup", None, |w, h| {
        h.execute(w, SetSetupTrunnion::new(w, "Setup1", Some([0.0, 0.0, -50.0]), None).expect("pivot"));
    });
    refused("datum", "a trunnion setup", None, |w, h| {
        h.execute(w, SetSetupTrunnion::new(w, "Setup1", None, Some(WorkDatum::APivot)).expect("datum"));
    });
    // The command refuses the mode beside a contour, so this setup has none.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let holding = Holding { h_register: 1, stick_out: 50.0, collet_od: 20.0 };
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding)).expect("held"));
    refuses("spindle", "setup 'Setup1': the part is in the spindle", None, &world);
    refused("past-g59", "work offset 7 is past G59", None, |w, h| {
        h.execute(w, SetSetupPost::new(w, "Setup1", Some(PostRef::Named("Mach4".into()))).expect("post"));
        h.execute(w, SetSetupWorkOffset::new(w, "Setup1", Some(6)).expect("offset 7"));
    });
}

#[test]
fn stock_the_job_cannot_state_is_refused() {
    let carried = "setup 'Setup2': its stock is what setup 'Setup1' leaves behind";
    refused("carried", carried, Some("Setup2"), |w, h| {
        h.execute(w, CreateSetup::new(w, None, None).expect("Setup2"));
        assert_eq!(setup_stock::effective(w, "Setup2"), Some(StockSource::FromPrevious));
    });
    // Its own block in the same hold still holds Setup1's cuts.
    refused("same-hold", carried, Some("Setup2"), |w, h| {
        h.execute(w, CreateSetup::new(w, None, None).expect("Setup2"));
        h.execute(w, AlignPartToSetup::preset(w, "Setup2", AlignPreset::FlipX).expect("the same flip"));
        stock(w, h, StockShape::Box { dx: 60.0, dy: 50.0, dz: 22.0 }, Point3::new(1.5, 2.5, 0.0));
        assert!(setup_stock::same_hold(w, "Setup1", "Setup2"));
        assert_eq!(setup_stock::effective(w, "Setup2"), Some(StockSource::Own));
    });
    refused("tilted", "'Stock': a tilted cylinder stock", None, |w, h| {
        let rot = [0.15f64.sin(), 0.0, 0.0, 0.15f64.cos()];
        let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot };
        let shape = StockShape::Cylinder { diameter: 90.0, height: 30.0 };
        h.execute(w, SetStock::new(w, shape, at).expect("tilted stock"));
        regenerate(w, h);
    });
}

#[test]
fn a_reduced_fidelity_solid_is_refused() {
    let coarse = |w: &World, name: &str| {
        let e = model::find_by_name(w, name).expect("model");
        model_fidelity::set(w, &e, Some(0.5));
    };
    refused("coarse-part", "model 'part' has a reduced or unknown mesh fidelity", None, |w, h| {
        coarse(w, "part");
        regenerate(w, h);
    });
    refused("coarse-jaw", "fixture 'jaw' is a chordal approximation", None, |w, h| {
        coarse(w, "jaw");
        regenerate(w, h);
    });
}

#[test]
fn a_tool_the_job_cannot_state_is_refused() {
    refused("corner", "tool 'CR': a flat end mill with a corner radius", None, |w, h| {
        let mut tool = catalog_tool(EM);
        tool.corner_r = 0.5;
        add_tool(w, h, "CR", tool);
        more(w, h, "CR", contour(40.0));
    });
    refused("indexable", "tool 'IX': an indexable cutter", None, |w, h| {
        let mut tool = catalog_tool(EM);
        tool.indexable = Some(IndexableFacts {
            nominal_diameter: tool.diameter,
            max_diameter: tool.diameter,
            diameter_basis: DiameterBasis::Nominal,
            lead_angle_deg: Some(90.0),
            apmx: 8.0,
            max_ramp_angle_deg: None,
            insert_grade: None,
            body_material: None,
            occupied_seats: 2,
            engaged_edges_per_insert: 1,
        });
        add_tool(w, h, "IX", tool);
        more(w, h, "IX", contour(40.0));
    });
    refused("neck", "tool 'EM-1000-4FL': its shank is not one cylinder", None, |w, h| {
        let name = "EM-1000-4FL";
        add_tool(w, h, name, catalog_tool(name));
        let p = SpunPoint::line;
        let necked = vec![p(0.0, 0.0), p(0.0, 5.0), p(22.0, 5.0), p(22.0, 4.0), p(30.0, 4.0), p(30.0, 5.0), p(62.0, 5.0), p(62.0, 0.0)];
        h.execute(w, SetToolCutter::new(w, name, Some(necked)).expect("drawn"));
        more(w, h, name, contour(40.0));
    });
}

/// Two tools on one number come only from a project file: the commands
/// refuse to make them.
#[test]
fn a_tool_number_clash_in_a_loaded_project_is_refused() {
    let (world, _h) = document();
    let tmp = Tmp::new("clash-project");
    let file = tmp.join("job.camproj");
    project::save(&world, &file).expect("save");
    let mut doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("json");
    let mut numbered = 0;
    for entity in doc["entities"].as_array_mut().expect("entities") {
        if entity["kind"] == "tool" {
            let number = entity.pointer_mut("/tool/number").map(|n| *n = 1.into()).or_else(|| {
                entity.get_mut("number").map(|n| *n = 1.into())
            });
            numbered += usize::from(number.is_some());
        }
    }
    assert_eq!(numbered, 2, "both tools carry a number in the file");
    std::fs::write(&file, doc.to_string()).expect("write");
    let loaded = new_world();
    project::load(&loaded, &file).expect("loads");
    refuses("clash", "would both post as T1", None, &loaded);
}

/// Each hole tool that reaches a generated operation and is not a pointed drill, on the
/// shipped first part: a copy of its drilling operation with that tool.
#[test]
fn a_hole_tool_the_job_cannot_state_is_refused() {
    let mut spot = catalog_tool("DR-0600");
    (spot.kind, spot.tip_angle) = (ToolKind::SpotDrill, 90.0);
    let mut flat = catalog_tool("DR-0600");
    flat.tip_angle = 180.0;
    // (name, tool, hole radius, floor of a blind hole, the cause)
    let cases = [
        ("SPOT", spot, 3.0, None, "tool 'SPOT': a spot drill - "),
        ("FLAT", flat, 3.0, None, "tool 'FLAT': a flat-bottom drill - "),
        ("TAP-M6", catalog_tool("TAP-M6"), 3.0, Some(5.0), "tool 'TAP-M6': a tap - "),
        ("BR-1000", catalog_tool("BR-1000"), 6.0, None, "tool 'BR-1000': a boring bar - "),
        ("RM-0600", catalog_tool("RM-0600"), 3.0, None, "tool 'RM-0600': a reamer - "),
        ("CM-0600-90", catalog_tool("CM-0600-90"), 3.0, None, "tool 'CM-0600-90': a chamfer mill - "),
        ("CB-1100", catalog_tool("CB-1100"), 3.0, Some(7.0), "tool 'CB-1100': a counterbore - "),
    ];
    for (name, tool, radius, floor, cause) in cases {
        let (world, mut h) = first_part();
        let drill = model::operation_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("op");
        if model::find_by_name(&world, name).is_none() {
            add_tool(&world, &mut h, name, tool);
        }
        let mut params = drill.params.clone();
        let OpParams::Drill { holes, cycle, bottom_z, .. } = &mut params else { panic!("Drill1 is a drill") };
        for hole in holes.iter_mut() {
            hole.radius = radius;
            if let Some(z) = floor {
                (hole.floor_z, hole.through) = (z, false);
            }
        }
        if name == "SPOT" {
            *cycle = CycleChoice::Spot;
        }
        if name == "CB-1100" {
            *bottom_z = Some(Height::fixed(7.0));
        }
        let op = CreateOperation::new(&world, "Hole", name, drill.src.clone(), params).expect("create");
        h.execute(&world, op);
        generate(&world, &mut h, "Hole");
        // A tap pairs with the drill before it, so that one is generated again.
        generate(&world, &mut h, "Drill1");
        generate(&world, &mut h, "Hole");
        refuses(&format!("hole-{name}"), cause, None, &world);
    }
}

#[test]
fn an_operation_the_job_cannot_state_is_refused() {
    refused("pattern", "Again: it is in a posted pattern", None, |w, h| {
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 5.0 };
        let members = ["Again".to_owned()];
        h.execute(w, CreatePatternFolder::new(w, &row, PatternOrder::ByTool, &members).expect("pattern"));
    });
    refused("control", "More: control cutter compensation is not read back", None, |w, h| {
        let mut params = contour(40.0);
        if let OpParams::Contour { lead, links, .. } = &mut params {
            *lead = Lead::Perpendicular { length: 6.0 };
            let approach = Approach { compensation: Compensation::Control, ..Approach::DEFAULT };
            *links = Links { approach, ..Links::PLANAR };
        }
        more(w, h, EM, params);
    });
}

/// Turning work stays in a setup when its lathe is taken off again.
#[test]
fn a_turning_operation_on_a_mill_setup_is_refused() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cylinder(10.0, 32.0, 64)));
    stock(&world, &mut h, StockShape::Cylinder { diameter: 14.0, height: 32.0 }, Point3::new(0.0, 0.0, 0.0));
    let tool = "TN-1600-0R8";
    add_tool(&world, &mut h, tool, catalog_tool(tool));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Lathe").expect("lathe"));
    let facing = OpParams::Facing {
        tolerance: 0.05,
        clearance_z: Height::fixed(40.0),
        top_z: Height::fixed(32.0),
        bottom_z: Height::fixed(30.0),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    add_op(&world, &mut h, "Faced", tool, facing);
    generate(&world, &mut h, "Faced");
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", None).expect("unmount"));
    generate(&world, &mut h, "Faced");
    refuses("turning", "Faced: not a mill operation", None, &world);
}

/// A tagged fixture with no facets has no box that a check could judge.
#[test]
fn a_fixture_with_unreadable_geometry_is_refused() {
    refused("ghost", "fixture 'ghost' has no readable geometry", None, |w, h| {
        h.execute(w, ImportModel::from_mesh("ghost", Mesh::from_facets(Vec::new())));
        h.execute(w, TagFixture::new(w, "ghost", Some("Setup1")).expect("fixture"));
        regenerate(w, h);
    });
}

#[test]
fn a_coordinate_that_is_not_a_finite_length_is_refused() {
    for (tag, bad) in [("nan", f64::NAN), ("huge", 1.0e9)] {
        refused(tag, "fixture 'bad' has a coordinate that is not a finite length", None, |w, h| {
            let mut tris = cube(Point3::new(70.0, 0.0, 0.0), Point3::new(80.0, 5.0, 5.0)).facets.to_vec();
            tris[0].a.z = bad;
            h.execute(w, ImportModel::from_mesh("bad", Mesh::from_facets(tris)));
            h.execute(w, TagFixture::new(w, "bad", Some("Setup1")).expect("fixture"));
            regenerate(w, h);
        });
    }
}
