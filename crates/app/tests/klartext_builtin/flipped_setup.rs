//! #6544: a two-setup job whose second setup lays the part on its back posts
//! to the iTNC 530 Klartext post as one program per setup. The turned setup
//! used to stop the post with `unsupported parameter PartTurn`. Now its
//! program carries the clamp note and the setup's own preset (cycle 247),
//! and the upright setup's program is as it was.
//!
//! Provenance: our own fixtures on the synthetic facing job of the parent
//! file; no vendor material.
//! Gate map: covers app::posting (part_turn, post_mounts), app::setup_align,
//! assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetPostOptions, SetSetupMachine, SetSetupPost, SetSetupPostOptions, SetSetupStockSource, SetSetupWorkOffset,
    SetStock,
};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::{posting, tools, world::new_world};
use flecs_ecs::prelude::World;

use super::{MILL, POST};

const TOOL: &str = "EM-0600-4FL";
const NOTE: &str = "PART TURNED IN THIS SETUP - CLAMP IT AS THE SETUP STATES";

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

/// Setup1 upright, Setup2 laid on its back (a half turn about X) when
/// `flip`; each with its own preset, one generated face each, one file per
/// setup.
pub(super) fn two_setups(flip: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(40.0, 40.0, 19.5))));
    let (name, mut tool) = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("tool");
    tool.rpm = 3500.0;
    h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    for i in 1..=2 {
        let setup = format!("Setup{i}");
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupMachine::builtin(&world, &setup, MILL).expect("machine"));
        h.execute(&world, SetSetupPost::new(&world, &setup, Some(PostRef::Named(POST.into()))).expect("post"));
        // Its own preset: the second setup is preset 2 (#6385 is the shared-preset default).
        h.execute(&world, SetSetupWorkOffset::new(&world, &setup, Some(i - 1)).expect("preset"));
        if i == 2 && flip {
            h.execute(&world, AlignPartToSetup::angles(&world, &setup, [180.0, 0.0, 0.0]).expect("flip"));
        }
        let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        if i == 2 && flip {
            // Setup2 defines its own 60x60x20 block centered at the origin rather than carrying Setup1's flipped stock.
            h.execute(&world, SetSetupStockSource::new(&world, &setup, StockSource::Own).expect("own stock"));
        }
        let op = format!("Face{i}");
        h.execute(&world, CreateOperation::new(&world, &op, TOOL, SrcRef::Stock, face()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, &op).expect("generate"));
    }
    let next = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    h.execute(&world, SetPostOptions::new(&world, next).expect("one file per setup"));
    world
}

/// The program of each setup, in order.
fn programs(world: &World, tag: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("camcraft-6544-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let files = posting::post_mounts(world, &dir.join("PLATE.H")).unwrap_or_else(|e| panic!("{tag} must post: {e}"));
    let out = files.iter().map(|f| f.posted.program.clone()).collect();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn a_flipped_second_setup_posts_to_klartext_as_its_own_program() {
    let upright = programs(&two_setups(false), "upright");
    let flipped = programs(&two_setups(true), "flipped");
    assert_eq!((upright.len(), flipped.len()), (2, 2));
    // The upright setup's program is as it was, and neither upright program says "turned".
    assert_eq!(flipped[0], upright[0], "Setup1 is untouched by Setup2's turn");
    assert!(!upright[1].contains(NOTE), "{}", upright[1]);
    // The flipped setup's program: its own face, its own preset, the clamp note.
    let nc = &flipped[1];
    assert!(nc.contains("Face2") && !nc.contains("Face1"), "{nc}");
    assert!(nc.contains(&format!("; {NOTE}")), "{nc}");
    assert!(nc.contains("CYCL DEF 247 DATUM SETTING ~\n  Q339=+2"), "the second setup's preset: {nc}");
    assert!(nc.contains("BEGIN PGM") && nc.contains("END PGM"), "{nc}");
    // The same words as the upright setup's program, apart from the note.
    let words = |p: &str| -> Vec<String> {
        p.lines().filter(|l| !l.contains(NOTE) && !l.starts_with("  Q")).map(|l| l.split_once(' ').map_or(l, |(_, r)| r).to_string()).collect()
    };
    assert_eq!(words(nc).len(), words(&upright[1]).len(), "one note more, nothing else");
}

/// Setup2 turned a quarter and turned back, then flipped over X two times,
/// posts without the clamp note: its part is not turned.
#[test]
fn a_setup_turned_and_turned_back_posts_without_the_clamp_note() {
    let upright = programs(&two_setups(false), "never");
    let world = two_setups(false);
    let mut h = History::default();
    for deg in [[0.0, 0.0, 90.0], [0.0, 0.0, -90.0], [180.0, 0.0, 0.0], [180.0, 0.0, 0.0]] {
        let turn = AlignPartToSetup::turn_by(&world, "Setup2", deg, camcraft_app::setup_turn::TurnPivot::PartCentre);
        h.execute(&world, turn.expect("turn"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate"));
    let back = programs(&world, "back");
    assert!(!back[1].contains(NOTE), "{}", back[1]);
    assert_eq!(back.len(), upright.len());
}

/// #7053: Back stays active and alone owns One file per setup. Top keeps
/// the document's pause. The two files still post, each with its preset.
#[test]
fn one_file_per_setup_on_the_active_back_setup_posts_both_presets() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(40.0, 40.0, 19.5))));
    let (name, mut tool) = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("tool");
    tool.rpm = 3500.0;
    h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    for (setup, preset, flip, op) in [("Top", 0usize, false, "FaceTop"), ("Back", 1usize, true, "FaceBack")] {
        h.execute(&world, CreateSetup::new(&world, Some(setup), None).expect("setup"));
        h.execute(&world, SetSetupMachine::builtin(&world, setup, MILL).expect("machine"));
        h.execute(&world, SetSetupPost::new(&world, setup, Some(PostRef::Named(POST.into()))).expect("post"));
        h.execute(&world, SetSetupWorkOffset::new(&world, setup, Some(preset)).expect("preset"));
        if flip {
            h.execute(&world, AlignPartToSetup::angles(&world, setup, [180.0, 0.0, 0.0]).expect("flip"));
        }
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if flip {
            h.execute(
                &world,
                SetSetupStockSource::new(&world, setup, StockSource::Own).expect("own stock"),
            );
        }
        h.execute(&world, CreateOperation::new(&world, op, TOOL, SrcRef::Stock, face()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Back")).expect("back active"));
    let cur = camcraft_app::setup_post_options::of(&world, Some("Back"));
    let next = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..cur };
    h.execute(&world, SetSetupPostOptions::new(&world, "Back", Some(next)).expect("back only"));
    assert_eq!(camcraft_app::setup::active(&world).as_deref(), Some("Back"));
    assert!(camcraft_app::setup_post_options::own(&world, Some("Top")).is_none(), "Top is not rewritten");
    assert_eq!(camcraft_app::setup_post_options::of(&world, Some("Top")).between_setups, BetweenSetups::Pause);
    let problems = camcraft_app::setup_post_options::program_problems(&world);
    assert!(
        problems.iter().all(|p| !p.contains("between setups")),
        "the export choice must not refuse Top for between setups: {problems:?}"
    );
    let dir = std::env::temp_dir().join(format!("camcraft-7053-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let files = posting::post_mounts(&world, &dir.join("PLATE.H")).expect("one file per setup");
    assert_eq!(files.len(), 2, "one file for Top and one for Back");
    assert_eq!(files[0].mount.setups, vec!["Top".to_owned()]);
    assert_eq!(files[1].mount.setups, vec!["Back".to_owned()]);
    let top = &files[0].posted.program;
    let back = &files[1].posted.program;
    assert!(top.contains("Q339=+1") && top.contains("FaceTop") && !top.contains("FaceBack"), "{top}");
    assert!(back.contains("Q339=+2") && back.contains("FaceBack") && !back.contains("FaceTop"), "{back}");
    assert!(back.contains(&format!("; {NOTE}")), "{back}");
    assert!(!top.contains(NOTE), "{top}");
    let _ = std::fs::remove_dir_all(&dir);
}
