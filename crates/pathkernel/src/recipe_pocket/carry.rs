//! Implements the carry of the stage verdicts through the pocket recipe (#4895 step c3, design `docs/design/path-kernel-k0-rev3.md` 2.3 and 8.2: each fallback a note, an incomplete stage an incomplete plan, a refusal of any stage the refusal of the recipe by name; our own design record).

use crate::entry::SeedRefusal;
use crate::finish::FinishRefusal;
use crate::load::LimitRefusal;
use crate::verdict::{Fallback, Gap, Gaps, Note, Refusal, Stage, Verdict};

/// A refused recipe: the refusal of the stage that refused (its stage and
/// its name), and the full text of that stage (with its reading and bound
/// where the stage gives them).
#[derive(Clone, Debug, PartialEq)]
pub struct PocketRefusal {
    refusal: Refusal,
    text: String,
}

impl PocketRefusal {
    #[must_use]
    pub fn refusal(&self) -> &Refusal {
        &self.refusal
    }
    /// The stage that refused.
    #[must_use]
    pub fn stage(&self) -> Stage {
        self.refusal.stage()
    }
    /// The name of the refusal.
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.refusal.reason()
    }
    /// The text of the stage that refused.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
    /// The same refusal, its text led by the part of the plan that it names.
    pub(super) fn of(mut self, part: &str) -> Self {
        self.text = format!("{part}: {}", self.text);
        self
    }
}

impl From<Refusal> for PocketRefusal {
    fn from(refusal: Refusal) -> Self {
        let text = refusal.to_string();
        Self { refusal, text }
    }
}

impl From<SeedRefusal> for PocketRefusal {
    fn from(e: SeedRefusal) -> Self {
        Self { refusal: e.refusal().clone(), text: e.text() }
    }
}

impl From<LimitRefusal> for PocketRefusal {
    fn from(e: LimitRefusal) -> Self {
        Self { refusal: e.refusal().clone(), text: e.text() }
    }
}

impl From<FinishRefusal> for PocketRefusal {
    fn from(e: FinishRefusal) -> Self {
        Self { refusal: e.refusal().clone(), text: e.text() }
    }
}

/// The notes, fallbacks and gaps of the stages that ran so far.
#[derive(Debug, Default)]
pub(super) struct Carry {
    notes: Vec<Note>,
    fallbacks: Vec<Fallback>,
    gaps: Vec<Gap>,
    gap_stage: Option<Stage>,
}

impl Carry {
    /// The output of one stage verdict; its notes, fallbacks and gaps are
    /// kept. A refused verdict refuses the recipe.
    pub(super) fn take<T>(&mut self, stage: Stage, v: Verdict<T>) -> Result<T, PocketRefusal> {
        match v {
            Verdict::Done { out, fallbacks, notes } => {
                self.fallbacks.extend(fallbacks);
                self.notes.extend(notes);
                Ok(out)
            }
            Verdict::Incomplete { out, gaps, notes } => {
                self.notes.extend(notes);
                self.gaps.extend_from_slice(gaps.list());
                self.gap_stage.get_or_insert(stage);
                Ok(out)
            }
            Verdict::Refused(r) => Err(r.into()),
        }
    }

    /// A note of the recipe itself (a strategy that ran as another one).
    pub(super) fn note(&mut self, n: Note) {
        self.notes.push(n);
    }

    /// A gap that the recipe leaves: the plan is incomplete there.
    pub(super) fn gap(&mut self, stage: Stage, g: Gap) {
        self.gaps.push(g);
        self.gap_stage.get_or_insert(stage);
    }

    /// The verdict of the recipe: done with each note and fallback, or
    /// incomplete with each gap (named at the first stage that left one);
    /// the fallbacks of an incomplete plan become notes, so none is lost.
    pub(super) fn close<T>(self, out: T) -> Result<Verdict<T>, PocketRefusal> {
        let Some(stage) = self.gap_stage else {
            return Ok(Verdict::Done { out, fallbacks: self.fallbacks, notes: self.notes });
        };
        let mut notes = self.notes;
        for f in &self.fallbacks {
            notes.push(Note::new(f.stage(), format!("fallback: asked {}, used {} - {}", f.asked(), f.used(), f.reason()))?);
        }
        Ok(Verdict::Incomplete { out, gaps: Gaps::new(stage, self.gaps)?, notes })
    }
}
