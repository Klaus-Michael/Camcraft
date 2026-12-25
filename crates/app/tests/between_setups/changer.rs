//! #7128: under One file per setup each output file is its own program,
//! so the machine's changer capacity is judged per file; one combined
//! file still refuses on the combined tool count.
//! Provenance: our own fixtures over our own commands; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SetStock};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::BetweenSetups;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::{choose, post_as, tmp};

#[test]
fn file_per_setup_judges_the_changer_capacity_per_output_file() {
    // #7128: one file per setup writes each file as its own program, so the
    // machine's changer capacity is judged per output file. Nine tools + one
    // + one on the ten-pocket Tormach 770MX post three files; the same
    // program as one combined file still refuses with the combined count,
    // because one file is one program.
    const TOOLS: [&str; 11] = [
        "EM-0200-2FL", "EM-0300-2FL", "EM-0400-2FL", "EM-0600-4FL", "EM-0800-4FL",
        "EM-1000-4FL", "EM-1200-2FL", "Router up-cut 3 mm", "Router down-cut 3 mm",
        "Router compression 3 mm", "Router up-cut 6 mm",
    ];
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Tormach 770MX").expect("machine"),
    );
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    let groups: [&[&str]; 3] = [&TOOLS[0..9], &TOOLS[9..10], &TOOLS[10..11]];
    let mut i = 0usize;
    for (si, tools) in groups.iter().enumerate() {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        if si > 0 {
            let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
            h.execute(&world, stock.expect("setup stock"));
        }
        for tool in tools.iter().copied() {
            let name = format!("Face{}", i + 1);
            let mut tool_def = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
            // The catalog's suggested speeds run above this machine's
            // 10000-rpm spindle max; the test states its own speed, as
            // the rpm refusal tells the user to do (edit_tool).
            tool_def.rpm = 6000.0;
            h.execute(&world, AddTool::new(&world, tool, tool_def).expect("add tool"));
            let params = OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                blend_turns: false, blend_radius: None,
                tilt: None,
                stepover: 2.0, // #8127: the 2 mm mill clears no more in one row
                clearance_z: Height::fixed(25.0),
                cut_z: Height::fixed(19.5 - 0.1 * i as f64),
                top_z: None,
                stepdown: None,
                feed: 1200.0,
                plunge_feed: 300.0,
                climb: true,
                picks: Default::default(),
            };
            h.execute(&world, CreateOperation::new(&world, &name, tool, SrcRef::Stock, params).expect("create"));
            h.execute(&world, GenerateOperation::new(&world, &name).expect("generate"));
            i += 1;
        }
    }
    assert_eq!(i, 11, "eleven tools across three setups");
    choose(&world, &mut h, BetweenSetups::FilePerSetup);
    let dir = tmp("changer-per-file");
    let files = posting::post_mounts(&world, &dir.join("prog.nc")).expect("posts one file per setup");
    assert_eq!(files.len(), 3, "one file per setup");
    let setups: Vec<Vec<String>> = files.iter().map(|f| f.mount.setups.clone()).collect();
    assert_eq!(
        setups,
        vec![vec!["Setup1".to_owned()], vec!["Setup2".to_owned()], vec!["Setup3".to_owned()]],
        "each file holds one setup"
    );
    for f in &files {
        assert!(f.path.exists(), "written: {}", f.path.display());
        assert!(f.posted.program.contains("M30"), "each file ends as a program of its own");
    }
    let _ = std::fs::remove_dir_all(&dir);
    // One combined file is one program: the same eleven tools refuse there.
    choose(&world, &mut h, BetweenSetups::Pause);
    let why = post_as(&world, "Tormach PathPilot", "changer-combined").expect_err("the combined program refuses");
    assert!(why.contains("11 tools") && why.contains("holds 10"), "{why}");
}
