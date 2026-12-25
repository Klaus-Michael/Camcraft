// Provenance: clean-room checks of the catalog case multiaxis/wrap-right-inch
// (#7109), step 3 of the staged microARC 4 kit, over CamCraft's own project
// file and posted program. Pulled into example_catalog.rs with `include!` so
// that each test keeps its name (the case contract lists
// `catalog_multiaxis_wrap_right_inch::regenerates` and `::rebuilds`).

mod catalog_multiaxis_wrap_right_inch {
    use super::*;

    const DIR: &str = "examples/catalog/multiaxis/wrap-right-inch";
    const KIT: &str = "docs/tester-kits/tormach-770mx-microarc4-staged/README.md";

    /// The kit's step 3 program: inch, the right-side machine, and a groove
    /// that turns A on its cuts the way the Tormach post writes wrapped A
    /// (G93 on a move that turns A with X Y Z, A counting on, never an arc
    /// that carries A).
    #[test]
    fn posts_an_inch_wrapped_groove_for_the_right_side_microarc() {
        use camcraft_app::{project, world};
        let dir = repo(DIR);
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("wrap-right-inch.camproj"))
            .expect("the wrap-right-inch project must load");
        assert!(notes.is_empty(), "unexpected load notes: {notes:?}");
        let proj = fs::read_to_string(dir.join("wrap-right-inch.camproj")).expect("read the project");
        assert!(proj.contains("Tormach 770MX + microARC 4 (right side)"), "the right-side machine");

        let nc = fs::read_to_string(dir.join("wrap-right-inch.nc")).expect("read wrap-right-inch.nc");
        let lines: Vec<&str> = nc.lines().collect();
        assert!(lines.iter().any(|l| l.split_whitespace().any(|w| w == "G20")), "an inch program (G20)");
        assert!(!lines.iter().any(|l| l.split_whitespace().any(|w| w == "G21")), "no metric word");
        let mut g93 = false;
        let mut last_a: Option<f64> = None;
        let (mut turned_feeds, mut a_words) = (0, Vec::new());
        for l in &lines {
            let ws: Vec<&str> = l.split_whitespace().collect();
            if ws.first().is_some_and(|w| w.starts_with('(')) {
                continue;
            }
            g93 = (g93 || ws.contains(&"G93")) && !ws.contains(&"G94");
            let a = ws.iter().find_map(|w| w.strip_prefix('A')?.parse::<f64>().ok());
            let arc = ws.iter().any(|w| matches!(*w, "G2" | "G3" | "G02" | "G03"));
            assert!(!(arc && a.is_some()), "an arc carries A: {l}");
            let xyz = ws.iter().any(|w| w.starts_with('X') || w.starts_with('Y') || w.starts_with('Z'));
            if ws.contains(&"G1") && a.is_some() && xyz {
                assert!(g93, "a feed that turns A with X Y Z is in G93: {l}");
                turned_feeds += 1;
            }
            if let (Some(p), Some(a)) = (last_a, a)
                && ws.contains(&"G1")
            {
                assert!((a - p).abs() <= 180.0, "A counts on, never the long way: {p} -> {a} at {l}");
            }
            if let Some(a) = a {
                a_words.push(a);
                last_a = Some(a);
            }
        }
        assert!(turned_feeds > 0, "the groove turns A on its cuts\n{nc}");
        // The chuck is at +X: no move passes the end of the 1" model toward
        // it, and the passes reach the groove floor (0.375 - 0.059).
        let word = |l: &str, c: char| l.split_whitespace().find_map(|w| w.strip_prefix(c)?.parse::<f64>().ok());
        let moves = || lines.iter().filter(|l| l.starts_with('G') && !l.contains("G53"));
        let max_x = moves().filter_map(|l| word(l, 'X')).fold(f64::NEG_INFINITY, f64::max);
        assert!(max_x <= 1.0 + 1e-9, "a move passes the chuck-side end: X{max_x}");
        let floor = moves()
            .filter(|l| word(l, 'X').is_some_and(|x| (0.45..=0.55).contains(&x)))
            .filter_map(|l| word(l, 'Z'))
            .fold(f64::INFINITY, f64::min);
        assert!((floor - 0.3157).abs() <= 0.001, "the groove floor is cut: Z{floor}");
        let span = a_words.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - a_words.iter().copied().fold(f64::INFINITY, f64::min);
        // The passes go all the way round: one stepover short of 360.
        assert!(span >= 350.0, "the passes go round the bar, A spans {span}");
        assert!(!g93, "the program ends in G94");

        // The kit page stages this case and refuses the two steps that wait.
        let kit = fs::read_to_string(repo(KIT)).expect("read the staged kit page");
        assert!(kit.contains("examples/catalog/multiaxis/wrap-right-inch/"), "the kit names the case");
        for wait in ["**Not staged:** waits for #6865", "**Not staged:** waits for #6696"] {
            assert!(kit.contains(wait), "the kit refuses a step that is not ready: {wait}");
        }
    }

    /// #8264: the generation pays for each facet at each waterline level of
    /// both halves, so the facets of the bar decide the heavy checks' time.
    /// Between the groove rims and the bar's ends the skin is a plain
    /// cylinder: axial stations there add facets and no shape. The mesh
    /// keeps the plain skin to six stations: the two ends, the two coarse
    /// steps and the two rims of the groove. Inside the groove it keeps the
    /// 0.25 mm steps: at least 29 stations, none further apart than a step.
    #[test]
    fn keeps_its_fine_mesh_inside_the_groove() {
        const BAR_RADIUS: f64 = 9.525;
        let obj = fs::read_to_string(repo(DIR).join("model/wrap-right-inch.obj")).expect("read the bar mesh");
        // Axial station (in um) -> each of its skin vertices is on the bar radius.
        let mut stations = std::collections::BTreeMap::<i64, bool>::new();
        for l in obj.lines() {
            let Some(rest) = l.strip_prefix("v ") else { continue };
            let v: Vec<f64> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            assert_eq!(v.len(), 3, "a vertex has three coordinates: {l}");
            let r = v[1].hypot(v[2]);
            if r < 1e-6 {
                continue; // the centre of an end face
            }
            let plain = stations.entry((v[0] * 1e3).round() as i64).or_insert(true);
            *plain &= (r - BAR_RADIUS).abs() < 1e-6;
        }
        let plain: Vec<f64> = stations.iter().filter(|(_, p)| **p).map(|(x, _)| *x as f64 / 1e3).collect();
        assert!(stations.len() > plain.len() + 4, "the groove is meshed: {stations:?}");
        let groove: Vec<f64> = stations.iter().filter(|(_, p)| !**p).map(|(x, _)| *x as f64 / 1e3).collect();
        assert!(groove.len() >= 29, "{} stations in the groove, at least 29: {groove:?}", groove.len());
        let widest = groove.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(widest <= 0.25 + 1e-6, "the groove steps are {widest} mm, at most 0.25: {groove:?}");
        assert!(plain.len() <= 6, "{} stations on the plain skin, at most 6: {plain:?}", plain.len());
    }

    // Each check costs 25-32 s in release on a host at load 250 (#8264:
    // mostly the Rotary Parallel generation, then the post); more load
    // stretches that. The heavy lane keeps both full checks; the tests
    // above pin the committed program and the mesh that keeps it cheap.
    #[test]
    #[ignore = "heavy lane (#7109, #8264 multiaxis/wrap-right-inch): 25-32 s in release, too slow for its 60 s budget in debug - run with --release -- --ignored"]
    fn regenerates() {
        run_case("multiaxis", "wrap-right-inch", "regenerates", regenerate);
    }

    #[test]
    #[ignore = "heavy lane (#7109, #8264 multiaxis/wrap-right-inch): 25-32 s in release, too slow for its 60 s budget in debug - run with --release -- --ignored"]
    fn rebuilds() {
        run_case("multiaxis", "wrap-right-inch", "rebuilds", rebuild);
    }
}
