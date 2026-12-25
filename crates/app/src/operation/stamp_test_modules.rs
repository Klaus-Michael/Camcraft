//! The test modules of `stamp.rs` (#8454): one for each file, so that `stamp.rs` stays under its limit.
//! They keep their `super::` paths: the glob below brings in the items of `stamp`.
//! Provenance: our own module list, moved out of stamp.rs.

use super::*;

#[path = "stamp_tests.rs"]
mod tests;
#[path = "stamp_skin_tests.rs"]
mod skin_tests;
#[path = "stamp_5681_tests.rs"]
mod thin_stock_tests;
#[path = "stamp_5617_tests.rs"]
mod hidden_rest_5617_tests;
#[path = "stamp_upright_reach_tests.rs"]
mod upright_reach_tests;
#[path = "stamp_7262_tests.rs"]
mod finish_scope_7262_tests;
#[path = "stamp_wire_tab_tests.rs"]
pub(super) mod wire_tab_tests;
#[path = "stamp_ring_feed_tests.rs"]
pub(super) mod ring_feed_tests;
