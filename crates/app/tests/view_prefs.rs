//! View preferences (issue #877): the theme and the colour-vision mode
//! are kept per user, survive a restart through the per-user file, and a
//! missing, corrupt or half-known file starts at the defaults with a
//! reason - never a crash. A pick is checked by name before it is set,
//! and the project file never carries either preference.
//!
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! #889: the tool-holder import choice rides the same file.
//! #1945: so does the AI Chat's offline-only switch - and never a key.
//! #1873: so does the optional path of the cadmpeg program.
//! #3812: so do the external MCP servers - and never a secret.
//! #5892: so does the floating viewport toolbar's button list (command-table ids).
//! #6721: so does the linked-model regenerate choice (`view_prefs/regenerate_linked.rs`).
//! #7382: so does the planner choice (`view_prefs/debug_v2_paths.rs`).
//! #7754: and one job under both planners (`view_prefs/planner_compare.rs`).
//! #8186: and the V2 parity table of each phase-1 kind (`view_prefs/v2_parity.rs`).
//!
//! Gate map (M4.4): covers app::prefs, app::prefs_disk, app::prefs_mcp, app::prefs_wheel, app::commands (theme, color_vision),
//! app::operation (planner_choice, generate/v2 dispatch).

use std::path::PathBuf;

use camcraft_app::commands::{check_theme, color_vision_of, color_vision_set, theme_of};
use camcraft_app::prefs::{self, FILE_NAME, FORMAT, ViewPrefs};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::world::new_world as world;

#[path = "view_prefs/regenerate_linked.rs"]
mod regenerate_linked;
#[path = "view_prefs/library_marks.rs"] mod library_marks;
#[path = "view_prefs/debug_v2_paths.rs"] mod debug_v2_paths;
#[path = "view_prefs/planner_compare.rs"] mod planner_compare;
#[path = "view_prefs/planner_compare_slot.rs"] mod planner_compare_slot;
#[path = "view_prefs/v2_parity.rs"] mod v2_parity;

/// A fresh, empty folder for one test.
fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft_prefs_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

#[test]
fn the_preferences_survive_a_restart() {
    let path = dir("restart").join(FILE_NAME);
    let chosen = ViewPrefs { theme: ThemeRef::Named("light".into()), color_vision: ColorVision::Tritan, ..ViewPrefs::default() };
    prefs::save(&path, &chosen).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(back, chosen);
    assert_eq!(note, None);
    // A theme file rides its path; Dark and Off write no key.
    let file = ViewPrefs { theme: ThemeRef::File("C:/themes/mine.json".into()), color_vision: ColorVision::Off, ..ViewPrefs::default() };
    prefs::save(&path, &file).expect("save");
    assert_eq!(prefs::load(&path).0, file);
    prefs::save(&path, &ViewPrefs::default()).expect("save");
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(text.contains(FORMAT) && !text.contains("theme") && !text.contains("colorVision"), "{text}");
}

#[test]
fn no_file_is_a_quiet_default_start() {
    let (p, note) = prefs::load(&dir("none").join(FILE_NAME));
    assert_eq!(p, ViewPrefs::default());
    assert_eq!(note, None, "a first run says nothing");
}

#[test]
fn a_corrupt_or_foreign_file_starts_at_the_defaults_and_says_why() {
    let d = dir("corrupt");
    for (name, text, why) in [
        ("broken.json", "{ not json", "not a preferences file"),
        ("foreign.json", r#"{"format": "camcraft-recent/1"}"#, "is not camcraft-prefs/1"),
    ] {
        let path = d.join(name);
        std::fs::write(&path, text).expect("write fixture");
        let (p, note) = prefs::load(&path);
        assert_eq!(p, ViewPrefs::default(), "{name}");
        let note = note.expect("a reason");
        assert!(note.contains(why) && note.contains("using the defaults"), "{note}");
    }
}

#[test]
fn an_unknown_value_falls_back_alone_and_is_named() {
    let path = dir("unknown").join(FILE_NAME);
    std::fs::write(
        &path,
        r#"{"format": "camcraft-prefs/1", "theme": {"named": "solarpunk"}, "colorVision": "tritan", "later": 1}"#,
    )
    .expect("write fixture");
    let (p, note) = prefs::load(&path);
    assert_eq!(p, ViewPrefs { theme: ThemeRef::Dark, color_vision: ColorVision::Tritan, ..ViewPrefs::default() }, "the rest survives");
    assert!(note.expect("named").contains("theme 'solarpunk' is not a built-in"));
    std::fs::write(&path, r#"{"format": "camcraft-prefs/1", "colorVision": "sepia"}"#).expect("write fixture");
    let (p, note) = prefs::load(&path);
    assert_eq!(p.color_vision, ColorVision::Off);
    assert!(note.expect("named").contains("colour-vision mode 'sepia' is not known"));
}

#[test]
fn a_pick_is_checked_by_name() {
    assert!(check_theme(&ThemeRef::Dark).is_ok());
    assert!(check_theme(&ThemeRef::Named("light".into())).is_ok());
    let stranger = check_theme(&ThemeRef::Named("solarpunk".into())).expect_err("not a built-in");
    assert!(stranger.contains("solarpunk"), "{stranger}");
    let gone = std::env::temp_dir().join(format!("camcraft-gone-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&gone);
    let missing = check_theme(&ThemeRef::File(gone.display().to_string())).expect_err("no such file");
    assert!(missing.contains("camcraft-gone"), "{missing}");
    // Existence is all the app seam checks; the parse is the shell's.
    let real = dir("pick").join("t.json");
    std::fs::write(&real, "{}").expect("temp theme file");
    assert!(check_theme(&ThemeRef::File(real.display().to_string())).is_ok());
}

#[test]
fn the_project_file_never_carries_the_colour_vision_mode() {
    // #6893: the mode is the session's (`SessionPrefs`); no world holds it.
    let mut session = camcraft_app::prefs::SessionPrefs::default();
    color_vision_set(&mut session, ColorVision::Tritan);
    let (w, path) = (world(), dir("cvd").join("doc.camproj"));
    camcraft_app::project::save(&w, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    assert!(!text.to_lowercase().contains("vision"), "the project file never carries it");
    camcraft_app::project::load(&world(), &path).expect("open elsewhere");
    camcraft_app::project::load(&w, &path).expect("re-open here");
    assert_eq!(color_vision_of(&session), ColorVision::Tritan, "the viewer's mode outlives the document");
    assert_eq!(theme_of(&session), ThemeRef::Dark);
}

/// #889: the "Import tool holders" choice is the person's, kept here -
/// written only when off, so a file from before it (or with it on)
/// reads as on, and an off choice survives a restart.
#[test]
fn the_tool_holder_import_choice_survives_a_restart() {
    let on = ViewPrefs::default();
    assert!(!on.skip_tool_holders, "holders are imported by default");
    assert!(!on.to_json().contains("importToolHolders"), "on is the absent key: {}", on.to_json());
    let path = dir("holders").join(FILE_NAME);
    let off = ViewPrefs { skip_tool_holders: true, ..ViewPrefs::default() };
    prefs::save(&path, &off).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert!(back.skip_tool_holders, "off survives: {back:?}");
    let older = format!("{{\"format\":\"{FORMAT}\",\"colorVision\":\"tritan\"}}");
    let (p, _) = ViewPrefs::from_json(&older).expect("an older file reads");
    assert!(!p.skip_tool_holders, "a file without the key imports holders");
}

/// #1945: "Offline only" survives a restart (written only when on), and
/// the file has no place for an API key: with every preference set, its
/// keys are exactly the known ones and none names a key or a secret.
#[test]
fn offline_only_survives_and_the_file_stores_zero_keys() {
    let path = dir("ai").join(FILE_NAME);
    assert!(!ViewPrefs::default().to_json().contains("aiOfflineOnly"), "off is the absent key");
    let all = ViewPrefs {
        theme: ThemeRef::Named("light".into()),
        color_vision: ColorVision::Tritan,
        skip_tool_holders: true,
        ai_offline_only: true,
        cadmpeg_path: Some("/opt/CAD tools/cadmpeg".into()),
        check_for_updates: false,
        show_start_tip: false,
        last_update_check_utc: Some(1_795_348_000),
        ..ViewPrefs::default()
    };
    prefs::save(&path, &all).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, all, "every preference survives");
    let text = std::fs::read_to_string(&path).expect("read back");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let mut keys: Vec<&str> = v.as_object().expect("object").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "aiOfflineOnly",
            "cadmpegPath",
            "checkForUpdates",
            "colorVision",
            "format",
            "importToolHolders",
            "lastUpdateCheckUtc",
            "showStartTip",
            "theme",
        ]
    );
    let lower = text.to_lowercase();
    for word in ["key", "token", "secret", "password", "bearer"] {
        assert!(!lower.contains(word), "prefs.json names '{word}': {text}");
    }
}

/// #1873: the optional path of the cadmpeg program survives a restart,
/// is the absent key when not set, and a file written before the key
/// existed still loads. A blank text is "not set", never a path.
#[test]
fn cadmpeg_path_survives_a_restart_and_old_preferences_still_load() {
    assert_eq!(ViewPrefs::default().cadmpeg_path, None);
    assert!(!ViewPrefs::default().to_json().contains("cadmpegPath"), "not set is the absent key");
    let older = format!("{{\"format\":\"{FORMAT}\",\"colorVision\":\"tritan\"}}");
    let (p, notes) = ViewPrefs::from_json(&older).expect("an older file reads");
    assert_eq!((p.cadmpeg_path, notes.len()), (None, 0));
    let path = dir("cadmpeg").join(FILE_NAME);
    let set = ViewPrefs { cadmpeg_path: Some("/opt/CAD tools/cadmpeg".into()), ..ViewPrefs::default() };
    prefs::save(&path, &set).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, set, "the path survives");
    let blank = format!("{{\"format\":\"{FORMAT}\",\"cadmpegPath\":\"  \"}}");
    let (p, _) = ViewPrefs::from_json(&blank).expect("a blank path reads");
    assert_eq!(p.cadmpeg_path, None, "a blank path is not set");
}

/// #5396: a hand-edited relative library folder is refused at load, with a note.
#[test]
fn a_relative_component_library_folder_is_refused_at_load() {
    let rel = format!("{{\"format\":\"{FORMAT}\",\"componentLibraryDir\":\"parts/lib\"}}");
    let (p, notes) = ViewPrefs::from_json(&rel).expect("a relative folder reads");
    assert_eq!(p.component_library_dir, None, "a relative folder is not used");
    assert!(notes.iter().any(|n| n.contains("componentLibraryDir")), "{notes:?}");
}

/// #2428: update check preference defaults to enabled (omitted from JSON),
/// disabled and timestamp values survive a restart, and a malformed timestamp
/// falls back without dropping theme/other preferences.
#[test]
fn update_check_preference_and_timestamp_survive_a_restart() {
    let def = ViewPrefs::default();
    assert!(def.check_for_updates);
    assert_eq!(def.last_update_check_utc, None);
    assert!(!def.to_json().contains("checkForUpdates"));
    assert!(!def.to_json().contains("lastUpdateCheckUtc"));

    let older = format!("{{\"format\":\"{FORMAT}\",\"colorVision\":\"tritan\"}}");
    let (p, notes) = ViewPrefs::from_json(&older).expect("an older file reads");
    assert!(p.check_for_updates);
    assert_eq!(p.last_update_check_utc, None);
    assert!(notes.is_empty());

    let path = dir("updates").join(FILE_NAME);
    let disabled = ViewPrefs {
        check_for_updates: false,
        last_update_check_utc: Some(1_795_348_123),
        ..ViewPrefs::default()
    };
    prefs::save(&path, &disabled).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, disabled);

    let bad_ts = format!(
        "{{\"format\":\"{FORMAT}\",\"colorVision\":\"deutan\",\"checkForUpdates\":false,\"lastUpdateCheckUtc\":\"not-a-number\"}}"
    );
    let (recovered, notes) = ViewPrefs::from_json(&bad_ts).expect("partial recovery");
    assert_eq!(recovered.color_vision, ColorVision::Deutan);
    assert!(!recovered.check_for_updates);
    assert_eq!(recovered.last_update_check_utc, None);
    assert_eq!(notes.len(), 1);
}

/// Read prefs text with this `externalMcpServers` list, and write it again:
/// the written list, the written text and the load notes.
fn rewrite(servers: &str) -> (Vec<serde_json::Value>, String, Vec<String>) {
    let text = format!("{{\"format\":\"{FORMAT}\",\"colorVision\":\"tritan\",\"externalMcpServers\":{servers}}}");
    let (read, notes) = ViewPrefs::from_json(&text).expect("the rest of the file reads");
    assert_eq!(read.color_vision, ColorVision::Tritan, "the other preferences survive");
    let written = read.to_json();
    let v: serde_json::Value = serde_json::from_str(&written).expect("json");
    (v["externalMcpServers"].as_array().cloned().unwrap_or_default(), written, notes)
}

/// Read prefs text with this `externalMcpServers` list: the ids that the
/// app uses and the load notes.
fn read(servers: &str) -> (Vec<String>, Vec<String>) {
    let text = format!("{{\"format\":\"{FORMAT}\",\"externalMcpServers\":{servers}}}");
    let (read, notes) = ViewPrefs::from_json(&text).expect("the rest of the file reads");
    (read.external_mcp_servers.into_iter().map(|s| s.id).collect(), notes)
}

/// #3812: an external MCP server survives a load and a save whole.
#[test]
fn external_servers_round_trip_in_prefs_json() {
    let entry = serde_json::json!({
        "id": "solidcraft", "command": "solidcraft-cli", "args": ["mcp", "--connect", "127.0.0.1:7777"],
        "enabled": true, "trustedHash": "0123456789abcdef".repeat(4), "allowCloudData": true, "allowReadOnlyAuto": true,
    });
    let (kept, _, notes) = rewrite(&format!("[{entry}]"));
    assert_eq!(kept, [entry]);
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!ViewPrefs::default().to_json().contains("externalMcpServers"), "none is the absent key");
}

/// #3812: an entry that states no switch has each one off.
#[test]
fn external_server_defaults_are_off() {
    let (kept, _, _) = rewrite(r#"[{"id":"solidcraft","command":"solidcraft-cli","args":["mcp"]}]"#);
    assert_eq!(kept.len(), 1, "the entry is kept");
    for switch in ["enabled", "allowCloudData", "allowReadOnlyAuto"] {
        assert_ne!(kept[0][switch], true, "{switch} is off");
    }
    assert!(kept[0].get("trustedHash").is_none(), "nothing is trusted yet");
}

/// #3812: no secret text of a bad entry reaches a note or the list that the
/// app uses, and the good entries stay.
#[test]
fn external_server_secrets_never_reach_the_file() {
    let (ids, notes) = read(
        r#"[{"id":"clean","command":"solidcraft-cli","args":["mcp"],"env":{"API":"HUSH0"},"apiKey":"HUSH1"},
            {"id":"flag","command":"x","args":["--token","HUSH2"]},
            {"id":"pair","command":"x","args":["MY_API_KEY=HUSH3"]},
            {"id":"url","command":"x","args":["https://me:HUSH4@host/mcp"]},
            {"id":"header","command":"x","args":["Authorization: Bearer HUSH5"]},
            {"id":"shell","command":"sh","args":["-c","x --password=HUSH6"]},
            {"id":"issued","command":"x","args":["sk-HUSH7"]},
            {"id":"hash","command":"x","trustedHash":"HUSH8"},
            {"id":"HUSH_9","command":"x"},
            {"id":"type","command":{"HUSH10":1}},
            {"id":"args","command":"x","args":"HUSH11"},
            {"id":"last","command":"y"}]"#,
    );
    assert_eq!(ids, ["clean", "last"]);
    assert_eq!(notes.len(), 10, "each refused entry has a note: {notes:?}");
    assert!(!notes.join(" ").contains("HUSH"), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("'flag'") && n.contains("secret")), "{notes:?}");
}

/// #3812: the first entry of an id wins, and the other is named. A value
/// that is not a list is noted.
#[test]
fn external_server_ids_are_unique() {
    let text = format!(
        r#"{{"format":"{FORMAT}","externalMcpServers":[{{"id":"one","command":"first"}},{{"id":"one","command":"second"}},{{"id":"two","command":"third"}}]}}"#
    );
    let (p, notes) = ViewPrefs::from_json(&text).expect("the file reads");
    let commands: Vec<_> = p.external_mcp_servers.iter().map(|s| s.command.as_str()).collect();
    assert_eq!(commands, ["first", "third"]);
    assert!(notes.len() == 1 && notes[0].contains("'one'"), "{notes:?}");
    let (ids, notes) = read(r#"{"id":"one"}"#);
    assert!(ids.is_empty() && notes.len() == 1, "{notes:?}");
}

/// #3812: a save never removes text of `externalMcpServers` that the app
/// did not change. A refused entry (a value of a wrong type, a false
/// positive of the secret guard, an upper-case hash) stays in the file,
/// unused. A list that the app sets is still checked before it is written.
#[test]
fn a_save_keeps_the_refused_external_servers() {
    let stated = r#"[{"id":"good","command":"x"},{"id":"typo","command":"x","enabled":"yes"},
        {"id":"guard","command":"x","args":["--tokenizer=bpe"]},{"id":"hash","command":"x","trustedHash":"ABC"}]"#;
    let (written, _, notes) = rewrite(stated);
    assert_eq!(notes.len(), 3, "each refused entry has a note: {notes:?}");
    assert_eq!(read(stated).0, ["good"], "a refused entry is not used");
    let stated: Vec<serde_json::Value> = serde_json::from_str(stated).expect("json");
    assert_eq!(written, stated, "the stated list is written back whole");
    let set = ViewPrefs {
        external_mcp_servers: vec![prefs::ExternalMcpServer {
            id: "flag".into(),
            command: "x".into(),
            args: vec!["--token=HUSH".into()],
            ..prefs::ExternalMcpServer::default()
        }],
        ..ViewPrefs::default()
    };
    assert!(!set.to_json().contains("HUSH"), "a list that the app sets is checked");
}

#[test]
fn the_toolbar_choice_survives_a_restart_in_order() {
    let path = dir("toolbar_order").join(FILE_NAME);
    let ids: Vec<String> = ["view.top", "inspect.frame", "operation.run"].map(String::from).to_vec();
    let chosen = ViewPrefs { viewport_toolbar: Some(ids.clone()), ..ViewPrefs::default() };
    prefs::save(&path, &chosen).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back.viewport_toolbar, Some(ids));
    assert_eq!(back, chosen);
}

#[test]
fn no_choice_writes_no_key_and_an_empty_bar_is_kept() {
    assert!(!ViewPrefs::default().to_json().contains("viewportToolbar"), "the default is the absent key");
    let empty = ViewPrefs { viewport_toolbar: Some(Vec::new()), ..ViewPrefs::default() };
    let (back, _) = ViewPrefs::from_json(&empty.to_json()).expect("reads back");
    assert_eq!(back.viewport_toolbar, Some(Vec::new()), "an empty bar is a choice");
    let (old, notes) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1"}"#).expect("an older file");
    assert_eq!((old.viewport_toolbar, notes.is_empty()), (None, true));
}

/// #5964: the surface installs its other built-in theme names (the
/// SolidCraft kit's ids); a pick of one passes and a stored one survives
/// a restart. A name that was never installed is still refused.
#[test]
fn an_installed_builtin_theme_is_picked_and_restored() {
    camcraft_app::commands::theme::install_builtins(|| vec!["test-kit-theme".to_owned()]);
    assert!(check_theme(&ThemeRef::Named("test-kit-theme".into())).is_ok());
    assert!(check_theme(&ThemeRef::Named("solarpunk".into())).is_err());
    let path = dir("installed").join(FILE_NAME);
    std::fs::write(&path, r#"{"format": "camcraft-prefs/1", "theme": {"named": "test-kit-theme"}}"#).expect("write fixture");
    let (p, note) = prefs::load(&path);
    assert_eq!(p.theme, ThemeRef::Named("test-kit-theme".into()));
    assert_eq!(note, None);
}

/// #7558: the wheel settings write no key while every value is the default.
#[test]
fn wheel_settings_at_their_defaults_write_no_key() {
    let json = prefs::ViewPrefs::default().to_json();
    assert!(!json.contains("\"wheel\""), "default wheel settings write no key: {json}");
}

/// #7558: a file without the "wheel" key reads the wheel defaults.
#[test]
fn an_old_prefs_file_reads_the_wheel_defaults() {
    let text = r#"{"format": "camcraft-prefs/1", "mouseMapping": "camcraft"}"#;
    let (p, _) = prefs::ViewPrefs::from_json(text).expect("an old file reads");
    assert!(!p.wheel.zoom_reverse);
    assert!(p.wheel.zoom_to_cursor);
    assert_eq!(p.wheel.wheel_zoom_speed, 1.0);
    assert!(p.wheel.smooth_wheel_zoom);
}

/// #7558: non-default wheel settings are written and read back.
#[test]
fn wheel_settings_round_trip() {
    let p = prefs::ViewPrefs {
        wheel: prefs::WheelPrefs { zoom_reverse: true, zoom_to_cursor: false, wheel_zoom_speed: 2.5, smooth_wheel_zoom: false },
        ..prefs::ViewPrefs::default()
    };
    let json = p.to_json();
    assert!(json.contains("\"wheel\""), "a changed wheel writes its key: {json}");
    let (back, notes) = prefs::ViewPrefs::from_json(&json).expect("reads back");
    assert!(notes.is_empty());
    assert_eq!(back.wheel, p.wheel);
}

/// #7558: a speed outside 0.25 to 4.0 is clamped when read, and a partial
/// "wheel" object fills its missing keys from the defaults.
#[test]
fn a_bad_wheel_speed_is_clamped() {
    for (raw, want) in [("0", 0.25), ("-1", 0.25), ("100", 4.0)] {
        let text = format!(r#"{{"format": "camcraft-prefs/1", "wheel": {{"wheelZoomSpeed": {raw}}}}}"#);
        let (p, _) = prefs::ViewPrefs::from_json(&text).expect("reads");
        assert_eq!(p.wheel.wheel_zoom_speed, want, "speed {raw}");
        assert!(p.wheel.zoom_to_cursor && p.wheel.smooth_wheel_zoom && !p.wheel.zoom_reverse, "missing keys take the defaults");
    }
}
