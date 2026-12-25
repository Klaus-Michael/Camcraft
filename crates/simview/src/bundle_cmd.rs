//! `camcraft-sim --bundle <dir>`: load and validate an open
//! `camcraft.sim-bundle.v1` directory headless, print its provenance JSON,
//! and refuse to exit 0 when fixtures are missing, incomplete, or non-closed.
//! Provenance: our own command line over `camcraft_sim::sim_bundle`.

use std::path::Path;

use camcraft_sim::sim_bundle::load_bundle;

use crate::{die, EXIT_NOT_JUDGED, EXIT_OK};

const USAGE: &str = "\
camcraft-sim --bundle <dir> - load an open camcraft.sim-bundle.v1 directory

USAGE:
    camcraft-sim --bundle <dir>

Loads setup.json, tools.json, part.stl, stock.stl (or analytic_stock),
workholding/*.stl, and toolpath references in millimeters, builds closed
FixtureMesh indices (with explicit AABB fallback on MeshError), and prints
one JSON provenance summary on stdout.

A bundle may state its toolpath as sim_bundle.plan (the planned paths, in the
setup frame) with no program.nc and no motion.json.gz. This command loads a
bundle and judges no move: exit 0 says nothing about any toolpath. To judge a
program against a sim job: camcraft-sim check <file.nc> --job <directory>.

EXIT:
    0  valid bundle loaded, all declared workholding meshes closed and complete
    1  bad input (missing/malformed bundle, unsupported units, unsafe path,
       corrupt STL, or collision_free_claim=true without complete closed fixtures)
    3  valid bundle loaded, fixtures missing, incomplete, or on AABB fallback
";

/// Run the `--bundle <dir>` loader (with `--bundle` as `args[0]`).
#[must_use]
pub fn run(args: &[String]) -> u8 {
    match args {
        [flag, dir] if flag == "--bundle" => {
            if dir == "-h" || dir == "--help" {
                print!("{USAGE}");
                return EXIT_OK;
            }
            match load_bundle(Path::new(dir)) {
                Ok(bundle) => {
                    println!("{}", bundle.summary_json());
                    if bundle.provenance.fixtures_ready_for_mesh_collision {
                        EXIT_OK
                    } else {
                        EXIT_NOT_JUDGED
                    }
                }
                Err(err) => die(&err.to_string()),
            }
        }
        [flag] if flag == "--bundle" => die("--bundle needs a directory path (try --help)"),
        _ => die("usage: camcraft-sim --bundle <dir> (try --help)"),
    }
}
