## #8578 - Keep stock place for zero in a bore and show Read::Unknown reason on Work zero page

**What was decided:**
1. In `crates/app/src/setup_origin.rs::origin_words_with`, when `has_material` is false and the anchor text does not name a `"corner"`, keep the place (`"{w}: no material stands at that point"`). Corner anchors keep `"off the stock: no material stands at that point"`.
2. In `crates/ui/src/egui_app/wcs_page.rs::box_anchor`, when `anchor_reference` is `None`, read `stock_corner_cache::read` and show `Read::Unknown(why)` instead of the "Import a model or set stock" fallback.

**Why:** A zero in the centre of a bore lost its place on the setup sheet, and the Work zero page told users to import a model/set stock when the carried stock was simply unknown (e.g. an ungenerated earlier operation).

**Considered and dropped:**
- Always replacing `"off the stock: ..."` with `"{w}: ..."`: would include the word `"corner"` for air corners, violating existing `stock_corner_left_cmd` pins.

**Cost to change:** Low; two small local branches.
