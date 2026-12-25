//! The `stock_engines` suite of `camcraft-sim` (#3188): the stock engines (dexel columns, SDF field, rotary, lathe) and their parity, arcs and previews.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

mod arc_plane;
mod arc_plane_true;
mod arc_sweep;
mod laid_cylinder;
mod scan_arc;
mod stock_backend_parity;
mod stock_bull_nose;
mod stock_columns;
mod stock_cut_twin;
mod stock_dual;
mod stock_eikonal;
mod stock_field_cost;
mod stock_lathe;
mod stock_lathe_blade;
mod stock_outline;
mod stock_posed;
mod stock_preview;
mod stock_rotary;
mod stock_rotary_flute;
mod stock_sdf;
mod stock_sdf_cut;
mod stock_sim;
mod stock_taper_tip;
mod stock_taper_tip_sweeps;
