//! The origin of a machine part (#2587): where the frame of a part is, also
//! for a part that the generated model gives no body, because a viewer has
//! to hold still the part that carries the work, drawn or not.
//!
//! Gate map (M4.4): covers camcraft_sim::machine_model.

use camcraft_sim::machine_model::{self, JointKind, MachineSpec, PartSpec};

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

/// The 3-axis VMC of `machine_model.rs`, with X stating no travel.
fn vmc_without_x_travel() -> MachineSpec {
    let mut spec = MachineSpec {
        parts: vec![
            PartSpec::new("base", None, JointKind::Fixed),
            PartSpec { axis: Some([-1.0, 0.0, 0.0]), travel: Some((-400.0, 400.0)), ..PartSpec::new("x", Some(0), JointKind::Linear) },
            PartSpec { axis: Some([0.0, -1.0, 0.0]), travel: Some((-250.0, 250.0)), ..PartSpec::new("y", Some(1), JointKind::Linear) },
            PartSpec { axis: Some([0.0, 0.0, 1.0]), travel: Some((-300.0, 300.0)), ..PartSpec::new("z", Some(0), JointKind::Linear) },
            PartSpec::new("head", Some(3), JointKind::Fixed),
        ],
    };
    spec.parts[1].travel = None;
    spec
}

#[test]
fn a_part_with_no_body_still_has_an_origin_that_moves() {
    let model = machine_model::generate(&vmc_without_x_travel()).expect("the model generates");
    assert!(model.bodies.iter().all(|b| b.part_id != "x"), "X states no travel, so it has no body: {:?}", model.bodies.iter().map(|b| &b.part_id).collect::<Vec<_>>());
    // X is part 1 of the spec. The table runs against the program axis.
    let home = model.part_origin(1, &[("x", 0.0), ("y", 0.0), ("z", 0.0)]).expect("the origin at home");
    let moved = model.part_origin(1, &[("x", 100.0), ("y", 0.0), ("z", 0.0)]).expect("the origin at X100");
    assert!(near(home, [0.0; 3]) && near(moved, [-100.0, 0.0, 0.0]), "{home:?} {moved:?}");
    // The fixed base and a part with a body are placed too. Every moving axis
    // must have a value, as for a pose, and an unknown part is refused.
    assert!(near(model.part_origin(0, &[("x", 0.0), ("y", 0.0), ("z", 0.0)]).expect("the base"), [0.0; 3]));
    let (y_home, y_moved) = (model.part_origin(2, &[("x", 0.0), ("y", 0.0), ("z", 0.0)]).expect("y"), model.part_origin(2, &[("x", 0.0), ("y", 50.0), ("z", 0.0)]).expect("y"));
    assert!(near(y_home, [0.0; 3]) && near(y_moved, [0.0, -50.0, 0.0]), "{y_home:?} {y_moved:?}");
    assert!(model.part_origin(9, &[("x", 0.0), ("y", 0.0), ("z", 0.0)]).is_err());
}
