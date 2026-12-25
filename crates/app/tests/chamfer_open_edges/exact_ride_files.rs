//! #7888: a program of several files writes the header note of an exact ride
//! (#6594) in the file that holds the ride, and in no other file.
//!
//! Gate map (#7888): covers app::posting (post_mounts, post_per_op, header
//! notes), app::operation (exact_ride).
//!
//! Provenance: the made-up plate of `exact_ride`; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, SetSetupPost, SetStock};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::exact_ride::{chamfered, common_dir, Doc, H};

const MILL: &str = "EM-0400-2FL";

/// A face operation that skims the top of the stock.
fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(H),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// S1 on Fanuc holds the ride `CHM` and the face `TOP1`; S2 on LinuxCNC holds
/// the face `TOP2`.
fn two_mounts() -> Doc {
    let mut d = chamfered(|_| ());
    let tool = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    d.h.execute(&d.w, AddTool::new(&d.w, MILL, tool).expect("tool"));
    for (setup, post, op) in [("S1", "Fanuc", "TOP1"), ("S2", "LinuxCNC", "TOP2")] {
        d.h.execute(&d.w, CreateSetup::new(&d.w, Some(setup), None).expect("setup"));
        d.h.execute(&d.w, SetSetupPost::new(&d.w, setup, Some(PostRef::Named(post.into()))).expect("own post"));
        if setup == "S2" {
            // The first setup keeps the stock of the document.
            let stock = StockShape::FromModel { source: "part".into() };
            d.h.execute(&d.w, SetStock::new(&d.w, stock, Default::default()).expect("stock"));
        }
        d.h.execute(&d.w, CreateOperation::new(&d.w, op, MILL, SrcRef::Stock, face()).expect("create"));
        d.h.execute(&d.w, GenerateOperation::new(&d.w, op).expect("generate"));
    }
    d.generate();
    d.why().expect("the ride is proved in the first setup");
    d
}

/// The exact-ride lines of a written file, in upper case.
fn notes(path: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).expect("written").to_uppercase();
    text.lines().filter(|l| l.contains("EXACT EDGES")).map(str::to_owned).collect()
}

fn assert_one_ride(case: &str, notes: &[String]) {
    assert_eq!(notes.len(), 1, "{case}: {notes:?}");
    assert!(notes[0].contains("CHM RIDES 4 EDGES OF MODEL PART"), "{case}: {notes:?}");
}

#[test]
fn only_the_mount_file_that_holds_the_ride_carries_its_note() {
    let d = two_mounts();
    let files = posting::post_mounts(&d.w, &common_dir().join("mounts_7888.nc")).expect("two mounts post");
    let setups: Vec<&[String]> = files.iter().map(|f| f.mount.setups.as_slice()).collect();
    assert_eq!(setups, [["S1"], ["S2"]], "one file per mount");
    assert_one_ride("S1", &notes(&files[0].path));
    assert_eq!(notes(&files[1].path), Vec::<String>::new(), "S2 holds no ride");
}

#[test]
fn only_the_operation_file_that_holds_the_ride_carries_its_note() {
    let d = two_mounts();
    let files = posting::post_per_op(&d.w, &common_dir(), "per_op_7888").expect("three operations post");
    let mut ops: Vec<&str> = files.iter().map(|f| f.op.as_str()).collect();
    ops.sort_unstable();
    assert_eq!(ops, ["CHM", "TOP1", "TOP2"], "one file per operation");
    for f in &files {
        let found = notes(&f.path);
        if f.op == "CHM" {
            assert_one_ride("CHM", &found);
        } else {
            assert_eq!(found, Vec::<String>::new(), "{} is no ride", f.op);
        }
    }
}
