//! #7417: a post with one file per setup refuses by name, before it
//! writes, when two of its output names are links to one file, and the
//! old file keeps its program.
//! Provenance: our own fixtures over our own commands; no vendor material.
//! The file is unix-only: each test makes a link through `std::os::unix`
//! or a hard link.
#![cfg(unix)]

use super::{choose, doc, tmp};
use camcraft_app::posting;
use camcraft_app::schema::BetweenSetups;

fn assert_file_per_setup_refuses_links(tag: &str, link: impl Fn(&std::path::Path, &std::path::Path)) {
    let (world, mut h) = doc();
    choose(&world, &mut h, BetweenSetups::FilePerSetup);
    let dir = tmp(tag);
    let shared = dir.join("machine_share.nc");
    std::fs::write(&shared, "OLD").expect("old program");
    let names = ["prog_01_Setup1.nc", "prog_02_Setup2.nc"];
    for name in names {
        link(&shared, &dir.join(name));
    }
    let why = posting::post_mounts(&world, &dir.join("prog.nc")).expect_err("two outputs, one file");
    assert!(why.contains(names[0]) && why.contains(names[1]), "names the two: {why}");
    assert!(why.contains("both names reach one file"), "says why: {why}");
    assert_eq!(std::fs::read_to_string(&shared).expect("read"), "OLD", "the old file stays");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_file_per_setup_refuses_two_outputs_that_are_links_to_one_file() {
    assert_file_per_setup_refuses_links("shared-file", |src, dst| {
        std::os::unix::fs::symlink(src, dst).expect("link");
    });
}

#[test]
fn one_file_per_setup_refuses_two_hard_linked_outputs() {
    assert_file_per_setup_refuses_links("shared-hard-link", |src, dst| {
        std::fs::hard_link(src, dst).expect("hard link");
    });
}
