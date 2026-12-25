//! Integration tests for `camcraft-sim --bundle <dir>`.
//! Every STL mesh and JSON manifest is synthetic and invented here.
//!
//! Gate map: covers simview::bundle_cmd, sim::sim_bundle.
//!
//! Provenance: public binary STL and JSON `camcraft.sim-bundle.v1` layout.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn run_bundle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_camcraft-sim")).args(args).output().expect("spawn")
}

fn fresh_dir(tag: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cc-simview-bundle-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn box_stl(lo: [f32; 3], hi: [f32; 3], drop_last: bool) -> Vec<u8> {
    let c = |i: usize| -> [f32; 3] {
        [
            if i & 1 == 1 { hi[0] } else { lo[0] },
            if i & 2 == 2 { hi[1] } else { lo[1] },
            if i & 4 == 4 { hi[2] } else { lo[2] },
        ]
    };
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    let mut tris: Vec<[[f32; 3]; 3]> =
        quads.iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]).collect();
    if drop_last {
        tris.pop();
    }
    let mut out = vec![b'b'; 80];
    out.extend_from_slice(&u32::try_from(tris.len()).expect("few").to_le_bytes());
    for t in tris {
        for _ in 0..3 {
            out.extend_from_slice(&0.0f32.to_le_bytes());
        }
        for v in t {
            for x in v {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn write_common(dir: &std::path::Path) -> (usize, usize, usize) {
    let part = box_stl([0.0, 0.0, 0.0], [20.0, 20.0, 10.0], false);
    let stock = box_stl([-2.0, -2.0, -1.0], [22.0, 22.0, 11.0], false);
    let nc = b"%\nG0 X0. Y0. Z20.\nM30\n%\n";
    std::fs::write(dir.join("part.stl"), &part).expect("part");
    std::fs::write(dir.join("stock.stl"), &stock).expect("stock");
    std::fs::write(dir.join("program.nc"), nc).expect("nc");
    std::fs::write(dir.join("tools.json"), r#"{"units":"mm","source_units":"mm","tools":[]}"#).expect("tools");
    (part.len(), stock.len(), nc.len())
}

#[test]
fn bundle_cli_exits_0_for_closed_3_for_missing_or_open_and_1_for_invalid() {
    // Closed complete fixture -> exit 0
    let dir_ok = fresh_dir("ok");
    let (pb, sb, nb) = write_common(&dir_ok);
    std::fs::create_dir_all(dir_ok.join("workholding")).expect("wh dir");
    let jaw = box_stl([-10.0, -15.0, -5.0], [30.0, -3.0, 5.0], false);
    std::fs::write(dir_ok.join("workholding/jaw.stl"), &jaw).expect("jaw");
    let setup_ok = format!(
        r#"{{"units":"mm","source_units":"mm","sim_bundle":{{"schema":"camcraft.sim-bundle.v1","units":"mm","source_units":"mm","part":{{"file":"part.stl","bytes":{pb}}},"stock_source":"mesh","stock":{{"file":"stock.stl","bytes":{sb}}},"workholding":[{{"file":"workholding/jaw.stl","bytes":{},"provenance":"job_setup_fixture"}}],"toolpath":{{"nc":{{"file":"program.nc","bytes":{nb}}}}},"fixture_status":"complete"}}}}"#,
        jaw.len()
    );
    std::fs::write(dir_ok.join("setup.json"), setup_ok).expect("setup");
    let o = run_bundle(&["--bundle", dir_ok.to_str().expect("utf8")]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "stdout={out} stderr={}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("\"fixtures_ready_for_mesh_collision\":true"), "{out}");
    assert!(out.contains("\"collision_free_claim\":false"), "{out}");
    let _ = std::fs::remove_dir_all(&dir_ok);

    // Missing workholding -> exit 3 (not judged, never 0)
    let dir_miss = fresh_dir("miss");
    let (pb, sb, nb) = write_common(&dir_miss);
    let setup_miss = format!(
        r#"{{"units":"mm","source_units":"mm","sim_bundle":{{"schema":"camcraft.sim-bundle.v1","units":"mm","source_units":"mm","part":{{"file":"part.stl","bytes":{pb}}},"stock_source":"mesh","stock":{{"file":"stock.stl","bytes":{sb}}},"workholding":[],"toolpath":{{"nc":{{"file":"program.nc","bytes":{nb}}}}},"fixture_status":"none_defined"}}}}"#
    );
    std::fs::write(dir_miss.join("setup.json"), setup_miss).expect("setup");
    let o = run_bundle(&["--bundle", dir_miss.to_str().expect("utf8")]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(3), "stdout={out} stderr={}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("\"fixtures_ready_for_mesh_collision\":false"), "{out}");
    assert!(out.contains("\"collision_free_claim\":false"), "{out}");
    let _ = std::fs::remove_dir_all(&dir_miss);

    // Open fixture mesh -> exit 3 with explicit aabb_fallback
    let dir_open = fresh_dir("open");
    let (pb, sb, nb) = write_common(&dir_open);
    std::fs::create_dir_all(dir_open.join("workholding")).expect("wh dir");
    let open = box_stl([-10.0, -15.0, -5.0], [30.0, -3.0, 5.0], true);
    std::fs::write(dir_open.join("workholding/open.stl"), &open).expect("open");
    let setup_open = format!(
        r#"{{"units":"mm","source_units":"mm","sim_bundle":{{"schema":"camcraft.sim-bundle.v1","units":"mm","source_units":"mm","part":{{"file":"part.stl","bytes":{pb}}},"stock_source":"mesh","stock":{{"file":"stock.stl","bytes":{sb}}},"workholding":[{{"file":"workholding/open.stl","bytes":{},"provenance":"op_workholding","fallback_reason":"open_mesh"}}],"toolpath":{{"nc":{{"file":"program.nc","bytes":{nb}}}}},"fixture_status":"complete"}}}}"#,
        open.len()
    );
    std::fs::write(dir_open.join("setup.json"), setup_open).expect("setup");
    let o = run_bundle(&["--bundle", dir_open.to_str().expect("utf8")]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(3), "stdout={out} stderr={}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("\"mesh_mode\":\"aabb_fallback\""), "{out}");
    let _ = std::fs::remove_dir_all(&dir_open);

    // Missing directory -> exit 1
    let o = run_bundle(&["--bundle", "no-such-bundle-dir-xyz"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("camcraft-sim: "));
}
