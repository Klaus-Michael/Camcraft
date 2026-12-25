//! #6594 S3a part 2: what reaches the exact ride rule from outside - a moved
//! path, a saved project, a pattern folder, a turned work offset, a copy of
//! the model. None of them opens the gate.
//!
//! Provenance: the made-up plate of `exact_ride`; no vendor material.

use camcraft_app::commands::{CreatePatternFolder, DuplicateModel, SetWcsOrigin};
use camcraft_app::schema::{Location, PatternKind, PatternOrder, Toolpath};
use camcraft_app::{brep_faces, model, project, world::new_world};

use super::exact_ride::{chamfered, common_dir, Doc};

/// Puts the operation's own path back with each move shifted by `d`.
fn shift(d: &Doc, dx: f64, dz: f64) {
    let op = model::find_by_name(&d.w, "CHM").expect("op");
    let t = model::toolpath_of(&d.w, &op).expect("path");
    let mut path = t.path;
    for m in &mut path.moves {
        for p in [&mut m.from, &mut m.to] {
            p.x += dx;
            p.z += dz;
        }
        if let Some(a) = &mut m.arc {
            a.center.x += dx;
        }
    }
    op.entity_view(&d.w).set(Toolpath::new(path, t.warnings));
}

#[test]
fn a_cached_path_that_stands_off_the_edge_is_convicted() {
    let d = chamfered(|_| ());
    shift(&d, 0.0, 0.0);
    assert_eq!(d.refusal(), None, "the same path: {:?}", d.why());
    shift(&d, 0.02, 0.0);
    d.keeps("0.02 mm beside the edge");
    let d = chamfered(|_| ());
    shift(&d, 0.0, -0.02);
    d.keeps("0.02 mm too deep");
}

#[test]
fn a_saved_project_is_refused_until_the_step_file_is_read_again() {
    let d = chamfered(|_| ());
    assert_eq!(d.refusal(), None);
    let file = common_dir().join("plate.camproj");
    project::save(&d.w, &file).expect("save");
    let w = new_world();
    project::load(&w, &file).expect("load");
    let part = model::find_by_name(&w, "part").expect("part");
    assert!(brep_faces::of(&w, &part).is_some(), "the project kept the table");
    let d = Doc { w, h: Default::default() };
    d.keeps("a loaded project");
}

#[test]
fn a_pattern_folder_keeps_the_refusal() {
    let mut d = chamfered(|_| ());
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 80.0 };
    d.h.execute(&d.w, CreatePatternFolder::new(&d.w, &kind, PatternOrder::ByTool, &["CHM".to_owned()]).expect("folder"));
    d.keeps("a pattern folder");
}

#[test]
fn a_turned_work_offset_keeps_the_refusal() {
    let mut d = chamfered(|_| ());
    let half = 15.0_f64.to_radians();
    let rot = [0.0, 0.0, half.sin(), half.cos()];
    d.h.execute(&d.w, SetWcsOrigin::new(&d.w, Location { rot, ..Location::default() }).expect("turned"));
    d.generate();
    d.keeps("a turned work offset");
    assert_eq!(d.why(), Err("the work offset is turned, flipped or tilted"));
}

#[test]
fn a_copy_of_the_model_opens_nothing_and_the_original_stays_open() {
    let mut d = chamfered(|_| ());
    d.h.execute(&d.w, DuplicateModel::new(&d.w, "part", Some("copy")).expect("copy"));
    let copy = model::find_by_name(&d.w, "copy").expect("copy");
    assert!(brep_faces::of(&d.w, &copy).is_some() && brep_faces::read_of(&d.w, &copy).is_none());
    assert_eq!(d.refusal(), None, "{:?}", d.why());
}
