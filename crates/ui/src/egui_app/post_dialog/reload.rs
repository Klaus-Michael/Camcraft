//! #8489: the post script can change while the Post window is open. The
//! window shows the settings that it read when it opened, and a setting at
//! its default is not stored as a choice, so the post would take the default
//! that is in the file now. This module compares the two before the window's
//! edit is applied, and shows the new settings instead of writing.
//!
//! Provenance: our own design over `posting::declared_options_for_post`.

use camcraft_app::post::options::DeclaredOption;
use camcraft_app::posting;

use super::PostDialogState;
use crate::egui_app::post_script_options::resolved_values;

/// How many changed settings the message names.
const NAMED: usize = 3;

impl PostDialogState {
    /// `None` when the script still declares the settings that the window
    /// shows. Else the new settings are on the window, and the text says
    /// what to do: nothing may be applied or written with this press.
    pub(crate) fn reload_changed_script(&mut self) -> Option<String> {
        let now = match posting::declared_options_for_post(&self.post) {
            Ok(now) => now,
            // It could not be read when the window opened either: the post
            // refuses with its own words.
            Err(_) if self.schema.is_empty() => return None,
            Err(why) => return Some(format!("The post script cannot be read any more: {why}")),
        };
        if now == self.schema {
            return None;
        }
        let changed = self.take_schema(now);
        Some(if changed.is_empty() {
            "The settings of the post script changed. Check them, then press again".to_owned()
        } else {
            let more = changed.len().saturating_sub(NAMED);
            let names = changed.iter().take(NAMED).map(String::as_str).collect::<Vec<_>>().join(", ");
            let more = if more == 0 { String::new() } else { format!(" and {more} more") };
            format!("The settings of the post script changed: {names}{more}. Check them, then press again")
        })
    }

    /// Takes the new settings, and returns the titles of those that the
    /// window now shows with a different value, or that are new or gone. A
    /// value that the user set in this window stays where the setting still
    /// takes the same kind of value.
    fn take_schema(&mut self, now: Vec<DeclaredOption>) -> Vec<String> {
        let stored = if self.reset_script { Default::default() } else { self.baseline.clone() };
        let opened = resolved_values(&self.schema, &stored);
        let mut values = resolved_values(&now, &stored);
        for opt in &now {
            let same_kind = self.schema.iter().any(|old| old.key == opt.key && old.kind == opt.kind);
            if let Some(v) = self.values.get(&opt.key)
                && same_kind
                && opened.get(&opt.key) != Some(v)
            {
                values.insert(opt.key.clone(), v.clone());
            }
        }
        let gone = self.schema.iter().filter(|old| !now.iter().any(|o| o.key == old.key));
        let changed = now
            .iter()
            .filter(|o| self.values.get(&o.key) != values.get(&o.key))
            .chain(gone)
            .map(|o| o.title.clone())
            .collect();
        self.values = values;
        self.schema = now;
        changed
    }
}
