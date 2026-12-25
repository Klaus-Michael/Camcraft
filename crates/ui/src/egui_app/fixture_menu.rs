//! The browser's model and fixture menu (#339 slice 4, #4596): a right-click
//! on a model row offers fixture and persistent-group verbs; on a model
//! group row it offers rename, membership, visibility and keep-models
//! delete; on a setup's Fixtures node, "Import fixture…" and the
//! fixture library's "Save fixture to library…" / "Insert from
//! library…" (#339 slice 6, `fixture_library_dialog`). Every row
//! of slice 4 queues the very command the setup's Fixtures page queues
//! (`TagFixture`, `UntagFixture`, `ImportFixtureDialog`) - one undo unit
//! each, never a world poke. #5952: the kit's Browser draws the menu
//! (`browser_menu`); this file says which rows there are and queues the
//! picked one. #7697: a tool row's "Delete" left with the Browser's tool
//! rows; the tool library window's editor deletes a document tool now.
//! Provenance: our own menu over our own commands; no HSMWorks material
//! consulted.

use camcraft_app::{model, model_group, setup};

use crate::state::{CommandKind, ModelGroupAction, State, TreeMenuTarget};

/// The menu's rows: a header (no command), then the verbs. Empty when
/// the target no longer stands (the menu then closes).
pub(crate) fn menu_rows(state: &State, target: &TreeMenuTarget) -> Vec<(String, Option<CommandKind>)> {
    let w = &state.world;
    match target {
        TreeMenuTarget::Model { name, row } => {
            let Some(e) = model::find_by_name(w, name).filter(|e| model::is_model(w, e)) else {
                return Vec::new();
            };
            let verb = if model::is_fixture(w, &e) {
                ("Stop using as fixture".to_owned(), CommandKind::UntagFixture(name.clone()))
            } else {
                // Workholding of the ACTIVE setup: the context every
                // setup editor works in (a click on a setup's node
                // activates it first).
                let setup = setup::active(w);
                let label = match &setup {
                    Some(s) => format!("Use as fixture ({s})"),
                    None => "Use as fixture".to_owned(),
                };
                (label, CommandKind::TagFixture { name: name.clone(), setup })
            };
            let mut rows = vec![
                ("Fixture".to_owned(), None),
                (verb.0, Some(verb.1)),
                ("Delete".to_owned(), Some(CommandKind::DeleteByName(name.clone()))),
            ];
            if !model::is_fixture(w, &e) {
                rows.insert(0, ("Model".to_owned(), None));
                rows.insert(
                    1,
                    (
                        "Duplicate model".to_owned(),
                        Some(CommandKind::DuplicateModel(name.clone())),
                    ),
                );
                rows.push(("Group".to_owned(), None));
                if let Some((key, def)) = model_group::group_of_model(w, name) {
                    rows.push((
                        "Move to group…".to_owned(),
                        Some(CommandKind::ModelGroup(ModelGroupAction::OpenChoice {
                            model: name.clone(),
                            row: *row,
                        })),
                    ));
                    let members = def
                        .members
                        .into_iter()
                        .filter(|member| member != name)
                        .collect();
                    rows.push((
                        "Remove from group".to_owned(),
                        Some(CommandKind::ModelGroup(ModelGroupAction::SetMembers {
                            key,
                            members,
                        })),
                    ));
                } else {
                    rows.push((
                        "Add to group…".to_owned(),
                        Some(CommandKind::ModelGroup(ModelGroupAction::OpenChoice {
                            model: name.clone(),
                            row: *row,
                        })),
                    ));
                }
            }
            // #2463: a linked model offers Unlink.
            if let Some(src) = camcraft_app::model_source::of(w, &e) {
                let file = std::path::Path::new(&src.path).file_name().map_or(src.path.clone(), |f| f.to_string_lossy().into_owned());
                rows.push(("Source".to_owned(), None));
                rows.push((format!("Unlink from {file}"), Some(CommandKind::UnlinkModel(name.clone()))));
            }
            rows
        }
        TreeMenuTarget::ModelGroup { name, row } => {
            let Some(entity) = model::find_by_name(w, name) else {
                return Vec::new();
            };
            if !model_group::is_group(w, &entity) {
                return Vec::new();
            }
            let hidden = state.model_groups.hidden_model_groups.iter().any(|key| key == name);
            vec![
                ("Model group".to_owned(), None),
                (
                    "Rename".to_owned(),
                    Some(CommandKind::ModelGroup(ModelGroupAction::BeginRename(
                        name.clone(),
                    ))),
                ),
                (
                    "Add models…".to_owned(),
                    Some(CommandKind::ModelGroup(ModelGroupAction::OpenMembers {
                        group: name.clone(),
                        row: Some(*row),
                        anchor: None,
                    })),
                ),
                (
                    if hidden {
                        "Show group".to_owned()
                    } else {
                        "Hide group".to_owned()
                    },
                    Some(CommandKind::ModelGroup(ModelGroupAction::ToggleVisibility(
                        name.clone(),
                    ))),
                ),
                (
                    "Delete group (keep models)".to_owned(),
                    Some(CommandKind::ModelGroup(ModelGroupAction::Delete(name.clone()))),
                ),
            ]
        }
        TreeMenuTarget::Fixtures(s) => vec![
            ("Fixtures".to_owned(), None),
            ("Import fixture…".to_owned(), Some(CommandKind::ImportFixtureDialog)),
            // #339 slice 6: the user fixture library.
            ("Save fixture to library…".to_owned(), Some(CommandKind::FixtureLibrarySaveDialog(s.clone()))),
            ("Insert from library…".to_owned(), Some(CommandKind::FixtureLibraryInsertDialog(s.clone()))),
            // #788: a generated, parametric vise.
            ("Add built-in vise…".to_owned(), Some(CommandKind::BuiltinViseDialog(s.clone()))),
            // #789: parallels, blocks, strap clamps, soft jaws.
            ("Add accessory…".to_owned(), Some(CommandKind::AccessoryDialog(s.clone()))),
            // #819: a parametric grid plate.
            ("Add fixture plate…".to_owned(), Some(CommandKind::FixturePlateDialog(s.clone()))),
        ],
        TreeMenuTarget::Operation(_) | TreeMenuTarget::Operations | TreeMenuTarget::Entry(_) => Vec::new(),
    }
}

/// The browser-build reason that a row's command cannot run, if any
/// (the old menu's disabled tip; a capability note, not a failure reason).
pub(super) fn refused(state: &State, cmd: &CommandKind) -> Option<&'static str> {
    state.browser_build.then(|| crate::browser_files::refusal(cmd, false)).flatten()
}

/// A decision row: "Stop using as fixture" (it leaves the workholding and
/// the fixture collision check). The kit's first Enter picks the first live
/// row, so a decision there must not run on it: its
/// item is a submenu whose first child is a harmless "Cancel" (the kit puts
/// the child cursor on the first child) and whose second child, the text
/// returned here, runs it. Enter on the row only opens the submenu.
pub(super) fn decision(target: &TreeMenuTarget, cmd: &CommandKind) -> Option<String> {
    match (target, cmd) {
        (TreeMenuTarget::Model { name, .. }, CommandKind::UntagFixture(_)) => Some(format!("Confirm stop using {name} as fixture")),
        _ => None,
    }
}

/// Queue the command of the item `id` (the row's index in `menu_rows`).
pub(super) fn pick(state: &mut State, target: &TreeMenuTarget, id: &str) {
    let Some((_, Some(cmd))) = id.parse::<usize>().ok().and_then(|k| menu_rows(state, target).into_iter().nth(k)) else {
        return;
    };
    if refused(state, &cmd).is_none() {
        state.pending.push_back(cmd);
    }
}
