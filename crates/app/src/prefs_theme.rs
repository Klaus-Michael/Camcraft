//! #877: the theme and colour-vision keys of the prefs file, split out
//! of `prefs` to keep that file under the 400-line rule (the repo's
//! sibling-file convention, as `prefs_spacemouse` and `prefs_mcp` do).
//! The theme is a built-in name, a file reference, or absent (dark); the
//! colour-vision mode is a word. Each is written only away from its
//! default; a value this build does not know falls back to its default
//! and names the reason in `notes` - the rest of the file stands.
//! Provenance: our own design, specced from issue #877.

use serde::{Deserialize, Serialize};

use crate::schema::{ColorVision, ThemeRef};

/// The theme as the file spells it: a built-in name or a path, never one
/// string standing for both (the old project file's `ThemeDto` shape).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ThemeOnDisk {
    Named(String),
    File(String),
}

/// The theme as the file carries it: `None` is the default (dark), so a
/// default choice adds no key.
#[must_use]
pub(super) fn theme_to_disk(theme: &ThemeRef) -> Option<ThemeOnDisk> {
    match theme {
        ThemeRef::Dark => None,
        ThemeRef::Named(n) => Some(ThemeOnDisk::Named(n.clone())),
        ThemeRef::File(p) => Some(ThemeOnDisk::File(p.clone())),
    }
}

/// The theme the file states. A name this build does not carry falls
/// back to dark and names the reason in `notes`; a file reference is
/// kept as written even when the file is gone (a network drive may come
/// back - the shell refuses it by name at draw).
pub(super) fn theme_from_disk(disk: Option<ThemeOnDisk>, notes: &mut Vec<String>) -> ThemeRef {
    match disk {
        None => ThemeRef::Dark,
        Some(ThemeOnDisk::File(p)) => ThemeRef::File(p),
        Some(ThemeOnDisk::Named(n)) if n == "dark" => ThemeRef::Dark,
        Some(ThemeOnDisk::Named(n)) if crate::commands::theme::is_builtin(&n) => ThemeRef::Named(n),
        Some(ThemeOnDisk::Named(n)) => {
            notes.push(format!("theme '{n}' is not a built-in - using dark"));
            ThemeRef::Dark
        }
    }
}

/// The colour-vision word the file carries for a mode.
fn vision_word(c: ColorVision) -> &'static str {
    match c {
        ColorVision::Off => "off",
        ColorVision::Protan => "protan",
        ColorVision::Deutan => "deutan",
        ColorVision::Tritan => "tritan",
    }
}

/// The colour-vision mode the file carries: `None` is the default (off),
/// so a default choice adds no key.
#[must_use]
pub(super) fn color_vision_to_disk(c: ColorVision) -> Option<String> {
    (c != ColorVision::Off).then(|| vision_word(c).to_owned())
}

/// The colour-vision mode the file states. A word this build does not
/// know falls back to off and names the reason in `notes`.
pub(super) fn color_vision_from_disk(word: Option<&str>, notes: &mut Vec<String>) -> ColorVision {
    match word {
        None => ColorVision::Off,
        Some(w) => match ColorVision::ALL.into_iter().find(|c| vision_word(*c) == w) {
            Some(c) => c,
            None => {
                notes.push(format!("colour-vision mode '{w}' is not known - using off"));
                ColorVision::Off
            }
        },
    }
}