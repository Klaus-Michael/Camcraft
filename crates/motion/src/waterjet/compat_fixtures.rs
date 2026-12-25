//! The waterjet cut before the lead plan (#5107): a set of cuts over the
//! options that existed before the plan - both lead shapes, G41/G42,
//! tabs, the tight-hole rule, the finish, open runs, the reversed
//! direction, arcs as chords and the laser's voice - each fingerprinted
//! (FNV-1a over the whole `Debug` of the result, each number read to
//! 1e-9 so that a platform's math library does not move it, #6978). The
//! fingerprints match the code before #5107; the default plan must
//! reproduce each.
//!
//! Provenance: our own fixtures.

use super::*;
use crate::cl::Toolpath;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64, n: u32) -> Loop {
    Loop::new((0..n).map(|k| {
        let t = std::f64::consts::TAU * f64::from(k) / f64::from(n);
        Point2::new(cx + r * t.cos(), cy + r * t.sin())
    }).collect()).unwrap()
}

/// FNV-1a, 64 bits.
pub(super) fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The fingerprint of a cut (#6978): FNV-1a over its `Debug` text with
/// each decimal number read to the nearest 1e-9 ([`rounded`]). The full
/// `f64` digits can differ in the last bit between platform math
/// libraries (on macOS arm64 against glibc; most likely `hypot`, which a
/// last-bit change of it on Linux reproduces), which says nothing about
/// the cut; a change of 1e-9 mm or more still shows. A value whose noise
/// lands on a rounding edge still flips the stamp: for a value off by one
/// ulp the chance is ulp(value) / 1e-9, about 2.2e-7 near 1 mm, 1.4e-5
/// near 100 mm and at most 1.2e-4 below 1024 mm. That keeps the stamp
/// one hash, as before.
pub(super) fn stamp(debug: &str) -> u64 {
    fnv(&rounded(debug))
}

/// `s` with each decimal number (a token with a point or an exponent, as
/// `Debug` writes an `f64`) replaced by its value in units of 1e-9,
/// rounded to the nearest whole unit; a value that rounds to zero reads
/// `0`, whatever its sign. Words, integers and the rest of the text are
/// kept as they are. For plate-size values: above about 9e6 mm the
/// product exceeds 2^53 units and loses its last whole units.
fn rounded(s: &str) -> String {
    let b = s.as_bytes();
    let digit = |j: usize| b.get(j).is_some_and(u8::is_ascii_digit);
    let skip_digits = |mut j: usize| {
        while digit(j) {
            j += 1;
        }
        j
    };
    let mut out = String::with_capacity(s.len());
    let (mut kept, mut i) = (0, 0);
    while i < b.len() {
        let in_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.');
        let neg = b[i] == b'-' && digit(i + 1);
        if in_word || !(digit(i) || neg) {
            i += 1;
            continue;
        }
        let mut j = skip_digits(i + usize::from(neg));
        let mut real = false;
        if b.get(j) == Some(&b'.') && digit(j + 1) {
            j = skip_digits(j + 1);
            real = true;
        }
        if b.get(j) == Some(&b'e') {
            let k = j + 1 + usize::from(b.get(j + 1) == Some(&b'-'));
            if digit(k) {
                j = skip_digits(k);
                real = true;
            }
        }
        if let (true, Ok(v)) = (real, s[i..j].parse::<f64>()) {
            out.push_str(&s[kept..i]);
            // Adding 0.0 turns a -0.0 into 0.0.
            out.push_str(&format!("{:.0}", (v * 1e9).round() + 0.0));
            kept = j;
        }
        i = j;
    }
    out.push_str(&s[kept..]);
    out
}

/// Each fixture by name, with the `Debug` of its result.
pub(super) fn cuts(base: &WaterjetParams) -> Vec<(&'static str, String)> {
    let plate = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 15.0, 96), rect(70.0, 25.0, 80.0, 35.0)];
    let part = Region::new(plate.clone()).unwrap();
    let tight = vec![rect(0.0, 0.0, 60.0, 40.0), circle(30.0, 20.0, 1.2, 48)];
    let tight_part = Region::new(tight.clone()).unwrap();
    let run = vec![vec![Point2::new(-20.0, 80.0), Point2::new(40.0, 80.0), Point2::new(60.0, 95.0)]];
    let tabs = JetTabs { count: 2, width: 6.0, at: vec![Point2::new(50.0, 0.0), Point2::new(50.0, 60.0)], ..JetTabs::default() };
    let auto = JetTabs { width: 3.0, auto: Some(AutoTabs::Count(3)), ..JetTabs::default() };
    let finish = crate::sheet::ContourFinish {
        corner_loops: Some(crate::sheet::CornerLoops { size: 2.0, min_angle: 60.0, shape: crate::sheet::LoopShape::Triangle }),
        overcut: 1.5,
    };
    let straight = WaterjetParams { lead_shape: LeadShape::Straight, ..base.clone() };
    let mut out: Vec<(&'static str, Result<Toolpath, GenError>)> = vec![
        ("arc", waterjet_profile(&plate, &[], &part, base)),
        ("straight", waterjet_profile(&plate, &[], &part, &straight)),
        ("arc g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..base.clone() })),
        ("straight g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..straight.clone() })),
        ("arc tabs", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(tabs.clone()), ..base.clone() })),
        ("straight tabs", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(tabs.clone()), ..straight.clone() })),
        ("auto tabs g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(auto), control_comp: true, lead_in: 3.0, lead_out: 3.0, ..base.clone() })),
        ("tight hole", waterjet_profile(&tight, &[], &tight_part, &WaterjetParams { lead_in: 40.0, lead_out: 4.0, ..base.clone() })),
        ("tight hole straight", waterjet_profile(&tight, &[], &tight_part, &WaterjetParams { lead_in: 40.0, lead_out: 4.0, ..straight.clone() })),
        ("finish", waterjet_profile(&plate, &[], &part, &WaterjetParams { finish, ..base.clone() })),
        ("open runs left", waterjet_profile(&plate, &run, &part, &WaterjetParams { open_side: OpenSide::Left, ..base.clone() })),
        ("reversed chords", waterjet_profile(&plate, &[], &part, &WaterjetParams { reversed: true, linearize: Some(0.01), ..base.clone() })),
        ("no silhouette", waterjet_profile(&plate, &[], &Region::empty(), base)),
        ("long lead shortened", waterjet_profile(&plate, &[], &part, &WaterjetParams { lead_in: 80.0, ..straight.clone() })),
        ("zero leads", waterjet_profile(&plate, &[], &part, &WaterjetParams { lead_in: 0.0, lead_out: 0.0, ..base.clone() })),
        ("laser", waterjet_profile(&plate, &[], &part, &WaterjetParams { voice: crate::sheet::Voice::LASER, abrasive_delay: 0.0, ..straight.clone() })),
    ];
    out.drain(..).map(|(name, r)| (name, format!("{r:?}"))).collect()
}

/// The `Debug` of one laser cut through `laser_profile` itself (its door,
/// its power note) over the holed plate with an open run and two tabs.
pub(super) fn laser_cut(base: &crate::laser::LaserParams) -> String {
    let plate = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 15.0, 96), rect(70.0, 25.0, 80.0, 35.0)];
    let part = Region::new(plate.clone()).unwrap();
    let run = vec![vec![Point2::new(-20.0, 80.0), Point2::new(40.0, 80.0)]];
    let tabs = JetTabs { count: 2, width: 3.0, at: vec![Point2::new(50.0, 0.0), Point2::new(50.0, 60.0)], ..JetTabs::default() };
    let p = crate::laser::LaserParams { tabs: Some(tabs), ..base.clone() };
    format!("{:?}", crate::laser::laser_profile(&plate, &run, &part, &p))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #6978: a platform's math library can differ from glibc in the last
    /// bit (on macOS arm64 the `auto tabs g41` stamp differs; the probable
    /// cause is `hypot` in the arc length of the automatic tabs, as a
    /// last-bit change of it on Linux gives the same change). The stamp
    /// reads each number to 1e-9, so a last-bit change leaves it, and a
    /// change of a micrometre does not.
    #[test]
    fn a_last_bit_change_keeps_the_stamp_and_a_micrometre_does_not() {
        // The points of the fixtures' Ø30 hole, one coordinate nudged.
        let nudged = |f: fn(f64) -> f64| {
            let mut p = circle(30.0, 30.0, 15.0, 96).points().to_vec();
            p[12].x = f(p[12].x);
            format!("{p:?}")
        };
        let text = nudged(|x| x);
        let ulp = nudged(|x| f64::from_bits(x.to_bits() + 1));
        assert_ne!(fnv(&text), fnv(&ulp), "the one-bit nudge reaches the text");
        assert_eq!(stamp(&text), stamp(&ulp), "a last-bit change of one coordinate keeps the stamp");
        assert_ne!(stamp(&text), stamp(&nudged(|x| x + 1e-6)), "a micrometre changes the stamp");
        // Noise around zero reads zero, whatever its sign.
        assert_eq!(stamp("Point3 { x: 0.0, y: 2.5 }"), stamp("Point3 { x: -3e-17, y: 2.5000000000000004 }"));
        // Only decimal numbers are read; words, integers and versions stay.
        assert_eq!(
            rounded("Gap { no: 1, mid: 41.33847353720568, lo: -2.5e-7 } G41 at v0.31.0, 12.500 mm"),
            "Gap { no: 1, mid: 41338473537, lo: -250 } G41 at v0.31.0, 12500000000 mm"
        );
    }
}
