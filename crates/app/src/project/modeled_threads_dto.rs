//! The file mirror of the modeled threads of a STEP model (#6374, slice S3,
//! `modeled_threads::ModeledThreads`): the measurement of each find and the
//! facet ranges of its faces, with the revision and the facet count the
//! record was landed with. The match to the thread tables is not saved: it
//! is a pure function of the measurement and is made again at load.
//!
//! No version step (the `source_faces` precedent): an older reader drops the
//! key, loses no geometry, and then reads the model as "threads not
//! checked", never as "no threads". The key never refuses a file: a record
//! that does not read, or whose numbers or ranges are not valid, is dropped
//! at load with a logged note.
//! Provenance: our own DTO, the pattern of the other entity keys.

use camcraft_geometry::thread_scan::{FoundThread, ScanHand, ScanState, ranges_fit};
use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Deserializer, Serialize};

use super::thread_callouts_dto::ReplacedDto;
use crate::modeled_threads::{ModeledThread, ThreadRecord};
use crate::thread_callouts::Replaced;

/// The longest text a file may hold in one field (bytes).
const TEXT_MAX: usize = 1 << 10;
/// The most finds a record may hold.
const FINDS_MAX: usize = 1 << 12;
/// The most causes and facet ranges one find may hold.
const LIST_MAX: usize = 1 << 12;
/// The widest thread a file may hold (mm).
const DIAMETER_MAX_MM: f64 = 10_000.0;

/// One find as measured.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FoundDto {
    pub solid: usize,
    pub axis_origin: [f64; 3],
    pub axis_dir: [f64; 3],
    pub major_mm: f64,
    pub minor_mm: f64,
    pub bottom: f64,
    pub top: f64,
    pub through: bool,
    pub ends: [String; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_mm: Option<f64>,
    #[serde(default)]
    pub starts: u32,
    /// "right" or "left".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flank_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_width_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crest_width_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_replaceable: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unverified: Vec<String>,
    /// `[start, end]` facet ranges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thread_facets: Vec<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end_facets: Vec<[usize; 2]>,
}

/// The record.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModeledThreadsDto {
    /// The revision and the facet count the record was landed with.
    pub rev: u64,
    pub len: usize,
    /// Set when the scan did not run to its end: the reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_checked: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumed_mm: Option<f64>,
    /// Required: a record with no list of finds is not a record that found none.
    pub threads: Vec<FoundDto>,
    /// The threads that were replaced with a bore (#6374 S6a): strict, and a
    /// version step (`thread_callouts_dto`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced: Option<Box<ReplacedDto>>,
}

impl FoundDto {
    fn of(f: &FoundThread) -> Self {
        let pair = |r: &std::ops::Range<usize>| [r.start, r.end];
        FoundDto {
            solid: f.solid,
            axis_origin: f.axis_origin,
            axis_dir: f.axis_dir,
            major_mm: f.major_mm,
            minor_mm: f.minor_mm,
            bottom: f.bottom,
            top: f.top,
            through: f.through,
            ends: f.ends.clone(),
            pitch_mm: f.pitch_mm,
            starts: f.starts,
            hand: f.hand.map(|h| (if h == ScanHand::Left { "left" } else { "right" }).to_owned()),
            flank_deg: f.flank_deg,
            turns: f.turns,
            root_width_mm: f.root_width_mm,
            crest_width_mm: f.crest_width_mm,
            causes: f.causes.clone(),
            not_replaceable: f.not_replaceable.clone(),
            unverified: f.unverified.clone(),
            thread_facets: f.thread_facets.iter().map(pair).collect(),
            end_facets: f.end_facets.iter().map(pair).collect(),
        }
    }

    /// The find, or the reason that this one is not valid.
    fn to_found(&self, len: usize) -> Result<FoundThread, &'static str> {
        // JSON holds no NaN and no infinity, so a number here is finite; a sum
        // that overflows to infinity fails the unit-direction test below.
        let long = |s: &str| s.len() > TEXT_MAX;
        let norm = self.axis_dir.iter().map(|x| x * x).sum::<f64>().sqrt();
        if !(norm > 0.5 && norm < 2.0) {
            return Err("has an axis that is not a unit direction");
        }
        if !(self.minor_mm > 0.0
            && self.major_mm >= self.minor_mm
            && self.major_mm <= DIAMETER_MAX_MM
            && self.bottom <= self.top
            && (self.top - self.bottom).is_finite())
        {
            return Err("has a diameter or an extent that is not valid");
        }
        if self.pitch_mm.is_some_and(|p| p <= 0.0) || self.starts > 64 {
            return Err("has a pitch or a start count that is not valid");
        }
        let hand = match self.hand.as_deref() {
            None => None,
            Some("right") => Some(ScanHand::Right),
            Some("left") => Some(ScanHand::Left),
            Some(_) => return Err("has a hand that is not right or left"),
        };
        let mut texts = self.ends.iter().chain(&self.causes).chain(&self.unverified).chain(self.not_replaceable.iter());
        if texts.any(|s| long(s)) || self.causes.len() > LIST_MAX || self.unverified.len() > LIST_MAX {
            return Err("holds a text too long to be one");
        }
        let ranges = |r: &[[usize; 2]]| -> Result<Vec<std::ops::Range<usize>>, &'static str> {
            if r.len() > LIST_MAX {
                return Err("holds too many facet ranges");
            }
            let out: Vec<_> = r.iter().map(|p| p[0]..p[1]).collect();
            if ranges_fit(&out, len) { Ok(out) } else { Err("has invalid, overlapping, or out-of-order facet ranges") }
        };
        Ok(FoundThread {
            solid: self.solid,
            axis_origin: self.axis_origin,
            axis_dir: self.axis_dir,
            major_mm: self.major_mm,
            minor_mm: self.minor_mm,
            bottom: self.bottom,
            top: self.top,
            through: self.through,
            ends: self.ends.clone(),
            pitch_mm: self.pitch_mm,
            starts: self.starts,
            hand,
            flank_deg: self.flank_deg,
            turns: self.turns,
            root_width_mm: self.root_width_mm,
            crest_width_mm: self.crest_width_mm,
            causes: self.causes.clone(),
            not_replaceable: self.not_replaceable.clone(),
            unverified: self.unverified.clone(),
            thread_facets: ranges(&self.thread_facets)?,
            end_facets: ranges(&self.end_facets)?,
        })
    }
}

impl ModeledThreadsDto {
    /// The saved form of a record with its stamp.
    #[must_use]
    pub fn of(rev: u64, len: usize, record: &ThreadRecord, replaced: Option<&Replaced>) -> Self {
        ModeledThreadsDto {
            rev,
            len,
            not_checked: record.not_checked().map(str::to_owned),
            assumed_mm: record.assumed_mm,
            threads: record.threads.iter().map(|t| FoundDto::of(&t.found)).collect(),
            replaced: replaced.map(|r| Box::new(ReplacedDto::of(r))),
        }
    }

    /// The record, matched to the tables again, or `None` with a logged note
    /// naming `owner`: a number, text, or facet range that fails validation.
    #[must_use]
    pub fn to_record(&self, owner: &str) -> Option<ThreadRecord> {
        let dropped = |why: &str| {
            tracing::warn!("project: model '{owner}' has a modeled-thread record that {why}; it is dropped, and the model reads as threads not checked");
            None
        };
        if self.threads.len() > FINDS_MAX {
            return dropped("holds too many threads");
        }
        if self.assumed_mm.is_some_and(|m| !(m.is_finite() && m > 0.0)) {
            return dropped("states a length unit that is not valid");
        }
        if self.not_checked.as_deref().is_some_and(|s| s.len() > 16 * TEXT_MAX) {
            return dropped("holds a text too long to be one");
        }
        let mut threads = Vec::with_capacity(self.threads.len());
        for (id, dto) in (0u32..).zip(&self.threads) {
            match dto.to_found(self.len) {
                Ok(found) => threads.push(ModeledThread::new(id, found)),
                Err(why) => return dropped(&format!("holds a thread that {why}")),
            }
        }
        let state = self.not_checked.clone().map_or(ScanState::Complete, ScanState::NotChecked);
        Some(ThreadRecord { state, assumed_mm: self.assumed_mm, threads })
    }
}

/// Read the key without refusing the file: a value that is not a record is
/// dropped with a logged note. The one exception is a record with replaced
/// threads, which refuses the file (`thread_callouts_dto`).
pub(super) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ModeledThreadsDto>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let holds_replaced = value.get("replaced").is_some_and(|r| !r.is_null());
    // A list would read as a struct in field order: only an object is a record.
    let parsed = if value.is_object() { serde_json::from_value::<ModeledThreadsDto>(value) } else { Err(serde::de::Error::custom("not an object")) };
    match parsed {
        Ok(dto) => match dto.replaced.as_ref().map(|r| r.to_replaced()) {
            Some(Err(why)) => Err(serde::de::Error::custom(why)),
            _ => Ok(Some(dto)),
        },
        Err(e) if holds_replaced => Err(serde::de::Error::custom(format!("the replaced threads of a model do not read: {e}"))),
        Err(e) => {
            tracing::warn!("project: a modeled-thread record does not read ({e}); it is dropped");
            Ok(None)
        }
    }
}

/// The saved form of `entity`'s record, stale or not.
#[must_use]
pub(super) fn collect(world: &World, entity: &Entity) -> Option<ModeledThreadsDto> {
    crate::modeled_threads::raw(world, entity).map(|s| ModeledThreadsDto::of(s.rev, s.len, &s.record, s.replaced.as_deref()))
}

/// Land a loaded record on model `entity`, after its facets and revision.
/// A record that is not valid is not landed. Replaced threads are built again
/// from the model before them: when the file says another thread, or its facets
/// are not those, the callouts land stale, which holds the post, and the note says so.
pub(super) fn land(world: &World, entity: &Entity, dto: Option<&ModeledThreadsDto>, owner: &str) -> Option<String> {
    let dto = dto?;
    let replaced = dto.replaced.as_ref().and_then(|r| r.to_replaced().ok());
    if let Some(replaced) = replaced {
        return crate::modeled_threads::land_replaced(world, entity, replaced)
            .then(|| format!("model '{owner}': its replaced threads do not match its facets or its modeled threads; restore all of them, or import the file again. Nothing posts until then"));
    }
    if let Some(record) = dto.to_record(owner) {
        crate::modeled_threads::put_loaded(world, entity, dto.rev, dto.len, record);
    }
    None
}
