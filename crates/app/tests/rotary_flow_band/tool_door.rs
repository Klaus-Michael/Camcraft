//! #7523 slice 2: the band's tool door. A flat end mill is let in (it is
//! seated on the real cutter, `rotary_flow_flat_tool`); a drill has no
//! side to rest on the band and is refused by name at the create door.

use camcraft_app::commands::{AddTool, CommandError, CreateOperation, History, ImportModel};
use camcraft_app::geometry::Mesh;
use camcraft_app::tools::catalog;

use super::{band_picks, bar, flow};

#[test]
fn a_drill_is_refused_by_name_on_the_band_and_a_flat_tool_is_let_in() {
    // The status Never: refused at the create door.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    for name in ["EM-0600-4FL", "DR-0600"] {
        let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar(2))));
    let flat = CreateOperation::new(&world, "EM", "EM-0600-4FL", band_picks(&world, 2, &[2.0, 8.0]), flow(None, 25.0));
    assert!(flat.is_ok(), "a flat end mill is let in");
    let ask = CreateOperation::new(&world, "OP", "DR-0600", band_picks(&world, 2, &[2.0, 8.0]), flow(None, 25.0));
    let Err(CommandError::Invalid(msg)) = ask else {
        panic!("expected an invalid refusal");
    };
    assert!(msg.contains("ball-nose"), "{msg}");
}
