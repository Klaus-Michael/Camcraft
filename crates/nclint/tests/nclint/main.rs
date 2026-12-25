//! The nclint directory suite (one test binary, docs/process/testing.md "New tests join a
//! directory suite"): the rule files and the lint API, the citation form, CamCraft's own
//! posted goldens, the typed commands, and the `nclint` CLI.
//!
//! Gate map: covers camcraft_nclint::rules, camcraft_nclint::check, camcraft_nclint::source,
//! camcraft_nclint::read, camcraft_nclint::command, src/bin/nclint.rs.
//!
//! Provenance: our own tests; `rules`, `citation` and `goldens` are folded in from
//! CamCraftLabs crates/camcraft-nclint (#6873), `labs_sets` from its nc-lint tests (#8111).

mod checks;
mod citation;
mod cli;
mod commands;
mod goldens;
mod labs_sets;
mod rules;
