//! The `sinumerik-lathe.cps` script suite (#6332): the post binary on every recorded
//! edge-case stream (`recorded/streams/*.cnc`), its program or its named
//! refusal compared with the golden in `recorded/golden/sinumerik-lathe/`.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_sinumerik_lathe::`
//!
//! Gate map (M4.4): covers assets/posts/sinumerik-lathe.cps, camcraft_post::post::engine,
//! camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("sinumerik-lathe.cps");
