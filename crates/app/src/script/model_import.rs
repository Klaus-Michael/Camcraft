//! Shared model-import landing (#5127): linked paths update every linked
//! model atomically, while an explicit new name still imports a new row.
//! Provenance: CamCraft's own script and command laws.

use std::path::Path;

use crate::commands::{ImportModel, LinkedModelUpdate, UpdateModel};
use crate::model;

use super::Env;

pub(super) struct Landed {
    pub name: String,
    pub updated_models: Option<Vec<String>>,
    pub picks: Option<serde_json::Value>,
}

pub(super) fn land(
    env: &mut Env,
    path: &Path,
    import: ImportModel,
    given_name: Option<&str>,
) -> Result<Landed, String> {
    let automatic_name = import.name().to_string();
    let name = given_name.unwrap_or(&automatic_name).to_string();
    // A free explicit name is a new model. It does not depend on the links
    // of other models, so an unrelated missing source file cannot block it.
    if given_name.is_some() && model::name_is_free(env.session.world(), &name) {
        env.session.execute(import.renamed(&name));
        return Ok(Landed {
            name,
            updated_models: None,
            picks: None,
        });
    }
    let links = crate::model_source::linked_models_at(env.session.world(), path, env.session.path())
        .map_err(|error| format!("cannot resolve linked model path {}: {error}", path.display()))?;
    let requested_linked_name =
        given_name.is_some_and(|requested| links.iter().any(|(linked, _)| linked == requested));
    let linked = if given_name.is_none() || requested_linked_name {
        LinkedModelUpdate::new(env.session.world(), &import, path, env.session.path())
            .map_err(|error| error.to_string())?
    } else {
        None
    };
    if let Some(plan) = linked {
        let names = plan.names().to_vec();
        let first = if names.iter().any(|linked| linked == &name) {
            name.clone()
        } else {
            names.first().cloned().unwrap_or_else(|| name.clone())
        };
        let picks = plan.picks();
        env.session.execute(plan.into_command());
        return Ok(Landed {
            name: first,
            updated_models: Some(names),
            picks,
        });
    }
    let picks = if model::find_by_name(env.session.world(), &name).is_some() {
        let command = UpdateModel::new(env.session.world(), &name, import.mesh().clone())
            .map_err(|error| error.to_string())?
            .with_fidelity(import.coarse_mm())
            .with_file_tolerance(import.file_tolerance())
            .with_hole(import.hole().map(str::to_string))
            .with_budget(import.facet_budget())
            .with_step_source(import.step_source().map(str::to_string))
            .with_source(import.source().cloned())
            .with_source_faces(import.source_faces())
            .with_brep_faces(import.brep_faces())
            .with_threads(import.threads());
        let picks = command.follow_report().to_json();
        env.session.execute(command);
        picks
    } else {
        if !model::name_is_free(env.session.world(), &name) {
            return Err(format!("name conflict: '{name}'"));
        }
        env.session.execute(import.renamed(&name));
        None
    };
    Ok(Landed {
        name,
        updated_models: None,
        picks,
    })
}
