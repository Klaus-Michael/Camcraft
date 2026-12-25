//! #3042: an SVG plate with a hole, imported by `ImportSvg`, cut by a 2D
//! Contour and posted by the default machine's mounted post (built-in entry
//! 0, Fanuc): the posted program is pinned as a golden.
//! Gate map (#3042): covers app::commands (ImportSvg), app::operation (generate), app::posting (post_setup).
//! Provenance: our own SVG plate-with-hole fixture (W3C SVG 1.1 `rect` and
//! `circle`) over our own commands and post processor.

use camcraft_app::commands::ImportSvg;

use super::*;

/// Removes the test's temp dir when the test ends, also when it fails.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PLATE_WITH_HOLE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="80mm" viewBox="0 0 100 80">
  <rect x="0" y="0" width="100" height="80"/>
  <circle cx="50" cy="40" r="10"/>
</svg>"#;

#[test]
fn svg_plate_with_hole_contour_posts_golden_fanuc_program() {
    let dir = TempDir(tmp_dir("3042-svg"));
    let svg_path = dir.0.join("plate_with_hole.svg");
    std::fs::write(&svg_path, PLATE_WITH_HOLE).expect("write svg");

    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "add tool");
    let shape = StockShape::Box { dx: 100.0, dy: 80.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "set stock");
    run(
        &world,
        &mut history,
        ImportSvg::new(&world, None, &svg_path, &DxfOptions::default()),
        "import svg",
    );

    // The import itself is pinned by name, so a changed importer fails here
    // and is not re-pinned silently as a different program.
    let (_, sk) = sketch::find(&world, "plate_with_hole").expect("plate_with_hole sketch");
    let chains: Vec<_> = sk.data.chains().all().collect();
    let closed = chains.iter().filter(|c| c.is_closed()).count();
    assert_eq!((closed, chains.len()), (2, 2), "the plate imports as 2 closed chains");
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for c in &chains {
        let (lo, hi) = c.bounds().expect("chain bounds");
        lo_x = lo_x.min(lo.x);
        lo_y = lo_y.min(lo.y);
        hi_x = hi_x.max(hi.x);
        hi_y = hi_y.max(hi.y);
    }
    for (got, want) in [(lo_x, 0.0), (lo_y, 0.0), (hi_x, 100.0), (hi_y, 80.0)] {
        assert!((got - want).abs() < 1e-6, "plate bounds {lo_x},{lo_y} .. {hi_x},{hi_y}");
    }

    run(
        &world,
        &mut history,
        CreateOperation::new(
            &world,
            "SvgContour",
            TOOL,
            SrcRef::Entity("plate_with_hole".into()),
            stock_contour_params(),
        ),
        "create contour",
    );
    run(&world, &mut history, GenerateOperation::new(&world, "SvgContour"), "generate contour");

    let nc_path = dir.0.join("plate_with_hole.nc");
    let posted = posting::post_setup(&world, &nc_path).expect("post with the default (Fanuc) post");
    common::write_golden("nc/contour_svg_plate_with_hole.nc", &posted.program);
}
