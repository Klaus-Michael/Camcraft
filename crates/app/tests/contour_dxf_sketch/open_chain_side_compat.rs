//! Existing side and cache compatibility pins (#4717).
//! Gate map: covers app::operation (stamp, contour_sketch), app::project.
//! Provenance: deterministic synthetic DXF geometry and the existing project format.

use super::*;

#[test]
fn legacy_cache_stamps_and_programs_reopen_current() {
    let (dir, world, mut history) = sheet_world("open-side-legacy-cache");
    let ids = plate_ids(&world);
    let mut original = Vec::new();
    for (name, chain, side) in [
        ("LegacyOpen", ids.open_line, None),
        ("LegacyInside", ids.outer, Some(ChainSide::Inside)),
        ("LegacyOutside", ids.outer, Some(ChainSide::Outside)),
    ] {
        let mut params = stock_contour_params();
        if let OpParams::Contour {
            chain_overrides, links, ..
        } = &mut params
        {
            // #6548: a file that states no link keeps Clearance; a new Contour starts on Auto.
            *links = camcraft_app::links::Links::PLANAR;
            *chain_overrides = vec![ChainOverride {
                entity: "plate".into(),
                chain,
                side,
                reverse: false,
            }];
        }
        let src = SrcRef::Selection(vec![GeoSel {
            entity: "plate".into(),
            feature: FeatureSel::SketchChain(chain),
        }]);
        run(
            &world,
            &mut history,
            CreateOperation::new(&world, name, TOOL, src, params),
            "legacy contour",
        );
        run(
            &world,
            &mut history,
            GenerateOperation::new(&world, name),
            "generate legacy contour",
        );
        let entity = model::find_by_name(&world, name).expect("operation");
        let op = model::operation_of(&world, &entity).expect("operation");
        let stamp = op.stamp.expect("generated stamp").0;
        eprintln!("legacy cache stamp {name}={stamp}");
        // Captured again at the #5781 bump of GENERATOR_OUTPUT_VERSION (3 -> 4),
        // and at the #5640 bump (4 -> 5), and at the #6048 bump (5 -> 6),
        // and at the #6138 bump (6 -> 7), and at the #6555 bump (7 -> 8),
        // and at the #7026 scoped salt, and at the #8368, #8444, and #8810 ones
        // (the operation's side is Auto in all three).
        let baseline = match name {
            "LegacyOpen" => 5_885_631_928_879_926_970,
            "LegacyInside" => 16_035_128_682_307_458_138,
            "LegacyOutside" => 9_548_362_832_438_504_042,
            _ => unreachable!("the fixture lists only the three legacy cases"),
        };
        assert_eq!(
            stamp, baseline,
            "the existing {name} digest must not change"
        );
        original.push((name, stamp, cached_path(&world, name).moves));
    }
    let path = dir.join("legacy.camproj");
    project::save(&world, &path).expect("save existing side values");
    let text = std::fs::read_to_string(&path).expect("project text");
    let back = new_world();
    project::open(&back, &text).expect("open existing side values");
    for (name, stamp, moves) in original {
        let entity = model::find_by_name(&back, name).expect("reopened operation");
        assert_eq!(
            operation::status_of(&back, &entity),
            OpStatus::Ok,
            "old cache {name} stays current"
        );
        assert_eq!(
            model::operation_of(&back, &entity)
                .expect("operation")
                .stamp
                .expect("stamp")
                .0,
            stamp
        );
        let reopened = cached_path(&back, name).moves;
        assert_eq!(reopened.len(), moves.len());
        for (actual, expected) in reopened.iter().zip(&moves) {
            assert_eq!(actual.kind, expected.kind);
            for (a, b) in [
                (actual.from.x, expected.from.x),
                (actual.from.y, expected.from.y),
                (actual.from.z, expected.from.z),
                (actual.to.x, expected.to.x),
                (actual.to.y, expected.to.y),
                (actual.to.z, expected.to.z),
            ] {
                assert!((a - b).abs() <= 1e-6, "{name}: {actual:?} != {expected:?}");
            }
            assert_eq!(actual.feed, expected.feed);
            assert_eq!(actual.axis, expected.axis);
            assert_eq!(actual.rotary, expected.rotary);
            match (&actual.arc, &expected.arc) {
                (Some(a), Some(b)) => {
                    assert_eq!(a.ccw, b.ccw);
                    assert_eq!(a.plane, b.plane);
                    assert!((a.center.x - b.center.x).abs() <= 1e-6);
                    assert!((a.center.y - b.center.y).abs() <= 1e-6);
                }
                (None, None) => {}
                _ => panic!("{name}: an arc changed kind on reopen"),
            }
        }
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
