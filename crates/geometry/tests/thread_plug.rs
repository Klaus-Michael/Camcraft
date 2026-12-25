//! Pins of the thread plug (#6374 slice S5): synthetic M6, M8 and M10
//! through threads plug to a watertight bore at the exact radius, with the
//! exact volume; restore is bit-identical; two threads that share their end
//! faces plug in any order and any subset; every refusal is named and every
//! post-condition refuses a broken result. Gate map: covers
//! camcraft_geometry::thread_plug. Provenance: the S2 synthetic ISO 68-1
//! threads (kernel tests/thread_util), our own plate generator; no model
//! file.

#![cfg(not(target_arch = "wasm32"))]

#[path = "../../kernel/tests/thread_util/mod.rs"]
mod thread_util;
#[path = "thread_plug/crossing.rs"]
mod crossing;
#[path = "thread_plug/fixture.rs"]
mod fixture;
#[path = "thread_plug/post.rs"]
mod post;
#[path = "thread_plug/refusals.rs"]
mod refusals;
#[path = "thread_plug/sets.rs"]
mod sets;
#[path = "thread_plug/single.rs"]
mod single;
