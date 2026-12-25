//! Provenance: our own mill posts and CL stream tests for tap pitch precision (#3699).
//! The tap feed is pitch x rpm, kept at 0.001 mm/min by the stream; the
//! control cuts the pitch F / S, so a rounded F word cuts a wrong pitch.
//! Gate map: covers assets/posts/fanuc.cps, assets/posts/doosan-dnm.cps,
//! assets/posts/mazak.cps, assets/posts/sinumerik.cps, assets/posts/tormach.cps,
//! assets/posts/linuxcnc.cps, camcraft_post::post::engine.
//! Lane shape: all tests here run in milliseconds.

use camcraft_post::post::engine;
use serde_json::json;
use std::path::Path;

struct Post {
    stem: &'static str,
    machine: &'static str,
    /// The stream cycle kind that posts as G84 on this control.
    cycle: &'static str,
    /// A Fanuc-family control writes a whole-number F with its point (#1836).
    point: bool,
    /// The Mazak `tapMode` option (#4569), when the post needs one.
    tap_mode: Option<&'static str>,
}

const FANUC: Post = Post { stem: "fanuc", machine: "3axis-vmc", cycle: "TAP", point: true, tap_mode: None };
const DOOSAN: Post = Post { stem: "doosan-dnm", machine: "doosan-dnm-3axis", cycle: "TAP", point: true, tap_mode: None };
const MAZAK: Post = Post { stem: "mazak", machine: "3axis-vmc", cycle: "TAP", point: true, tap_mode: Some("asynchronous") };
const MAZAK_SYNC: Post = Post { tap_mode: Some("synchronous"), ..MAZAK };
const MAZAK_UNSTATED: Post = Post { tap_mode: None, ..MAZAK };
const SINUMERIK: Post = Post { stem: "sinumerik", machine: "3axis-vmc", cycle: "TAP", point: false, tap_mode: None };
const TORMACH: Post = Post { stem: "tormach", machine: "tormach-1100mx", cycle: "TAP", point: false, tap_mode: None };
// LinuxCNC posts a rigid tap as G33.1; its G84 is the floating-holder tap.
const LINUXCNC: Post = Post { stem: "linuxcnc", machine: "linuxcnc-3axis", cycle: "FLOATINGTAP", point: false, tap_mode: None };

struct Posted {
    program: String,
    warnings: Vec<String>,
}

fn post_tap(post: &Post, feed_um: u64, rpm: &str, units: &str) -> Result<Posted, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cps = std::fs::read_to_string(root.join(format!("assets/posts/{}.cps", post.stem))).expect("post script");
    let machine = serde_json::from_str(
        &std::fs::read_to_string(root.join(format!("assets/machines/{}.mch", post.machine))).expect("machine file"),
    )
    .expect("machine JSON");
    let cycle = post.cycle;
    // #3482: a tap states no peck here; a peck on a tap is the chip-break tap.
    let q = if cycle.ends_with("TAP") { 0 } else { 2000 };
    let stream = format!(
        "PARAM WorkOffset G54\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\n\
         TOOL 1 \"6MM TAP\"\nPARAM SpindleSpeed {rpm}\nPARAM OperationName TapPrecision\nSECTION TapPrecision\n\
         Rapid X 0 Y 0 Z 5000\n\
         CYCLE {cycle} X 0 Y 0 R 2000 Z -10000 Q {q} P 0 F {feed_um}\n\
         Rapid X 0 Y 0 Z 2000\nPlunge X 0 Y 0 Z -10000 F {feed_um}\n\
         Rapid X 0 Y 0 Z 2000\nENDSECTION\n"
    );
    // The LinuxCNC machine file states no safe Z; its G28 retract keeps the test on the tap.
    let mut options = json!({ "Units": units, "retractMode": "g28" });
    if let Some(mode) = post.tap_mode {
        options["tapMode"] = json!(mode);
    }
    let out = engine::run_with(&cps, &machine, &stream, &options)
        .map_err(|e| e.to_string())?;
    Ok(Posted {
        program: out.program,
        warnings: out.warnings.iter().map(|w| w.to_string()).collect(),
    })
}

fn g84_feed(program: &str) -> Option<&str> {
    program
        .lines()
        .find(|line| line.split_whitespace().any(|word| word == "G84"))
        .and_then(|line| line.split_whitespace().find(|word| word.starts_with('F')))
}

fn assert_feed(post: &Post, feed_um: u64, rpm: &str, units: &str, word: &str) {
    let out = post_tap(post, feed_um, rpm, units)
        .unwrap_or_else(|e| panic!("{} {word}: tap posts: {e}", post.stem));
    assert!(out.warnings.is_empty(), "{} {word}: {:?}\n{}", post.stem, out.warnings, out.program);
    assert_eq!(g84_feed(&out.program), Some(word), "{}:\n{}", post.stem, out.program);
}

fn assert_tap_refused(post: &Post, feed_um: u64, rpm: &str, units: &str) {
    match post_tap(post, feed_um, rpm, units) {
        Err(error) => assert!(error.contains("G84 (tap)"), "{}: {error}", post.stem),
        Ok(out) => {
            assert!(
                out.warnings
                    .iter()
                    .any(|w| w.contains("G84 (tap)") && w.contains("TapPrecision")),
                "{}: tap pitch must be refused by operation name: {:?}\n{}",
                post.stem,
                out.warnings,
                out.program
            );
            assert!(g84_feed(&out.program).is_none(), "{}: refused tap writes no G84:\n{}", post.stem, out.program);
        }
    }
}

/// The issue's two feeds (M1.4 x 0.3 at S115, M2 x 0.4 at S333), a feed
/// that needs three decimals, a whole feed, both units, and the refusals.
fn check_post(post: &Post) {
    assert_feed(post, 34_500, "115", "mm", "F34.5");
    assert_feed(post, 133_200, "333", "mm", "F133.2");
    assert_feed(post, 34_561, "115", "mm", "F34.561");
    assert_feed(post, 600_000, "1000", "mm", if post.point { "F600." } else { "F600" });
    assert_feed(post, 34_500, "115", "inch", "F1.3583");
    assert_feed(post, 133_200, "333", "inch", "F5.2441");
    // S115 changes the pitch of 34.5 mm/min at a requested 115.4 rpm.
    assert_tap_refused(post, 34_500, "115.4", "mm");
    // A positive feed below the smallest inch step must not become F0.
    assert_tap_refused(post, 1, "100", "inch");
}

#[test]
fn fanuc_g84_keeps_exact_tap_feed() {
    check_post(&FANUC);
}

#[test]
fn doosan_dnm_g84_keeps_exact_tap_feed() {
    check_post(&DOOSAN);
}

#[test]
fn mazak_g84_keeps_exact_tap_feed() {
    check_post(&MAZAK);
}

/// #4569: a G84 block without H lets a control parameter select if F is
/// the feed per minute or the thread pitch. With no stated mode the tap
/// is refused by name, and no G84 block is written.
#[test]
fn mazak_refuses_tapping_when_the_control_mode_is_unknown() {
    for mode in [None, Some("unstated")] {
        let post = Post { tap_mode: mode, ..MAZAK_UNSTATED };
        for units in ["mm", "inch"] {
            // A 1 mm pitch at 600 rpm: the stream supplies 600 mm/min.
            let said = match post_tap(&post, 600_000, "600", units) {
                Err(error) => error,
                Ok(out) => {
                    assert!(g84_feed(&out.program).is_none(), "{mode:?} {units}: G84 without a mode:\n{}", out.program);
                    out.warnings.join("; ")
                }
            };
            assert!(said.contains("Mazak G84 tapping mode is not established"), "{mode:?} {units}: {said}");
            assert!(said.contains("TapPrecision") && said.contains("tapMode"), "{mode:?} {units}: {said}");
        }
    }
}

/// #4569: the synchronous mode reads F as the thread pitch F / S.
#[test]
fn mazak_synchronous_tap_writes_the_pitch() {
    let post = &MAZAK_SYNC;
    assert_feed(post, 600_000, "600", "mm", "F1.");
    assert_feed(post, 34_500, "115", "mm", "F0.3");
    assert_feed(post, 133_200, "333", "mm", "F0.4");
    assert_feed(post, 34_500, "115", "inch", "F0.011811");
    // 0.010003 mm cannot be written at four decimals within 0.01 percent.
    assert_tap_refused(post, 10_003, "1000", "mm");
}

#[test]
fn mazak_still_posts_drilling_without_a_tapping_mode() {
    let drill = Post { cycle: "DRILL", ..MAZAK_UNSTATED };
    let out = post_tap(&drill, 600_000, "600", "mm").expect("ordinary drilling posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    assert!(
        out.program
            .lines()
            .any(|line| line.split_whitespace().any(|w| w == "G81") && line.split_whitespace().any(|w| w == "F600.")),
        "{}",
        out.program
    );
}

#[test]
fn sinumerik_g84_keeps_exact_tap_feed() {
    check_post(&SINUMERIK);
}

#[test]
fn tormach_g84_keeps_exact_tap_feed() {
    check_post(&TORMACH);
}

#[test]
fn linuxcnc_g84_keeps_exact_tap_feed() {
    check_post(&LINUXCNC);
}
