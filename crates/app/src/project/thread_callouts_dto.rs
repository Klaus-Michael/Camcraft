//! The file mirror of the replaced threads of a model (#6374, slice S6a,
//! `thread_callouts::Replaced`): the callouts, and the model as it was before
//! the first replacement. It rides the `modeled_threads` key.
//!
//! This part is strict where its key is lenient: an unreadable callout
//! refuses the file. Dropping it would leave a plain bore that no longer says
//! it was a thread, and the modeled thread could not be put back. For the
//! same reason a file with it steps to [`THREAD_CALLOUT_PROJECT_VERSION`].
//! Provenance: our own DTO, the pattern of the other conditional steps.

use std::sync::Arc;

use camcraft_tools::thread_table::{StdName, ThreadHand, ThreadSpec, find_std, minor_band};
use serde::{Deserialize, Serialize};

use super::brep_faces_dto::BrepFacesDto;
use super::{ProjectError, wire::corrupt};
use super::entity::EntityDto;
use super::file::PROJECT_VERSION;
use super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION;
use super::deep_peck_version::DEEP_PECK_PROJECT_VERSION;
use super::modeled_threads_dto::ModeledThreadsDto;
use super::wire::{dto_to_facets, facets_to_dto};
use crate::geometry::Triangle;
use crate::thread_callouts::{Original, Replaced, ThreadCallout};

/// v109 (#6374), conditional: a model holds replaced threads. An older reader
/// drops the key and keeps the bore, so it must refuse the file by its
/// version. Files without a replaced thread keep the version they had. A v109
/// file has the current PROJECT_VERSION shape plus the key, and may hold the
/// records of every earlier conditional step. It stands above v108 (#4095).
pub const THREAD_CALLOUT_PROJECT_VERSION: u32 = 109;
const _: () = assert!(
    THREAD_CALLOUT_PROJECT_VERSION > CONTOUR_TAB_PROJECT_VERSION,
    "the thread callout step of #6374 must stand above every other conditional step"
);
const _: () = assert!(
    THREAD_CALLOUT_PROJECT_VERSION > DEEP_PECK_PROJECT_VERSION,
    "the thread callout step of #6374 must stand above the deep-hole pecking step (#4095)"
);
// v109 is not the next ladder number. If PROJECT_VERSION moves, a v109 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v109 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v109 (#6374) reads as the v88 shape: map the thread callout step again when PROJECT_VERSION moves"
);

/// The newer of `prev` and the v109 step, for `NEWEST_PROJECT_VERSION`.
pub(super) const fn newest_with(prev: u32) -> u32 {
    if THREAD_CALLOUT_PROJECT_VERSION > prev { THREAD_CALLOUT_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below`, or v109 with a replaced thread.
pub(super) fn written(below: u32, entities: &[EntityDto]) -> u32 {
    let holds = entities.iter().any(|e| e.modeled_threads.as_ref().is_some_and(|t| t.replaced.is_some()));
    if holds { below.max(THREAD_CALLOUT_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: v109 reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == THREAD_CALLOUT_PROJECT_VERSION { PROJECT_VERSION } else { version }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CalloutDto {
    pub id: u32,
    pub major_mm: f64,
    pub pitch_mm: f64,
    /// "right" or "left".
    pub hand: String,
    pub tap_drill_mm: f64,
}

/// A fixture stands in the machine as its file shows it, so no row is a
/// fixture with replaced threads: `add_fixture` refuses such a model, and a file
/// that has one is refused.
pub(super) fn validate(dto: &EntityDto) -> Result<(), ProjectError> {
    let replaced = dto.modeled_threads.as_ref().is_some_and(|t| t.replaced.is_some());
    if replaced && dto.fixture.is_some() {
        return Err(corrupt(format!("'{}' is a fixture with replaced threads: a fixture keeps its modeled threads", dto.name)));
    }
    Ok(())
}

/// The callouts and the model before the first replacement.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReplacedDto {
    pub callouts: Vec<CalloutDto>,
    pub chord_mm: f64,
    pub facets: Vec<[[f64; 3]; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solids: Option<Vec<[usize; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brep_faces: Option<BrepFacesDto>,
    pub threads: ModeledThreadsDto,
}

impl ReplacedDto {
    #[must_use]
    pub fn of(r: &Replaced) -> Self {
        let o = &r.original;
        ReplacedDto {
            callouts: r
                .callouts
                .iter()
                .map(|c| CalloutDto {
                    id: c.id,
                    major_mm: c.spec.major_mm,
                    pitch_mm: c.spec.pitch_mm,
                    hand: (if c.spec.hand.is_right() { "right" } else { "left" }).to_owned(),
                    tap_drill_mm: c.tap_drill_mm,
                })
                .collect(),
            chord_mm: o.chord_mm,
            facets: facets_to_dto(&o.facets),
            solids: crate::mesh_solids::to_wire(&o.solids),
            brep_faces: o.brep_faces.as_ref().map(|t| BrepFacesDto::of(t)),
            threads: ModeledThreadsDto::of(0, o.facets.len(), &o.record, None),
        }
    }

    /// The record, or why the file is refused.
    pub fn to_replaced(&self) -> Result<Replaced, String> {
        let facets: Arc<[Triangle]> = dto_to_facets(self.facets.clone()).into();
        if facets.is_empty() || self.threads.len != facets.len() {
            return Err("the model before the replacement does not fit its thread record".to_owned());
        }
        if !(self.chord_mm.is_finite() && self.chord_mm > 0.0) {
            return Err("the chord of the replaced threads is not valid".to_owned());
        }
        if self.threads.replaced.is_some() {
            return Err("the model before the replacement holds replaced threads itself".to_owned());
        }
        let record = self.threads.to_record("before the replacement").ok_or("the thread record before the replacement is not valid")?;
        let solids = crate::mesh_solids::from_wire(self.solids.as_deref(), facets.len(), "before the replacement");
        if self.solids.is_some() && solids.is_empty() {
            return Err("the solids before the replacement do not fit its facets".to_owned());
        }
        let brep_faces = match &self.brep_faces {
            Some(t) => Some(Arc::new(t.to_table(&facets, self.chord_mm).map_err(|why| format!("the face table before the replacement {why}"))?)),
            None => None,
        };
        let callouts = self.callouts.iter().map(CalloutDto::to_callout).collect::<Result<Vec<_>, _>>()?;
        if callouts.is_empty() || !callouts.windows(2).all(|w| w[0].id < w[1].id) {
            return Err("the replaced threads are empty, repeated or out of order".to_owned());
        }
        Ok(Replaced { original: Arc::new(Original { facets, solids, brep_faces, record: Arc::new(record), chord_mm: self.chord_mm }), callouts })
    }
}

impl CalloutDto {
    fn to_callout(&self) -> Result<ThreadCallout, String> {
        let hand = match self.hand.as_str() {
            "right" => ThreadHand::Right,
            "left" => ThreadHand::Left,
            _ => return Err(format!("replaced thread {} has a hand that is not right or left", self.id)),
        };
        let name: Option<StdName> = find_std(self.major_mm, self.pitch_mm);
        let spec = ThreadSpec { major_mm: self.major_mm, pitch_mm: self.pitch_mm, hand, name };
        let (lo, hi) = minor_band(&spec).map_err(|why| format!("replaced thread {}: {why}", self.id))?;
        // The bore must be one that this thread can have: a callout never names
        // a thread that its own bore does not fit.
        if !(self.tap_drill_mm >= lo - 1e-6 && self.tap_drill_mm <= hi + 1e-6) {
            return Err(format!("replaced thread {} has a bore of {} mm, outside the minor diameters of its thread", self.id, self.tap_drill_mm));
        }
        Ok(ThreadCallout { id: self.id, spec, tap_drill_mm: self.tap_drill_mm })
    }
}
