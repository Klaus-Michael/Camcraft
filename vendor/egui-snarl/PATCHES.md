# egui-snarl 0.13.0, vendored for CamCraft (#7534)

Third-party code under its own licence: MIT OR Apache-2.0 (`LICENSE-MIT`,
`LICENSE-APACHE` in this directory, unchanged). Copyright (c) 2023 Zakarum.
It is not CamCraft code and it is not under the CamCraft clean-room
provenance rules; CamCraft's own use of it is `crates/ui/src/egui_app/operation_graph/`.

Source: the published crate
<https://static.crates.io/crates/egui-snarl/egui-snarl-0.13.0.crate>,
SHA-256 `85f2ff4e282e753cfa316a4a801da56fa6f5a82f3ad9fa0691a66000fcda94b9`
(upstream repository <https://github.com/zakarumych/egui-snarl>).

Why vendored: the maintainer's order on #7534. The crate must build against
the workspace egui 0.37 (the SolidCraft `[patch.crates-io]` of the root
`Cargo.toml`) and never pin or pull a second egui.

## What is kept

- `src/` unchanged in content. The crate ships its files with CRLF line
  ends; git stores them with LF (the repository's text normalization). No
  other byte differs (`diff --strip-trailing-cr`).
- `LICENSE-MIT`, `LICENSE-APACHE`.

## What is left out

- `examples/`, `README.md`, `CHANGELOG.md`, the images (`demo.png`,
  `logo.png`, `logo.svg`), the crate's `Cargo.lock` and `Cargo.toml.orig`.
  The crate has no tests in `src/`.

## Changes from upstream (all in `Cargo.toml`; no source change)

1. `egui = "0.37"` is `egui = "=0.37.0"`, the workspace pin, so Cargo takes
   the patched workspace egui (marked `PATCHED (camcraft)`).
2. The `[dev-dependencies]` (eframe, egui_extras, serde_json, syn,
   wasm-bindgen-futures) are removed: no example or test is kept.
3. The optional `egui-probe` feature and its dependency are removed (not
   used); a `[lints.rust]` check-cfg line keeps its `cfg` known.
4. `publish = false`.

The node-selection and `request_fit` patches of the maintainer's other
projects are not copied: the Operation graph pane does not need them
(upstream selection and double-click fit are enough for a read-only pane).
Drop this directory when the workspace can take the crates.io crate as is.
