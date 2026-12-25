//! #7511: whether the program asks the control to smooth or blend the
//! posted path. Rotary Flow's stepdown reads an earlier operation's cached
//! path as cut only within 0.03 mm (`SURE`); a control that smooths or
//! blends may leave the path by its own tolerance, often with no bound in
//! the program, so then nothing is read. #8152: a Face staged from the
//! floor those cuts cleared (its path carries the note) is judged the same
//! way at post time.
//!
//! Read for two setups when the stepdown is planned: the active one (the
//! program posts with its post, its options and its script options,
//! `setup_post_options::in_force`) and the reader's own (one file per
//! setup posts with that setup's). Judged again at post time ([`posted`])
//! on the script that runs, known by its text, and on the options merged
//! for that run: a post or options chosen then (`cam.post`, the command
//! line's `--cps` and `--post-option`) refuse a stepdown that read cuts.
//!
//! What each built-in post writes, read from its script (2026-12-22):
//! - every post: the #616 flag (`smoothing`) arms the dialect's mode; the
//!   Doosan DNM arms `G5.1 Q1 R5` for every section, whatever the kind;
//! - Fanuc: `aiContourControl` writes `G05.1 Q1 R<level>` at every
//!   operation (no tolerance word);
//! - Doosan DNM: a script option `smoothing` arms the same AICC;
//! - LinuxCNC: the header writes `G64 P<blendTolerance>` (default
//!   0.025 mm, up to 5 mm) unless `pathControl` is `exact` (`G61`);
//! - Tormach PathPilot: `G64 P0.001` (inch, 0.0254 mm) in every header;
//! - Mach3, Mach4: a bare `G64` (no tolerance) in every header;
//! - TinyG: `G64` in every header (its firmware is said to run it as an
//!   exact path; not proved from the script, so not trusted);
//! - Haas, Siemens 840D and 810M, Heidenhain (ISO and Klartext), Mazak,
//!   grblHAL, Grbl 1.1, FluidNC, Makera Carvera, RichAuto, Centroid CNC12
//!   Mill: no smoothing or blending word unless the #616 flag is on.
//!
//! Every other post (a script file, an edited copy of a shipped one, the
//! lathe, plasma and EDM posts, a renamed post) is not judged here, so
//! nothing is read under it, and a stepdown that read is refused on it. The
//! LinuxCNC and Tormach tolerances are not taken off the tool either: the
//! carve's margin is spent on the chord, the arc fit and the rounding.
//! What the control does on its own (a Haas default `G187`, a Fanuc
//! parameter, a Heidenhain cycle 32 left from an earlier program) is the
//! operator's setting, as the tool length and wear registers are; so is a
//! builder's M code in `programStartLines` (`post::program_lines` lets
//! any M code through), whose text is in the term with the options.
//!
//! Provenance: our own reading of our post scripts; no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;
use serde_json::Value;

/// The built-in posts that write no smoothing or blending word unless the
/// #616 flag or the option named in [`why_in`] asks for one.
const EXACT: &[&str] = &[
    "Fanuc",
    "Doosan DNM",
    "LinuxCNC",
    "Haas",
    "Siemens 840D",
    "Siemens 810M",
    "Heidenhain",
    "Heidenhain Klartext",
    "Mazak",
    "grblHAL",
    "Grbl 1.1",
    "FluidNC",
    "Makera Carvera",
    "RichAuto DSP A11",
    "Centroid CNC12 Mill",
];

/// The setups whose post and options shape the posted path: the active
/// one, and the reader's own.
fn contexts(world: &World, setup: Option<&str>) -> [Option<String>; 2] {
    [crate::setup::active(world), setup.map(str::to_owned)]
}

/// Why the program may let the control leave a cached path of `setup` by
/// more than the carve's margin; `None` when it posts the path as cached.
#[must_use]
pub(super) fn why(world: &World, setup: Option<&str>) -> Option<String> {
    contexts(world, setup).iter().find_map(|s| {
        let post = crate::setup_mount::post_of(world, s.as_deref());
        why_in(crate::posting::post_name(&post), &stored(world, s.as_deref(), &post))
    })
}

/// What [`why_in`] reads of a setup's stored choice: its script options
/// for `post`, and its #616 flag as the post sees it (`Smoothing`).
fn stored(world: &World, setup: Option<&str>, post: &crate::schema::PostRef) -> Value {
    let opts = crate::setup_post_options::script_for_post(world, setup, post);
    let mut v = serde_json::to_value(opts).unwrap_or(Value::Null);
    if crate::setup_post_options::of(world, setup).smoothing {
        v["Smoothing"] = Value::Bool(true);
    }
    v
}

/// Why the shipped post `name` (`None`: a script that is not one) with
/// `options` (what the script sees as `postOptions`) lets the control
/// leave the path; `None` when it writes the path as given.
fn why_in(name: Option<&str>, options: &Value) -> Option<String> {
    let on = |k: &str| options.get(k).is_some_and(|v| !matches!(v, Value::Bool(false) | Value::Null));
    if on("Smoothing") || on("smoothing") {
        return Some("contour smoothing is on in the post options".to_owned());
    }
    let Some(name) = name.filter(|n| EXACT.contains(n)) else {
        return Some("the post is not one whose path control is checked".to_owned());
    };
    let exact = options.get("pathControl").and_then(Value::as_str) == Some("exact");
    match name {
        "Fanuc" if on("aiContourControl") => Some("AI contour control (G05.1) is on".to_owned()),
        "LinuxCNC" if !exact => Some("the header blends the path (G64 P)".to_owned()),
        _ => None,
    }
}

/// The inputs of [`why`], for the reader's stamp: each setup's smoothing
/// flag, post and script options.
#[must_use]
pub(super) fn term(world: &World, setup: Option<&str>) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"rotary-flow-posted-exact-7511");
    for s in contexts(world, setup) {
        let s = s.as_deref();
        let post = crate::setup_mount::post_of(world, s);
        h.write_u8(u8::from(crate::setup_post_options::of(world, s).smoothing));
        h.write(crate::setup_post_options::post_key(&post).as_bytes());
        // Only a judged post's options are read: a script file's would be
        // looked up on disk, every frame, for nothing (it is never read).
        if crate::posting::post_name(&post).is_some_and(|n| EXACT.contains(&n)) {
            h.write(format!("{:?}", crate::setup_post_options::script_for_post(world, s, &post)).as_bytes());
        }
    }
    h.finish()
}

/// The options a program posts with (after [`exact_ride::posted`]), or
/// the refusal of a stepdown that read earlier cuts when the script that
/// runs, known by its text, or the options merged for this run let the
/// control blend the path. The stepdowns judged are those of a setup on
/// `setup`'s machine: every output that holds `setup` is one machine's.
///
/// [`exact_ride::posted`]: crate::operation::exact_ride::posted
pub(crate) fn posted(world: &World, cps: &str, options: Value, setup: Option<&str>) -> Result<Value, String> {
    let options = crate::operation::exact_ride::posted(world, cps, options, setup)?;
    let Some(why) = why_in(crate::posting::shipped_post(cps), &options) else {
        return Ok(options);
    };
    let machine = crate::setup_mount::machine_of(world, setup);
    let ops = crate::posting::program_ops(world).unwrap_or_default();
    // #8152: a Face that was staged from the floor the cuts ahead cleared.
    let floored = |e: &flecs_ecs::prelude::Entity| crate::model::toolpath_of(world, e).is_some_and(|t| t.path.notes.iter().any(|n| n == super::FACE_FLOOR_NOTE));
    let reader = ops.into_iter().find_map(|(name, e)| {
        let op = crate::model::operation_of(world, &e)?;
        let own = op.setup.as_deref();
        if crate::setup_mount::machine_of(world, own) != machine {
            return None;
        }
        if super::reads(&op.params) && !super::credited(world, &name, own, false, true).is_empty() {
            return Some((name, "its stepdown skips the air that earlier operations cut"));
        }
        (super::face_reads(&op.params) && floored(&e)).then_some((name, "it is staged from the floor that earlier operations cut"))
    });
    match reader {
        None => Ok(options),
        Some((name, read)) => Err(format!(
            "{name}: {read}, and {why}, so the control may leave those cuts; post with a post that writes the path exactly, or select this post and these options for the setup and generate {name} again"
        )),
    }
}
