//! The `script_cycles` suite of `camcraft-post` (#3188): canned drilling, boring, reaming and tapping cycles and their dwells on each dialect.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

#[macro_use]
#[path = "../recorded/mod.rs"]
mod recorded;

mod bore_cycle;
mod cycle_dwell;
mod deep_peck_chain;
mod cycle_hop;
mod doosan_rigid_tap;
mod dwell_cycles_modal_p;
mod expanded_bore_refusal;
mod fanuc_rigid_tap;
mod fine_bore_cycle;
mod fine_bore_fanuc;
mod g73_g85_dwell_linuxcnc;
mod g83_dwell;
mod g83_dwell_linuxcnc;
mod haas_dwell_cycles;
mod haas_left_hand_tap;
mod heidenhain_cycles;
mod linuxcnc_tap_dwell;
mod mazak_cycle_guards;
mod negative_dwell_refusal;
mod ream_cycle;
mod ream_lathe;
mod sinumerik_dwell;
mod sinumerik_g83_dwell;
mod sinumerik_g89_dwell;
mod sinumerik_siemens_cycles;
mod tap_chip_break;
mod tap_feed_mill_posts;
mod tormach_tap_dwell;
