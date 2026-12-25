//! #8694: the stock alphas of the shader are the constants that the palette gate uses
//! (`colorvision::STOCK_ALPHA`, `STOCK_ALPHA_SELECTED`), which judge "selected/plain stock" as drawn.
//! Provenance: our own test over our own shader text.
//!
//! Gate map: covers ui::viewport (shader).

use super::SHADER;
use crate::egui_app::colorvision::{STOCK_ALPHA, STOCK_ALPHA_SELECTED};

#[test]
fn the_shader_alphas_of_the_stock_are_the_constants_of_the_gate() {
    let want = format!("var alpha = mix({STOCK_ALPHA:.2}, {STOCK_ALPHA_SELECTED:.2}, in.sel);");
    assert!(SHADER.contains(&want), "fs_stock mixes the plain and the selected alpha as the gate says: {want}");
}
