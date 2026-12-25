//! Issue #5447: a tool that states its maximum ramp angle has each entry
//! of a pocket that goes down into stock steeper than it named on the
//! generated path, advisory: the operation stays Ok and nothing holds
//! the post. A tool that states no angle, or 90 degrees, names none. A
//! second pocket over the region the first one cleared goes down
//! through air, and the program ahead acquits each entry that its sure
//! grid (#6260) proves clear. The verdict is cached
//! with the path, so stating, changing or clearing the angle marks the
//! operation Stale until it is generated again.
//!
//! Gate map (#5447): covers app::operation (generate, stamp), app::commands
//! (ChangeTool, PasteOperation), sim::verify (ramp_limit).
//! Provenance: our own test over the catalog case 2d/first-part (#2392),
//! a made-up plate.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{ChangeTool, GenerateOperation, History, PasteOperation};
use camcraft_app::operation::OpStatus;
use camcraft_app::verify::Warning;
use camcraft_app::{model, operation, project, setup, world};
use flecs_ecs::prelude::World;

/// The case's pocket, and the faced top it goes down from.
const POCKET: &str = "2D Pocket1";
const FACED_TOP: f64 = 15.0;

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

/// The case with its pocket's tool stating `limit`, a copy of the pocket
/// named `twin` at the end of the setup when given, and every operation
/// regenerated in setup order.
fn first_part(limit: Option<f64>, twin: Option<&str>) -> World {
    let w = world::new_world();
    let proj = repo("examples/catalog/2d/first-part/first-part.camproj");
    let notes = project::load_noted(&w, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    assert!(notes.is_empty(), "load notes: {notes:?}");
    let mut h = History::default();
    let pocket = model::find_by_name(&w, POCKET).and_then(|e| model::operation_of(&w, &e)).expect("the case's pocket");
    let mut tool = model::find_by_name(&w, &pocket.tool).and_then(|e| model::tool_of(&w, &e)).expect("the pocket's tool");
    tool.catalog.max_ramp_deg = limit;
    h.execute(&w, ChangeTool::new(&w, &pocket.tool, tool).unwrap_or_else(|e| panic!("state the limit: {e}")));
    if let Some(name) = twin {
        h.execute(&w, PasteOperation::new(&w, name, pocket, Vec::new()).unwrap_or_else(|e| panic!("paste {name}: {e}")));
    }
    for (name, entity) in setup::operation_order(&w) {
        h.execute(&w, GenerateOperation::new(&w, &name).unwrap_or_else(|e| panic!("generate {name}: {e}")));
        assert_eq!(operation::status_of(&w, &entity), OpStatus::Ok, "{name} after generate");
    }
    w
}

/// `op`'s ramp findings (move, degrees, limit, mm) and whether any holds the post.
fn ramps(w: &World, op: &str) -> (Vec<(usize, f64, f64, f64)>, bool) {
    let tp = model::find_by_name(w, op).and_then(|e| model::toolpath_of(w, &e)).expect("a cached path");
    let found: Vec<&Warning> = tp.warnings.iter().filter(|w| matches!(w, Warning::RampTooSteep { .. })).collect();
    let rows = found
        .iter()
        .filter_map(|w| match **w {
            Warning::RampTooSteep { at, deg, limit_deg, mm } => Some((at, deg, limit_deg, mm)),
            _ => None,
        })
        .collect();
    (rows, found.iter().any(|w| w.blocks_post()))
}

/// `op`'s feed moves that go down below the faced top: index and angle.
fn descents(w: &World, op: &str) -> Vec<(usize, f64)> {
    let tp = model::find_by_name(w, op).and_then(|e| model::toolpath_of(w, &e)).expect("a cached path");
    tp.path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-6 && m.to.z < FACED_TOP - 1e-6)
        .map(|(i, m)| {
            let run = match m.arc {
                Some(a) => {
                    let (r, sweep) = a.radius_sweep(m.from, m.to);
                    r * sweep
                }
                None => (m.to.x - m.from.x).hypot(m.to.y - m.from.y),
            };
            (i, descent_deg(m, run))
        })
        .collect()
}

/// The descent of `m` over an XY `run`, degrees: 90 for no run.
fn descent_deg(m: &Move, run: f64) -> f64 {
    if run > 0.0 { (m.from.z - m.to.z).atan2(run).to_degrees() } else { 90.0 }
}

#[test]
fn a_stated_limit_names_the_pocket_entries_steeper_than_it() {
    let w = first_part(Some(0.5), None);
    let (found, holds) = ramps(&w, POCKET);
    assert!(!found.is_empty(), "the helix entry goes down into the shelf's stock");
    assert!(!holds, "advisory: the risk is the tool, the post is not held");
    let steep = descents(&w, POCKET);
    for (at, deg, limit, mm) in &found {
        assert_eq!(*limit, 0.5);
        assert!(*deg > 0.5 && *mm > 0.0, "{found:?}");
        assert!(steep.iter().any(|(i, _)| i == at), "move {at} is a feed move down below the faced top: {found:?}");
    }
}

#[test]
fn no_stated_limit_and_a_plunging_tool_name_nothing() {
    for limit in [None, Some(90.0)] {
        let w = first_part(limit, None);
        let (found, _) = ramps(&w, POCKET);
        assert!(found.is_empty(), "{limit:?}: {found:?}");
    }
}

#[test]
fn a_second_pocket_over_the_cleared_shelf_is_acquitted_where_the_sure_grid_proves_air() {
    let w = first_part(Some(0.5), Some("2D Pocket2"));
    let (first, _) = ramps(&w, POCKET);
    assert!(!first.is_empty(), "the first pocket still goes down into stock");
    assert!(
        descents(&w, "2D Pocket2").iter().any(|(_, deg)| *deg > 0.5),
        "the copy goes down below the faced top steeper than the limit, where the raw block stood"
    );
    // The re-read reads the sure prior grid (#6260): a cell counts as
    // cut only when the first pocket cut all of it. The copy's flat
    // runs on the very edge of the first pocket's cut, so the cells
    // there stand at the faced top and those entries stay named (the
    // cost #6260 accepts). Each entry the first pocket cleared all
    // round is acquitted, and no finding is new or deeper.
    let (copy, _) = ramps(&w, "2D Pocket2");
    assert!(copy.len() < first.len(), "the program ahead acquits the entries over its sure cut: {copy:?}");
    for (at, _, _, mm) in &copy {
        let Some((_, _, _, was)) = first.iter().find(|f| f.0 == *at) else {
            panic!("move {at} is named on the copy only: {copy:?}");
        };
        assert!(*mm <= *was + 1e-9, "move {at}: {mm} mm on the copy, {was} mm on the first");
    }
}

/// The version a save of `w` writes.
fn saved_version(w: &World) -> (String, Option<u64>) {
    let text = project::save_text(w).unwrap_or_else(|e| panic!("save: {e}"));
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("json: {e}"));
    let v = doc["version"].as_u64();
    (text, v)
}

#[test]
fn a_saved_ramp_finding_steps_the_file_to_its_own_version_and_reads_back() {
    // An older reader has no `ramp_too_steep` tag: the file says v112 so
    // that it refuses the file by its version, not as broken JSON.
    let w = first_part(Some(0.5), None);
    let (found, _) = ramps(&w, POCKET);
    assert!(!found.is_empty(), "the helix entry goes down into the shelf's stock");
    let (text, v) = saved_version(&w);
    assert_eq!(v, Some(u64::from(project::RAMP_LIMIT_PROJECT_VERSION)), "a cached ramp finding steps the file");
    let back = world::new_world();
    project::open(&back, &text).unwrap_or_else(|e| panic!("this build reads its own v112 file: {e}"));
    assert_eq!(ramps(&back, POCKET).0, found, "the finding reads back as saved");
}

#[test]
fn a_stated_limit_with_no_finding_keeps_the_file_version() {
    // The tool key alone is additive (#898): an older reader skips it.
    let (_, plain) = saved_version(&first_part(None, None));
    let (_, ninety) = saved_version(&first_part(Some(90.0), None));
    assert_eq!(ninety, plain, "no cached ramp finding: no step");
    assert_ne!(plain, Some(u64::from(project::RAMP_LIMIT_PROJECT_VERSION)));
}

#[test]
fn stating_changing_or_clearing_a_limit_marks_the_operation_stale() {
    let w = world::new_world();
    let proj = repo("examples/catalog/2d/first-part/first-part.camproj");
    project::load(&w, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    let pocket = model::find_by_name(&w, POCKET).expect("the case's pocket");
    assert_eq!(operation::status_of(&w, &pocket), OpStatus::Ok, "no angle stated: the saved cache is current");
    let tool_name = model::operation_of(&w, &pocket).expect("the pocket").tool;
    let mut h = History::default();
    for limit in [Some(0.5), Some(5.0), None] {
        let mut tool = model::find_by_name(&w, &tool_name).and_then(|e| model::tool_of(&w, &e)).expect("its tool");
        tool.catalog.max_ramp_deg = limit;
        h.execute(&w, ChangeTool::new(&w, &tool_name, tool).unwrap_or_else(|e| panic!("{limit:?}: {e}")));
        assert_eq!(operation::status_of(&w, &pocket), OpStatus::Stale, "{limit:?}: the verdict is judged again");
        h.execute(&w, GenerateOperation::new(&w, POCKET).unwrap_or_else(|e| panic!("generate {limit:?}: {e}")));
        assert_eq!(operation::status_of(&w, &pocket), OpStatus::Ok, "{limit:?} after generate");
    }
}
