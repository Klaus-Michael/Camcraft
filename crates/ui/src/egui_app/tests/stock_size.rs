//! #197: the Stock page shows the models' size through the real shell.
//! Provenance: our own page law.

use super::*;

/// #197: the Stock page shows the models' size above the stock fields -
/// the seeded 60 x 60 x 30 block - so stock can be sized against it.
#[test]
fn the_stock_page_shows_the_models_size() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    assert!(
        harness.query_by_label("Models: 60.000 x 60.000 x 30.000 mm").is_some(),
        "the stock page names the seeded block's size"
    );
}

/// #1440: the Stock page follows the WCS page's layout - titled groups,
/// the fit allowance in its own group, and the actions below them all.
/// #6191: the "one row", "equal width" and "one column" pixel pins left;
/// the actions stay reachable at 1280 x 720.
#[test]
fn the_stock_page_is_laid_out_in_groups_like_the_wcs_page() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    let rect = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect();
    let groups = ["Shape", "Size", "Position and rotation", "Fit to models"];
    let tops: Vec<f32> = groups.iter().map(|g| rect(&harness, g).top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "groups stack top to bottom: {tops:?}");
    // Each field sits in its group, under the group's title.
    assert!(rect(&harness, "Length (X)").top() > tops[1] && rect(&harness, "Length (X)").top() < tops[2]);
    assert!(rect(&harness, "X center").top() > tops[2] && rect(&harness, "X center").top() < tops[3]);
    assert!(rect(&harness, "Extra material").top() > tops[3]);
    // Apply sits in the fixed footer beside Close (#8276).
    let pane = harness.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties");
    let a = pane.get_by_label("Apply").rect();
    let c = pane.get_by_label("Close").rect();
    assert!(a.max.x <= c.min.x && (a.center().y - c.center().y).abs() <= 2.0, "Apply sits beside Close in footer: {a:?} / {c:?}");
    super::fit_rule::reachable_at_min_window(&mut harness, "Stock page", super::fit_rule::Room::Leaf(Tab::Properties), &["Apply", "Fit to Models"]);
}

/// #7696: the shape choice sits directly above the Size group - nothing
/// between them - and the Material group follows the size.
#[test]
fn the_shape_sits_directly_above_the_size_and_material_follows() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    let top = |l: &str| harness.get_by_label(l).rect().top();
    let (shape, size, material, pos) = (top("Shape"), top("Size"), top("Material"), top("Position and rotation"));
    assert!(shape < size && size < material && material < pos, "Shape, Size, Material, Position: {shape} {size} {material} {pos}");
    assert!(
        harness.query_by_label("Models: 60.000 x 60.000 x 30.000 mm").is_some_and(|n| n.rect().top() > size && n.rect().top() < material),
        "the models' size sits in the Size group"
    );
}

/// #7696: the fit allowance is "Extra material", not "Fit margin", for one
/// margin and per side alike.
#[test]
fn the_fit_allowance_is_called_extra_material() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    assert!(harness.query_by_label("Extra material").is_some());
    assert!(harness.query_by_label("Fit margin").is_none(), "the old name is gone");
    harness.state_mut().state.stock_ui.fit_per_side = true;
    harness.run_steps(2);
    assert!(harness.query_by_label("Extra material Top").is_some());
    assert!(harness.query_by_label("Fit margin Top").is_none());
}

/// #1440 review: with no models, the from-model Source group still shows
/// the raw-stock row (here its hint), as it did before the layout tidy.
#[test]
fn the_stock_page_keeps_the_raw_stock_row_with_no_models() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut harness.state_mut().state;
        st.stock_ui.shape = 2;
        st.ui_target = UiTarget::Stock;
    }
    harness.run();
    assert!(harness.query_by_label("No models to take stock from.").is_some(), "no models");
    assert!(
        harness
            .query_by_label("Apply a stock from a model to say whether its source is raw stock only.")
            .is_some(),
        "the raw-stock row shows with no models"
    );
}
