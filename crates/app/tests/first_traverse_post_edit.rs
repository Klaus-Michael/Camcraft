//! #8490: the first-traverse warnings of an operation follow the content of
//! the mounted post file. An exact copy of a shipped post that starts at the
//! top of the axis is trusted to descend only in the start column; one
//! changed comment character ends the trust, and the strict reading must
//! find the clamp beside the column - in the page's cached warning list and
//! in the hold key, also when the edit keeps the file's modified time.
//!
//! Provenance: our own fixture over the shipped Klartext post; the shop rule
//! "never traverse through uncut stock or steel" (machine-tool handbooks).
//! No vendor material.
//!
//! Gate map (#8490): covers app::operation (first_traverse_live,
//! first_traverse_entry, post_hold).

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetStock, TagFixture,
};
use camcraft_app::geometry::{cube, IDENTITY_Q, Point3};
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::model;
use flecs_ecs::prelude::World;
use std::path::{Path, PathBuf};

const CLEAR: f64 = 30.0;

fn face(clear: f64, cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None::<Tilt>,
        blend_radius: None,
        blend_turns: false,
        stepover: 3.0,
        clearance_z: Height::fixed(clear),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A world with stock, tool and a document post that is an exact file copy
/// of the shipped post that starts at the top of the axis; the setup follows
/// the document's post. The copy lives in the cargo test temp dir under
/// `tag`, so two tests never share one file.
///
/// #8490 note on the mount: the front-door command (`SetSetupPost`,
/// `SelectPost`) validates a file script by running it with no machine, and
/// the shipped Klartext post refuses that run - its `onOpen` wants a
/// controller profile. The state the issue describes (the setup posts with
/// a file copy) is the state `posting::post_set` leaves: the setter the pick
/// command itself applies, minus the front-door run.
fn world_with_post_copy(tag: &str) -> (World, History, PathBuf) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let at = Location { pos: Point3::new(60.0, 40.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, at).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", t).expect("tool"));
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/heidenhain-klartext.cps");
    let text = std::fs::read_to_string(&src).unwrap_or_else(|e| panic!("read the shipped post {}: {e}", src.display()));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("camcraft-8490-{tag}"));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let copy = dir.join("klartext-copy.cps");
    std::fs::write(&copy, &text).expect("write the copy");
    camcraft_app::posting::post_set(&world, &PostRef::File(copy.to_string_lossy().into_owned()));
    (world, h, copy)
}

/// A clamp of `top` mm far off the stock and off every move, beside the
/// start column: the strict reading finds it, the axis-top column reading
/// does not.
fn far_clamp(world: &World, h: &mut History, top: f64) {
    let clamp = model::spawn(world, "Clamp1");
    model::set_facets(world, &clamp, cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, top)).facets.to_vec().into());
    model::set_rev(world, &clamp, 1);
    h.execute(world, TagFixture::new(world, "Clamp1", None).expect("tagged"));
}

fn generate(world: &World, h: &mut History) {
    h.execute(world, CreateOperation::new(world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(CLEAR, 9.0)).expect("create"));
    h.execute(world, GenerateOperation::new(world, "Face1").expect("generate"));
}

/// One comment character of the copy: the same length, still a comment, so
/// the script still runs and the digest of the text no longer matches the
/// shipped post.
fn edit_one_comment_character(copy: &Path) {
    let text = std::fs::read_to_string(copy).expect("read the copy");
    let edited = text.replacen("Original CamCraft Klartext post", "Originel CamCraft Klartext post", 1);
    assert_ne!(edited, text, "the comment edit must change the file");
    std::fs::write(copy, edited).expect("write the edit");
}

/// #8490 steps 1 to 4: the exact copy is trusted, the clamp beside the
/// start column stays unread; after one comment character the copy is no
/// longer the shipped text, and the page's warning list must show the
/// clamp as a new reading does - without another change in the document.
#[test]
fn a_comment_edit_of_the_mounted_post_moves_the_cached_warnings() {
    let (world, mut h, copy) = world_with_post_copy("page-warnings");
    far_clamp(&world, &mut h, 40.0);
    generate(&world, &mut h);
    let e = model::find_by_name(&world, "Face1").expect("op");

    let before = camcraft_app::operation::first_traverse_entity_warnings_cached(&world, &e);
    assert!(
        !before.iter().any(|w| matches!(w, Warning::FirstTraverseLow { fixture: true, .. })),
        "the trusted copy reads the column way, so the clamp beside the column is not read: {before:?}"
    );

    edit_one_comment_character(&copy);

    let after = camcraft_app::operation::first_traverse_entity_warnings_cached(&world, &e);
    assert!(
        after.iter().any(|w| matches!(w, Warning::FirstTraverseLow { fixture: true, .. })),
        "the edited copy reads the strict way and must find the clamp over the clearance plane: {after:?}"
    );
}

/// The hold key of an operation carries the content of the mounted post
/// file, not only its modified time: an edit that keeps the time must still
/// move the key, so the status word is recomputed.
#[test]
fn a_time_preserving_post_edit_moves_the_hold_key() {
    let (world, mut h, copy) = world_with_post_copy("hold-key");
    far_clamp(&world, &mut h, 40.0);
    generate(&world, &mut h);
    let e = model::find_by_name(&world, "Face1").expect("op");

    let before = camcraft_app::operation::hold_inputs(&world, &e);
    let prev = std::fs::metadata(&copy).and_then(|m| m.modified()).expect("the old modified time");
    edit_one_comment_character(&copy);
    // Put the modified time back: the change keeps the time. The handle
    // opens for writing: setting the times needs write access to the file's
    // attributes on Windows (a read handle is refused there).
    let file = std::fs::OpenOptions::new().write(true).open(&copy).expect("open the copy for its times");
    file.set_times(std::fs::FileTimes::new().set_modified(prev)).expect("restore the modified time");
    let after = camcraft_app::operation::hold_inputs(&world, &e);

    assert_ne!(before, after, "a change that keeps the modified time must still move the hold key");
}

/// #8490 review fix, the counter test of the kept script cache ("Frame
/// cost" in crates/ui/AGENTS.md: a still frame computes nothing): the cold
/// read of a mounted script computes exactly one digest; ten more reads of
/// the unchanged file compute none and keep the digest; the edited text
/// computes exactly one new digest and moves the key. The count is per
/// path, so the reads of another test never move it.
#[test]
fn a_still_frame_computes_no_script_digest() {
    let (world, mut h, copy) = world_with_post_copy("digest-counter");
    generate(&world, &mut h);
    let e = model::find_by_name(&world, "Face1").expect("op");
    let path = copy.to_string_lossy().into_owned();

    let cold = camcraft_app::operation::script_digest_computes(&path);
    let first = camcraft_app::operation::hold_inputs(&world, &e).post_digest;
    assert!(first.is_some(), "a file post carries a digest");
    assert_eq!(
        camcraft_app::operation::script_digest_computes(&path),
        cold + 1,
        "the cold read computes exactly one digest"
    );

    for _ in 0..10 {
        let again = camcraft_app::operation::hold_inputs(&world, &e).post_digest;
        assert_eq!(again, first, "an unchanged file keeps its digest");
    }
    assert_eq!(
        camcraft_app::operation::script_digest_computes(&path),
        cold + 1,
        "ten still reads compute no digest"
    );

    edit_one_comment_character(&copy);
    let edited = camcraft_app::operation::hold_inputs(&world, &e).post_digest;
    assert_ne!(edited, first, "the edited text must move the digest");
    assert_eq!(
        camcraft_app::operation::script_digest_computes(&path),
        cold + 2,
        "the edited text computes exactly one new digest"
    );
}