# CamCraft Drawing Fuzz Targets

Standalone `cargo-fuzz` package for `camcraft-geometry` DXF and SVG readers (#5149).
Excluded from the main workspace `Cargo.toml`.

## Run

```sh
cargo install cargo-fuzz
cargo +nightly fuzz run fuzz_dxf
cargo +nightly fuzz run fuzz_svg
```
