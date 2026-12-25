//! #7175: the reporter's screw rotor on a stated A - Rotary Parallel
//! plans the proved wrap passes and Rotary Contour the proved rings.

use camcraft_app::model;

use super::{MICROARC, contour, generate, parallel, screw, world_on};

#[test]
fn the_screw_rotor_on_a_stated_line_plans_proved_passes_and_names_its_rest() {
    // The reporter's part: clamped ON the stated A line, its lobes
    // helical. #7175: Rotary Parallel no longer runs the laid raster
    // there - it plans the radial-drop wrap passes - and Rotary Contour
    // plans the radial-drop rings, every move proved by the swept-ball
    // guard. Neither reaches into the helical flutes everywhere: the
    // verify names the rest they leave and blocks the post (never
    // silent), and it finds no gouge.
    use camcraft_app::verify::Warning::Envelope;
    for (op, kind) in [(parallel(None), "Rotary Parallel"), (contour(None), "Rotary Contour")] {
        let world = world_on(screw(2.0), op, Some(MICROARC));
        generate(&world).unwrap_or_else(|e| panic!("{kind} plans the proved passes: {e}"));
        let e = model::find_by_name(&world, "OP").expect("op");
        let cached = model::toolpath_of(&world, &e).expect("a cached path");
        let note = format!("{kind}: the model is not a shape of revolution");
        assert!(cached.path.notes.iter().any(|n| n.contains(&note)), "{:?}", cached.path.notes);
        let blocking: Vec<_> = cached.warnings.iter().filter(|w| w.blocks_post()).collect();
        // The rotor still cannot be posted: the verify names the rest
        // left in the flutes (2.2 mm read at #7328) and blocks the post -
        // an empty list would pass `all` and prove nothing.
        assert!(
            blocking.iter().any(|w| matches!(w, Envelope { gouge_mm, rest_mm, .. } if *gouge_mm == 0.0 && *rest_mm > 1.0)),
            "{kind}: the verify must name the flutes' rest and block the post: {:?}",
            cached.warnings
        );
        assert!(
            blocking.iter().all(|w| matches!(w, Envelope { gouge_mm, .. } if *gouge_mm == 0.0)),
            "{kind}: only rest blocks the post, never a gouge: {:?}",
            cached.warnings
        );
    }
}
