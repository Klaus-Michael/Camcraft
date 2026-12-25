//! #6570 / #6571: the favourites and defaults of the machine and post
//! libraries ride the per-user file: each key is written only when it holds
//! something, survives a restart, tolerates an id that names nothing any
//! more, and drops a blank or repeated id.
//! Provenance: our own tests, specced from plans/6570-6571 slice 6.

use super::dir;
use camcraft_app::prefs::{self, FILE_NAME, LibraryPrefs, ViewPrefs};

#[test]
fn the_marks_survive_a_restart_and_an_empty_set_is_no_key() {
    let path = dir("library-marks").join(FILE_NAME);
    let none = ViewPrefs::default().to_json();
    for key in ["favoriteMachines", "defaultMachine", "favoritePosts", "defaultPost", "machineStarsSeeded", "showMachineType"] {
        assert!(!none.contains(key), "{key} is absent when empty: {none}");
    }
    let library = LibraryPrefs {
        favorite_machines: vec!["builtin:Haas DM-1".into(), "shop.mch".into()],
        default_machine: Some("shop.mch".into()),
        favorite_posts: vec!["Fanuc".into()],
        default_post: Some("Fanuc".into()),
        machine_stars_seeded: true,
        show_machine_type: true,
    };
    let on = ViewPrefs { library, ..ViewPrefs::default() };
    prefs::save(&path, &on).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, on, "the marks survive a restart");
    prefs::save(&path, &ViewPrefs::default()).expect("save empty");
    assert_eq!(prefs::load(&path).0.library, LibraryPrefs::default());
}

#[test]
fn a_gone_id_stays_and_a_blank_or_repeated_id_goes() {
    let text = r#"{"format":"camcraft-prefs/1","favoriteMachines":["gone.mch","","gone.mch","b"],"defaultMachine":"  ","favoritePosts":["x"],"defaultPost":"never-shipped"}"#;
    let (p, notes) = ViewPrefs::from_json(text).expect("reads");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(p.library.favorite_machines, ["gone.mch", "b"], "the id of a missing file is kept, the rest cleaned");
    assert_eq!(p.library.default_machine, None, "a blank default is none");
    assert_eq!(p.library.default_post.as_deref(), Some("never-shipped"));
    let (old, _) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1"}"#).expect("old file");
    assert_eq!(old.library, LibraryPrefs::default(), "a file from before the marks reads empty");
}

#[test]
fn toggling_stars_once_and_unstars_the_second_time() {
    let mut l = LibraryPrefs::default();
    assert!(l.toggle_machine("a") && l.machine_is_favorite("a"));
    assert!(!l.toggle_machine("a") && !l.machine_is_favorite("a"));
    assert!(!l.toggle_machine("  "), "a blank id is never starred");
    assert!(l.toggle_post("p") && l.post_is_favorite("p") && !l.machine_is_favorite("p"), "the two lists are apart");
}

/// UI owner, 19 Dec: a machine file that the user adds is starred, and the
/// user may unstar it. The unstar is a line of the preferences file and
/// survives a restart; an add of the same file does not star it again by the
/// migration, which runs once.
#[test]
fn an_unstar_is_kept_across_a_reload_and_the_migration_runs_once() {
    let path = dir("library-seed").join(FILE_NAME);
    let mut on = ViewPrefs::default();
    assert!(on.library.seed_machine_stars(["old-a.mch", "old-b.mch", "old-a.mch"]), "first load: it runs");
    assert_eq!(on.library.favorite_machines, ["old-a.mch", "old-b.mch"], "each old file once");
    assert!(on.library.star_machine("new.mch") && !on.library.star_machine("new.mch"), "an add stars once, never toggles off");
    assert!(!on.library.toggle_machine("old-a.mch"), "the user unstars");
    prefs::save(&path, &on).expect("save");
    let (mut back, _) = prefs::load(&path);
    assert_eq!(back, on, "the stars and the record that the migration ran survive");
    assert!(!back.library.seed_machine_stars(["old-a.mch", "old-b.mch"]), "it never runs twice");
    assert!(!back.library.machine_is_favorite("old-a.mch"), "the unstar stays after a reload");
    let (old, _) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1","favoriteMachines":["x"]}"#).expect("old file");
    assert!(!old.library.machine_stars_seeded, "a file from before the migration has not run it");
}
