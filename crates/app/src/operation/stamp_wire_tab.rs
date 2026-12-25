//! The scoped salt for a wire tab narrower than the cutting wire. Such a tab
//! is now refused at generation, so a path that was generated with one
//! before reads out of date and posts only after a new Generate. Only a
//! cut with tabs on and a stated width under the wire's diameter writes
//! anything: every other wire operation keeps its digest. When the wire's
//! diameter is not known (no wire EDM, no condition), nothing is written
//! here, and the condition's own share of the stamp already reads "not
//! stated" (`wire_op::stamp_condition`), which no generated path carries.
//! Provenance: our own staleness design (`stamp`); the comparison is the
//! generator's (`wire_edm::tab_narrower_than_wire`).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::WireContourOp;

pub(super) fn write(world: &World, setup: Option<&str>, tool_name: &str, op: &WireContourOp, h: &mut std::hash::DefaultHasher) {
    #[cfg(test)]
    if super::test_modules::wire_tab_tests::skip_salt() {
        return;
    }
    let Some(width) = op.tabs.as_ref().and_then(|t| t.width) else { return };
    let Ok(c) = super::super::wire_op::condition_of(world, setup, tool_name, op) else { return };
    if crate::wire_edm::tab_narrower_than_wire(width, c.wire_diameter) {
        h.write(b"wire-tab-narrow");
    }
}
