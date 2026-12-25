// Provenance: clean-room per-case result tests of the plain 2d catalog cases
// (contour-tabs, edge-work, first-part, hole-work); moved out of example_catalog.rs
// to keep that file from growing (400-line law) when #3433 added a case.

mod catalog_2d_contour_tabs {
    use super::*;
    #[test]
    fn regenerates() {
        run_case("2d", "contour-tabs", "regenerates", regenerate);
    }
    #[test]
    fn rebuilds() {
        run_case("2d", "contour-tabs", "rebuilds", rebuild);
    }
}

mod catalog_2d_edge_work {
    use super::*;
    #[test]
    fn regenerates() {
        run_case("2d", "edge-work", "regenerates", regenerate);
    }
    #[test]
    fn rebuilds() {
        run_case("2d", "edge-work", "rebuilds", rebuild);
    }
}

mod catalog_2d_first_part {
    use super::*;
    #[test]
    fn regenerates() {
        run_case("2d", "first-part", "regenerates", regenerate);
    }
    #[test]
    fn rebuilds() {
        run_case("2d", "first-part", "rebuilds", rebuild);
    }
}

mod catalog_2d_hole_work {
    use super::*;
    #[test]
    fn regenerates() {
        run_case("2d", "hole-work", "regenerates", regenerate);
    }
    #[test]
    fn rebuilds() {
        run_case("2d", "hole-work", "rebuilds", rebuild);
    }
}
