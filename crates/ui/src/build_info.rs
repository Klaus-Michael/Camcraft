//! Identification embedded when the UI crate is compiled. Settings > About
//! and the debug report show it (flow slice 21: the ribbon has no badge).

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const BUILT_UTC: &str = env!("CAMCRAFT_BUILD_UTC");
pub(crate) const SOURCE_SHA: &str = env!("CAMCRAFT_SOURCE_SHA");
