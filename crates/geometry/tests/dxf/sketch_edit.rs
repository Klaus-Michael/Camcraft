//! Provenance: hand-built ASCII DXF examples from Autodesk's public group conventions; the
//! expected layers, chains and parts are counted by hand. Issue 4581.
//! Gate map (M4.4): covers camcraft_geometry::sketch_edit.

use camcraft_geometry::dxf::parse;
use camcraft_geometry::sketch_chains::{ChainId, LoopRole};
use camcraft_geometry::sketch_data::SketchData;
use camcraft_geometry::sketch_edit::{SketchEditError, move_chains, split_parts};

fn rect(layer: &str, x: f64, y: f64, w: f64, h: f64) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{}\n20\n{y}\n10\n{}\n20\n{}\n10\n{x}\n20\n{}\n",
        x + w,
        x + w,
        y + h,
        y + h
    )
}

fn circle(layer: &str, x: f64, y: f64, r: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{r}\n")
}

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
}

fn sketch(entities: &[String]) -> SketchData {
    let text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n",
        entities.concat()
    );
    SketchData::from_dxf(parse(text.as_bytes()).expect("the drawing parses"), None, None).expect("the drawing chains")
}

/// Two plates on one layer `0`: a 40 x 30 plate with a hole and an island in the hole, and a
/// 20 x 20 plate with one hole.
fn nested_sheet() -> SketchData {
    sketch(&[
        rect("0", 0.0, 0.0, 40.0, 30.0),
        circle("0", 20.0, 15.0, 10.0),
        circle("0", 20.0, 15.0, 3.0),
        rect("0", 60.0, 0.0, 20.0, 20.0),
        circle("0", 70.0, 10.0, 4.0),
    ])
}

fn ids_on(data: &SketchData, layer: &str) -> Vec<ChainId> {
    data.chains().all().filter(|c| c.layer() == layer).map(|c| c.id()).collect()
}

fn holes(data: &SketchData) -> Vec<ChainId> {
    let is_hole = |n: &Result<_, _>| matches!(n, Ok(camcraft_geometry::sketch_chains::Nesting { role: LoopRole::Hole, .. }));
    data.chains().closed.iter().filter(|c| is_hole(&c.nesting)).map(|c| c.id).collect()
}

#[test]
fn chains_move_to_a_new_layer_and_keep_their_geometry() {
    let data = nested_sheet();
    assert_eq!(data.layers(), ["0"]);
    let picked = holes(&data);
    assert_eq!(picked.len(), 2, "the two holes (the island is an outer loop)");

    let moved = move_chains(&data, &picked, "holes").expect("the holes move");
    assert_eq!(moved.data.layers(), ["0", "holes"]);
    assert_eq!(moved.moved.len(), 2);
    for (from, to) in &moved.moved {
        assert!(picked.contains(from));
        assert!(data.chains().find(*to).is_none(), "the id names the layer, so it is new");
        let now = moved.data.chains().find(*to).expect("the moved chain");
        assert_eq!(now.layer(), "holes");
    }
    assert_eq!(ids_on(&moved.data, "holes").len(), 2);
    assert_eq!(ids_on(&moved.data, "0").len(), 3);
    // Nothing but the layer names changed.
    assert_eq!(moved.data.primitives().len(), data.primitives().len());
    for (was, now) in data.primitives().iter().zip(moved.data.primitives()) {
        assert_eq!(was.primitive, now.primitive);
    }
    assert_eq!(moved.data.bounds(), data.bounds());
    assert_eq!(holes(&moved.data).len(), 2, "nesting does not read the layers");
    assert_ne!(moved.data.primitive_signature(), data.primitive_signature(), "dependents see the edit");

    // Back to the first layer: the first drawing's ids again; the empty layer stays listed.
    let back = move_chains(&moved.data, &ids_on(&moved.data, "holes"), "0").expect("the holes move back");
    assert_eq!(back.data.chains(), data.chains());
    assert_eq!(back.data.layers(), ["0", "holes"]);
}

#[test]
fn an_empty_pick_makes_a_new_layer_and_nothing_else() {
    let data = nested_sheet();
    let made = move_chains(&data, &[], "spare").expect("a new empty layer");
    assert_eq!(made.data.layers(), ["0", "spare"]);
    assert!(made.moved.is_empty());
    assert_eq!(made.data.chains(), data.chains());
}

#[test]
fn a_layer_move_that_changes_nothing_or_names_no_chain_is_refused_by_name() {
    let data = nested_sheet();
    let all = ids_on(&data, "0");

    let why = move_chains(&data, &all, "0").expect_err("already there");
    assert_eq!(why, SketchEditError::NoChange { layer: "0".into() });
    assert!(why.to_string().contains("already on layer '0'"), "{why}");
    let why = move_chains(&data, &[], "0").expect_err("the layer exists and nothing moves");
    assert_eq!(why, SketchEditError::NoChange { layer: "0".into() });

    let ghost = ChainId(0xdead_beef);
    let why = move_chains(&data, &[all[0], ghost], "cut").expect_err("an unknown chain");
    assert_eq!(why, SketchEditError::UnknownChain { chain: ghost });
    assert!(why.to_string().contains(&ghost.to_string()), "{why}");

    for bad in ["", "   ", "a\nb", &"x".repeat(256)] {
        let why = move_chains(&data, &all, bad).expect_err("a bad layer name");
        assert_eq!(why, SketchEditError::LayerName, "{bad:?}");
    }
}

#[test]
fn a_layer_move_that_would_join_or_repeat_geometry_is_refused() {
    // Two open lines that meet at (10, 0), on two layers: on one layer they would be one chain.
    let data = sketch(&[line("a", (0.0, 0.0), (10.0, 0.0)), line("b", (10.0, 0.0), (10.0, 10.0))]);
    assert_eq!(data.chains().open.len(), 2);
    let on_a = ids_on(&data, "a");
    let why = move_chains(&data, &on_a, "b").expect_err("the two lines would join");
    assert_eq!(why, SketchEditError::ChangesChains { chain: on_a[0], layer: "b".into() });
    assert!(why.to_string().contains("join"), "{why}");

    // The same circle on two layers: on one layer the second repeats the first.
    let data = sketch(&[circle("a", 0.0, 0.0, 5.0), circle("b", 0.0, 0.0, 5.0)]);
    let on_a = ids_on(&data, "a");
    let why = move_chains(&data, &on_a, "b").expect_err("the circle would repeat");
    assert_eq!(why, SketchEditError::ChangesChains { chain: on_a[0], layer: "b".into() });
}

#[test]
fn a_nested_sheet_splits_into_one_part_for_each_top_level_loop() {
    let data = nested_sheet();
    let parts = split_parts(&data).expect("two parts");
    assert_eq!(parts.len(), 2);

    // Left to right: the plate with the hole and the island, then the small plate.
    let (plate, small) = (&parts[0], &parts[1]);
    assert_eq!(plate.primitives().len(), 6, "four sides, the hole and the island");
    assert_eq!(plate.chains().closed.len(), 3);
    assert_eq!(small.primitives().len(), 5, "four sides and the hole");
    assert_eq!(small.chains().closed.len(), 2);
    for part in &parts {
        let top: Vec<_> = part.chains().closed.iter().filter(|c| c.nesting.as_ref().is_ok_and(|n| n.depth == 0)).collect();
        assert_eq!(top.len(), 1, "one top-level loop for each part");
        assert!(part.chains().open.is_empty() && part.chains().rejected.is_empty());
        assert_eq!(part.units(), data.units());
        assert_eq!(part.join_tolerance(), data.join_tolerance());
        assert_eq!(part.layers(), ["0"]);
    }
    let (lo, hi) = small.bounds().expect("bounds");
    assert_eq!((lo.x, lo.y, hi.x, hi.y), (60.0, 0.0, 80.0, 20.0), "a part stays where it was drawn");

    // No primitive is lost and none is made: the parts hold the drawing exactly once.
    let mut kept: Vec<_> = parts.iter().flat_map(|p| p.primitives().iter().cloned()).collect();
    let mut drawn = data.primitives().to_vec();
    let key = |p: &camcraft_geometry::drawing::LayeredEntity| format!("{p:?}");
    kept.sort_by_key(key);
    drawn.sort_by_key(key);
    assert_eq!(kept, drawn);
    // The chain ids do not change: a part is a subset of the drawing on the same layers.
    let mut ids: Vec<ChainId> = parts.iter().flat_map(|p| p.chains().closed.iter().map(|c| c.id)).collect();
    let mut before: Vec<ChainId> = data.chains().closed.iter().map(|c| c.id).collect();
    ids.sort();
    before.sort();
    assert_eq!(ids, before);
}

#[test]
fn a_part_takes_its_holes_from_every_layer() {
    let data = sketch(&[
        rect("cut", 0.0, 0.0, 30.0, 30.0),
        circle("drill", 15.0, 15.0, 5.0),
        rect("cut", 50.0, 0.0, 30.0, 30.0),
        circle("drill", 65.0, 15.0, 5.0),
    ]);
    let parts = split_parts(&data).expect("two parts");
    assert_eq!(parts.len(), 2);
    for part in &parts {
        assert_eq!(part.layers(), ["cut", "drill"]);
        assert_eq!(part.chains().closed.len(), 2);
    }
}

#[test]
fn a_split_refuses_one_part_open_chains_and_crossing_loops_by_name() {
    let one = sketch(&[rect("0", 0.0, 0.0, 40.0, 30.0), circle("0", 20.0, 15.0, 10.0)]);
    let why = split_parts(&one).expect_err("one part");
    assert_eq!(why, SketchEditError::OnePart);
    assert!(why.to_string().contains("one top-level loop"), "{why}");

    let open = sketch(&[rect("0", 0.0, 0.0, 10.0, 10.0), rect("0", 20.0, 0.0, 10.0, 10.0), line("marks", (0.0, 20.0), (5.0, 20.0))]);
    let loose = open.chains().open[0].id;
    let why = split_parts(&open).expect_err("an open chain");
    assert_eq!(why, SketchEditError::OpenChain { chain: loose, layer: "marks".into() });
    assert!(why.to_string().contains("open") && why.to_string().contains("'marks'"), "{why}");

    // Two plates that overlap: neither is inside the other, so no reading of the parts is safe.
    let crossing = sketch(&[rect("0", 0.0, 0.0, 20.0, 20.0), rect("0", 10.0, 10.0, 20.0, 20.0), rect("0", 50.0, 0.0, 5.0, 5.0)]);
    let why = split_parts(&crossing).expect_err("crossing loops");
    assert!(matches!(why, SketchEditError::Ambiguous { .. }), "{why}");
    assert!(why.to_string().contains("crosses or touches"), "{why}");

    // A branch: three line ends meet in one point, so those lines form no chain.
    let branch = sketch(&[
        rect("0", 0.0, 0.0, 10.0, 10.0),
        rect("0", 20.0, 0.0, 10.0, 10.0),
        line("0", (40.0, 0.0), (50.0, 0.0)),
        line("0", (50.0, 0.0), (60.0, 0.0)),
        line("0", (50.0, 0.0), (50.0, 10.0)),
    ]);
    let why = split_parts(&branch).expect_err("unchained primitives");
    assert!(matches!(why, SketchEditError::Unchained { .. }), "{why}");
    assert!(why.to_string().contains("form no chain"), "{why}");
}
