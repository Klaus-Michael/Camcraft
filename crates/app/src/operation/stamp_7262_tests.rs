//! #7262: Finish3D operations take the finish-scope salt so caches saved before
//! scoped hidden-rest verification read Stale once and clear on regenerate, while
//! every other operation kind keeps its stamp unchanged.

use super::*;

use crate::commands::{AddTool, History, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::OpType as T;
use crate::tools::{Tool, catalog};

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}

#[test]
fn finish3d_scope_salt_covers_finish3d_only() {
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))),
    );
    h.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let src = SrcRef::Entity("part".into());
    for (ty, expect) in [
        (T::Finish3D, true),
        (T::Contour5D, false),
        (T::Swarf, false),
        (T::RotaryContour, false),
        (T::Pocket3D, false),
        (T::Facing, false),
    ] {
        let params = crate::operation::seed_params(ty.ordinal());
        let salted = current_stamp(&world, TOOL, &src, &params, "", None).expect("salted");
        SKIP_FINISH_SCOPE_SALT.with(|c| c.set(true));
        let unsalted = current_stamp(&world, TOOL, &src, &params, "", None).expect("unsalted");
        SKIP_FINISH_SCOPE_SALT.with(|c| c.set(false));
        assert_eq!(salted != unsalted, expect, "{ty:?} salt mismatch");
    }
}
