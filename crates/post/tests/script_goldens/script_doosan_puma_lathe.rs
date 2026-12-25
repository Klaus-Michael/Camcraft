//! The `doosan-puma-lathe.cps` script suite (#6331): the post binary on every
//! recorded edge-case stream (`recorded/streams/*.cnc`), its program or its
//! named refusal compared with the golden in
//! `recorded/golden/doosan-puma-lathe/`.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_doosan_puma_lathe::`
//!
//! Gate map (M4.4): covers assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("doosan-puma-lathe.cps");
