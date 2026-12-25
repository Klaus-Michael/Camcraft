//! #7511: nothing is read as cut when the program asks the control to
//! smooth or blend the path, or when a probe that sets a work offset moves
//! the frame after the cut. Pinned:
//! - the #616 smoothing flag, for every kind (a rough that asks a
//!   tolerance and a Face that asks none), and turning it on or off makes
//!   the stepdown Stale;
//! - the flag of the active setup and the flag of the reader's own setup
//!   both count, and the document's flag counts only through a setup that
//!   follows it;
//! - Fanuc's AI contour control, the Mach3 header's bare G64 and the
//!   LinuxCNC header's G64 P read nothing; LinuxCNC with the exact path
//!   (G61) reads;
//! - a setup's own post and own script options are read for that setup,
//!   not the document's (the active S2 owns Mach3, or Fanuc's AI contour
//!   control, while S1 and the document do not; and the reverse);
//! - the last probe that sets an offset counts, a suppressed one does not.
//!
//! Provenance: our own fixtures; no vendor material.

use super::*;
use camcraft_app::commands::{
    ActivateSetup, CreateSetup, EditOperationParams, ReorderOperation, SelectPost, SetPostOptions, SetPostScriptOptions, SetSetupPost, SetSetupPostOptions,
    SetSetupPostScriptOptions,
};
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::{PostOptions, PostRef, PostScriptOptions};

fn smoothing(world: &World, on: bool) {
    let next = PostOptions { smoothing: on, ..camcraft_app::setup_post_options::document(world) };
    History::default().execute(world, SetPostOptions::new(world, next).expect("smoothing"));
}

fn own_smoothing(world: &World, setup: &str, on: bool) {
    let next = PostOptions { smoothing: on, ..camcraft_app::setup_post_options::document(world) };
    History::default().execute(world, SetSetupPostOptions::new(world, setup, Some(next)).expect("own options"));
}

/// Setups S1 (ROUGH and OP, the first) and S2; S2 active.
fn two_setups(world: &World) {
    let mut h = History::default();
    for s in ["S1", "S2"] {
        h.execute(world, CreateSetup::new(world, Some(s), None).expect("setup"));
    }
    h.execute(world, ActivateSetup::new(world, Some("S2")).expect("activate"));
}

#[test]
fn with_smoothing_on_nothing_is_read_whatever_the_kind() {
    // A rough asks min(0.2 x stock to leave, 0.25) mm of the control (#616).
    let world = both(ball(), SrcRef::Entity("bar".into()), offset(0.5));
    reads("smoothing off", &world);
    smoothing(&world, true);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "smoothing turned on");
    is_alone("smoothing on", &world);
    smoothing(&world, false);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "smoothing turned off");
    generate(&world, "OP");
    reads("smoothing off again", &world);
    // A Face asks no tolerance, and a Doosan post still arms G5.1 on it.
    let world = face_ahead(end_mill(10.0));
    smoothing(&world, true);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "smoothing turned on, a Face ahead");
    is_alone("a Face under smoothing", &world);
}

#[test]
fn the_flag_of_the_active_setup_and_of_the_readers_own_setup_both_count() {
    // The program posts with the active setup's options, a file per setup
    // with each setup's own.
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    own_smoothing(&world, "S1", false);
    own_smoothing(&world, "S2", true);
    is_alone("S2 active and smoothing", &world);
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    own_smoothing(&world, "S1", true);
    own_smoothing(&world, "S2", false);
    is_alone("the reader's own setup smoothing", &world);
    // The document's flag is read only through a setup that follows it.
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    smoothing(&world, true);
    own_smoothing(&world, "S1", false);
    own_smoothing(&world, "S2", false);
    generate(&world, "OP");
    reads("both setups own their options, smoothing off", &world);
}

pub(super) fn script_option(world: &World, post: &str, key: &str, value: OptionValue) {
    let mut next = PostScriptOptions::default();
    next.by_post.entry(format!("builtin:{post}")).or_default().insert(key.to_owned(), value);
    History::default().execute(world, SetPostScriptOptions::new(world, next).expect("script options"));
}

pub(super) fn select(world: &World, post: &str) {
    History::default().execute(world, SelectPost::new(world, PostRef::Named(post.to_owned())).expect("post"));
}

#[test]
fn a_post_that_blends_the_path_reads_nothing() {
    let world = face_ahead(end_mill(10.0));
    script_option(&world, "Fanuc", "aiContourControl", OptionValue::Bool(true));
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "AI contour control turned on");
    is_alone("Fanuc G05.1", &world);
    let world = face_ahead(end_mill(10.0));
    select(&world, "Mach3");
    is_alone("Mach3 G64", &world);
    let world = face_ahead(end_mill(10.0));
    select(&world, "LinuxCNC");
    is_alone("LinuxCNC G64 P0.025", &world);
    script_option(&world, "LinuxCNC", "pathControl", OptionValue::Str("exact".to_owned()));
    generate(&world, "OP");
    reads("LinuxCNC G61", &world);
}

fn own_post(world: &World, setup: &str, post: &str) {
    History::default().execute(world, SetSetupPost::new(world, setup, Some(PostRef::Named(post.to_owned()))).expect("own post"));
}

fn own_aicc(world: &World, setup: &str, on: bool) {
    let mut next = PostScriptOptions::default();
    next.by_post.entry("builtin:Fanuc".to_owned()).or_default().insert("aiContourControl".to_owned(), OptionValue::Bool(on));
    History::default().execute(world, SetSetupPostScriptOptions::for_setup(world, setup, Some(next)).expect("own script options"));
}

#[test]
fn a_setups_own_post_and_script_options_are_read_for_it() {
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    own_post(&world, "S2", "Mach3");
    is_alone("the active S2 owns Mach3, the document Fanuc", &world);
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    select(&world, "Mach3");
    own_post(&world, "S1", "Fanuc");
    own_post(&world, "S2", "Fanuc");
    generate(&world, "OP");
    reads("both setups own Fanuc, the document Mach3", &world);
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    own_aicc(&world, "S2", true);
    is_alone("the active S2 owns AI contour control, the document's is off", &world);
    let world = face_ahead(end_mill(10.0));
    two_setups(&world);
    script_option(&world, "Fanuc", "aiContourControl", OptionValue::Bool(true));
    own_aicc(&world, "S1", false);
    own_aicc(&world, "S2", false);
    generate(&world, "OP");
    reads("both setups own AI contour control off, the document's is on", &world);
}

fn probe(set_wcs: Option<u8>) -> OpParams {
    use camcraft_app::probing::{ProbeDir, ProbeMode};
    OpParams::Probe {
        clearance_z: Height::fixed(30.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [8.0, 0.0, 9.0],
        radius: 0.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 2.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs,
        tolerance: 0.5,
    }
}

/// A probe named `name` setting `set_wcs`, just ahead of `before`.
fn add_probe(world: &World, name: &str, set_wcs: Option<u8>, before: &str) {
    let mut h = History::default();
    if model::find_by_name(world, "PROBE-4").is_none() {
        h.execute(world, AddTool::new(world, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe tool"));
    }
    h.execute(world, CreateOperation::new(world, name, "PROBE-4", SrcRef::Stock, probe(set_wcs)).expect("probe"));
    h.execute(world, ReorderOperation::new(world, name, before, false).expect("ahead"));
}

#[test]
fn nothing_cut_before_a_probe_that_sets_a_work_offset_is_read() {
    for (set_wcs, read) in [(Some(0), false), (None, true)] {
        let world = face_ahead(end_mill(10.0));
        add_probe(&world, "PROBE", set_wcs, "OP");
        if read {
            assert_eq!(status(&world, "OP"), OpStatus::Ok, "a probe that sets nothing changes no reading");
            reads("a probe that sets nothing", &world);
        } else {
            assert_eq!(status(&world, "OP"), OpStatus::Stale, "a probe that sets G54");
            is_alone("a probe that sets G54", &world);
        }
    }
    // Ahead of ROUGH it moves nothing that ROUGH cut.
    let world = face_ahead(end_mill(10.0));
    add_probe(&world, "P1", Some(0), "ROUGH");
    generate(&world, "OP");
    reads("a probe ahead of ROUGH", &world);
    // The last one counts: ROUGH stands between two.
    add_probe(&world, "P2", Some(0), "OP");
    is_alone("ROUGH between two probes", &world);
    // A suppressed probe is not posted, and moves nothing.
    History::default().execute(&world, EditOperationParams::with_suppressed(&world, "P2", true).expect("suppress"));
    generate(&world, "OP");
    reads("the second probe suppressed", &world);
}
