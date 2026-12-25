//! The Browser's open and closed rows (#5952): the Setup, Models and Tools
//! sections and the model groups, kept by key in the kit's `FoldMemory`.
//! View state, never a command and never saved.
//! Provenance: our own keys over the SolidCraft kit's fold memory.

use camcraft_app::model_group;

use crate::egui_app::browser_tree::BrowserSection;
use crate::state::State;

/// The prefix of a model group's fold key.
const GROUP_FOLD: &str = "group:";

/// A model group's fold key.
pub(crate) fn model_group_fold_key(key: &str) -> String {
    format!("{GROUP_FOLD}{key}")
}

impl State {
    /// Whether a Browser section is open: open until folded.
    #[must_use]
    pub(crate) fn section_open(&self, section: BrowserSection) -> bool {
        self.browser_folds.is_open(section.key(), true)
    }

    pub(crate) fn set_section_open(&mut self, section: BrowserSection, open: bool) {
        self.browser_folds.set_open(section.key(), true, open);
    }

    pub(crate) fn set_model_group_expanded(&mut self, key: &str, open: bool) {
        self.browser_folds.set_open(&model_group_fold_key(key), false, open);
    }

    /// Expand All / Collapse All: the two sections and every model group
    /// (#7697: the tools are no section of the Browser any more).
    pub(crate) fn set_browser_open(&mut self, open: bool) {
        let mut keys: Vec<String> =
            model_group::groups(&self.world).into_iter().map(|(key, _)| model_group_fold_key(&key)).collect();
        keys.extend([BrowserSection::Setup, BrowserSection::Models].map(|s| s.key().to_owned()));
        self.browser_folds.apply(open, keys.iter().map(String::as_str));
    }

    /// Forget the fold of each model group whose key `gone` names.
    pub(crate) fn forget_group_folds(&mut self, gone: impl Fn(&str) -> bool) {
        let folds = &mut self.browser_folds;
        for set in [&mut folds.collapsed, &mut folds.expanded] {
            set.retain(|fold| !fold.strip_prefix(GROUP_FOLD).is_some_and(&gone));
        }
    }
}
