//! CamCraft app layer - a clean-room implementation.
//!
//! Provenance: independent implementation specced solely from public
//! documentation of commercial CAM workflows and published technical
//! literature. No HSMWorks source, binaries, or assets were consulted.

pub use camcraft_cl::cl;
// #5855: the program's membership, shared by the post and `verify`.
pub mod active_program;
pub mod cli;
pub mod cli_exports;
mod cli_run;
pub mod cli_skill;
pub mod cli_ui;
pub mod clock;
pub mod commands;
// #3073: saved cut recipes - an operation's settings under a name.
pub mod cut_recipe;
pub mod cutting;
// #7211: the depth a pass bites in the stock ahead, for the power gate.
pub mod cutting_bite;
// #890: which row of a tool's per-material cutting data the document picks.
pub mod chip_pair;
pub mod cutting_rows;
// #6889: the stated machine limits a feeds-and-speeds edit is judged by.
pub mod cutting_limits;
// #891: turning cutting data - CSS ops, working diameter, the suggestion.
pub mod cutting_hole;
pub mod cutting_turn;
pub mod smoothing;
pub use camcraft_motion::drilling;
// #6896: the export writers that the UI and MCP share.
pub mod export_files;
// #7054: the document copy a post runs on off the window's thread.
pub mod document_copy;
pub mod fixture;
pub use camcraft_post::kinematics::turning_chain as fixture_chain;
pub mod fixture_clearance;
// #744: editable spun & extruded fixture profiles + DXF/STEP integration.
pub mod fixture_profile;
// #339 slice 6: the user fixture library file.
pub mod fixture_library;
// #3645: the user tool component library and its sync status.
pub mod component_library;
pub mod step_source;
// #6374: the modeled threads that a STEP import found.
pub mod modeled_threads;
pub mod thread_holes;
pub mod detect_threads_cmd;
pub mod thread_callouts;
pub mod thread_callouts_cmd;
pub mod thread_callout_ops;
pub mod model_source;
pub mod fixture_carried;
// #561: locate the part in a fixture (or the fixture on the part) by mates.
pub mod fixture_clash;
pub mod fixture_housing;
pub mod fixture_locate;
pub mod fixture_stack;
pub mod fixture_struck;
pub mod fixture_turning;
pub mod fixture_view;
// #8305: the machined stock that a fit stands on, and the vise on it.
pub mod held_stock;
pub mod vise_grip;
pub mod seat_check;
pub mod vise;
pub mod vise_fit;
pub mod accessory;
pub mod plate;
pub mod modvise;
pub use camcraft_motion::finishing3d;
pub use camcraft_geometry::geo2d;
pub mod geometry;
pub use camcraft_motion::links;
pub use camcraft_motion::path_picks;
pub use camcraft_motion::load;
pub use camcraft_motion::machining2d;
pub use camcraft_motion::machining3d;
pub use camcraft_motion::multiaxis;
pub use camcraft_motion::turning;
/// #4055: the path kernel, through motion (no direct app edge).
pub use camcraft_motion::pathkernel;
// #6891: the one generation job service of the GUI and MCP.
pub mod jobs;
pub mod logging;
pub mod machine;
// #6885: the ribbon's mode table and the mode-switch findings, one home
// for the UI prompt and MCP `load_machine`.
pub mod machine_modes;
// #25: deviation classes on the machined mesh.
pub mod machined_classes;
pub mod mcp;
// #1945: AI provider endpoints, wire formats, keys and the HTTP client.
pub mod ai;
pub mod model;
pub mod model_group;
// #5985: named pick lists that operations can share.
pub mod shared_geometry;
// #864: models imported coarser than the importer promises.
pub mod model_fidelity;
// #2996: what a model checked at reduced accuracy says.
pub mod fidelity_note;
pub mod mesh_open;
pub mod mesh_solids;
// #3915: the SolidCraft face names of a model's facets.
pub mod source_faces;
// #6594: the B-rep faces and edges behind a STEP model's facets.
pub mod brep_faces;
pub mod model_vouch;
pub mod operation;
pub mod op_time;
mod op_time_memo;
pub mod program_time;
pub mod pick;
pub use camcraft_post::data_dir;
pub use camcraft_post::post;
pub mod path_sig;
pub mod posting;
// #6896 (partial): the post orchestration that `cam.post` and the UI's post
// in the window share; the background post job does not use it yet.
pub mod post_run;
// #5859: the read-back of a posted program as structured findings.
pub mod posting_readback;
// #2070: the user post store and the read-only post preview service.
pub mod post_preview;
pub mod post_store;
pub use camcraft_post::post_library;
// #6239: the line on the old NC file in a post refusal.
pub mod post_refusal_note;
// #6126: a long warning list of a blocked post, grouped.
pub mod post_refusal_groups;
// #2950: the browser's own .mch and .cps files, kept for the session.
pub use camcraft_post::session_files;
// #530: the op-family door at post; #5489: `misfit` flags one op.
pub mod posting_family;
// #6372: the program Z of a world Z, for the playback readout.
pub mod posting_program_z;
/// Which spindle a lathe post turns for a section, and the door that
/// keeps a milling operation off the work spindle (#1190).
pub mod lathe_voice;
// #2218: simulate and verify an external NC program (camcraft-gcode).
pub mod nc_sim;
// #155: standalone Pause / Home entries in the operation list.
pub mod program_entry;
// #3012: pattern folders - linear and grid copies of member operations.
pub mod pattern_folder;
pub use camcraft_motion::plasma;
// #1883: the waterjet profile and the 2D sheet kernel it shares.
pub use camcraft_motion::{sheet, waterjet};
// #4081: the laser profile generator (the waterjet's laws, its own voice).
pub use camcraft_motion::laser;
// #4587: the center punch generator (marks at circle centres).
pub use camcraft_motion::sheet::punch as center_punch;
pub use camcraft_motion::wire_edm;
pub use camcraft_motion::probing;
// #541: sinker EDM burn to depth.
pub use camcraft_motion::sinker;
// #543: sinker rough and finish with undersize.
pub use camcraft_motion::sinker_undersize;
// #547: electrode generation from part faces.
pub use camcraft_motion::sinker_cavity;
pub use camcraft_motion::sinker_electrode;
pub use camcraft_motion::sinker_wear;
// #544: sinker EDM orbit patterns.
pub use camcraft_motion::sinker_orbit;
// #545: sinker EDM side burning.
pub use camcraft_motion::sinker_side;
// #3333: the start and exit picks of the sinker kinds.
pub use camcraft_motion::sinker_picks;
pub mod project;
// #35: pocket and slot recognition on the model's faces.
pub mod recognize;
// #182: the CPU rasteriser behind the MCP stock render.
pub mod raster;
// #877: the theme and colour-vision mode, kept per user (not per project).
pub mod prefs;
mod prefs_setups;
mod prefs_library;
// #3812: the external MCP servers of prefs.json.
mod prefs_mcp;
// #7558: the mouse wheel settings of prefs.json.
mod prefs_wheel;
// #7947: the serde layout of prefs.json, split from prefs.rs.
mod prefs_disk;
// #2428: startup update check against GitHub Releases (native only for HTTP).
pub mod update_check;
pub mod recent;
// #7552: the last open project, recorded for the next start.
pub mod reopen;
pub mod rest;
pub mod ribbon;
pub mod rotary_stack;
// #3592: a setup's trunnion pivot and work datum.
pub mod setup_trunnion;
// #2772 parts 1-2: the stated rotation-axis resolver (the op's own
// direction, else the machine's stated rotary line, through the WCS).
pub mod rotary_stated;
pub mod schema;
pub mod script;
pub mod selection;
// #6892: the document session (world, history, path, stamp, revision).
pub mod session;
// #1862: DXF profiles placed on a setup's stock, and the virtual model reference.
pub use camcraft_geometry::sketch_data;
// #4581: layer moves and part splits of a sketch.
pub use camcraft_geometry::sketch_edit;
// #3194: shapes stated by their dimensions, compiled to sketch outlines.
pub use camcraft_geometry::sketch_recipe;
// #1863: the DXF primitives a sketch's data holds, for the viewport's drawing.
pub use camcraft_geometry::dxf;
// #5146: the drawing types the sketch and profile code holds, for app and ui callers.
pub use camcraft_geometry::drawing;
pub mod sketch;
// #4476: hole patterns on the stock - the door of MCP and the Stock page.
pub mod hole_pattern_op;
mod sketch_bounds;
pub mod sketch_model;
pub mod setup;
pub mod setup_offsets;
// #326: the part's alignment per setup.
pub mod setup_align;
// #343: each setup's own machine and post, and the one-mount law.
pub mod setup_mount;
// #6542: where a setup's post came from (machine, user or default).
pub mod post_source;
// #2410: the router options that a machine kind offers (UI and MCP).
pub mod router_offer;
// #870: the WCS origin said in words ("top of stock, front-left corner").
pub mod setup_origin;
// #316: transforms between setups and the setup-relative link.
pub mod setup_relative;
// #1510: a tilted milling WCS is refused at generation.
pub mod setup_wcs_tilt;
// #1720, #1649: a flipped WCS axis is stored; the post mirrors X/Y and refuses the rest.
pub mod setup_wcs_flip;
pub mod setup_post_options;
// #1031: a setup's workholding (chuck/collet) rpm limit.
pub mod setup_workholding;
// #3070: the guided sheet job - stock, Z zero, allowance, clamp plane.
pub mod sheet_job;
pub mod sheet_report;
// #3406: part-in-spindle mode on a mill - lathe tools on the table.
pub mod part_in_spindle;
pub mod setup_sheet;
// #320: a setup's stock source - its own, or what the setup before leaves.
pub mod setup_stock;
// #8438: the box a stock corner is read from (material left, not the raw block).
pub mod stock_corner;
// #8078: an own stock that is a copy, and that its source stock outgrew.
pub mod setup_stock_copy;
// #406: the incoming stock's sheet for the viewport.
pub mod setup_stock_view;
// #406 (hand check of #519): the incoming stock closed into a block.
pub mod setup_stock_shell;
// #606: the pivot of a typed part-alignment turn.
pub mod setup_turn;
pub use camcraft_sim::solid_rest;
pub use camcraft_sim::sim;
pub use camcraft_geometry::geometry::stock;
pub mod stock_sim;
// #1094: the model that is only the stock's source is not the part.
pub mod stock_source;
pub mod stock_material;
// #1538: fit-to-models measures the parts, never the fixtures.
pub mod stock_fit;
// #1094: the geometry fingerprint a raw-stock-only mark is checked by.
pub mod stock_print;
pub mod sim_job;
pub mod stock_export;
// #561: a square stock keeps its allowance round a located part.
pub mod stock_follow;
pub mod stock_play;
pub mod stock_play_worker;
// #1666: the radius the stock sweeps about the lathe's spindle axis.
pub mod stock_turn;
pub mod stock_view;
pub mod tool_library;
pub mod tool_picker_inputs;
pub mod tool_table;
pub mod tool_list;
pub mod tool_list_export;
pub mod tool_holder_read;
// #221: the number a tool posts as, and the clash law.
pub mod tool_numbers;
mod tool_reservations;
pub use camcraft_tools::tools;
// #894: the thread mills' form constants, sanity law and pitch door.
pub use camcraft_tools::thread_mill;
// #5564: clean-room ISO metric and ASME B1.1 unified screw-thread library.
pub use camcraft_tools::thread_library;
// #1444: the undercut cutters' record law and profile.
pub use camcraft_tools::undercut;
// #630: the lathe tool orientation code (LinuxCNC 1-9) and its control point.
pub use camcraft_tools::orientation;
pub use camcraft_tools::catalog_fields;
pub use camcraft_tools::cutting_rows as tool_cutting_rows;
// #6889: the pure cutting formulas (rpm, feed) and their inverses (Vc, fz).
pub use camcraft_tools::cutting as tool_cutting;
pub use camcraft_tools::cutting_inverse as tool_cutting_inverse;
pub use camcraft_tools::turning_data;
pub use camcraft_tools::waterjet as waterjet_tools;
// #4081: the laser head's constructor and door.
pub use camcraft_tools::laser as laser_tools;
// #1521: a torch's cut-data recipe per material and plate thickness.
pub use camcraft_tools::plasma_cut as plasma_cut_tools;
pub use camcraft_tools::wire as wire_tools;
// #93: the drawn spun profile of a milling holder.
pub use camcraft_tools::spun;
// #743 part 2: STEP/SpunProfile <-> DXF half-profile conversion.
pub mod tool_profile_dxf;
// #93 slice 2: the drawn cutter law, and the tool's stored drawn cutter.
pub use camcraft_tools::cutter_profile;
// #93 slice 3: the drawn cutter carried onto new numbers, and its neck.
pub use camcraft_tools::cutter_fit;
pub mod tool_cutter;
// #793: the built-in taper holder library.
pub use camcraft_tools::holder_library;
// #368: a tool's modelled body and the reads the judging laws take from it.
pub mod tool_body;
// #3644: the document component table and each tool's component stack.
pub mod tool_assembly;
// #4339: the plan that converts standalone tools to component stacks.
pub mod tool_convert;
// #3644: the records the table holds, for the callers outside this crate.
pub use camcraft_tools::{component, component_geometry, connection_code};
// #3898: the fit queries and the records a component is built from, for the
// tool library window (the UI reaches the tools crate through app only);
// `milling_cutter` for a row's #3646 cutter facts, `lathe_assembly` for its
// #4278 lathe body.
pub use camcraft_tools::{component_fit, frame, indexable_catalog, insert_iso1832, insert_seat, lathe_assembly, milling_cutter};
// #371: the editor's placement preview and picks, the sim's posed body.
pub mod tool_body_view;
// #369: lathe-held tool bodies (the turning tool frame).
pub mod tool_body_lathe;
// #369/#396: the turning tool frame and the insert zone, for the UI.
pub use camcraft_tools::{lathe_holder, lathe_insert_zone};
// #361: the one door a body file is read through; the lathe placement reads.
pub mod tool_body_file;
pub mod tool_body_lathe_view;
// #361 / #1040: modular multi-piece tool bodies assembled by ISO 13399 CSYS.
pub mod tool_body_assembly;
// #743: the simulated tool as the collision laws read it, revolved.
pub mod sim_tool_body;
// #4266: the sim playback's machine-frame view - the math lives in
// camcraft-sim (pure vectors, no document concern); `app` re-exports it
// for the UI ("app holds the document, nothing else").
pub use camcraft_sim::machine_view as sim_machine_view;
// #1038: a lathe-held body drawn as modelled in the holder law's frame.
pub mod sim_lathe_body;
// #6895: test documents for the crates above app (feature `testkit`).
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
pub mod request;
pub mod units;
pub use camcraft_sim::verify;
// #645: the viewport view preferences (#727's name toggle), per user.
pub mod view;
// #261: the moves a cached path's warnings name.
pub mod warned_moves;
pub mod world;
