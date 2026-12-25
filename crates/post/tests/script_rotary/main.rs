//! The `script_rotary` suite of `camcraft-post` (#3188): rotary and trunnion output: inverse kinematics, path safety, poses and inverse-time feed.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

#[path = "../ac_trunnion_support/mod.rs"]
mod ac_trunnion_support;

mod a_turn_short; // #8085: which machines post a turn about X the short way
mod ab_air_cut_kit; // the TR210 air-cut tester kit (#5315)
mod ab_probe_armed; // a touch probe armed through every move, the solved A B section in G93 G31
mod ab_trunnion_frame; // a turned or shifted setup's section through that pass
mod ab_trunnion_opening_cut; // a solved section that opens with its plunge
mod ab_trunnion_line_map; // a program line names its own record after the pass
mod ab_trunnion_pass; // a Haas TR's A carrying B, through the AC trunnion pass and haas.cps
mod ab_trunnion_sections; // a solved section after another section, and a platter turned at the pole
mod ac_trunnion_held_rapid; // a rapid that holds A and C under a turned table: proved, timed or refused (#6273)
mod ac_trunnion_ik;
mod ac_trunnion_pass;
mod ac_trunnion_pass_entry;
mod ac_trunnion_pass_gates;
mod ac_trunnion_path_safety;
mod cold_start; // a machinist's tool change and restart rules for a trunnion mill (coldStart, toolChangeXY)
mod doosan_lone_x_sign;
mod g93_feed;
mod fluidnc_a; // #8076: the FluidNC post writes the same A, line for line
mod horizontal_ab_kit; // #7522: the horizontal A-swivel / B-rotary air-cut kit (MMS2 five-axis mill)
mod horizontal_ab_limits; // #7522: its A travel and its endless B
mod grbl_indexed_a; // #8076: the Grbl 1.1 post's indexed A about X
mod grbl_turning_a; // #8076: the Grbl 1.1 post's turning A (G93)
mod linuxcnc_rotary_a; // #6743: the LinuxCNC post's A about X, indexed and wrapped
mod mach4_trunnion;
mod opening_rotary_pose;
mod rotary_chain;
mod rotary_sign;
mod setup_trunnion_mount;
mod tilt_chain_held;
mod tilt_chain_joints;
mod tool_angle_exact;
mod tormach_no_a_word;
mod tormach_rotary_travel;
mod tormach_turning_a_refusals;
mod trunnion_schema;
mod upright_after_tilt;
