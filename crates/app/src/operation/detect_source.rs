//! #3544: Detect holes on an operation whose source is the stock. A new
//! Drill, Bore or Thread operation reads the stock unless a model is
//! picked, and the stock has no holes or bosses. A refusal that said
//! "the source model" pointed the user at the wrong thing, so it names
//! the stock and the models the user can pick instead.
//! Provenance: our own wording; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::model;
use crate::operation::SrcRef;

/// What Detect holes read, for its refusals: "the stock" or "the source
/// model".
pub(super) fn searched(src: &SrcRef) -> &'static str {
    if matches!(src, SrcRef::Stock) { "the stock" } else { "the source model" }
}

/// The fix that a refusal on a stock source adds for MCP callers, or
/// nothing for any other source: `name` reads the stock, and each model of
/// the document is a source to pick (`source: "<model>"`, the MCP
/// `add_operation` key).
pub(super) fn stock_hint(world: &World, name: &str, src: &SrcRef) -> String {
    stock_hint_with(world, name, src, false)
}

/// The fix that a refusal on a stock source adds for the desktop app (#7641):
/// names the Source control at the top of the operation instead of MCP syntax.
pub(super) fn stock_hint_ui(world: &World, name: &str, src: &SrcRef) -> String {
    stock_hint_with(world, name, src, true)
}

fn stock_hint_with(world: &World, name: &str, src: &SrcRef, for_ui: bool) -> String {
    if !matches!(src, SrcRef::Stock) {
        return String::new();
    }
    let names: Vec<String> = model::model_entities(world).into_iter().map(|(n, _)| n).collect();
    if names.is_empty() {
        return if for_ui {
            format!(
                ". '{name}' reads the stock, not a model: import a model and set Source to it at the top of this operation"
            )
        } else {
            format!(". '{name}' reads the stock, not a model: import a model and pick it as the source")
        };
    }
    if for_ui {
        format!(
            ". '{name}' reads the stock, not a model: set Source to {} at the top of this operation",
            names.join(" or ")
        )
    } else {
        let opts: Vec<String> = names.into_iter().map(|n| format!("source: \"{n}\"")).collect();
        format!(". '{name}' reads the stock, not a model: pick a model as the source ({})", opts.join(" or "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Name;
    use crate::world::new_world;

    #[test]
    fn stock_hint_distinguishes_mcp_and_ui_wording() {
        let world = new_world();
        assert_eq!(stock_hint(&world, "Bore1", &SrcRef::Entity("M".into())), "");
        assert_eq!(stock_hint_ui(&world, "Bore1", &SrcRef::Entity("M".into())), "");

        let empty_ui = stock_hint_ui(&world, "Bore1", &SrcRef::Stock);
        assert!(empty_ui.contains("Source"), "{empty_ui}");
        assert!(!empty_ui.contains("source: \""), "{empty_ui}");

        world.entity().set(Name("CAM-File".into()));
        let mcp = stock_hint(&world, "Bore1", &SrcRef::Stock);
        assert!(mcp.contains("source: \"CAM-File\""), "{mcp}");

        let ui = stock_hint_ui(&world, "Bore1", &SrcRef::Stock);
        assert_eq!(
            ui,
            ". 'Bore1' reads the stock, not a model: set Source to CAM-File at the top of this operation"
        );
        assert!(!ui.contains("source: \""), "{ui}");
    }
}
