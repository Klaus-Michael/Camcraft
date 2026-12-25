//! Built-in taper and clamp combinations from the tables in holder_library.

use super::{
    BT30, BT40, CAT40, Clamp, ER_SIZES, ErSize, HolderEntry, INCH_BORES, METRIC_BORES, Taper, Bore,
    SF32, SK30, cat30, chuck, din, fifty, hsk, hydraulic, shrink, tts,
};

/// The standalone chucks' default gauge lengths (mm, nose face to the
/// body's back face), ER11 to ER40: typical straight-shank chuck heads,
/// rounded up - a longer body draws more steel, never less. ER50 has
/// no standalone chuck: the zip with [`ER_SIZES`] stops at ER40.
const STANDALONE_GAUGE: [f64; 6] = [30.0, 40.0, 45.0, 50.0, 55.0, 65.0];

/// Every built-in holder, in the editor's order: by taper, ER chucks
/// then Weldon holders.
#[must_use]
pub fn library() -> Vec<HolderEntry> {
    let er = |taper: Option<Taper>, er: &ErSize, gauge_len: f64| HolderEntry {
        taper,
        clamp: Clamp::Er(*er),
        gauge_len,
        label: "",
    };
    let sizes = |from: &str, to: &str| {
        let at = |n: &str| ER_SIZES.iter().position(|e| e.name == n).unwrap_or(0);
        ER_SIZES.get(at(from)..=at(to)).unwrap_or(&[]).iter()
    };
    let weldon = |taper: Taper, b: &Bore, gauge_len: f64| HolderEntry {
        taper: Some(taper),
        clamp: Clamp::Weldon { bore: b.1, body_d: b.2 },
        gauge_len,
        label: b.0,
    };
    let mut v = Vec::new();
    v.extend(sizes("ER16", "ER32").map(|e| er(Some(BT30), e, 60.0)));
    // BT30's 46 mm flange: the 16 mm and 1/2 in bores are the largest a
    // BT30 side-lock body is built for.
    v.extend(METRIC_BORES.iter().filter(|b| b.1 <= 16.0).map(|b| weldon(BT30, b, 60.0)));
    v.extend(INCH_BORES.iter().filter(|b| b.1 <= 12.7).map(|b| weldon(BT30, b, 60.0)));
    v.extend(sizes("ER16", "ER32").map(|e| er(Some(BT40), e, 70.0)));
    // ER40's Ø63 nut is the BT40 flange's width: a longer default gauge.
    v.extend(sizes("ER40", "ER40").map(|e| er(Some(BT40), e, 80.0)));
    // #3919: the Ø78 ER50 nut stands wider than the flange.
    v.extend(sizes("ER50", "ER50").map(|e| er(Some(BT40), e, 100.0)));
    v.extend(METRIC_BORES.iter().chain(INCH_BORES.iter()).map(|b| weldon(BT40, b, 63.0)));
    v.extend(sizes("ER32", "ER32").map(|e| er(Some(CAT40), e, 70.0)));
    v.extend(sizes("ER50", "ER50").map(|e| er(Some(CAT40), e, 100.0)));
    v.extend(INCH_BORES.iter().chain(METRIC_BORES.iter()).map(|b| weldon(CAT40, b, 63.5)));
    // #792: the standalone straight-shank chucks, nose face to the
    // body's back face (where the shank goes into the spindle).
    v.extend(ER_SIZES.iter().zip(STANDALONE_GAUGE).map(|(e, g)| er(None, e, g)));
    // #794: the Tormach TTS holders.
    v.extend(tts::entries());
    // #3919: the DIN 69871 SK and router ISO30 holders, then HSK.
    v.extend(din::entries());
    v.extend(hsk::entries());
    v.extend(fifty::entries());
    v.extend(cat30::entries());
    // #3919: the hydraulic expansion chucks, before the shrink-fit ones.
    v.extend(hydraulic::entries());
    // #3919: the shrink-fit chucks, taper by taper, after every ER and
    // Weldon entry.
    v.extend(shrink::entries());
    v.extend(chuck::entries());
    // The owner's SF32 drawing ends at the spindle face. Reuse the
    // small SK30 body envelopes and gauge lengths for the stated clamps.
    let sf32: Vec<_> = v.iter()
        .filter(|e| e.taper == Some(SK30))
        .filter(|e| match e.clamp {
            Clamp::Er(er) => matches!(er.name, "ER16" | "ER20" | "ER25"),
            Clamp::Weldon { .. } | Clamp::Shrink { .. } | Clamp::DrillChuck { .. } => true,
            Clamp::Hydraulic { .. } => false,
        })
        .map(|e| HolderEntry { taper: Some(SF32), ..*e })
        .collect();
    v.extend(sf32);
    v
}
