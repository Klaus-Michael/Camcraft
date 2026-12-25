//! The document copy (#7054 S1): a copy of the document, made through the
//! project file, posts the same bytes, file names and words as the live
//! document; what a copy cannot hold routes the post back to the window.
//! Both sides post through the public `post_mounts` / `post_per_op` into
//! two temporary folders.
//!
//! Gate map: covers app::document_copy, app::project (collect,
//! apply_noted), app::posting (post_mounts, post_per_op), app::stock_sim
//! (carry engine), app::stock_source (the incoming-stock acknowledgement).
//! Provenance: our own tests over CamCraft's example catalog and our own
//! fixtures; no outside material.

#[path = "document_copy/fixtures.rs"]
mod fixtures;
#[path = "document_copy/support.rs"]
mod support;

#[path = "document_copy/catalog.rs"]
mod catalog;
#[path = "document_copy/job.rs"]
mod job;
#[path = "document_copy/probe.rs"]
mod probe;
#[path = "document_copy/probe_agie.rs"]
mod probe_agie;
#[path = "document_copy/probe_stop.rs"]
mod probe_stop;
#[path = "document_copy/session.rs"]
mod session;
#[path = "document_copy/stops.rs"]
mod stops;
#[path = "document_copy/threads.rs"]
mod threads;
