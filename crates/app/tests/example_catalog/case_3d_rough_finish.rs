// Provenance: original CamCraft 3D rough-and-finish catalog contract (#2866).
mod catalog_3d_rough_finish {
    use super::*;

    #[test]
    fn a_saved_finish_cache_requires_regeneration_before_posting() {
        use camcraft_app::{model, operation, posting, project, world::new_world};

        let path = repo("examples/catalog/3d/rough-finish/rough-finish.camproj");
        let world = new_world();
        project::load(&world, &path).expect("the saved 3D example opens");
        // Captured from the catalog before #4062. Refreshing the example
        // must not change the legacy stamps this regression checks.
        for (name, stamp) in [
            ("3D Finish Parallel", 18_025_079_038_417_063_645),
            ("3D Finish Waterline", 16_991_609_629_404_338_725),
        ] {
            let entity = model::find_by_name(&world, name).expect("finish operation");
            assert!(model::toolpath_of(&world, &entity).is_some(), "{name}: saved cache");
            let mut op = model::operation_of(&world, &entity).expect("operation definition");
            op.stamp = Some(operation::GenStamp(stamp));
            entity.entity_view(&world).set(op);
            assert_eq!(operation::status_of(&world, &entity), operation::OpStatus::Stale, "{name}");
        }
        let pocket = model::find_by_name(&world, "3D Pocket1").expect("pocket operation");
        assert_eq!(operation::status_of(&world, &pocket), operation::OpStatus::Ok);
        let err = posting::post_setup_unwritten(&world).expect_err("pre-#4062 finish caches must not post");
        assert!(err.contains("3D Finish") && err.contains("regenerate"), "{err}");
    }

    #[test]
    #[ignore = "heavy lane (#3975 3d/rough-finish): ~29 s idle / ~60 s under load in debug, over its 60 s budget under the parallel suite - run with --release -- --ignored"]
    fn regenerates() {
        run_case("3d", "rough-finish", "regenerates", regenerate);
    }

    #[test]
    #[ignore = "heavy lane (#3975 3d/rough-finish): ~29 s idle / ~60 s under load in debug, over its 60 s budget under the parallel suite - run with --release -- --ignored"]
    fn rebuilds() {
        run_case("3d", "rough-finish", "rebuilds", rebuild);
    }

    #[test]
    fn interlevel_rapid_stops_at_feed_height_above_prior_floor() {
        // #3671: between levels the tool must not rapid down to the floor
        // of the cut level above with 0 margin. The rapid must stop at feed
        // height (plunge_height = 2.0 mm) above the last cut floor.
        let dir = repo("examples/catalog/3d/rough-finish");
        let nc = std::fs::read_to_string(dir.join("rough-finish.nc")).expect("read nc");
        let op_lines = section(&nc, "3D Pocket1");
        assert!(!op_lines.is_empty(), "3D Pocket1 section present");
        let mut lowest_rapid_z = f64::INFINITY;
        for line in &op_lines {
            if (line.starts_with("G00") || line.starts_with("G0 "))
                && let Some(z) = word(line, 'Z')
                && z < lowest_rapid_z
            {
                lowest_rapid_z = z;
            }
        }
        // The last level cuts at Z8. The level above it cut at Z10.
        // The rapid before the last level must stop at Z10 + 2.0 = Z12.
        assert!(
            lowest_rapid_z >= 12.0 - 1e-6,
            "lowest rapid in 3D Pocket1 was Z {lowest_rapid_z}, expected >= 12.0 (feed height above Z10)"
        );
    }
    /// #3852: in the posted 3D Pocket, no plunge feeds from the hop plane
    /// (none is longer than the 2 mm plunge height plus the 2 mm stepdown),
    /// and no linear move posts with zero length (the same X, Y and Z as
    /// the position before it).
    #[test]
    fn pocket_posts_no_hop_plane_plunge_and_no_zero_length_move() {
        let dir = repo("examples/catalog/3d/rough-finish");
        let nc = std::fs::read_to_string(dir.join("rough-finish.nc")).expect("read nc");
        let op_lines = section(&nc, "3D Pocket1");
        assert!(!op_lines.is_empty(), "3D Pocket1 section present");
        let mut at: Option<(f64, f64, f64)> = None;
        let (mut zero, mut long) = (Vec::new(), Vec::new());
        for line in &op_lines {
            let g = line.split_whitespace().next().unwrap_or("");
            if !matches!(g, "G00" | "G01" | "G02" | "G03") {
                continue;
            }
            let (Some(x), Some(y), Some(z)) = (word(line, 'X'), word(line, 'Y'), word(line, 'Z')) else {
                continue;
            };
            if g == "G01" && let Some((px, py, pz)) = at {
                if (px, py, pz) == (x, y, z) {
                    zero.push(*line);
                }
                if (px, py) == (x, y) && pz - z > 2.0 + 2.0 + 1e-6 {
                    long.push(*line);
                }
            }
            at = Some((x, y, z));
        }
        assert!(zero.is_empty(), "{} zero-length moves posted: {:?}", zero.len(), zero);
        assert!(long.is_empty(), "plunges that feed from the hop plane: {long:?}");
    }

    /// #3670: the 3D Pocket's entry is a helix. A pass that restarts in a
    /// level after a hop over the dome must not feed straight down into
    /// uncut stock: it takes the entry type, or it goes down only where
    /// the column is already cleared (the centre-cutting plunge law).
    #[test]
    fn pocket_re_entries_never_plunge_into_uncut_stock() {
        use camcraft_app::{model, operation, project, setup, world};
        use camcraft_motion::plunge_law::{Solid, first_solid_plunge};
        let dir = repo("examples/catalog/3d/rough-finish");
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("rough-finish.camproj")).expect("rough-finish project");
        assert!(notes.is_empty(), "load notes: {notes:?}");
        let (_, pocket) = setup::operation_order(&w)
            .into_iter()
            .find(|(n, _)| n == "3D Pocket1")
            .expect("the 3D Pocket of the case");
        let op = model::operation_of(&w, &pocket).expect("pocket operation");
        let (t, _) = operation::generate(&w, &op, "3D Pocket1").expect("the pocket generates");
        // Stock box: 22 mm tall, its top at Z22 (clearance 47 = top + 25).
        let solid = Solid { top: 22.0, footprint: None };
        assert_eq!(first_solid_plunge(&t, 3.0, &solid), None, "a re-entry plunges into uncut stock: {:?}", t.notes);
    }

    /// The review of #3670 found stock outside the core but inside the
    /// cutter at this point. Read the mesh and previous swept cuts directly;
    /// do not call the production core or full-disc clearance predicates.
    #[test]
    fn pocket_re_entry_keeps_the_outer_stock_clear() {
        use camcraft_app::{geometry::import::obj, model, operation, project, setup, world};
        use camcraft_motion::cl::MoveKind;
        use camcraft_motion::geometry::Point3;
        let dir = repo("examples/catalog/3d/rough-finish");
        let witness = Point3::new(-0.138840, -9.9, 10.0);
        let mesh = obj::parse(&fs::read(dir.join("model/rough-finish.obj")).expect("catalog OBJ")).expect("OBJ mesh");
        let surface = mesh.facets.iter().filter_map(|t| {
            let (ux, uy) = (t.b.x - t.a.x, t.b.y - t.a.y);
            let (vx, vy) = (t.c.x - t.a.x, t.c.y - t.a.y);
            let (px, py) = (witness.x - t.a.x, witness.y - t.a.y);
            let det = ux * vy - uy * vx;
            if det.abs() < 1e-12 { return None; }
            let (u, v) = ((px * vy - py * vx) / det, (ux * py - uy * px) / det);
            (u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9)
                .then_some(t.a.z + u * (t.b.z - t.a.z) + v * (t.c.z - t.a.z))
        }).reduce(f64::max).expect("mesh surface under witness");
        assert!((surface - 8.155466).abs() < 1e-5, "surface Z{surface}");
        assert!(surface < witness.z && witness.z < 22.0, "the witness is stock above the model");
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("rough-finish.camproj")).expect("rough-finish project");
        assert!(notes.is_empty(), "load notes: {notes:?}");
        let (_, pocket) = setup::operation_order(&w).into_iter().find(|(n, _)| n == "3D Pocket1").expect("pocket");
        let op = model::operation_of(&w, &pocket).expect("operation");
        let (path, _) = operation::generate(&w, &op, "3D Pocket1").expect("pocket generates");
        let mut cleared = false;
        for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
            let axial = m.arc.is_none() && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6
                && m.from.z > witness.z && m.to.z <= witness.z;
            let reaches = (m.to.x - witness.x).hypot(m.to.y - witness.y) < 3.0;
            assert!(!axial || !reaches || cleared, "move {i} plunges through outer stock at {witness:?}: {m:?}");
            // A chord wholly below the witness removes its stock. Shrink
            // the cutter by more than the chord sagitta to prove coverage.
            cleared |= m.segments3(0.001).iter().any(|(a, b)| {
                if a.z.max(b.z) > witness.z { return false; }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let len2 = dx * dx + dy * dy;
                let f = if len2 > 0.0 {
                    (((witness.x - a.x) * dx + (witness.y - a.y) * dy) / len2).clamp(0.0, 1.0)
                } else { 0.0 };
                (witness.x - a.x - f * dx).hypot(witness.y - a.y - f * dy) < 2.998
            });
        }
        assert!(cleared, "a cutting entry eventually removes the witness stock");
    }

    #[test]
    fn finish_links_avoid_clearance_and_plunges_rapid_to_feed_height() {
        use camcraft_app::{model, operation, project, setup, stock_sim, verify, world};
        use camcraft_motion::cl::MoveKind;
        use camcraft_motion::geo2d::Point2;

        let dir = repo("examples/catalog/3d/rough-finish");
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("rough-finish.camproj")).expect("rough-finish project");
        assert!(notes.is_empty(), "load notes: {notes:?}");

        let (_, pocket) = setup::operation_order(&w).into_iter().find(|(n, _)| n == "3D Pocket1").expect("pocket");
        let pocket_tp = model::toolpath_of(&w, &pocket).expect("pocket toolpath");
        let pocket_op = model::operation_of(&w, &pocket).expect("pocket op");
        let pocket_r = model::find_by_name(&w, &pocket_op.tool)
            .and_then(|te| model::tool_of(&w, &te))
            .expect("pocket tool")
            .diameter
            * 0.5;
        // #6224, #6260: the links read the SURE grid (the one the verify
        // law judges them on), and its disc padded by one cell diagonal.
        let mut dex = stock_sim::stock_grid(&w, None, pocket_r).expect("stock grid");
        let cut = stock_sim::SimOp { moves: &pocket_tp.path.moves, radius: pocket_r, ball: false, cone: None, corner: None };
        stock_sim::simulate_sure(&mut dex, &[cut]).expect("sure grid");
        let pad = dex.cell * std::f64::consts::SQRT_2;
        let prior = stock_sim::Columns::of_grid(&dex);

        for name in ["3D Finish Parallel", "3D Finish Waterline"] {
            let (_, finish_e) = setup::operation_order(&w).into_iter().find(|(n, _)| n == name).expect(name);
            assert_eq!(operation::status_of(&w, &finish_e), operation::OpStatus::Ok, "{name}");
            let op = model::operation_of(&w, &finish_e).expect("finish op");
            let tp = model::toolpath_of(&w, &finish_e).expect("finish toolpath");
            let r = model::find_by_name(&w, &op.tool)
                .and_then(|te| model::tool_of(&w, &te))
                .expect("finish tool")
                .diameter
                * 0.5;
            let internal_z47 = tp.path.moves.iter().enumerate().filter(|&(idx, m)| {
                idx > 1 && idx + 1 < tp.path.moves.len() && (m.from.z >= 47.0 - 1e-6 || m.to.z >= 47.0 - 1e-6)
            }).count();
            assert_eq!(internal_z47, 0, "{name}: internal moves must not climb to clearance Z47");
            for (idx, m) in tp.path.moves.iter().enumerate() {
                if m.kind != MoveKind::Plunge {
                    continue;
                }
                let stk = verify::prior_surface(&prior, Point2::new(m.from.x, m.from.y), r + pad).unwrap_or(22.0);
                let max_feed_start = (stk + camcraft_motion::approach::DEFAULT_PLUNGE_HEIGHT).min(47.0);
                assert!(
                    m.from.z <= max_feed_start + 1e-6,
                    "{name}: plunge move {idx} started at Z{} above feed height Z{max_feed_start}",
                    m.from.z
                );
            }
        }
    }

    /// #8068: a link that rides over a roughing step drops to the next cut
    /// at the plunge feed. The 0.3 mm floor leaves out the raster's own
    /// short chords, which may tip a little past 45 degrees.
    #[test]
    fn finish_links_feed_no_steep_descent_at_the_cutting_feed() {
        use camcraft_app::{model, operation::OpParams, project, setup, world};
        use camcraft_motion::cl::MoveKind;

        let w = world::new_world();
        project::load(&w, &repo("examples/catalog/3d/rough-finish").join("rough-finish.camproj")).expect("rough-finish project");
        for name in ["3D Finish Parallel", "3D Finish Waterline"] {
            let (_, e) = setup::operation_order(&w).into_iter().find(|(n, _)| n == name).expect(name);
            let OpParams::Finish3D { feed, plunge_feed, .. } = model::operation_of(&w, &e).expect("op").params else {
                panic!("{name}: a 3D Finish");
            };
            assert!(plunge_feed < feed);
            let path = model::toolpath_of(&w, &e).expect("toolpath").path;
            let steep: Vec<_> = path.moves.iter()
                .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none())
                .filter(|m| m.from.z - m.to.z > (m.to.x - m.from.x).hypot(m.to.y - m.from.y).max(0.3))
                .collect();
            assert!(!steep.is_empty(), "{name}: the case has a link that drops off a roughing step");
            for m in steep {
                assert_eq!(m.feed, Some(plunge_feed), "{name}: {m:?}");
            }
        }
    }

    #[test]
    fn finish_parallel_accepts_retract_17_over_cleared_stock_and_refuses_retract_15() {
        use camcraft_app::commands::{EditOperationParams, GenerateOperation, History};
        use camcraft_app::operation::{Height, OpParams};
        use camcraft_app::{model, posting, project, setup, world};

        let dir = repo("examples/catalog/3d/rough-finish");
        for (pocket_bottom, rz, expect_post) in [(None, 17.0, true), (Some(16.0), 15.0, false)] {
            let w = world::new_world();
            project::load(&w, &dir.join("rough-finish.camproj")).expect("rough-finish project");
            let mut history = History::default();
            if let Some(pb) = pocket_bottom {
                let (_, pocket_e) = setup::operation_order(&w)
                    .into_iter()
                    .find(|(n, _)| n == "3D Pocket1")
                    .expect("pocket");
                let mut pocket = model::operation_of(&w, &pocket_e).expect("pocket op");
                if let OpParams::Pocket3D { bottom_z, .. } = &mut pocket.params {
                    *bottom_z = Height::fixed(pb);
                }
                history.execute(&w, EditOperationParams::new(&w, "3D Pocket1", pocket.params).expect("edit pocket"));
                history.execute(&w, GenerateOperation::new(&w, "3D Pocket1").expect("gen pocket"));
            }
            let (_, finish_e) = setup::operation_order(&w)
                .into_iter()
                .find(|(n, _)| n == "3D Finish Parallel")
                .expect("finish parallel");
            let mut op = model::operation_of(&w, &finish_e).expect("op");
            if let OpParams::Finish3D { retract_z, .. } = &mut op.params {
                *retract_z = Some(Height::fixed(rz));
            }
            history.execute(&w, EditOperationParams::new(&w, "3D Finish Parallel", op.params).expect("edit"));
            history.execute(&w, GenerateOperation::new(&w, "3D Finish Parallel").expect("gen parallel"));
            history.execute(&w, GenerateOperation::new(&w, "3D Finish Waterline").expect("gen waterline"));
            let res = posting::post_setup_unwritten(&w);
            if expect_post {
                assert!(res.is_ok(), "retract_z={rz} over <=Z16 stock should post: {res:?}");
            } else {
                let err = res.expect_err("retract_z=15 through Z16 standing stock must be refused");
                assert!(err.contains("stock") || err.contains("rapid"), "expected stock rapid refusal: {err}");
            }
        }
    }

}
