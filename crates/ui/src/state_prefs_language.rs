//! #853 Part 2: the interface-language seam of the per-user preferences
//! (issue #4259, review delta): how the language of a run is resolved (the
//! environment override, the stored tag, the system locale), how a save
//! writes it back, and the two picks - a deliberate pick pins, the un-pin
//! returns to the locale. This file is the language part of
//! `state_prefs.rs`, split along the domain seam so neither file grows
//! past the 400-line law. Provenance: our own wiring over our own
//! `app::prefs` and `camcraft-i18n` (decision file
//! `docs/decisions/853-part2-kit-fonts.md`); no HSMWorks material.

use camcraft_app::prefs;
use camcraft_i18n::Lang;

use super::State;

impl State {
    /// Startup and reload: resolve the language of this run and wear it.
    /// `CAMCRAFT_LANG` (`init_from_env`) wins for the run and is never
    /// written back; otherwise a stored tag sets the language, and with
    /// neither the system locale applies. Absence of a stored tag is
    /// "follow the system", so an unrelated save never pins a language. A
    /// tag that is stated but that this build does not speak is not the
    /// system's word: the interface falls back to English (the source
    /// language) rather than a locale the file never asked for.
    ///
    /// #853 Part 2, review delta SHOULD-FIX: a stored tag is the person's
    /// stated word, pinned or not. The pin flag records a deliberate pick,
    /// but a tag from an older build or a hand edit was stated too, so the
    /// load treats a stated tag as pinned. That lets the save rule "an
    /// unrelated save never erases a stored tag" cover a tag this build
    /// does not speak; an explicit un-pin (`follow_system_language`) still
    /// erases it, because the un-pin clears the flag and writes the file.
    pub(super) fn wear_language(&mut self, stored_language: Option<&str>, stored_pinned: bool) -> Option<Lang> {
        let env = camcraft_i18n::init_from_env();
        let language = if camcraft_i18n::env_override() {
            Some(env)
        } else {
            match stored_language {
                None => None,
                Some(tag) => match Lang::from_tag(tag) {
                    Some(l) => Some(l),
                    // `init_from_env` followed the system locale for the
                    // absent case; an unknown stated tag overrides it with
                    // English instead.
                    None => {
                        camcraft_i18n::set_lang(Lang::En);
                        None
                    }
                },
            }
        };
        self.language = language;
        self.language_pinned = stored_pinned || stored_language.is_some();
        if !camcraft_i18n::env_override()
            && let Some(l) = self.language
        {
            camcraft_i18n::set_lang(l);
        }
        self.language
    }

    /// The `(language, language_pinned)` pair a save writes. #853 Part 2:
    /// an environment override never writes its word back (it is this run
    /// only), so the save keeps what the file states. Otherwise the
    /// in-memory language is the truth: a deliberate pick wrote a tag and
    /// pinned it, and "follow the system locale" is `None` with no pin (so
    /// an unrelated save of that state writes no tag, and an explicit
    /// un-pin erases a stored one).
    ///
    /// #853 Part 2, review SHOULD-FIX 4 and the delta SHOULD-FIX: a pinned
    /// state whose in-memory language is `None` is a stored tag this build
    /// does not speak (the load falls back to English for this run, and a
    /// stated tag loads as pinned). The decision rule "an unrelated save
    /// never erases a stored tag" covers that tag: an unrelated pick
    /// writes the file without dropping the user's stated word.
    pub(super) fn language_for_save(&self, stated: &prefs::ViewPrefs) -> (Option<String>, bool) {
        if camcraft_i18n::env_override() {
            return (stated.language.clone(), stated.language_pinned);
        }
        let language = match (&self.language, self.language_pinned) {
            (None, true) => stated.language.clone(),
            _ => self.language.map(|l| l.tag().to_owned()),
        };
        (language, self.language_pinned)
    }

    /// #853 Part 2: choose the interface language. `set_lang` refuses an
    /// unknown catalogue and falls back to English, so a bad pick never
    /// leaves keys or blanks. A deliberate pick sets `language_pinned` and
    /// is written back; an environment override (`CAMCRAFT_LANG`) wins over
    /// a stored tag and is never written back.
    pub(super) fn select_language(&mut self, next: Lang) {
        let chosen = camcraft_i18n::set_lang(next);
        let changed = self.language != Some(chosen);
        self.language = Some(chosen);
        self.language_pinned = true;
        *self.status = format!("language: {}", chosen.native_name());
        if changed {
            self.persist_prefs();
        }
    }

    /// #853 Part 2: return to "follow the system locale" (Restore page
    /// defaults): no pinned tag, and the effective language re-resolved from
    /// the environment and locale. A deliberate pick is what pins; this is
    /// the un-pin.
    pub(crate) fn follow_system_language(&mut self) {
        camcraft_i18n::init_from_env();
        let changed = self.language.is_some() || self.language_pinned;
        self.language = None;
        self.language_pinned = false;
        *self.status = "language: follow the system locale".to_owned();
        if changed {
            self.persist_prefs();
        }
    }
}