//! The `script_probe` suite of `camcraft-post` (#3188): probing cycles: dialects, guards, reports, rotated work offsets and the spindle.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

#[macro_use]
#[path = "../recorded/mod.rs"]
mod recorded;
#[path = "../linuxcnc_probe/mod.rs"]
mod linuxcnc_probe;
#[path = "../macro_b/mod.rs"]
mod macro_b;

mod air_test;
mod mazak_probe_guards;
mod mazak_sequence_labels;
mod probe_dialects;
mod probe_diameter;
mod probe_diameter_posts; // #6669: the macro-B and 840D posts keep the diameter error
mod probe_g10_l20;
mod probe_guard;
mod probe_guard_no_length;
mod probe_rect; // #6144: the rectangular boss / pocket centre and size
mod probe_measure_flow; // #7106: measure-only runs on in tolerance; one tool change
mod probe_report;
mod probe_rotated_wcs;
mod probe_spindle;
mod probe_spindle_stop;
mod probe_summary_family; // #7135: the Fanuc-family end-of-program probe summary
mod probe_classic_options; // a Haas classic control: skip Z less the length, M78/M79, the probe by hand
mod probe_tormach;
mod probe_var_liveness; // #8325: every macro variable read in probe result is written after touch and before result
