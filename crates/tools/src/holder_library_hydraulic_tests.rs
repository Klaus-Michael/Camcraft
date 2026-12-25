//! #3919 slice 9: the HSK-A63 hydraulic expansion chucks match the
//! catalogue rows recorded in docs/decisions/3919-standard-holders-9.md,
//! list before every shrink-fit entry, get one grouped picker row, draw
//! one straight body, and leave every earlier entry as it was.

use super::super::{find, library, picker_rows, resolve, HolderEntry, PickerRow};
use super::*;

/// The maker's pages, article by article, as read from each page on
/// 4 Dec 2026 (not from the library's table): article number, clamping
/// diameter D1, tool-side D2, external diameter D, gauge length A (mm).
const PAGES: [(&str, f64, f64, f64, f64); 10] = [
    ("307502 6", 6.0, 21.0, 27.0, 80.0),
    ("307502 8", 8.0, 21.0, 27.0, 80.0),
    ("307502 10", 10.0, 24.0, 32.0, 85.0),
    ("307502 12", 12.0, 24.0, 32.0, 90.0),
    ("307502 14", 14.0, 27.0, 34.0, 90.0),
    ("307502 16", 16.0, 27.0, 34.0, 95.0),
    ("307502 18", 18.0, 33.0, 42.0, 95.0),
    ("307502 20", 20.0, 33.0, 42.0, 100.0),
    ("307502 25", 25.0, 44.0, 52.5, 115.0),
    ("307502 32", 32.0, 44.0, 52.5, 120.0),
];

fn rows() -> Vec<HolderEntry> {
    library().into_iter().filter(|e| matches!(e.clamp, Clamp::Hydraulic { .. })).collect()
}

/// Each library row is the page of its article: name, bore, d2, D, A.
#[test]
fn the_hsk_a63_hydraulic_rows_match_the_recorded_pages() {
    let got = rows();
    assert_eq!(got.len(), PAGES.len());
    for (e, &(article, d1, d2, d, a)) in got.iter().zip(&PAGES) {
        assert_eq!(e.name(), format!("HSK-A63 Hydraulic {d1} mm"), "{article}");
        assert_eq!(e.taper.map(|t| t.name), Some("HSK-A63"), "{article}");
        assert_eq!(e.clamp, Clamp::Hydraulic { bore: d1, nose_d: d2, body_d: d }, "{article}");
        assert_eq!(e.gauge_len, a, "{article}");
        // The gauge length holds the flange and the minimum body.
        assert!(e.min_gauge() <= e.gauge_len, "{article}");
        assert!(e.fits_shank(d1).is_ok() && e.fits_shank(d1 + 0.5).is_err(), "{article}");
    }
}

/// The entries sit after the CAT30 holders and before the first
/// shrink-fit entry; every other entry is as before this slice (the
/// library had 463 entries, 38 of them the slice 8 tail).
#[test]
fn the_hsk_a63_hydraulic_entries_are_listed_and_no_earlier_entry_moves() {
    let lib = library();
    let first = lib.iter().position(|e| matches!(e.clamp, Clamp::Hydraulic { .. })).expect("hydraulic entries");
    assert_eq!(lib.len(), 463 + 10 + 30 + 24);
    assert!(lib[first..first + 10].iter().all(|e| matches!(e.clamp, Clamp::Hydraulic { .. })));
    assert!(lib[..first].iter().all(|e| !matches!(e.clamp, Clamp::Shrink { .. } | Clamp::Hydraulic { .. })));
    assert_eq!(lib[first - 1].taper.map(|t| t.name), Some("CAT30"));
    assert!(matches!(lib[first + 10].clamp, Clamp::Shrink { .. }));
    // The slice 8 tail is still the last 38 entries before the drill chucks.
    let tail: Vec<String> = lib[..473].iter().rev().take(38).rev().map(HolderEntry::name).collect();
    assert_eq!(tail.first().map(String::as_str), Some("HSK-A100 Shrink 6 mm"));
    assert_eq!(tail.last().map(String::as_str), Some("HSK-A40 Shrink 16 mm"));
    // Spot rows that existed before, written out.
    assert!(find("HSK-A63 ER32").is_ok() && find("HSK-A63 Shrink 12 mm").is_ok() && find("BT40 Weldon 12 mm").is_ok());
    let shrink = find("HSK-A63 Shrink 12 mm").expect("an entry");
    assert_eq!(shrink.clamp, Clamp::Shrink { bore: 12.0, nose_d: 24.0, body_d: 32.0 });
    assert_eq!(shrink.gauge_len, 70.0);
    // One grouped picker row, after the CAT30 rows and before the
    // shrink-fit rows.
    let rows = picker_rows();
    let at = rows.iter().position(|r| matches!(r, PickerRow::Hydraulic { .. })).expect("a hydraulic row");
    let PickerRow::Hydraulic { taper, bores } = &rows[at] else { panic!("a hydraulic row") };
    assert_eq!(taper.name, "HSK-A63");
    assert_eq!(*bores, PAGES.map(|p| p.1).to_vec());
    assert_eq!(rows[at].name(), "HSK-A63 Hydraulic");
    assert_eq!(rows.iter().filter(|r| matches!(r, PickerRow::Hydraulic { .. })).count(), 1);
    assert!(rows[..at].iter().all(|r| !matches!(r, PickerRow::Shrink { .. })));
    assert_eq!(resolve("hsk-a63 hydraulic", 12.0), find("HSK-A63 Hydraulic 12 mm"));
    let err = resolve("HSK-A63 Hydraulic", 7.0).expect_err("no 7 mm bore");
    assert!(err.to_string().contains("HSK-A63 Hydraulic bore"), "{err}");
    assert!(resolve("BT40 Hydraulic", 12.0).is_err());
}

/// HSK-A63 Hydraulic 12 mm at its 90 default, point by point: one
/// straight body of D 32 plus the margin from the nose face, then the
/// 45-degree flare up to the 26 mm collar of the Ø63 flange.
#[test]
fn the_hsk_a63_hydraulic_outline_is_one_straight_body() {
    assert!((HYDRAULIC_MARGIN - 2.0).abs() < 1e-9, "HYDRAULIC_MARGIN must be 2.0 mm, got {HYDRAULIC_MARGIN}");
    let e = find("HSK-A63 Hydraulic 12 mm").expect("an entry");
    assert!((e.body_r() - 18.0).abs() < 1e-9, "HSK-A63 Hydraulic 12 mm body_r must be 18.0 mm, got {}", e.body_r());
    let (nose, gauge) = (30.0, 120.0);
    let got: Vec<(f64, f64)> = e.points(nose, gauge - nose).expect("draws").iter().map(|p| (p.z, p.r)).collect();
    let (br, fr, front) = (18.0, 31.5, gauge - 26.0);
    let want = [(nose, 0.0), (nose, br), (front - (fr - br), br), (front, fr), (gauge, fr), (gauge, 0.0)];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g.0 - w.0).abs() < 1e-9 && (g.1 - w.1).abs() < 1e-9, "{got:?}");
    }
    // Never smaller than the maker's steel: the tool-side D2 and the body
    // D are inside the drawn radius at the nose face and above.
    for p in rows() {
        let Clamp::Hydraulic { nose_d, body_d, .. } = p.clamp else { continue };
        assert!(p.body_r() >= body_d * 0.5 + HYDRAULIC_MARGIN - 1e-9 && body_d >= nose_d, "{}", p.name());
        let pts = p.points(nose, p.gauge_len).expect("draws");
        assert!(pts.get(1).is_some_and(|q| (q.z - nose).abs() < 1e-9 && q.r >= body_d * 0.5), "{}", p.name());
    }
}
