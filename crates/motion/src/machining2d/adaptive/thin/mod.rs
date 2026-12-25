//! Thin-wall, thin-island, and open-bay aware adaptive roughing.
//!
//! Splits cleanly into:
//! - [`policy`]: geometric slenderness & Euler-Bernoulli cantilever beam policy,
//!   engagement-coupled feed scaling, and shared metric types.
//! - [`grid`]: separable 2D Euclidean distance transform, morphology, connected
//!   components, and Zhang-Suen medial-ridge thickness extraction.
//! - [`wall_map`]: prospective standing-material wall/wrap/attachment monitor.
//! - [`features`]: localized thin-feature detection and diameter-supported
//!   half-moon fallback caps.
//! - [`audit`]: independent sequence replay evaluator for peel/sliver auditing.
//! - [`plan`]: pre-screened multi-stage planner (`ThinOutcome`, `plan_thin_aware`),
//!   supported by [`prescreen`], [`stage0`], [`conformal`], [`ring_ops`], [`morph`], [`zigzag`],
//!   [`channel`], [`fallback`], and [`join`].
//!
//! Provenance: clean-room public computational geometry (Held 1991; Felzenszwalb
//! & Huttenlocher 2012; Zhang & Suen 1984; Stori & Wright 2000; Otkur & Lazoglu
//! 2007; Held & Spielberger 2009; Euler-Bernoulli cantilever beam compliance)
//! combined with our own 185-degree wrap / half-moon support-cap rules ported
//! from our earlier open-source prototype. No vendor material consulted.

#[cfg(test)]
mod audit;
mod channel;
mod conformal;
mod fallback;
mod features;
mod grid;
mod join;
mod morph;
mod plan;
mod policy;
mod prescreen;
mod ring_ops;
mod stage0;
mod wall_map;
mod zigzag;

#[cfg(test)]
mod probe_tests;
#[cfg(test)]
mod tests;

pub(crate) use plan::{THIN_PLAN_NOTE_PREFIX, plan_thin_aware};
pub(crate) use policy::ThinWallPolicy;
pub(crate) use stage0::ThinOutcome;
#[cfg(test)]
pub(crate) use audit::audit_passes;
#[cfg(test)]
pub(crate) use features::{detect_thin_features, support_cap};
#[cfg(test)]
pub(crate) use policy::section_feed_scale;
#[cfg(test)]
pub(crate) use wall_map::WallMap;
