//! The `script_dialects` suite of `camcraft-post` (#3188): per-controller words: preambles, decimal points, traverses, spindle and coolant words, comments, units and lathe limits.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

#[macro_use]
#[path = "../recorded/mod.rs"]
mod recorded;

#[path = "../../../app/tests/common/legacy_program.rs"]
#[allow(dead_code)]
mod legacy_program;

mod comment_escape;
mod control_feed_decimal_point;
mod decimal_point_fanuc_family;
mod doosan_dnm_post;
mod doosan_g43_z_word; // #7647: G43 H with its Z word in one block
mod doosan_puma_dry_run;
mod doosan_puma_post;
mod doosan_puma_refusals;
mod doosan_puma_safety_pins;
mod end_units;
mod fanuc_aicc;
mod fanuc_aicc_tcpm; // #3321: AICC off at the G43.4 arm and at G31
mod fanuc_lathe_unit_block; // #4351: G21 / G20 alone on its block
mod fanuc_g43_z_word; // #6320: G43 H with its Z word in one block
mod fanuc_manual_guide_blank;
mod fanuc_mgi_blank;
mod fanuc_post;
mod first_traverse_clearance;
mod first_traverse_clearance_fanuc_family;
mod grbl_dialect;
mod grbl_family_manual_load; // #7144: grblHAL and FluidNC stops for a hand-loaded tool, never M6
mod grbl_family_same_tool;
mod grbl_realtime_comments;
mod grbl_reverse_spindle;
mod haas_classic_control;
mod haas_feed_decimal_point;
mod haas_feed_refusal;
mod haas_lathe_dialect;
mod haas_lathe_refusals;
mod haas_source_header; // the program names its source project, its sha256 and the post
mod heidenhain_arc_centre;
mod heidenhain_block_form;
mod heidenhain_helix;
mod klartext_header_wrap;
mod lathe_gcode_system;
mod lathe_live_feed_cap;
mod lathe_post_refusals;
mod lathe_spindle_direction_change; // #8549: a change of direction inside an open section is refused
mod linuxcnc_manual_load; // #7144: a hand-loaded tool gets stops, never M6
mod linuxcnc_pallet_start_note; // #8617: the pallet start note and the end-on-first-pallet check
mod linuxcnc_post;
mod mach3_post;
mod note_active_words; // #8170: one ACTIVE rule for note() on every guarded post
mod mach_manual_load; // #7144: Mach3 & Mach4 manualLoadTools stops, never M6
mod mach4_feed_decimals;
mod mach4_post;
mod mach4_safe_start;
mod mach4_same_tool; // #3565: skipSameToolChange, off by default
mod mazak_feed_mode;
mod mazak_guards;
mod mazak_spindle_words;
mod plasma_resume;
mod program_start_end_lines; // #7217: PathPilot recordVideo and start/end lines
mod sinumerik_810m_coolant; // #7648: coolant Off needs no machine code
mod sinumerik_810m_post;
mod sinumerik_language; // #7076: siemens native cycle mode and CYCLE832 control
mod sinumerik_lathe;
mod sinumerik_tool_change; // #7077: a stated builder call replaces M6
mod tinyg_realtime_comments;
mod tip_comments; // #3372: the tool comment of a tip-formed tool says its tip
mod tormach_coolant;
mod tormach_manual_load; // #7127: a hand-loaded tool gets stops, never M6
mod tormach_post;
mod tormach_same_tool;
mod tormach_same_tool_spindle; // #6139: the same tool, speed and direction run on
mod tormach_stop_tool;
mod tormach_traverse_clearance;
