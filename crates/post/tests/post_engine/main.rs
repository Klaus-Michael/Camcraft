//! The `post_engine` suite of `camcraft-post` (#3188): the post engine, its machine files, the post binary's command line and the explain output.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

#[macro_use]
#[path = "../recorded/mod.rs"]
mod recorded;

mod atomic_write_cli;
mod builtin_snippets;
mod declared_options;
mod explain;
mod explain_fanuc_family;
mod explain_lathe;
mod explain_remaining;
mod explain_tormach;
mod folder_scan;
mod machine_check;
mod machine_feed_share;
mod machine_feed_share_posed;
mod machine_feed_share_frame;
mod machine_controller;
mod machine_malformed_units;
mod machine_sides;
mod machine_specs;
mod machine_specs_cases;
mod machine_tree;
mod machine_urdf;
mod mch_head_search;
mod one_line;
mod pallet;
mod post_engine;
mod post_output_budget;
mod post_preview;
mod repeat_moves;
mod session_files;
mod swallowed_on_command;
mod shipped_strokes;
mod start_param_refusal;
mod text_pdf;
mod tool_change_macros;
mod tool_number_max;
mod tool_reservations;
mod tool_reservations_cli;
mod vendor_mch_cli;
mod warnings_as_data;
