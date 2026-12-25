//! The theme switcher on the State: install, options and the shown label (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    /// Install the user's theme (M6.1 C, #877): the world singleton is
    /// the truth, and this frame's job is to say whether it changed
    /// since the last - a pick or the startup preferences read can
    /// move it between frames, and none of them reaches into
    /// egui from app (layering; the command-law's other half). A
    /// refused reference - the file vanished, a corrupt parse, a
    /// stranger name - names itself in the status line ONCE per change
    /// and leaves the live tokens untouched: the screen never loses
    /// its look to a missing accessory mid-session, and never
    /// half-applies.
    pub fn sync_theme(&mut self, ctx: &egui::Context) {
        let next = theme_of(&self.session_prefs);
        if next == self.theme_key {
            return;
        }
        self.theme_key = next.clone();
        match theme_files::resolve(&mut self.theme_cache, &next) {
            Ok((tokens, notes)) => {
                // #5964: the colour-vision gate holds on every theme. A
                // theme that the active remap cannot read (its warning or
                // refusal text, as that eye sees it) is refused by name,
                // as a remap that the theme cannot carry is refused.
                let mode = camcraft_app::commands::color_vision_of(&self.session_prefs);
                if let Some(why) = crate::egui_app::colorvision::gate(mode, &tokens) {
                    // A backstop: `select_theme` gates every pick; this is
                    // reached only by a reference set another way (a test).
                    self.refuse(ErrorScope::Setup, format!("theme refused: {why} (keeping the current look)"));
                    return;
                }
                theme::set_current(&tokens);
                theme::apply(ctx);
                if !notes.is_empty() {
                    // Reported, never silently dropped (B's law, kept
                    // through C's swap path): the first note rides the
                    // status line beside the theme's name.
                    *self.status = format!("theme: {} - {}", theme_label(&self.session_prefs), notes[0]);
                }
            }
            Err(why) => {
                *self.status = format!("theme refused: {why} (keeping the current look)");
            }
        }
    }

    /// The switcher's rows (M6.1 C): the two built-ins, the kit's
    /// built-in themes (#5964), the discovered
    /// files (label: the descriptor name when it parses, the file stem
    /// when it does not - a listed file is pickable enough to name why
    /// not), and Browse for anywhere else. Labels are screen furniture;
    /// what the document stores is the reference each row queues.
    #[must_use]
    pub fn theme_options(&self) -> Vec<(String, CommandKind)> {
        let mut rows: Vec<(String, CommandKind)> = vec![
            ("Dark".into(), CommandKind::SelectTheme(ThemeRef::Dark)),
            (
                "Light".into(),
                CommandKind::SelectTheme(ThemeRef::Named("light".into())),
            ),
        ];
        // #5964: the kit's built-in themes, in the kit's order.
        theme_files::install();
        for k in theme_files::kit_themes() {
            rows.push((k.name.clone(), CommandKind::SelectTheme(ThemeRef::Named(k.id.clone()))));
        }
        for path in &self.theme_paths {
            let label = match self.theme_cache.peek_label(path) {
                Some(name) => name,
                None => path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_owned(),
            };
            rows.push((
                label,
                CommandKind::SelectTheme(ThemeRef::File(path.display().to_string())),
            ));
        }
        rows.push(("Browse...".into(), CommandKind::SelectThemeDialog));
        rows
    }

    /// The rows of the short theme lists (the ribbon's Theme door and View >
    /// Theme): `theme_options` without the kit's themes (#5964), which only
    /// the Settings window's list offers - thirty rows would run the door's
    /// list off a 720-point window. The door adds one row that opens it.
    #[must_use]
    pub fn theme_door_options(&self) -> Vec<(String, CommandKind)> {
        self.theme_options()
            .into_iter()
            .filter(|(_, cmd)| {
                !matches!(cmd, CommandKind::SelectTheme(ThemeRef::Named(id)) if theme_files::kit_theme(id).is_some())
            })
            .collect()
    }

    /// The switcher's selected text: which row the document matches.
    /// A file not in the discovered list still shows its path - the
    /// `post_label` law, one truth for what the screen wears.
    #[must_use]
    pub fn theme_selection_text(&self) -> String {
        match theme_of(&self.session_prefs) {
            ThemeRef::Dark => "Dark".to_owned(),
            ThemeRef::Named(name) => titled(&name),
            ThemeRef::File(path) => {
                for p in &self.theme_paths {
                    if p.display().to_string() == path {
                        return self.theme_cache.peek_label(p).unwrap_or_default();
                    }
                }
                path
            }
        }
    }
}
