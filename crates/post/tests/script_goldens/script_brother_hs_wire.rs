//! The `brother-hs-wire.cps` script suite (#7518, the per-script-suite law
//! of #926): the post binary on every recorded edge-case stream
//! (`recorded/streams/*.cnc`), its program or its named refusal compared
//! with the golden in `recorded/golden/brother-hs-wire/`. The recorded
//! streams are cutting streams posted machine-less (or on a mill), so the
//! Brother wire post refuses each by name - it posts only wire EDM work on
//! a machine declared `wire_edm`; its wire programs are pinned by app's
//! `brother_hs_wire_post`.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_brother_hs_wire::`
//!
//! Gate map (#7518): covers assets/posts/brother-hs-wire.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("brother-hs-wire.cps");
