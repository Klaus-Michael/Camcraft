## #7823 - Extend `HEAVY_CRATES` with `post` and `sim` and enforce coverage in a plan test

**What was decided.** Keep `HEAVY_CRATES` as a fixed constant in `xtask/src/plan.rs`, add `"post"` and `"sim"` to it (`&["kernel", "geometry", "post", "sim", "motion", "app"]`), and enforce completeness with a plan-level unit test in `xtask/src/heavy_tests.rs`.

**Why.** `HEAVY_CRATES` is a shared `pub const` read by `plan`, `heavy`, `light`, `known_fail_scan`, and synthetic fixture tests. Keeping it explicit matches `ALL_CRATES`, `BATCH_CRATES`, and `CLIPPY`, avoids filesystem scans on every planner call, and keeps `ui` separate (its ignored pixel goldens run in dedicated debug snapshot lanes, and its other ignored tests are manual evidence generators or live-AI network tests). The new plan-level test scans every crate in `ALL_CRATES` (except `ui`, whose two snapshot lanes are verified directly) and asserts that every `#[ignore]` test in `src/`, `tests/`, and the `camcraft-app` `tests/roots/files_*.rs` roots (#7749) is selected by an automatic release heavy step.

**What was considered and dropped.** Replacing `HEAVY_CRATES` with runtime filesystem discovery of crates that contain `#[ignore]`. That approach would still need an explicit exclusion list for `ui`, would add filesystem I/O to every `is_heavy` check, and would diverge on synthetic workspace fixtures.

**Cost to change later.** Low. Every caller reads `plan::HEAVY_CRATES`, so replacing the constant with a function later touches only `xtask/src/`.
