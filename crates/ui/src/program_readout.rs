//! #7052: the Deviate sentence for a whole program verdict - the model
//! surface verdict (`actions::deviate_readout`) and the material where
//! the model has no surface (`stock_sim::off_part_readout`). One pure
//! string for the status line at arming time and for the Deviate bar
//! every frame. Provenance: our own wording; no vendor text.

use camcraft_app::stock_sim::{off_part_readout, ProgramSim};
use camcraft_app::units::Unit;

/// The no-model arm: nothing could be judged, so nothing reads clean.
pub const NOT_JUDGED: &str = "deviate: not judged - the model has no surface";
/// The surface is met, but material stands where the model has none.
pub const SURFACE_CLEAN: &str = "deviate: model surface clean;";

/// The Deviate sentence. A program clean on both counts, or with rest or
/// gouge on the model surface, starts with `deviate_readout`; a program
/// whose only problem is off-part material never says "clean - ...
/// everywhere". The off-part clause follows when material stands.
#[must_use]
pub fn program_readout(sim: &ProgramSim, unit: Unit) -> String {
    if sim.off_part.floor.is_none() {
        return String::from(NOT_JUDGED);
    }
    let mut s = if sim.dev.is_clean() && !sim.off_part.is_clear() {
        String::from(SURFACE_CLEAN)
    } else {
        crate::actions::deviate_readout(&sim.dev, unit)
    };
    if !sim.off_part.is_clear() {
        s.push_str(&off_part_readout(&sim.off_part, unit));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::geometry::Point3;
    use camcraft_app::stock_sim::{Deviation, OffPart, SimSurface};

    fn sim(rest: f64, off_cells: usize, floor: Option<f64>) -> ProgramSim {
        let dev = Deviation {
            cells_x: 1,
            cells_y: 1,
            cell: 1.0,
            tol: 0.01,
            dev: vec![rest],
            rest_cells: usize::from(rest > 0.01),
            gouge_cells: 0,
            rest_volume: rest,
            gouge_volume: 0.0,
            max_rest: rest,
            max_gouge: 0.0,
            max_rest_at: (rest > 0.01).then(|| Point3::new(0.0, 0.0, 15.0 + rest)),
            max_gouge_at: None,
        };
        let off_part = OffPart {
            floor,
            cells: off_cells,
            volume: 15.0 * off_cells as f64,
            max: if off_cells > 0 { 15.0 } else { 0.0 },
            max_at: (off_cells > 0).then(|| Point3::new(-29.5, -29.5, 15.0)),
            bounds: (off_cells > 0).then_some([-30.0, -30.0, 30.0, 30.0]),
        };
        ProgramSim { dev, surface: SimSurface { verts: Vec::new(), vcls: Vec::new(), tris: Vec::new() }, off_part, stock_floor: None }
    }

    #[test]
    fn a_program_clean_on_both_counts_keeps_the_clean_sentence() {
        let s = program_readout(&sim(0.0, 0, Some(0.0)), Unit::Millimeters);
        assert_eq!(s, "deviate: clean - the program meets the model everywhere");
    }

    #[test]
    fn off_part_material_on_a_clean_surface_never_reads_clean_everywhere() {
        let s = program_readout(&sim(0.0, 2000, Some(0.0)), Unit::Millimeters);
        assert!(s.starts_with("deviate: model surface clean; OFF-PART 2000 cells"), "{s}");
        assert!(!s.contains("everywhere"), "{s}");
        assert!(s.contains("(-29.50, -29.50, z 15.00)"), "{s}");
    }

    #[test]
    fn rest_on_the_surface_and_off_part_material_are_both_named() {
        let s = program_readout(&sim(2.0, 2000, Some(0.0)), Unit::Millimeters);
        assert!(s.starts_with("deviate: REST 1 cells"), "{s}");
        assert!(s.contains(" OFF-PART 2000 cells"), "{s}");
        assert!(!s.contains("clean"), "{s}");
    }

    #[test]
    fn rest_on_the_surface_alone_keeps_the_old_sentence() {
        let s = program_readout(&sim(2.0, 0, Some(0.0)), Unit::Millimeters);
        assert!(s.starts_with("deviate: REST 1 cells"), "{s}");
        assert!(!s.contains("OFF-PART"), "{s}");
    }

    #[test]
    fn no_model_surface_is_not_judged_and_never_clean() {
        assert_eq!(program_readout(&sim(0.0, 0, None), Unit::Millimeters), NOT_JUDGED);
    }
}
