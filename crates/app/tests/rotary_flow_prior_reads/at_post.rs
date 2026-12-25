//! #7511: a post or options chosen at post time are judged on the script
//! that runs, known by its text, and on the options merged for the run.
//! The fixture posts end to end: ROUGH and the stepdown OP on the Tormach
//! 4th axis, the document's post LinuxCNC with the exact path (G61).
//! Pinned, through `cam.post` and `camcraft-cli process`:
//! - a blending choice (LinuxCNC's G64 P, a post off the checked list)
//!   refuses the stepdown by name; the exact path posts;
//! - an edited copy of a shipped post is not trusted, an unedited one is;
//! - Fanuc's AI contour control asked for one run refuses;
//! - a stepdown that read nothing, and an op without one, post on a blend.
//!
//! Provenance: our own fixtures; no vendor material.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::posted::{script_option, select};
use super::*;
use camcraft_app::commands::{CreateSetup, EditOperationParams, LoadMachine, SetSetupWcsFromPivot};
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::PostRef;
use camcraft_app::{cli, posting, project, script};

const REFUSED: &str = "OP: its stepdown skips the air that earlier operations cut";

/// [`face_ahead`] on the Tormach 4th axis (its A states the line through
/// the work offset origin), posted by LinuxCNC with the exact path.
fn on_the_fourth(stepdown: bool) -> World {
    let world = document(end_mill(10.0), SrcRef::Stock, face(false));
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    h.execute(&world, CreateSetup::new(&world, Some("S1"), None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "S1", Some([0.0; 3])).expect("pivot"));
    select(&world, "LinuxCNC");
    script_option(&world, "LinuxCNC", "pathControl", OptionValue::Str("exact".to_owned()));
    if !stepdown {
        let mut p = flow();
        if let OpParams::RotaryFlow { stepdown, .. } = &mut p {
            *stepdown = None;
        }
        h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("no stepdown"));
    }
    generate(&world, "ROUGH");
    generate(&world, "OP");
    world
}

fn tmp(tag: &str, ext: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft_7511_{tag}_{}.{ext}", std::process::id()))
}

/// `cam.post` of the saved `world` with `args` (a JS object's inside):
/// `Ok` with the program, or the refusals.
fn script_post(world: &World, tag: &str, args: &str) -> Result<String, Vec<String>> {
    let (proj, nc) = (tmp(tag, "camproj"), tmp(tag, "nc"));
    project::save(world, &proj).expect("save");
    let q = |p: &PathBuf| serde_json::json!(p.display().to_string());
    let out = script::run(&format!("cam.load({}); cam.generate(); cam.post({{ to: {}, {args} }})", q(&proj), q(&nc)));
    let text = std::fs::read_to_string(&nc);
    let _ = (std::fs::remove_file(&proj), std::fs::remove_file(&nc));
    if out.ok { Ok(text.expect("posted file")) } else { Err(out.errors) }
}

/// `camcraft-cli process` of the saved `world` with `args`: whether the exit code
/// is 0, and a file was written.
fn cli_post(world: &World, tag: &str, args: &[&str]) -> (bool, bool) {
    let (proj, nc) = (tmp(tag, "camproj"), tmp(tag, "nc"));
    project::save(world, &proj).expect("save");
    let (p, o) = (proj.display().to_string(), nc.display().to_string());
    let all: Vec<String> = ["process", p.as_str(), "-o", o.as_str()].iter().chain(args).map(|s| (*s).to_owned()).collect();
    let posted = cli::run(&all) == 0;
    let written = nc.exists();
    let _ = (std::fs::remove_file(&proj), std::fs::remove_file(&nc));
    (posted, written)
}

fn refused(tag: &str, got: Result<String, Vec<String>>) {
    let errors = got.err().unwrap_or_else(|| panic!("{tag}: posted"));
    assert!(errors.iter().any(|e| e.contains(REFUSED)), "{tag}: {errors:?}");
}

#[test]
fn a_post_or_options_chosen_at_post_time_that_blend_refuse_the_stepdown() {
    let world = on_the_fourth(true);
    reads("the document's LinuxCNC G61", &world);
    let posted = script_post(&world, "doc", "cps: 'LinuxCNC'").expect("the document's choice posts");
    assert!(posted.contains("G61"), "the exact path is written");
    refused("blend for this run", script_post(&world, "blend", "cps: 'LinuxCNC', options: { pathControl: 'blend' }"));
    refused("a post off the checked list", script_post(&world, "pathpilot", "cps: 'Tormach PathPilot'"));
    assert_eq!(cli_post(&world, "cli-blend", &["--cps", "LinuxCNC", "--post-option", "pathControl=blend"]), (false, false));
    assert_eq!(cli_post(&world, "cli-pathpilot", &["--cps", "Tormach PathPilot"]), (false, false));
    assert_eq!(cli_post(&world, "cli-exact", &["--cps", "LinuxCNC", "--post-option", "pathControl=exact"]), (true, true));
    // AI contour control asked for one run, judged on the merged options.
    let fanuc = posting::builtin_post_text("Fanuc").expect("Fanuc");
    let aicc = BTreeMap::from([("aiContourControl".to_owned(), OptionValue::Bool(true))]);
    let ask = |extra| posting::program_options_for_script(&world, fanuc, Some(&PostRef::Named("Fanuc".into())), Some("S1"), extra);
    assert!(ask(None).is_ok(), "Fanuc as stored writes the path");
    assert!(ask(Some(&aicc)).is_err_and(|e| e.starts_with(REFUSED) && e.contains("G05.1")), "{:?}", ask(Some(&aicc)));
}

#[test]
fn a_shipped_post_is_known_by_its_text() {
    let world = on_the_fourth(true);
    let text = posting::builtin_post_text("LinuxCNC").expect("LinuxCNC");
    let (copy, edited) = (tmp("copy", "cps"), tmp("edited", "cps"));
    std::fs::write(&copy, text).expect("copy");
    std::fs::write(&edited, format!("{text}\n// edited\n")).expect("edited");
    let exact = |p: &PathBuf| format!("cps: {}, options: {{ pathControl: 'exact' }}", serde_json::json!(p.display().to_string()));
    let (same, other) = (script_post(&world, "copy", &exact(&copy)), script_post(&world, "edited", &exact(&edited)));
    let _ = (std::fs::remove_file(&copy), std::fs::remove_file(&edited));
    assert!(same.is_ok(), "an unedited copy is LinuxCNC: {same:?}");
    refused("an edited copy", other);
}

#[test]
fn a_stepdown_that_read_nothing_or_none_posts_on_a_blend() {
    let world = on_the_fourth(false);
    assert!(script_post(&world, "plain-pathpilot", "cps: 'Tormach PathPilot'").is_ok());
    assert_eq!(cli_post(&world, "plain-blend", &["--cps", "LinuxCNC", "--post-option", "pathControl=blend"]), (true, true));
    // The document's LinuxCNC blends: the stepdown cuts the air it planned.
    let world = on_the_fourth(true);
    script_option(&world, "LinuxCNC", "pathControl", OptionValue::Str("blend".to_owned()));
    generate(&world, "OP");
    assert!(!cache(&world, "OP").path.notes.iter().any(|n| n.contains("earlier operation")), "{:?}", cache(&world, "OP").path.notes);
    assert_eq!(cli_post(&world, "alone-blend", &["--cps", "LinuxCNC"]), (true, true));
}
