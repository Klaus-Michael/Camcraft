//! The GPU kernel's parity fixtures (#2627, #2628): the text files that
//! camcraft-sim's `stock_cut_twin::gpu_fixtures` writes, read back into
//! kernel input, the twin layer's hash and the f64 reference.
//! Provenance: this codebase's own fixture format.
use camcraft_gpu::{CutGrid, CutInput, CutItem, CUT_UP};

pub const BALL: &str = include_str!("../fixtures/cut_twin_ball_2627.txt");
pub const FLAT: &str = include_str!("../fixtures/cut_twin_flat_2627.txt");
pub const BALL_ARC: &str = include_str!("../fixtures/cut_twin_ball_arc_2628.txt");
pub const FLAT_ARC: &str = include_str!("../fixtures/cut_twin_flat_arc_2628.txt");
// #2628: the other tools of the twin
pub const TAPER: &str = include_str!("../fixtures/cut_twin_taper_2628.txt");
pub const DRILL: &str = include_str!("../fixtures/cut_twin_drill_2628.txt");
pub const BULL: &str = include_str!("../fixtures/cut_twin_bull_2628.txt");
pub const SHANKED: &str = include_str!("../fixtures/cut_twin_shanked_2628.txt");
// #2628 S4: tilted poses
pub const FLAT_TILTED: &str = include_str!("../fixtures/cut_twin_flat_tilted_2628.txt");
pub const BULL_TILTED: &str = include_str!("../fixtures/cut_twin_bull_tilted_2628.txt");
pub const SHANKED_TILTED: &str = include_str!("../fixtures/cut_twin_shanked_tilted_2628.txt");
// #2628: the dovetail head, rounded and sharp
pub const DOVE: &str = include_str!("../fixtures/cut_twin_dove_2628.txt");
pub const DOVE_SHARP: &str = include_str!("../fixtures/cut_twin_dove_sharp_2628.txt");
// #2628: turning on the +X spindle
pub const LATHE_NOSE: &str = include_str!("../fixtures/cut_twin_lathe_nose_2628.txt");
pub const LATHE_BLADE: &str = include_str!("../fixtures/cut_twin_lathe_blade_2628.txt");
pub const LATHE_THREAD: &str = include_str!("../fixtures/cut_twin_lathe_thread_2628.txt");

/// Every fixture, with whether its chords stand for arcs (#2628).
pub const FIXTURES: [(&str, &str, bool); 16] = [
    (BALL, "ball", false),
    (FLAT, "flat", false),
    (BALL_ARC, "ball arc", true),
    (FLAT_ARC, "flat arc", true),
    (TAPER, "taper", false),
    (DRILL, "drill", false),
    (BULL, "bull", false),
    (SHANKED, "shanked", false),
    (FLAT_TILTED, "flat tilted", false),
    (BULL_TILTED, "bull tilted", false),
    (SHANKED_TILTED, "shanked tilted", false),
    (DOVE, "dovetail", false),
    (DOVE_SHARP, "dovetail sharp", false),
    (LATHE_NOSE, "lathe nose", false),
    (LATHE_BLADE, "lathe blade", false),
    (LATHE_THREAD, "lathe thread", false),
];

pub struct Fixture {
    pub input: CutInput,
    /// FNV-1a 64 of the sim twin's layer bits.
    pub twin: u64,
    pub reference: Vec<f32>,
}

pub fn fnv(layer: &[f32]) -> u64 {
    layer.iter().flat_map(|v| v.to_bits().to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub fn hex(t: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(t, 16).unwrap_or_else(|_| panic!("bad hex {t}")))
}

pub fn int<T: std::str::FromStr>(t: &str) -> T {
    t.parse().unwrap_or_else(|_| panic!("bad number {t}"))
}

pub fn fixture(text: &str) -> Fixture {
    let mut grid = None;
    let mut items = Vec::new();
    let mut tex = Vec::new();
    let mut twin = None;
    let mut slot = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let t: Vec<&str> = line.split_whitespace().collect();
        match t[0] {
            "grid" => grid = Some(CutGrid { dims: [int(t[1]), int(t[2]), int(t[3])], cell: hex(t[4]), cap: hex(t[5]) }),
            "item" => items.push(CutItem {
                a: [hex(t[1]), hex(t[2]), hex(t[3])],
                b: [hex(t[4]), hex(t[5]), hex(t[6])],
                r: hex(t[7]),
                flank: hex(t[8]),
                margin: hex(t[9]),
                kind: int(t[10]),
                base: [int(t[11]), int(t[12]), int(t[13])],
                lo: [int(t[14]), int(t[15]), int(t[16])],
                hi: [int(t[17]), int(t[18]), int(t[19])],
                cot: hex(t[20]),
                corner: hex(t[21]),
                shank: hex(t[22]),
                // #2628 S4: the axis, on tilted items only
                axis: if t.len() > 25 { [hex(t[23]), hex(t[24]), hex(t[25])] } else { CUT_UP },
                // #2628: a turning item's hull count and vertices
                hull_n: if t.len() > 26 { int(t[26]) } else { 0 },
                hull: std::array::from_fn(|i| match (t.get(27 + 2 * i), t.get(28 + 2 * i)) {
                    (Some(x), Some(y)) => [hex(x), hex(y)],
                    _ => [0.0; 2],
                }),
            }),
            "twin" => twin = Some(u64::from_str_radix(t[1], 16).unwrap_or_else(|_| panic!("bad hash {line}"))),
            "t" => {
                slot += int::<usize>(t[1]);
                tex.push((slot, hex(t[2])));
            }
            _ => panic!("unknown fixture line: {line}"),
        }
    }
    let grid = grid.expect("the fixture has a grid line");
    let n = grid.texels().expect("the fixture grid is good");
    let mut reference = vec![-4.0 * grid.cap; n];
    for (s, w) in tex {
        reference[s] = w;
    }
    Fixture { input: CutInput { grid, items }, twin: twin.expect("the fixture has a twin line"), reference }
}
