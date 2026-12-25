//! The kit's weight families on the interface font (#5229; pre-review of
//! #5484, nit 1), split out of the panel engine module (#7534): the card
//! titles draw in those families, so each must bind to a face.
//! Provenance: our own glue over the public type-face API of the SolidCraft
//! UI kit (MIT OR Apache-2.0); no HSMWorks material involved.

/// Whether `fonts` bind each of the kit's weight families to a face.
pub(crate) fn weights_bound(fonts: &egui::FontDefinitions) -> bool {
    solidcraft_ui_kit::type_face::sans_families().iter().all(|family| fonts.families.get(family).is_some_and(|faces| !faces.is_empty()))
}

/// `fonts` with the kit's weight families bound to the regular faces where
/// they are absent or empty (an empty list binds nothing). Refused by name
/// when no regular face exists to bind them to: the card titles could not
/// draw, so the cards are not drawn and the status line says why.
pub(crate) fn bind_weights(mut fonts: egui::FontDefinitions) -> Result<egui::FontDefinitions, String> {
    for family in solidcraft_ui_kit::type_face::sans_families() {
        if fonts.families.get(&family).is_some_and(Vec::is_empty) {
            fonts.families.remove(&family);
        }
    }
    let fonts = solidcraft_ui_kit::type_face::with_weight_families(fonts);
    if weights_bound(&fonts) {
        Ok(fonts)
    } else {
        Err(String::from("the panel cards are not drawn: the interface font has no regular face to draw their titles"))
    }
}
