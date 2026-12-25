//! #3919 slice 8: the shrink-fit chucks on HSK-A100, HSK-A50, HSK-A80
//! and HSK-A40 match the short series recorded in
//! docs/decisions/3919-standard-holders-8.md, list after every other
//! shrink-fit taper, and draw the shared DIN 69882-8 envelope.

use super::super::{find, library, picker_rows, resolve, HolderEntry, PickerRow};
use super::*;

/// The new tapers, in the library's order.
const NEW: [&str; 4] = ["HSK-A100", "HSK-A50", "HSK-A80", "HSK-A40"];

/// The recorded short series (mm): bore, length A (the default gauge).
fn recorded(taper: &str) -> &'static [(f64, f64)] {
    const A100: [(f64, f64); 10] =
        [(6.0, 85.0), (8.0, 85.0), (10.0, 90.0), (12.0, 95.0), (14.0, 95.0), (16.0, 100.0), (18.0, 100.0), (20.0, 105.0), (25.0, 115.0), (32.0, 120.0)];
    const A50: [(f64, f64); 9] = [(3.0, 60.0), (4.0, 60.0), (5.0, 60.0), (6.0, 80.0), (8.0, 80.0), (10.0, 85.0), (12.0, 90.0), (14.0, 90.0), (16.0, 95.0)];
    const A40: [(f64, f64); 9] = [(3.0, 60.0), (4.0, 60.0), (5.0, 60.0), (6.0, 80.0), (8.0, 80.0), (10.0, 80.0), (12.0, 90.0), (14.0, 90.0), (16.0, 90.0)];
    match taper {
        "HSK-A100" | "HSK-A80" => &A100,
        "HSK-A50" => &A50,
        _ => &A40,
    }
}

/// The DIN 69882-8 nose (d2) and body (d3) of each bore, as the maker's
/// pages for these tapers state them (decision file).
fn din(bore: f64) -> (f64, f64) {
    match bore {
        b if b < 3.5 => (11.0, 15.0),
        b if b < 4.5 => (14.0, 22.0),
        b if b < 5.5 => (16.0, 22.0),
        b if b < 9.0 => (21.0, 27.0),
        b if b < 13.0 => (24.0, 32.0),
        b if b < 17.0 => (27.0, 34.0),
        b if b < 21.0 => (33.0, 42.0),
        _ => (44.0, 53.0),
    }
}

fn shrink_rows(taper: &str) -> Vec<(String, (f64, f64, f64, f64))> {
    library()
        .into_iter()
        .filter(|e| e.taper.is_some_and(|t| t.name == taper))
        .filter_map(|e| match e.clamp {
            Clamp::Shrink { bore, nose_d, body_d } => Some((e.name(), (bore, nose_d, body_d, e.gauge_len))),
            _ => None,
        })
        .collect()
}

/// Each new taper's shrink-fit entries are the recorded series, row by
/// row: name, bore, nose d2, body d3 and length A.
#[test]
fn the_hsk_a100_a50_a80_and_a40_shrink_rows_match_the_recorded_table() {
    for t in NEW {
        let got = shrink_rows(t);
        let want = recorded(t);
        assert_eq!(got.len(), want.len(), "{t}");
        for ((name, row), &(bore, gauge)) in got.iter().zip(want) {
            let (nose_d, body_d) = din(bore);
            assert_eq!(*name, format!("{t} Shrink {bore} mm"));
            assert_eq!(*row, (bore, nose_d, body_d, gauge), "{name}");
        }
    }
    // Spot checks against the maker's pages, written out.
    let row = |n: &str| {
        let e = find(n).expect("a library entry");
        let Clamp::Shrink { bore, nose_d, body_d } = e.clamp else { panic!("{n} is a shrink-fit chuck") };
        (bore, nose_d, body_d, e.gauge_len)
    };
    assert_eq!(row("HSK-A100 Shrink 14 mm"), (14.0, 27.0, 34.0, 95.0));
    assert_eq!(row("HSK-A100 Shrink 32 mm"), (32.0, 44.0, 53.0, 120.0));
    assert_eq!(row("HSK-A80 Shrink 6 mm"), (6.0, 21.0, 27.0, 85.0));
    assert_eq!(row("HSK-A50 Shrink 10 mm"), (10.0, 24.0, 32.0, 85.0));
    assert_eq!(row("HSK-A40 Shrink 16 mm"), (16.0, 27.0, 34.0, 90.0));
}

/// The four tapers list their shrink-fit entries after SK50's, at the
/// end of the original shrink series, before the SF32 extension.
#[test]
fn the_hsk_a100_a50_a80_and_a40_shrink_entries_are_listed() {
    let lib: Vec<_> = library().into_iter().take_while(|e| !matches!(e.clamp, Clamp::DrillChuck { .. })).collect();
    let tail: Vec<String> = lib.iter().rev().take(38).rev().map(HolderEntry::name).collect();
    assert_eq!(tail.first().map(String::as_str), Some("HSK-A100 Shrink 6 mm"));
    assert_eq!(tail.last().map(String::as_str), Some("HSK-A40 Shrink 16 mm"));
    let sk50 = lib.iter().rposition(|e| e.taper.is_some_and(|t| t.name == "SK50")).expect("SK50 entries");
    assert_eq!(lib.len() - 1 - sk50, 38);
    for e in lib.iter().filter(|e| e.taper.is_some_and(|t| NEW.contains(&t.name)) && matches!(e.clamp, Clamp::Shrink { .. })) {
        assert!(e.min_gauge() <= e.gauge_len, "{}", e.name());
    }
    let rows: Vec<String> = picker_rows().into_iter().filter(|r| matches!(r, PickerRow::Shrink { .. })).map(|r| r.name()).collect();
    let n = rows.len();
    assert!(n >= 5);
    assert_eq!(rows[n - 1], "SF32 Shrink");
    assert_eq!(rows[n - 5..n - 1], NEW.map(|t| format!("{t} Shrink")));
    assert_eq!(resolve("hsk-a50 shrink", 12.0), find("HSK-A50 Shrink 12 mm"));
    let err = resolve("HSK-A40 Shrink", 20.0).expect_err("no 20 mm bore on HSK-A40");
    assert!(err.to_string().contains("HSK-A40 Shrink bore"), "{err}");
}

/// HSK-A100 Shrink 32 mm at its 120 default, point by point: the cone
/// from the nose face (Ø44 + margin) to the body (Ø53 + margin), the body
/// up to the flare from the collar's tool-side face (29 below the gauge
/// line), the Ø100 collar up to the gauge line (no standoff). HSK-A40
/// Shrink 16 mm at its 90 default: the Ø34 body plus margin stands 1
/// inside the Ø40 collar, so the flare is 1 long.
#[test]
fn the_hsk_a100_and_a40_shrink_outlines_are_the_table() {
    let zr = |n: &str, nose: f64, g: f64| -> Vec<(f64, f64)> {
        find(n).expect("a library entry").points(nose, g).expect("draws").iter().map(|p| (p.z, p.r)).collect()
    };
    let close = |a: &[(f64, f64)], b: &[(f64, f64)]| {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9)
    };
    let (nose, gauge) = (30.0, 150.0);
    let (r0, br, fr, front) = (22.0 + SHRINK_MARGIN, 26.5 + SHRINK_MARGIN, 50.0, gauge - 29.0);
    let zc = nose + (br - r0) / SHRINK_TAPER;
    let foot = front - (fr - br);
    assert!(zc < foot);
    let want = [(nose, 0.0), (nose, r0), (zc, br), (foot, br), (front, fr), (gauge, fr), (gauge, 0.0)];
    let got = zr("HSK-A100 Shrink 32 mm", nose, gauge - nose);
    assert!(close(&got, &want), "{got:?}");

    let (nose, gauge) = (30.0, 120.0);
    let (r0, br, fr, front) = (13.5 + SHRINK_MARGIN, 17.0 + SHRINK_MARGIN, 20.0, gauge - 20.0);
    let zc = nose + (br - r0) / SHRINK_TAPER;
    let foot = front - (fr - br);
    assert!(zc < foot && (foot - (front - 1.0)).abs() < 1e-9);
    let want = [(nose, 0.0), (nose, r0), (zc, br), (foot, br), (front, fr), (gauge, fr), (gauge, 0.0)];
    let got = zr("HSK-A40 Shrink 16 mm", nose, gauge - nose);
    assert!(close(&got, &want), "{got:?}");
}
