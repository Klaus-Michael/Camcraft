//! The upright-reach salt: a milling Envelope cache saved before an upright
//! ball's hidden rest beyond its reach stopped holding the post reads Stale
//! until regenerated. Rotary, turning and other kinds keep their stamps.
//!
//! Provenance: our own staleness design (see `stamp`), the #5617 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::OpType as T;
use crate::tools::catalog;

#[test]
fn upright_reach_salt_covers_the_milling_envelope_kinds() {
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let src = SrcRef::Entity("part".into());
    for (ty, expect) in [
        (T::Finish3D, true),
        (T::Contour5D, true),
        (T::Parallel5D, true),
        (T::RotaryParallel, false),
        (T::Pocket3D, false),
        (T::ProfileFinish, false),
        (T::Facing, false),
    ] {
        let params = crate::operation::seed_params(ty.ordinal());
        let salted = current_stamp(&world, TOOL, &src, &params, "", None).expect("salted");
        SKIP_UPRIGHT_REACH_SALT.with(|c| c.set(true));
        let unsalted = current_stamp(&world, TOOL, &src, &params, "", None).expect("unsalted");
        SKIP_UPRIGHT_REACH_SALT.with(|c| c.set(false));
        assert_eq!(salted != unsalted, expect, "{ty:?} salt mismatch");
    }
}
