//! Warnings, short NC header notes, and cached capability checks for a
//! Z-turned setup WCS posting in `Bake` mode (#6771).
//!
//! Provenance: our own design over RS-274 / ISO 6983 table-coordinate
//! output when a controller work-offset register holds translation only;
//! no vendor material consulted.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use flecs_ecs::prelude::World;

use crate::clock::Instant;
use crate::model;
use crate::schema::{PostRef, WcsRotationOutput};

use super::wcs_rotation::{OffsetFrame, offset_frame};
use super::wcs_slot::wcs_slot;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ControlSupport {
    Supported,
    InvertedAxes,
    MissingMachine(String),
    NoMachine,
    ScriptUnsupported,
}

const VOICE_CACHE_CAP: usize = 64;
const VOICE_RESTAT: Duration = Duration::from_secs(1);

struct FileVoiceEntry {
    stamp: Option<(SystemTime, u64)>,
    checked: Option<Instant>,
    voices: Option<bool>,
}

static VOICE_TEXT_CACHE: OnceLock<Mutex<HashMap<u64, Option<bool>>>> = OnceLock::new();
static VOICE_FILE_CACHE: OnceLock<Mutex<HashMap<String, FileVoiceEntry>>> = OnceLock::new();

fn voices_by_text(text: &str) -> Option<bool> {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    let key = h.finish();
    let cache = VOICE_TEXT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key) {
        return *hit;
    }
    let val = crate::post::dialect::voices_wcs_rotation(text).ok();
    let mut map = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if map.len() >= VOICE_CACHE_CAP {
        map.clear();
    }
    map.insert(key, val);
    val
}

fn post_voices_wcs_rotation(post: &PostRef) -> Option<bool> {
    match post {
        PostRef::Builtin => super::BUILTINS
            .first()
            .and_then(|(name, _)| super::builtin_post_text(name).ok())
            .and_then(voices_by_text),
        PostRef::Named(name) => super::builtin_post_text(name).ok().and_then(voices_by_text),
        PostRef::File(path) if crate::session_files::post_text(path).is_none() && !crate::posting::job::using_script_snapshot() => {
            let files = VOICE_FILE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
            {
                let map = files.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(e) = map.get(path)
                    && e.checked.is_some_and(|t| t.elapsed() < VOICE_RESTAT)
                {
                    return e.voices;
                }
            }
            let stamp = std::fs::metadata(path)
                .ok()
                .and_then(|m| Some((m.modified().ok()?, m.len())));
            {
                let mut map = files.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(e) = map.get_mut(path)
                    && e.stamp == stamp
                {
                    e.checked = Some(Instant::now());
                    return e.voices;
                }
            }
            let voices = super::script_of(post).ok().and_then(|(_, text)| voices_by_text(&text));
            let mut map = files.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if map.len() >= VOICE_CACHE_CAP {
                map.clear();
            }
            map.insert(
                path.clone(),
                FileVoiceEntry { stamp, checked: Some(Instant::now()), voices },
            );
            voices
        }
        PostRef::File(_) => super::script_of(post).ok().and_then(|(_, text)| voices_by_text(&text)),
    }
}

pub(super) fn control_support(
    world: &World,
    setup: Option<&str>,
    post_override: Option<&PostRef>,
    explicit_cps: Option<&str>,
) -> Option<ControlSupport> {
    let cps_ok = match explicit_cps {
        Some(cps) => voices_by_text(cps),
        None => match post_override {
            Some(p) => post_voices_wcs_rotation(p),
            None => post_voices_wcs_rotation(&crate::setup_mount::post_of(world, setup)),
        },
    };
    if cps_ok == Some(false) {
        return Some(ControlSupport::ScriptUnsupported);
    }
    let (_, mch) = crate::machine::of_setup(world, setup);
    match mch.as_ref() {
        Some(m) if m.coordinate_rotation == Some(true) => {
            if !m.inverted_axes().is_empty() {
                return Some(ControlSupport::InvertedAxes);
            }
        }
        Some(m) => return Some(ControlSupport::MissingMachine(m.model.clone())),
        None => return Some(ControlSupport::NoMachine),
    }
    cps_ok.map(|_| ControlSupport::Supported)
}

fn setup_yaw_word(world: &World, setup: Option<&str>) -> Option<(f64, String, Option<String>)> {
    let wcs = crate::setup::wcs_entity(world, setup)?;
    let loc = model::transform_of(world, &wcs)?;
    let OffsetFrame::Yaw { deg, .. } = offset_frame(&loc) else {
        return None;
    };
    let word = crate::setup::offset_name(
        world,
        setup,
        u32::try_from(wcs_slot(world, setup)).map_or(u32::MAX, |s| s.saturating_add(1)),
    );
    Some((deg, word, crate::setup::effective(world, setup)))
}

/// Non-blocking warning when a Z-turned setup WCS posts in `Bake` mode (#6771).
#[must_use]
pub fn bake_yaw_setup_warning(
    world: &World,
    setup: Option<&str>,
    options_override: Option<WcsRotationOutput>,
    post_override: Option<&PostRef>,
    explicit_cps: Option<&str>,
) -> Option<String> {
    let mode = options_override.unwrap_or_else(|| crate::setup_post_options::of(world, setup).wcs_rotation);
    if mode != WcsRotationOutput::Bake {
        return None;
    }
    let (deg, word, owner_setup) = setup_yaw_word(world, setup)?;
    let subject = match owner_setup.as_deref() {
        Some(s) => format!("{s} {word}"),
        None => word,
    };
    let post_label = match post_override {
        Some(p) => super::post_ref_label(p),
        None if explicit_cps.is_some() => "this post script".to_owned(),
        None => super::post_ref_label(&crate::setup_mount::post_of(world, setup)),
    };
    let guidance = match control_support(world, setup, post_override, explicit_cps) {
        Some(ControlSupport::Supported) => {
            "Switch WCS rotation to Control (G68 / ROT) in Post options to program in rotated WCS axes.".to_owned()
        }
        Some(ControlSupport::ScriptUnsupported) => format!(
            "{post_label} does not support G68 / ROT; turn the model/stock to match machine axes if WCS axes are intended."
        ),
        Some(ControlSupport::MissingMachine(m)) => format!(
            "Mounted machine '{m}' does not declare coordinate_rotation for G68 / ROT."
        ),
        Some(ControlSupport::InvertedAxes) => {
            "G68 / ROT is not supported with inverted machine axes.".to_owned()
        }
        Some(ControlSupport::NoMachine) | None => {
            "Mount a G68 / ROT-capable machine and post to switch to Control.".to_owned()
        }
    };
    Some(format!(
        "Bake mode: {subject} is rotated {deg:.1} deg about Z, so posted XY coordinates use machine table axes rather than WCS axes. {guidance}"
    ))
}

/// Deduplicated [`bake_yaw_setup_warning`] lines for the setups in a posted file (#6771).
pub(crate) fn bake_yaw_warnings_for_setups(
    world: &World,
    setups: &[String],
    post_override: Option<&PostRef>,
    explicit_cps: Option<&str>,
) -> Vec<String> {
    let mut out = Vec::new();
    for s in setups {
        let ctx = (!s.is_empty()).then_some(s.as_str());
        if let Some(msg) = bake_yaw_setup_warning(world, ctx, None, post_override, explicit_cps)
            && !out.contains(&msg)
        {
            out.push(msg);
        }
    }
    out
}

fn strip_parens(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            _ => c,
        })
        .collect()
}

/// Short NC header comments (`<= 70` chars, no parens) for Z-turned setups in `Bake` mode (#6771).
pub(crate) fn bake_yaw_header_notes(world: &World, setups: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for s in setups {
        let ctx = (!s.is_empty()).then_some(s.as_str());
        if crate::setup_post_options::of(world, ctx).wcs_rotation != WcsRotationOutput::Bake {
            continue;
        }
        let Some((deg, word, owner_setup)) = setup_yaw_word(world, ctx) else {
            continue;
        };
        let word = strip_parens(&word);
        let full = owner_setup
            .as_deref()
            .map(strip_parens)
            .map(|name| format!("Bake: {name} {word} turned {deg:.1} deg Z - table XY, not WCS axes"));
        let line = match full {
            Some(ref s) if s.len() <= 70 => s.clone(),
            _ => format!("Bake: {word} turned {deg:.1} deg Z - table XY, not WCS axes"),
        };
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}
