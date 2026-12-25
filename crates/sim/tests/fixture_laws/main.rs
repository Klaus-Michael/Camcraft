//! The `fixture_laws` suite of `camcraft-sim` (#3188): the fixture, chuck and machine-model collision laws on straight, posed and turned moves.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

mod c_axis_fixture;
mod clearance_7223;
mod fixture_arc_sagitta;
mod fixture_mesh;
mod fixture_mesh_column;
mod fixture_mesh_convict;
mod fixture_mesh_posed;
mod fixture_stack_span;
mod lathe_chuck;
mod lathe_chuck_jaws;
mod machine_model;
mod machine_model_origin;
mod machine_model_frame;
mod machine_model_refusals;
mod machine_model_tree_map;
mod posed_band_cylinder;
mod ac_trunnion_chain;
mod posed_fixture;
mod posed_fixture_midpose;
mod sim_bundle;
mod sim_bundle_plan;
mod sim_bundle_tools;
mod turning_chain;
mod undercut_fixture_envelope;
mod urdf_fixture;
mod urdf_load;
mod urdf_read;
mod urdf_refuse_map;
mod urdf_refuse_mesh;
mod urdf_refuse_tree;
mod urdf_refuse_values;
mod urdf_units;
