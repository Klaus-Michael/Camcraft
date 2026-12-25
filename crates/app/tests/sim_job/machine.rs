//! #2588: an inch project gives the millimeter job of the mm project, and a
//! machine that states its travel adds its table to the workholding.
//! Provenance: the documents of `../sim_job.rs` over the shipped `vmc.mch`.
//!
//! Gate map (#2588): covers app::sim_job.

use flecs_ecs::prelude::World;
use serde_json::Value;

use camcraft_app::commands::{DeleteFixture, History, LoadMachine, SetUnits};
use camcraft_app::geometry::Point3;
use camcraft_app::units::Unit;
use camcraft_app::{fixture, machine};
use camcraft_sim::sim_bundle::{FixtureStatus, LengthUnit, SimBundle};

use super::{Tmp, corners, document, export, files, generate};

/// The shipped mill that states its parts and their travel.
pub(super) fn vmc_text() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/vmc.mch");
    std::fs::read_to_string(path).expect("vmc.mch")
}

pub(super) fn mount(world: &World, h: &mut History, text: &str) {
    let parsed = machine::parse_mch(text).expect("the machine parses");
    h.execute(world, LoadMachine::new(world, "vmc.mch".into(), Some(parsed)).expect("mount"));
}

fn regenerate(world: &World, h: &mut History) {
    generate(world, h, "Outline");
    generate(world, h, "Again");
}

#[test]
fn an_inch_project_gives_the_same_millimeter_job() {
    let (mm, _h) = document();
    let (inch, mut h) = document();
    h.execute(&inch, SetUnits::new(&inch, Unit::Inches).expect("inch"));
    regenerate(&inch, &mut h);
    let tmp = Tmp::new("inch");
    let a = export(&mm, &tmp.join("mm"));
    let b = export(&inch, &tmp.join("inch"));
    assert_eq!(a.provenance.source_units, LengthUnit::Mm);
    assert_eq!(b.provenance.source_units, LengthUnit::Inch);
    assert_eq!(b.provenance.tools_source_units, Some(LengthUnit::Inch));
    assert_eq!(a.wcs_frames, b.wcs_frames);
    assert_eq!(a.tools, b.tools);
    assert_eq!(a.plan, b.plan);
    assert_eq!(corners(&a.part.triangles), corners(&b.part.triangles));

    // On disk only the two words of the source unit differ.
    let (a, b) = (files(&tmp.join("mm")), files(&tmp.join("inch")));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    for (name, bytes) in &a {
        if name.ends_with(".json") {
            let text = String::from_utf8_lossy(&b[name]).replace("\"inch\"", "\"mm\"");
            let read = |t: &str| serde_json::from_str::<Value>(t).expect("json");
            assert_eq!(read(&String::from_utf8_lossy(bytes)), read(&text), "{name}");
        } else {
            assert_eq!(bytes, &b[name], "{name}");
        }
    }
}

/// The loaded table has the bounds of the law's table box, as STL floats.
fn assert_is_table(job: &SimBundle, world: &World, at: usize) {
    let table = fixture::table_box(world, Some("Setup1")).expect("the machine states its travel");
    let loaded = &job.workholding[at];
    let f = |p: Point3| [p.x as f32, p.y as f32, p.z as f32];
    assert_eq!(loaded.provenance, "machine_table");
    assert_eq!((f(loaded.aabb.min), f(loaded.aabb.max)), (f(table.min), f(table.max)));
    assert_eq!([table.min.x, table.max.x, table.min.y, table.max.y, table.max.z], [-600.0, 600.0, -500.0, 500.0, -500.0]);
    assert!(loaded.is_closed_mesh());
}

#[test]
fn the_machine_table_is_listed_alone_as_partial_and_beside_a_fixture_as_complete() {
    let (world, mut h) = document();
    mount(&world, &mut h, &vmc_text());
    regenerate(&world, &mut h);
    let tmp = Tmp::new("table");
    let job = export(&world, &tmp.join("both"));
    let listed: Vec<&str> = job.workholding.iter().map(|f| f.provenance.as_str()).collect();
    assert_eq!(listed, ["job_setup_fixture", "machine_table"]);
    assert_eq!(job.provenance.fixture_status, FixtureStatus::Complete);
    assert_is_table(&job, &world, 1);

    h.execute(&world, DeleteFixture::new(&world, "jaw").expect("delete the jaw"));
    regenerate(&world, &mut h);
    let job = export(&world, &tmp.join("table"));
    assert_eq!(job.workholding.len(), 1);
    assert_eq!(job.provenance.fixture_status, FixtureStatus::Partial);
    assert!(!job.provenance.fixtures_ready_for_mesh_collision);
    assert!(job.provenance.gaps.iter().any(|g| g.contains("only the machine table")));
    assert_is_table(&job, &world, 0);
}
