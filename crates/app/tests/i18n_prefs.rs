//! #853 Part 2: the `language` key in `prefs.json` (BCP 47 text).
//!
//! Absent means "follow the system locale"; a malformed tag is a status note
//! and keeps the rest of the file; an unrelated save never erases a stored
//! tag. Provenance: our own test over `camcraft_app::prefs`.
//!
//! Gate map (M4.4): covers app::prefs.

use camcraft_app::prefs::{self, FORMAT, FILE_NAME, ViewPrefs};

fn text_with_language(language: Option<&str>, extra: &str) -> String {
    let lang = language.map(|l| format!(",\n  \"language\": {l:?}")).unwrap_or_default();
    format!("{{\n  \"format\": \"{FORMAT}\"{lang}{extra}\n}}")
}

#[test]
fn absent_language_follows_the_system_locale() {
    let (p, notes) = ViewPrefs::from_json(&text_with_language(None, "")).expect("prefs");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(p.language, None);
    assert!(!p.language_pinned);
    assert_eq!(p, ViewPrefs::default(), "absent keys keep their defaults");
}

#[test]
fn a_stored_language_survives_a_restart_and_never_writes_a_blank_key() {
    let p = ViewPrefs { language: Some("zh-CN".into()), language_pinned: true, ..ViewPrefs::default() };
    let json = p.to_json();
    assert!(json.contains("\"language\": \"zh-CN\""), "{json}");
    let (again, notes) = ViewPrefs::from_json(&json).expect("read back");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(again.language.as_deref(), Some("zh-CN"));
    assert!(again.language_pinned);
    let blank = ViewPrefs { language: None, language_pinned: false, ..ViewPrefs::default() };
    assert!(!blank.to_json().contains("\"language\""), "an unpinned preference writes no key");
}

#[test]
fn a_malformed_tag_is_a_status_note_and_keeps_the_rest_of_the_file() {
    let (p, notes) = ViewPrefs::from_json(&text_with_language(Some("not a tag!"), ",\n  \"checkForUpdates\": false"))
        .expect("the file still reads");
    assert!(!p.check_for_updates, "the rest of the file stands");
    assert_eq!(p.language.as_deref(), Some("not a tag!"), "the stated tag is kept for display");
    assert!(notes.iter().any(|n| n.contains("language")), "the bad tag is named: {notes:?}");
}

#[test]
fn an_unrelated_save_keeps_the_stored_language() {
    let dir = std::env::temp_dir().join(format!("camcraft-i18n-prefs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let store = dir.join(FILE_NAME);
    let stated = ViewPrefs { language: Some("zh-CN".into()), language_pinned: true, ..ViewPrefs::default() };
    prefs::save(&store, &stated).expect("write");
    let (mut loaded, _) = prefs::load(&store);
    loaded.show_start_tip = false;
    prefs::save(&store, &loaded).expect("unrelated save");
    let (again, _) = prefs::load(&store);
    assert_eq!(again.language.as_deref(), Some("zh-CN"), "the tag survives an unrelated save");
    assert!(again.language_pinned);
    assert!(!again.show_start_tip, "the unrelated change lands");
    let _ = std::fs::remove_dir_all(&dir);
}
