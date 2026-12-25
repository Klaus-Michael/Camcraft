//! The GPU kernel's parity fixtures (#2627, #2628): each fixture is the
//! twin's kernel items and layers for one tool and program, checked
//! here against the twin and read by `camcraft-gpu`'s `cut_parity`
//! (`CAMCRAFT_BLESS=1` writes them again).
//! Provenance: this codebase's own f32 twin and f64 field cut.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin_work.
use super::lathe;
use super::*;
use camcraft_sim::stock_sim::KIND_LATHE;

/// The text of the GPU kernel's parity fixture (#2627): the kernel
/// items of the twin, the twin's layer and the f64 layer, as f32 bit
/// patterns, sparse (only texels off the `-4 cap` floor).
fn gpu_fixture(tool: SdfTool, name: &str, moves: &[Move], what: &str) -> String {
    let (want, meta) = reference(&tool, moves);
    let work = twin_work(moves, &tool, &meta).expect("the work list");
    let items = twin_items(&work, &meta).expect("the kernel items");
    let twin = run_twin(&work, &meta).expect("the twin cuts");
    let h = |v: f32| format!("{:08x}", v.to_bits());
    // FNV-1a over the twin layer's bits, in slot order
    let fnv = twin.iter().flat_map(|v| v.to_bits().to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let mut s = format!(
        "# {name}: the f32 cut twin (#2626) on the block and {what}\n\
         # of crates/sim/tests/stock_engines/stock_cut_twin/gpu_fixtures.rs, for the GPU kernel parity of #2627.\n\
         # Written by the_gpu_kernel_fixtures_match_the_twin; CAMCRAFT_BLESS=1 writes it again.\n\
         # f32 values are hex bit patterns. grid: dims cell cap. item: a b r flank margin\n\
         # kind base lo hi cot corner shank. twin: FNV-1a 64 of the twin layer's bits\n\
         # (slot order, LE).\n\
         # t: slot step from the last t line, f64 reference (texels off the floor).\n"
    );
    let [dx, dy, dz] = meta.dims;
    s += &format!("grid {dx} {dy} {dz} {} {}\n", h(meta.cell as f32), h(meta.cap as f32));
    for it in &items {
        let t = &it.tile;
        let v3 = |p: [f32; 3]| format!("{} {} {}", h(p[0]), h(p[1]), h(p[2]));
        let i3 = |p: [i64; 3]| format!("{} {} {}", p[0], p[1], p[2]);
        s += &format!(
            "item {} {} {} {} {} {} {} {} {} {} {} {}\n",
            v3(t.a),
            v3(t.b),
            h(t.r),
            h(t.flank),
            h(t.margin),
            t.kind,
            i3(it.base.map(i64::from)),
            i3(it.lo.map(i64::from)),
            i3(it.hi.map(i64::from)),
            h(t.cot),
            h(t.corner),
            h(t.shank),
        );
        // #2628 S4: a tilted item carries its axis after the shank (three
        // more hex fields); upright lines stay
        // as they were
        if t.axis != UP32 || t.kind == KIND_LATHE {
            s.pop();
            s += &format!(" {}\n", v3(t.axis));
        }
        // #2628: a turning item then carries its hull count and vertices
        if t.kind == KIND_LATHE {
            s.pop();
            let verts: Vec<String> = t.hull[..t.hull_n as usize].iter().map(|v| format!("{} {}", h(v[0]), h(v[1]))).collect();
            s += &format!(" {} {}\n", t.hull_n, verts.join(" "));
        }
    }
    s += &format!("twin {fnv:016x}\n");
    let floor = (-4.0 * meta.cap) as f32;
    let mut last = 0;
    for (n, w) in want.iter().enumerate() {
        if w.to_bits() != floor.to_bits() {
            s += &format!("t {} {}\n", n - last, h(*w));
            last = n;
        }
    }
    s
}

/// The fixtures that `crates/gpu/tests/cut_parity.rs` reads are the
/// twin's current output (the `facet_grid_2619` pattern of #2620).
#[test]
fn the_gpu_kernel_fixtures_match_the_twin() {
    // the level feed, the ramp and the plunge: the three flat paths;
    // and the XY arcs of #2628, whose chords carry the arc margin
    let lines = program()[..3].to_vec();
    let arcs = arc_program();
    // the first three moves on three leans (Y, compound, 60 degrees to -X)
    let tilted = super::tilted::tilted_program()[..3].to_vec();
    let turning = lathe::turning(&lathe::x_axis(), [0.0, 0.0, 1.0])[..3].to_vec();
    for (tool, name, moves, what) in [
        (BALL, "cut_twin_ball_2627", &lines, "the first three moves"),
        (FLAT, "cut_twin_flat_2627", &lines, "the first three moves"),
        (BALL, "cut_twin_ball_arc_2628", &arcs, "the four XY arcs of arc_program"),
        (FLAT, "cut_twin_flat_arc_2628", &arcs, "the four XY arcs of arc_program"),
        // #2628: the other tools on the same three lines (the bull's
        // level and plunge closed forms and its ramp's golden section)
        (TAPER, "cut_twin_taper_2628", &lines, "the first three moves"),
        (DRILL, "cut_twin_drill_2628", &lines, "the first three moves"),
        (BULL, "cut_twin_bull_2628", &lines, "the first three moves"),
        (SHANKED, "cut_twin_shanked_2628", &lines, "the first three moves"),
        // #2628 S4: tilted poses - the general profile, the flat's and
        // the bull's golden section off +Z, the shank along the axis
        (FLAT, "cut_twin_flat_tilted_2628", &tilted, "the first three moves of tilted_program"),
        (BULL, "cut_twin_bull_tilted_2628", &tilted, "the first three moves of tilted_program"),
        (SHANKED, "cut_twin_shanked_tilted_2628", &tilted, "the first three moves of tilted_program"),
        // #2628: the dovetail head, rounded and sharp (golden section on
        // every move, the corner arc and the narrowing flank)
        (super::undercut::DOVE, "cut_twin_dove_2628", &lines, "the first three moves"),
        (super::undercut::DOVE_SHARP, "cut_twin_dove_sharp_2628", &lines, "the first three moves"),
        // #2628: turning on the +X spindle - the nose's bare chord, a
        // blade's and a thread's swept hull
        (lathe::tool(lathe::NOSE), "cut_twin_lathe_nose_2628", &turning, "the three feeds of lathe::turning"),
        (lathe::tool(lathe::BLADE), "cut_twin_lathe_blade_2628", &turning, "the three feeds of lathe::turning"),
        (lathe::tool(lathe::THREAD), "cut_twin_lathe_thread_2628", &turning, "the three feeds of lathe::turning"),
    ] {
        let path = format!("{}/../gpu/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
        let text = gpu_fixture(tool, name, moves, what);
        if std::env::var("CAMCRAFT_BLESS").is_ok_and(|v| v == "1") {
            std::fs::write(&path, &text).expect("write the fixture");
            continue;
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert!(have == text, "{path} is stale or missing; CAMCRAFT_BLESS=1 writes it again");
    }
}
