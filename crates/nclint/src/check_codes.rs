//! The codes that each check of the rule data model names. Our own design (CamCraftLabs#440).
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use crate::rules::{Check, When};

impl Check {
    /// Every list of codes in the check; each code must parse.
    pub(crate) fn code_lists(&self) -> Vec<&Vec<String>> {
        match self {
            Check::RequiresWord {
                triggers,
                superseded_by,
                ..
            } => vec![triggers, superseded_by],
            Check::WordsTogether { triggers, .. } => vec![triggers],
            Check::ForbiddenWhile { codes, .. }
            | Check::AllowedCodes { codes, .. }
            | Check::OnlyGCode { codes }
            | Check::ProgramEnd { codes, .. } => vec![codes],
            Check::AxisAfterCancel { exempt: list } | Check::CycleReturnR { cycles: list } => {
                vec![list]
            }
            Check::SameGroup { groups } => groups.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The codes that the check compares with the active motion mode: the modal state must
    /// follow each one, or the check never fires on it.
    pub(crate) fn motion_codes(&self) -> &[String] {
        match self {
            Check::RequiresWord {
                triggers,
                when: When::Motion | When::Arc,
                ..
            }
            | Check::WordsTogether {
                triggers,
                when: When::Motion | When::Arc,
                ..
            } => triggers,
            Check::CycleReturnR { cycles } => cycles,
            _ => &[],
        }
    }
}
