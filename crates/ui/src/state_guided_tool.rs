//! New-tool guide draft and AddTool dispatch, over CamCraft's own command model (#4567).

use camcraft_app::commands::{AddTool, CommandError, HolderPick};
use camcraft_app::holder_library::HolderRef;
use camcraft_app::model::ToolAttachment;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::{cutting_rows, model};

use super::{ErrorScope, State, ToolUi, UiTarget};

#[path = "state_guided_tool_display.rs"]
mod display;
use display::GuideDisplay;
pub(crate) use display::KindChoices;

const SOURCE_MISSING: &str = "The source tool is no longer in the document.";
pub(crate) const UNAVAILABLE_TYPE: &str =
    "This tool type is not available for the mounted machines. Choose a supported type in Cutter or restore a compatible machine.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    Empty,
    Catalog,
    Document,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Start,
    Cutter,
    Holder,
    Review,
}

impl Step {
    pub(crate) const ALL: [Self; 4] = [Self::Start, Self::Cutter, Self::Holder, Self::Review];
}

pub(crate) struct GuidedTool {
    pub(crate) step: Step,
    pub(crate) focus_step: bool,
    pub(crate) start: Start,
    pub(crate) source: Option<SourceSnapshot>,
    pub(crate) draft: ToolUi,
    pub(crate) holder: HolderPick,
    pub(crate) finish_error: Option<String>,
    pub(crate) edit_cutting_data: bool,
    pub(crate) display: GuideDisplay,
    checked: Option<(ReviewInput, Result<Review, String>)>,
    #[cfg(test)]
    pub(crate) review_checks: usize,
}

#[derive(Clone, PartialEq)]
pub(crate) struct SourceSnapshot {
    pub(crate) name: String,
    tool: Tool,
    exact_draft: bool,
}

impl SourceSnapshot {
    fn copy_refusal(&self, state: &State) -> Option<&'static str> {
        let world = &state.world;
        let Some(entity) = model::find_by_name(world, &self.name) else {
            return Some(SOURCE_MISSING);
        };
        let attachment = model::tool_attachment_of(world, &entity);
        self.refusal_for(
            attachment,
            || model::tool_of(world, &entity).as_ref() == Some(&self.tool),
            || crate::machine_modes::tool_kind_offered(world, self.tool.kind),
            camcraft_app::stock_material::in_force(world, camcraft_app::setup::active(world).as_deref()),
        )
    }

    fn refusal_for(
        &self,
        attachment: Option<ToolAttachment>,
        definition_matches: impl FnOnce() -> bool,
        kind_offered: impl FnOnce() -> bool,
        material: Option<WorkMaterial>,
    ) -> Option<&'static str> {
        if let Some(attachment) = attachment {
            return Some(match attachment {
                ToolAttachment::LinkedStack => {
                    "The source tool has a linked component stack. Use Duplicate to keep it."
                }
                ToolAttachment::DrawnCutter => {
                    "The source tool has a drawn cutter. Use Duplicate to keep its outline."
                }
                ToolAttachment::LibraryHolder => {
                    "The source tool has a library holder with stored placement. Use Duplicate to keep it."
                }
                ToolAttachment::DrawnHolder => {
                    "The source tool has a drawn holder body. Use Duplicate to keep it."
                }
                ToolAttachment::ImportedBody => {
                    "The source tool has an imported or assembled body. Use Duplicate to keep it."
                }
            });
        }
        if !definition_matches() || !kind_offered() {
            return Some("The source tool or machine changed. Select the source again.");
        }
        if !self.exact_draft {
            return Some(
                "The guide would change the stored tool definition. Use Duplicate to keep it.",
            );
        }
        if cutting_rows::seeded_for(&self.tool, material).is_some() {
            return Some(
                "The material in force would change the copy’s running speeds or feeds. Use Duplicate to keep them.",
            );
        }
        None
    }
}

#[derive(PartialEq)]
struct ReviewInput {
    revision: u64,
    draft: ToolUi,
    holder: HolderPick,
    copy_source: Option<SourceSnapshot>,
}

impl ReviewInput {
    fn command(&self, state: &State) -> Result<AddTool, CommandError> {
        if !crate::machine_modes::tool_kind_offered(&state.world, self.draft.tool_kind()) {
            return Err(CommandError::Needs(UNAVAILABLE_TYPE.into()));
        }
        if let Some(reason) = self
            .copy_source
            .as_ref()
            .and_then(|source| source.copy_refusal(state))
        {
            return Err(CommandError::Needs(reason.into()));
        }
        let tool = self.draft.to_tool();
        let command = AddTool::with_holder(
            &state.world,
            self.draft.name.trim(),
            tool.clone(),
            self.holder.clone(),
        )?;
        if self.copy_source.is_some() && command.definition() != &tool {
            return Err(CommandError::Needs(
                "The material in force would change the draft’s running speeds or feeds. Set them to match the active cutting data, or use Duplicate to keep the source.".into(),
            ));
        }
        Ok(command)
    }
}

pub(crate) struct Review {
    pub(crate) number: u32,
    pub(crate) holder: Option<HolderRef>,
    pub(crate) note: Option<String>,
    pub(crate) warning: Option<String>,
}

impl GuidedTool {
    pub(crate) fn new(state: &State) -> Self {
        Self {
            step: Step::Start,
            focus_step: true,
            start: Start::Empty,
            source: None,
            draft: state.new_tool_draft(),
            holder: HolderPick::MachineDefault,
            finish_error: None,
            edit_cutting_data: false,
            display: GuideDisplay::new(state),
            checked: None,
            #[cfg(test)]
            review_checks: 0,
        }
    }

    pub(crate) fn go_to(&mut self, step: Step) {
        self.step = step;
        self.focus_step = true;
        self.finish_error = None;
    }

    pub(crate) fn set_source(&mut self, state: &State, source: Option<(&str, &Tool)>) {
        self.display.clear_source_refusal();
        self.draft = state.new_tool_draft();
        self.source = source.map(|(name, tool)| {
            self.draft = ToolUi::from_tool(&self.draft.name, tool, false);
            SourceSnapshot {
                name: name.to_owned(),
                tool: tool.clone(),
                exact_draft: self.start != Start::Document || self.draft.to_tool() == *tool,
            }
        });
        self.holder = if self.start == Start::Document {
            HolderPick::Bare
        } else {
            HolderPick::MachineDefault
        };
        self.edit_cutting_data = false;
    }

    pub(crate) fn copy_refusal(&mut self, state: &State) -> Option<&'static str> {
        if self.start == Start::Document {
            let source = self.source.as_ref()?;
            self.display.source_refusal(state, source)
        } else {
            None
        }
    }

    fn input(&self, state: &State) -> ReviewInput {
        ReviewInput {
            revision: state.doc_version,
            draft: self.draft.clone(),
            holder: self.holder.clone(),
            copy_source: if self.start == Start::Document {
                self.source.clone()
            } else {
                None
            },
        }
    }

    pub(crate) fn review(&mut self, state: &State) -> Result<(&Review, Option<&str>), &str> {
        let input = self.input(state);
        if self
            .checked
            .as_ref()
            .is_some_and(|(previous, _)| *previous != input)
        {
            self.checked = None;
        }
        let (_, checked) = self.checked.get_or_insert_with(|| {
            let _span = crate::frame_cost::span("ui/guided_tool/check_add");
            #[cfg(test)]
            {
                self.review_checks += 1;
            }
            let checked = input
                .command(state)
                .map(|command| Review {
                    number: command.number(),
                    holder: command.holder_reference().cloned(),
                    note: command.note(),
                    warning: command.warning(),
                })
                .map_err(|error| error.to_string());
            (input, checked)
        });
        let review = checked.as_ref().map_err(String::as_str)?;
        let clamp = review
            .holder
            .as_ref()
            .map(|holder| self.display.holder_clamp(holder, self.draft.shank_d, state.units()));
        Ok((review, clamp))
    }
}

impl State {
    /// #6537: a catalog tool added from the tool library: like `AddTool`,
    /// then its speed above the machine's spindle limit is held to it.
    pub(super) fn add_catalog_tool(&mut self, name: &str, tool: Tool) {
        let command = AddTool::with_holder(&self.world, name, tool, HolderPick::MachineDefault).map(|mut c| {
            c.clamp_to_spindle(&self.world);
            c
        });
        self.land_added_tool(name, command);
    }

    pub(super) fn land_added_tool(
        &mut self,
        name: &str,
        command: Result<AddTool, CommandError>,
    ) -> bool {
        match command {
            Ok(command) => {
                let number = command.number();
                let notes: Vec<String> = command
                    .note()
                    .into_iter()
                    .chain(command.clamp_note())
                    .chain(command.warning())
                    .collect();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if notes.is_empty() {
                    format!("tool {name} added (T{number})")
                } else {
                    format!("tool {name} added (T{number}) - {}", notes.join(" - "))
                };
                true
            }
            Err(err) => {
                self.refuse(ErrorScope::Tool, format!("tool not added: {err}"));
                false
            }
        }
    }

    pub(super) fn finish_guided_tool(&mut self) {
        let Some(mut guide) = self.guided_tool.take() else {
            return;
        };
        if guide.step != Step::Review {
            self.guided_tool = Some(guide);
            return;
        }
        // Another queued action may have changed the destination since
        // Review was drawn. Show the new result before asking for Finish.
        let input = guide.input(self);
        if guide
            .checked
            .as_ref()
            .is_none_or(|(checked, result)| *checked != input || result.is_err())
        {
            guide.finish_error =
                Some("The document changed. Review the updated tool before finishing.".into());
            self.guided_tool = Some(guide);
            return;
        }
        let command = input.command(self);
        let name = input.draft.name.trim();
        if self.land_added_tool(name, command) {
            self.clear_reason("Guided tool");
            crate::actions::target(self, UiTarget::Tool(name.to_owned()));
        } else {
            // #6300: the window and the status line say the word; the
            // reason is the row "Guided tool" of the Issues card.
            let why = self.error_for(ErrorScope::Tool).map_or_else(|| self.status.to_string(), str::to_owned);
            self.feedback = None;
            self.fail("Guided tool", "tool not added", why);
            guide.finish_error = Some(crate::status_reasons::word_line("tool not added"));
            self.guided_tool = Some(guide);
        }
    }
}

#[cfg(test)]
#[path = "state_guided_tool_tests.rs"]
mod reasons_tests;
