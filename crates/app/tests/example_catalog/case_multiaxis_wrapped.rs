// Provenance: clean-room checks of the catalog case multiaxis/wrapped (#2869),
// over CamCraft's own project file and posted program. Pulled into
// example_catalog.rs with `include!` so that each test keeps its name (the
// case contract test lists `catalog_multiaxis_wrapped::regenerates` and
// `catalog_multiaxis_wrapped::rebuilds`).

mod catalog_multiaxis_wrapped {
    use super::*;

    /// The three rotary kinds are saved, and each posted section turns A.
    #[test]
    fn keeps_three_rotary_operations_and_posts_a_axis_moves() {
        use camcraft_app::operation::{self, OpParams};
        use camcraft_app::{model, project, setup, world};
        let dir = repo("examples/catalog/multiaxis/wrapped");
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("wrapped.camproj"))
            .expect("the wrapped catalog project must load");
        assert!(notes.is_empty(), "unexpected load notes: {notes:?}");
        let mut kinds = Vec::new();
        for (name, entity) in setup::operation_order(&w) {
            // #6168: the case was rebuilt after the Rotary Offset salt, so
            // the saved rough cache reads Ok again, like the other two.
            assert_eq!(operation::status_of(&w, &entity), operation::OpStatus::Ok, "{name} saved cache");
            let op = model::operation_of(&w, &entity).expect("saved operation");
            kinds.push(match op.params {
                OpParams::RotaryContour { .. } => "Contour",
                OpParams::RotaryParallel { .. } => "Parallel",
                OpParams::RotaryOffset { .. } => "Offset",
                other => panic!("unexpected operation in wrapped example: {other:?}"),
            });
        }
        kinds.sort_unstable();
        assert_eq!(kinds, ["Contour", "Offset", "Parallel"]);
        let part = model::find_by_name(&w, "wrapped").expect("embedded model");
        assert!(camcraft_app::model_source::of(&w, &part).is_none(), "portable model");

        let nc = fs::read_to_string(dir.join("wrapped.nc")).expect("read wrapped.nc");
        let sections: Vec<_> = nc.split("(OPERATION: ").skip(1).collect();
        assert_eq!(sections.len(), 3, "each rotary operation must appear in the program");
        for section in sections {
            // Motion blocks: G0, G1 and the inverse-time G93 G1 of a wrapped move.
            let mut angles: Vec<f64> = section
                .lines()
                .filter(|line| line.starts_with('G'))
                .flat_map(str::split_whitespace)
                .filter_map(|word| word.strip_prefix('A')?.parse::<f64>().ok())
                .collect();
            assert!(angles.iter().all(|a| a.is_finite()), "A angles must be finite");
            angles.sort_by(f64::total_cmp);
            angles.dedup();
            assert!(angles.len() > 1, "each rotary operation must move the A axis: {section}");
        }

        // Round-off can change posted coordinates by a few last digits (#4604).
        // The heavy tests compare the full program.
        // This one is a clearance rapid over the groove (#6168).
        let rapid = [('X', 0.092), ('Y', 0.0), ('Z', 19.992), ('A', -75.658)];
        let reference = nc.lines().any(|line| {
            let mut words = line.split_ascii_whitespace();
            words.next() == Some("G0")
                && rapid.into_iter().all(|(axis, expected)| {
                    words
                        .next()
                        .and_then(|word| word.strip_prefix(axis))
                        .and_then(|value| value.parse::<f64>().ok())
                        .is_some_and(|value| (value - expected).abs() <= 0.003)
                })
        });
        assert!(reference, "the wrapped program must contain the rotary clearance rapid");
    }

    /// The recorded rough keeps the documented radial allowance on the
    /// plain skin, and one level cuts beside the model in the groove (#6168).
    #[test]
    fn documents_rough_radial_allowance_in_recorded_program() {
        let dir = repo("examples/catalog/multiaxis/wrapped");
        let nc = fs::read_to_string(dir.join("wrapped.nc")).expect("read wrapped.nc");
        let rough = nc
            .split("(OPERATION: ")
            .skip(1)
            .find(|section| section.starts_with("Wrap rough"))
            .expect("the recorded roughing section");
        let (mut x, mut y, mut z) = (0.0_f64, 0.0_f64, 0.0_f64);
        // Cutting tip radii: over the 10 mm skin, and under it (the groove).
        let mut skin = Vec::new();
        let mut groove = Vec::new();
        for line in rough.lines() {
            let words: Vec<_> = line.split_whitespace().collect();
            if !words.contains(&"G0") && !words.contains(&"G1") {
                continue;
            }
            for word in &words {
                if let Some(value) = word.strip_prefix('X') {
                    x = value.parse().expect("posted X coordinate");
                }
                if let Some(value) = word.strip_prefix('Y') {
                    y = value.parse().expect("posted Y coordinate");
                }
                if let Some(value) = word.strip_prefix('Z') {
                    z = value.parse().expect("posted Z coordinate");
                }
            }
            if words.contains(&"G1") {
                let radius = y.hypot(z);
                if radius < 10.0 {
                    // The groove mouth is 7.14 mm wide at the skin.
                    assert!(x.abs() < 3.57, "a cut under the skin is in the groove: X{x}");
                    groove.push(radius);
                } else {
                    skin.push(radius);
                }
            }
        }
        assert!(!skin.is_empty(), "the recorded rough must contain cutting moves");
        // The skin has a 10 mm radius. The 0.05 mm roughing tolerance
        // covers the small changes in the posted radii along the chords.
        assert!(
            skin.iter().all(|r| *r >= 10.1 - 0.05),
            "the rough cuts must leave 0.1 mm radially within the roughing tolerance"
        );
        // #6168: one level cuts beside the model, 0.15 mm under the skin.
        // Without it the stock in the groove stands and the run refuses.
        assert!(!groove.is_empty(), "the recorded rough must cut a level in the groove");
        assert!(
            groove.iter().all(|r| (r - 9.85).abs() <= 0.05),
            "the groove level sits at the 9.85 mm radius within the roughing tolerance"
        );

        let readme = fs::read_to_string(dir.join("README.md")).expect("read case notes");
        let script = fs::read_to_string(dir.join("build.camscript")).expect("read case script");
        let min = |radii: &[f64]| radii.iter().copied().fold(f64::INFINITY, f64::min);
        let max = |radii: &[f64]| radii.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let measured = format!("cutting tip radii are {:.3} to {:.3} mm", min(&groove), max(&skin));
        assert!(
            readme.contains(&measured),
            "case notes must report the measured tip radius range: {measured}"
        );
        let in_groove = format!("groove level are {:.3} to {:.3} mm", min(&groove), max(&groove));
        assert!(
            readme.contains(&in_groove),
            "case notes must report the measured groove level: {in_groove}"
        );
        assert!(
            script.contains("stock_to_leave: 0.1") && script.contains("stepdown: 0.25"),
            "the case requests a nonzero allowance and the stepdown that reaches the groove"
        );
        assert!(
            readme.contains("leaves about 0.1 mm radially"),
            "case notes must state the recorded radial allowance"
        );
    }

    /// #7479 slice B: the case's Rotary Offset rough with the Ramp and the
    /// Helix entries asked (the committed case plunges). Each still
    /// generates; no proof refusal swaps the program back to the plunge;
    /// and no descent runs steeper at the tool tip than the stated angle
    /// (the A axis is X: the radius is hypot(y, z)). About 27 s in debug:
    /// the heavy lane runs it, as it runs `regenerates` and `rebuilds`.
    #[test]
    #[ignore = "heavy lane (#7479 multiaxis/wrapped entries): ~27 s in debug, two Rotary Offset generations - run with --release -- --ignored"]
    fn the_rough_takes_a_ramp_and_a_helix_entry_at_their_true_angle() {
        use camcraft_app::operation::{self, OpParams};
        use camcraft_app::{model, project, setup, world};
        use camcraft_motion::cl::MoveKind;
        use camcraft_motion::machining3d::Entry3D;
        let dir = repo("examples/catalog/multiaxis/wrapped");
        let w = world::new_world();
        project::load_noted(&w, &dir.join("wrapped.camproj")).expect("the wrapped catalog project must load");
        let (name, entity) = setup::operation_order(&w)
            .into_iter()
            .find(|(_, e)| matches!(model::operation_of(&w, e).map(|o| o.params), Some(OpParams::RotaryOffset { .. })))
            .expect("the case's Rotary Offset rough");
        let angle = 3.0f64;
        for asked in [Entry3D::Ramp, Entry3D::Helix] {
            let mut op = model::operation_of(&w, &entity).expect("saved operation");
            let OpParams::RotaryOffset { entry, links, .. } = &mut op.params else { unreachable!() };
            assert_eq!(*entry, Entry3D::Plunge, "the committed case plunges");
            *entry = asked;
            links.ramp_angle = angle;
            links.approach.ramp_angle = angle;
            links.approach.helix_angle = angle;
            let (path, _) = operation::generate(&w, &op, &name).unwrap_or_else(|e| panic!("{asked:?}: {e}"));
            assert!(
                !path.notes.iter().any(|n| n.contains("every level plunges")),
                "{asked:?}: the world proof swapped the program: {:?}",
                path.notes
            );
            let mut steepest = 0.0f64;
            let mut descents = 0;
            for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
                let (r0, r1) = (m.from.y.hypot(m.from.z), m.to.y.hypot(m.to.z));
                let (dx, dy, dz) = (m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z);
                let drop = r0 - r1;
                let run = (dx * dx + dy * dy + dz * dz - drop * drop).max(0.0).sqrt();
                if drop > 1e-9 && run > 1e-6 {
                    steepest = steepest.max(drop / run);
                    descents += 1;
                }
            }
            assert!(descents > 0, "{asked:?}: no entry descent");
            assert!(
                steepest <= angle.to_radians().tan() * (1.0 + 1e-3),
                "{asked:?}: a descent runs {:.3} deg at the tip, stated {angle}",
                steepest.atan().to_degrees()
            );
        }
    }

    /// #7479 delta review X1: with a lead or a lag the pose turns along
    /// each move; Ramp, Helix and the lead-out arc must still generate on
    /// the case (as main does), with their entries kept, the proof
    /// reading the case's own BN-0600 column (8 mm shank, 44 mm holder).
    #[test]
    #[ignore = "heavy lane (#7479 multiaxis/wrapped entries with lead or lag): several Rotary Offset generations - run with --release -- --ignored"]
    fn the_rough_keeps_its_entries_under_a_lead_or_a_lag() {
        use camcraft_app::operation::{self, OpParams};
        use camcraft_app::{model, project, setup, world};
        use camcraft_motion::machining3d::Entry3D;
        let dir = repo("examples/catalog/multiaxis/wrapped");
        let w = world::new_world();
        project::load_noted(&w, &dir.join("wrapped.camproj")).expect("the wrapped catalog project must load");
        let (name, entity) = setup::operation_order(&w)
            .into_iter()
            .find(|(_, e)| matches!(model::operation_of(&w, e).map(|o| o.params), Some(OpParams::RotaryOffset { .. })))
            .expect("the case's Rotary Offset rough");
        for (lead, lag) in [(10.0, 0.0), (0.0, 10.0)] {
            for (asked, arc) in [(Entry3D::Ramp, false), (Entry3D::Helix, false), (Entry3D::Plunge, true)] {
                let mut op = model::operation_of(&w, &entity).expect("saved operation");
                let OpParams::RotaryOffset { entry, links, lead_deg, lag_deg, .. } = &mut op.params else { unreachable!() };
                (*entry, *lead_deg, *lag_deg) = (asked, lead, lag);
                links.approach.level_exit_arc = arc;
                let what = format!("lead {lead}, lag {lag}, {asked:?}, arc {arc}");
                let (path, _) = operation::generate(&w, &op, &name).unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(!path.notes.iter().any(|n| n.contains("every level plunges")), "{what}: swapped: {:?}", path.notes);
            }
        }
    }

    // #2869: about 30 s each in debug alone, too close to the 60 s budget
    // beside the other cases. The heavy lane keeps both full checks; the
    // test above pins the committed program.
    #[test]
    #[ignore = "heavy lane (#2869 multiaxis/wrapped): ~30 s in debug alone, too close to its 60 s budget under the parallel suite - run with --release -- --ignored"]
    fn regenerates() {
        run_case("multiaxis", "wrapped", "regenerates", regenerate);
    }

    #[test]
    #[ignore = "heavy lane (#2869 multiaxis/wrapped): ~30 s in debug alone, too close to its 60 s budget under the parallel suite - run with --release -- --ignored"]
    fn rebuilds() {
        run_case("multiaxis", "wrapped", "rebuilds", rebuild);
    }
}
