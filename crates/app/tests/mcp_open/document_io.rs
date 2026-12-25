//! Pins for #6881: the app's one Open and Save (`project::load_document_path`,
//! `install_document`, `save_document`), the functions that the window,
//! MCP and scripts (and so the CLI) call. Open over a non-empty document
//! releases it and starts a clean history; the user's preferences belong to
//! the session (#6893), beside the document, and survive the replacement;
//! a refused read changes nothing. Save refuses a file open read-only and a
//! file changed on disk (unless overwrite), and a save marks the history
//! clean, stamps the file and ends read-only.
//! Gate map: covers app::project (document_io).
//! Provenance: our own fixtures over the documented open and save laws.

use crate::{Client, tmp_dir, write_box_stl};
use camcraft_app::commands::{
    History, SetUnits, color_vision_of, color_vision_set, theme_of, theme_set,
};
use camcraft_app::prefs::SessionPrefs;
use camcraft_app::project::{self, DiskStamp, DocumentSlots, SaveError};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::units::Unit;
use camcraft_app::{model, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::json;
use std::path::{Path, PathBuf};

/// What a front end holds: the fields that it lends as `DocumentSlots`.
struct Doc {
    world: World,
    history: History,
    path: Option<PathBuf>,
    read_only: bool,
    stamp: Option<DiskStamp>,
}

impl Doc {
    fn new() -> Self {
        Self {
            world: new_world(),
            history: History::default(),
            path: None,
            read_only: false,
            stamp: None,
        }
    }

    fn slots(&mut self) -> DocumentSlots<'_> {
        DocumentSlots {
            world: &mut self.world,
            history: &mut self.history,
            path: &mut self.path,
            read_only: &mut self.read_only,
            stamp: &mut self.stamp,
        }
    }

    fn open(&mut self, path: &Path) {
        let loaded = project::load_document_path(path).expect("the project opens");
        project::install_document(self.slots(), loaded);
    }

    fn edit(&mut self) {
        let next = if camcraft_app::units::of(&self.world) == Unit::Millimeters {
            Unit::Inches
        } else {
            Unit::Millimeters
        };
        let cmd = SetUnits::new(&self.world, next).expect("a unit change");
        self.history.execute(&self.world, cmd);
        assert!(self.history.is_dirty());
    }
}

/// A saved job with a model, and a saved empty document, in `dir`.
fn fixtures(dir: &Path) -> (PathBuf, PathBuf) {
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let job = dir.join("job.camproj");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl }));
    c.ok(
        "set_stock",
        json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }),
    );
    c.ok("save_project", json!({ "path": job }));
    let empty = dir.join("empty.camproj");
    Client::new().ok("save_project", json!({ "path": empty }));
    (job, empty)
}

#[test]
fn open_over_a_non_empty_document_replaces_it_with_a_clean_history_and_keeps_preferences() {
    let dir = tmp_dir("doc-io-open");
    let (job, empty) = fixtures(&dir);
    let mut doc = Doc::new();
    doc.read_only = true;
    doc.open(&job);
    assert!(
        model::find_by_name(&doc.world, "block").is_some(),
        "the job's model is the document"
    );
    assert_eq!(doc.path.as_deref(), Some(job.as_path()));
    assert!(doc.stamp.is_some(), "the opened file is stamped (#3608)");
    assert!(
        !doc.read_only,
        "an open ends read-only; the caller marks it again"
    );

    doc.edit();
    // The window's preferences (#6893): one session object beside the
    // document, never inside it.
    let mut prefs = SessionPrefs::default();
    let theme = ThemeRef::Named("light".to_owned());
    theme_set(&mut prefs, &theme);
    color_vision_set(&mut prefs, ColorVision::Deutan);

    // A refused read leaves the document, its history and its file as they were.
    assert!(project::load_document_path(&dir.join("missing.camproj")).is_err());
    assert!(model::find_by_name(&doc.world, "block").is_some());
    assert!(doc.history.can_undo());
    assert_eq!(doc.path.as_deref(), Some(job.as_path()));

    doc.open(&empty);
    assert!(
        model::find_by_name(&doc.world, "block").is_none(),
        "nothing of the old document survives"
    );
    assert!(model::named_entities(&doc.world).is_empty());
    assert!(!doc.history.can_undo(), "the history starts again");
    assert!(!doc.history.is_dirty(), "the opened document is clean");
    assert_eq!(doc.path.as_deref(), Some(empty.as_path()));
    assert_eq!(
        theme_of(&prefs),
        theme,
        "the theme is the user's; the session keeps it, not the document (#6893)"
    );
    assert_eq!(color_vision_of(&prefs), ColorVision::Deutan);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn save_refuses_a_read_only_or_changed_file_and_otherwise_writes_stamps_and_cleans() {
    let dir = tmp_dir("doc-io-save");
    let (job, _) = fixtures(&dir);
    let original = std::fs::read_to_string(&job).expect("job file");
    let mut doc = Doc::new();
    doc.open(&job);
    doc.read_only = true;
    doc.edit();

    let refused = project::save_document(doc.slots(), &job, true);
    assert!(
        matches!(refused, Err(SaveError::ReadOnly(ref why)) if why.contains("read-only")),
        "{refused:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&job).expect("job file"),
        original,
        "nothing was written"
    );
    assert!(doc.history.is_dirty() && doc.read_only);

    let copy = dir.join("copy.camproj");
    project::save_document(doc.slots(), &copy, false).expect("a save to another file");
    assert_eq!(doc.path.as_deref(), Some(copy.as_path()));
    assert!(!doc.read_only, "a save to another file ends read-only");
    assert!(!doc.history.is_dirty(), "the saved document is clean");
    assert!(doc.stamp.is_some());

    let foreign = "{\"written by\": \"another program\"}";
    std::fs::write(&copy, foreign).expect("a foreign write");
    doc.edit();
    let refused = project::save_document(doc.slots(), &copy, false);
    assert!(
        matches!(refused, Err(SaveError::ChangedOnDisk(ref p)) if p == &copy),
        "{refused:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&copy).expect("copy"),
        foreign,
        "nothing was written"
    );
    assert!(doc.history.is_dirty());
    project::save_document(doc.slots(), &copy, true).expect("overwrite replaces the file");
    assert!(project::open(&new_world(), &std::fs::read_to_string(&copy).expect("copy")).is_ok());
    assert!(!doc.history.is_dirty());
    project::save_document(doc.slots(), &copy, false)
        .expect("the session's own save is the new stamp");

    let nowhere = dir.join("no-such-folder").join("x.camproj");
    let failed = project::save_document(doc.slots(), &nowhere, false);
    assert!(matches!(failed, Err(SaveError::Write(_))), "{failed:?}");
    assert_eq!(
        doc.path.as_deref(),
        Some(copy.as_path()),
        "a failed save keeps the document's file"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// #6950 review: an agent attached to the window (the live seam) saves the
/// window's document to another file. The window keeps its own file, so its
/// unsaved changes stay unsaved and Close, New, Open and Quit still ask.
/// A save over the window's own file is the window's save: clean.
#[test]
fn an_agent_save_to_another_file_leaves_the_window_dirty_and_over_its_own_file_clean() {
    use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};
    let dir = tmp_dir("doc-io-live");
    let (job, _) = fixtures(&dir);
    let original = std::fs::read_to_string(&job).expect("job file");
    let mut doc = Doc::new();
    doc.open(&job);
    doc.edit();
    let live = |doc: &mut Doc, args: serde_json::Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": "save_project", "arguments": args.clone() } })
        .to_string();
        let options = LiveOptions {
            gate: LiveGate::allow_once("save_project", args),
            selection: None,
            read_only: false,
            doc_stamp: doc.stamp.clone(),
        };
        let answer = answer_live_with(&doc.world, &mut doc.history, doc.path.as_deref(), &line, &options);
        answer.reply.expect("a reply")
    };
    let copy = dir.join("agent-copy.camproj");
    let reply = live(&mut doc, json!({ "path": copy.display().to_string() }));
    assert!(!reply.contains("\"isError\":true"), "{reply}");
    assert!(copy.exists(), "the agent's copy is written");
    assert_eq!(std::fs::read_to_string(&job).expect("job file"), original, "the window's file is not");
    assert!(doc.history.is_dirty(), "the window's change is still unsaved");

    let reply = live(&mut doc, json!({}));
    assert!(!reply.contains("\"isError\":true"), "{reply}");
    assert!(!doc.history.is_dirty(), "a save over the window's own file is clean");
    let _ = std::fs::remove_dir_all(dir);
}
