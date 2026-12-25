use super::*;

/// One CL move: kind, endpoints, contact feed (absent for rapids).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct MoveDto {
    pub kind: MoveKindDto,
    pub from: [f64; 3],
    pub to: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
    /// Added at v5: the circular segment this move traverses, absent for
    /// the straight-line moves every pre-v5 path held (and every path
    /// with no arcs still writes - the field skips serialization).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc: Option<ArcDto>,
    /// Added at v22 (M5.1 stage A, no version bump - the arc-v5
    /// precedent): the tool pose the move states, as the unit axis's
    /// exact components (#5790). Absent means no angle stated -
    /// what every path this app has ever generated held - so a save
    /// of a prismatic document is byte-shape identical to its
    /// pre-seam self, and the field skips serialization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<[f64; 3]>,
    /// Added with issue #33 (no version bump - the axis-v22 additive
    /// precedent): the spindle's stated C angle, unwrapped degrees,
    /// exact. Absent on every move but a C-axis live-tool cut,
    /// so every document without one saves byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotary: Option<f64>,
}

/// An arc move's center with direction. `kind` stays the motion class
/// (rapid/feed/plunge); the arc is geometry. `center` is the plane's
/// word-order pair (`cl::ArcPlane`): XY's (x, y) for every arc saved
/// before M11.2.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ArcDto {
    pub center: [f64; 2],
    pub ccw: bool,
    /// Added with M11.2 A (no version bump - the arc-v5 / axis-v22
    /// additive precedent): `"xz"` / `"yz"` for a vertical-plane arc;
    /// absent is XY, which every pre-M11.2 file holds and every XY arc
    /// still writes - the key skips serialization, so a save of an
    /// XY-only document is byte-identical to its pre-M11.2 self.
    #[serde(default, skip_serializing_if = "ArcPlaneDto::is_xy")]
    pub plane: ArcPlaneDto,
}

/// The stored plane spelling (`cl::ArcPlane`'s file face).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ArcPlaneDto {
    #[default]
    Xy,
    Xz,
    Yz,
}

#[path = "entity_arc_plane.rs"]
mod arc_plane;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MoveKindDto {
    Rapid,
    Feed,
    Plunge,
}

/// The cached generation output: path plus the warnings that came with it,
/// plus - from v10 - the canned-cycle list that rides alongside the moves
/// of a drilling path (see `crate::cl::Cycle`). Absent from any pre-v10
/// cache, which is exactly right: no pre-v10 build ever generated a cycle.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PathDto {
    pub moves: Vec<MoveDto>,
    pub warnings: Vec<Warning>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycles: Vec<CycleDto>,
    /// The generator's status notes (M8.1): substitutions the entry
    /// laws made at generation time. Absent is none - a pre-Phase-8
    /// cache generated no notes, and the key never appears on a path
    /// generated quiet (the cycles-v10/rev-v20 additive law).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The control-compensated spans (M13.11, `crate::cl::CompSpan`):
    /// absent is none - every path cut in computer, and every cache
    /// before the option. The same additive law as the notes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comps: Vec<CompSpanDto>,
    /// The threading-cycle records (issue #34): the same additive law.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<super::thread_dto::ThreadCycleDto>,
    /// The probing touches (#108, `crate::cl::ProbeTouch`): absent is
    /// none - every cutting path. A touch lost on load would post as a
    /// plain feed through the part, so a touch that does not sit on
    /// its move is dropped AND the path's probe op re-generates (its
    /// cache no longer matches: see `to_cache`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub probes: Vec<super::touch_dto::ProbeTouchDto>,
    /// The declared edge breaks (#303, `crate::cl::EdgeBreak`): the
    /// same additive law - absent is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breaks: Vec<super::break_dto::EdgeBreakDto>,
    /// The plasma record (#670, `crate::cl::PlasmaCut`): the same
    /// additive law - absent is none, every path but a plasma cut's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plasma: Option<super::plasma_dto::PlasmaCutDto>,
    /// The edge stretches the generator skipped (#5942,
    /// `crate::cl::Toolpath::skipped`): the same additive law - absent is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skipped: u32,
    /// The lost-coverage notes (#7072, `crate::cl::Toolpath::lost`): the same additive law.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[path = "comp_dto.rs"]
mod comp_dto;
pub use comp_dto::{CompSideDto, CompSpanDto};

/// One cached cycle: the post's source of truth for a hole, stored beside (not instead of) the moves it expands to.
/// Floats are written exact, as `MoveDto` writes its coordinates (#5790): a cycle round-trips byte-identically and stays bit-exact with its moves' depths.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CycleDto {
    pub kind: CycleKindDto,
    pub xy: [f64; 2],
    pub r_z: f64,
    pub bottom_z: f64,
    pub entry_z: f64,
    pub peck: f64,
    pub dwell: f64,
    pub first_move: u64,
    /// #4095 (v108): the deep-hole pecking numbers that made this chain; absent for every other cycle.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub deep: Option<super::deep_peck_dto::DeepPeckDto>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CycleKindDto {
    Spot,
    Drill,
    Peck,
    Deep,
    Tap,

    Bore,
    BackBore,
    FloatingTap,
    Ream,
    /// #1445: fine boring (G76). Older files never carry it.
    FineBore,
}

impl CycleDto {
    fn from_cycle(c: &Cycle) -> Self {
        CycleDto {
            kind: match c.kind {
                CycleKind::Spot => CycleKindDto::Spot,
                CycleKind::Drill => CycleKindDto::Drill,
                CycleKind::Peck => CycleKindDto::Peck,
                CycleKind::Deep => CycleKindDto::Deep,
                CycleKind::Tap => CycleKindDto::Tap,
                CycleKind::FloatingTap => CycleKindDto::FloatingTap,
                CycleKind::Bore => CycleKindDto::Bore,
                CycleKind::BackBore => CycleKindDto::BackBore,
                CycleKind::Ream => CycleKindDto::Ream,
                CycleKind::FineBore => CycleKindDto::FineBore,
            },
            xy: [c.xy.x, c.xy.y],
            r_z: c.r_z,
            bottom_z: c.bottom_z,
            entry_z: c.entry_z,
            peck: c.peck,
            dwell: c.dwell,
            first_move: c.first_move as u64, deep: c.deep.as_ref().map(Into::into),
        }
    }

    pub(super) fn to_cycle(self) -> Cycle {
        Cycle {
            kind: match self.kind {
                CycleKindDto::Spot => CycleKind::Spot,
                CycleKindDto::Drill => CycleKind::Drill,
                CycleKindDto::Peck => CycleKind::Peck,
                CycleKindDto::Deep => CycleKind::Deep,
                CycleKindDto::Tap => CycleKind::Tap,
                CycleKindDto::FloatingTap => CycleKind::FloatingTap,
                CycleKindDto::Bore => CycleKind::Bore,
                CycleKindDto::BackBore => CycleKind::BackBore,
                CycleKindDto::Ream => CycleKind::Ream,
                CycleKindDto::FineBore => CycleKind::FineBore,
            },
            xy: Point2::new(self.xy[0], self.xy[1]),
            r_z: self.r_z,
            bottom_z: self.bottom_z,
            entry_z: self.entry_z,
            peck: self.peck,
            dwell: self.dwell,
            first_move: usize::try_from(self.first_move).unwrap_or(usize::MAX), deep: self.deep.as_ref().map(Into::into),
        }
    }
}

/// A setup as files hold it (M3.2 A): the furniture it owns, by name.
/// `wcs` names the setup's one WCS entity (v54, #342); it may name an
/// entity the file does not contain - the WCS is simply not placed yet.
/// Older files held a list indexed by [`LEGACY_WCS_NAMES`] (see [`WcsDto`]).
/// `datum_from` is
/// clone provenance for the setup sheet (stage D); every stamp ignores
/// it, so it defaults and rides along for the reader, not the machinery.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SetupDto {
    pub stock: String,
    #[serde(default)]
    pub wcs: WcsDto,
    #[serde(default)]
    pub datum_from: String,
    /// v51 (#196): the setup's picked program offset as its G-word
    /// (`"G55"`). Absent - every older file, and a setup never picked -
    /// is the inferred per-operation law, so the key is the migration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_offset: Option<String>,
    /// v53 (#326): how the part sits in this setup, document -> setup
    /// frame. Absent - every older file, and a setup holding the part as
    /// modelled - is the identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_alignment: Option<AlignmentDto>,
    /// v55 (#343): the setup's own machine. Absent follows the document's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<SetupMachineDto>,
    /// v55 (#343): the setup's own post. Absent follows the document's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<SetupPostDto>,
    /// #6542: who chose the setup's own post; see `post_source_dto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_source: Option<String>,
    /// v56 (#316): the setup this one is placed relative to. Absent -
    /// every older file - links nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_to: Option<String>,
    /// v57 (#320): where the setup's stock comes from (`"own"` |
    /// `"from_previous"`). Absent - every older file, and a setup never
    /// picked - is #317's implicit rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_source: Option<String>,
    /// #389: the setup's own post options, additive (no version step).
    /// Absent follows the document's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_options: Option<SetupPostOptionsDto>,
    /// #258: the setup's own per-post script option overrides; absent
    /// follows the document's (`post_options.script`), additive (no version step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_properties: Option<
        std::collections::BTreeMap<
            String,
            std::collections::BTreeMap<String, crate::post::options::OptionValue>,
        >,
    >,
    /// #821: the setup's stated nose-to-rotary-centerline figure, mm,
    /// additive (no version step). Absent states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nose_to_axis: Option<f64>,
    /// #1031: the rated maximum rpm of the setup's chuck or collet,
    /// additive (no version step). Absent - every older file - states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workholding_max_rpm: Option<f64>,
    /// #3070: the guided sheet job's answers, additive (no version
    /// step). Absent - every older file - states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_job: Option<crate::sheet_job::SheetJob>,
    /// #3406: the setup's part-in-spindle mode, v86. Absent states none.
    /// Older readers must refuse the version rather than discard the
    /// mode and post an admitted axial Drill as ordinary milling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_in_spindle: Option<crate::part_in_spindle::PartInSpindle>,
    /// #3592: the setup's trunnion `A` pivot (machine mm) and the point
    /// its work offset is set on, v89. Absent states none. Older readers
    /// must refuse the version rather than discard the mount and post
    /// the setup on the machine file's pivot and datum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trunnion_pivot: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_datum: Option<crate::setup_trunnion::WorkDatum>,
    /// #5455: the setup's WCS origin from its rotary pivot (mm, document
    /// axes), v97. Absent states none. Older readers must refuse the
    /// version rather than discard the figure and judge the index swing
    /// about the WCS origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wcs_from_pivot: Option<[f64; 3]>,
    /// #3447: the setup's place in the program (its creation order), v77.
    /// Absent - every older file - sorts first, by name. An old reader
    /// must refuse the file rather than drop the key and post in name order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

/// A setup's WCS as files hold it. v54 (#342) writes one entity name
/// (`"wcs": "Setup2/WCS"`); v21-v53 wrote one name per `G54`..`G59` slot
/// (`"wcs": ["Setup2/G54", ...]`), which only the v53 -> v54 rung reads
/// (`project::wcs_one`). Absent is an empty name: the default entity.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum WcsDto {
    One(String),
    Slots(Vec<String>),
}

impl Default for WcsDto {
    fn default() -> Self {
        WcsDto::One(String::new())
    }
}

/// A setup's part alignment as files hold it (#326): the same
/// translation + unit quaternion (x, y, z, w) an entity's placement uses.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AlignmentDto {
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
}

impl AlignmentDto {
    #[must_use]
    pub fn from_location(l: &crate::schema::Location) -> Self {
        AlignmentDto { translation: [l.pos.x, l.pos.y, l.pos.z], rotation: l.rot }
    }

    /// The stored transform, or `None` when it is not rigid (a non-finite
    /// number, a quaternion off unit length by more than float noise).
    #[must_use]
    pub fn to_location(&self) -> Option<crate::schema::Location> {
        let [x, y, z] = self.translation;
        let q = self.rotation;
        let n2 = q.iter().map(|v| v * v).sum::<f64>();
        if !(x.is_finite() && y.is_finite() && z.is_finite()) || !n2.is_finite() || (n2 - 1.0).abs() > 1e-9 {
            return None;
        }
        Some(crate::schema::Location { pos: crate::geometry::Point3::new(x, y, z), rot: q })
    }
}

/// The fixture marker as files hold it (M3.2 stage B): a tag on a model
/// entity - the solid itself is that model's own `facets`, its placement
/// the entity's `translation`/`rotation`, and the machine's table is
/// never stored here (it derives from the `machine` key). `setup` is the
/// DECLARED binding, same grammar as `OperationDto::setup`: absent
/// means the first setup by name (the implicit-setup law), so a tagged
/// model in a setup-free document saves as one key and nothing more.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct FixtureDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// Stands still while a rotary turns the part (M13.8 (2)); absent
    /// reads false - it turns with the part, every older file's law -
    /// and false saves as no key, so such files round-trip unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// A built-in vise's parameters (#788); absent - plain steel. Kept
    /// as raw JSON so a key this build can't read is dropped with a load
    /// note, never a failed load (#812, `fixture_keys`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vise: Option<serde_json::Value>,
    /// A fixture plate's grid (#819); absent - not a plate. Same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<serde_json::Value>,
    /// Where this fixture stands on a plate (#819); same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_plate: Option<serde_json::Value>,
    /// A mod-vise jaw block's parameters (#820); same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_jaw: Option<serde_json::Value>,
    /// A built-in accessory's kind and dimensions (#789). Same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory: Option<serde_json::Value>,
    /// Editable 2D profile (spun / extruded, #744); same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<serde_json::Value>,
    /// #8329: the word that the gap under it is right; same lenient read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_word: Option<serde_json::Value>,
    /// #8305: the word that the part hangs in the jaws; an older build ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hangs: Option<serde_json::Value>,
}

/// An operation as files hold it: definition, the stamp the last generate
/// saw (raw digest; its meaning lives in `operation::current_stamp`), and
/// the cache that stamp was taken for. `stamp` present without a cache (or
/// the reverse, e.g. after an edit clears the stamp but keeps the old path
/// on screen) is legitimate and reads Stale.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OperationDto {
    /// Optional UI label; the enclosing entity name remains its stable key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Position within the setup; absent preserves legacy name order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// Un-carriable parameters dropped on a migration (#1517): non-empty blocks posting until reviewed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub needs_review: Vec<String>,
    /// #8412: the stored places follow the part of a turned setup. Absent in a file of an older version.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub places_follow: bool,
    /// True when created by the setup's "Probe work offset" toggle (#6645, v110);
    /// absent reads false so existing projects keep user probes distinct.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setup_work_offset_probe: bool,
    pub tool: String,
    pub src: SrcDto,
    pub params: ParamsDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<PathDto>,
    /// Gzipped + base64-encoded `PathDto` for large toolpath caches (#5574).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_gz: Option<String>,
    /// The setup this operation machines in (M3.2 A). Absent means the
    /// first setup by name - exactly what every pre-v21 operation was
    /// (the implicit-setup law), so a v21 save of a setup-free document
    /// is byte-identical to its v20 save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// The area controls (M11.5). Absent means the identity - what every
    /// earlier file held - and an untouched operation writes nothing, so
    /// no version bump (the v22 `axis` precedent).
    #[serde(default, skip_serializing_if = "AreaDto::is_default")]
    pub area: AreaDto,
    /// The op's coolant (#112), `off` / `flood` / `mist` /
    /// `through-tool`. Absent reads flood - every earlier file's post -
    /// and flood writes no key, so older files round-trip byte for byte
    /// with no version bump (the `area` precedent).
    #[serde(default, skip_serializing_if = "crate::operation::CoolantMode::is_default")]
    pub coolant: crate::operation::CoolantMode,
    /// The op's after-action (#110), `optional-stop` / `program-stop` /
    /// `go-home`; absent reads none (carry on), the coolant's law.
    #[serde(default, skip_serializing_if = "crate::operation::AfterOperation::is_default")]
    pub after: crate::operation::AfterOperation,
    /// Left out of the posted program (#110); absent reads false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suppressed: bool,
    /// Optional per-operation spindle speed override in rpm (#5172);
    /// absent uses the tool's rpm (byte-identical to earlier saves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_rpm: Option<f64>,
    /// Why the last generation failed (#4480); absent - no record, so no
    /// version bump (the `area` precedent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<super::FailureDto>,
    /// #7729: the probe measurement results imported from a controller
    /// log; absent - no import, so no version bump (the `area` and
    /// `failure` precedent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probe_results: Option<super::ProbeResultsDto>,
}

impl MoveDto {
    /// Every float is written exact (#5790): the shortest decimal that
    /// parses back to the same double (serde_json with
    /// `float_roundtrip`), so an open gives back the bits of the
    /// session and save-load-save is byte-identical. No lattice snap
    /// here: a snapped value can land on a rounding tie of the post
    /// (0.0005) that the session's value is just under, and one job
    /// then posted two programs. A file that an earlier version wrote
    /// keeps its snapped values.
    fn from_move(m: &Move) -> Self {
        let xyz = |p: Point3| [p.x, p.y, p.z];
        MoveDto {
            kind: match m.kind {
                MoveKind::Rapid => MoveKindDto::Rapid,
                MoveKind::Feed => MoveKindDto::Feed,
                MoveKind::Plunge => MoveKindDto::Plunge,
            },
            from: xyz(m.from),
            to: xyz(m.to),
            feed: m.feed,
            arc: m.arc.map(|a| ArcDto {
                center: [a.center.x, a.center.y],
                ccw: a.ccw,
                plane: ArcPlaneDto::from_plane(a.plane),
            }),
            // Exact, as the coordinates: the opened path takes the
            // code paths (prismatic or tilted) that the session took.
            axis: m.axis,
            rotary: m.rotary,
        }
    }

    pub(super) fn to_move(self) -> Move {
        let m = Move::new(
            match self.kind {
                MoveKindDto::Rapid => MoveKind::Rapid,
                MoveKindDto::Feed => MoveKind::Feed,
                MoveKindDto::Plunge => MoveKind::Plunge,
            },
            Point3::new(self.from[0], self.from[1], self.from[2]),
            Point3::new(self.to[0], self.to[1], self.to[2]),
            self.feed,
        );
        // VERBATIM, not `with_arc_in`: that door snaps the center to
        // the lattice, and from_move writes the session's exact center
        // (#5790). A snap here would move an off-lattice center (an
        // upright 3+2 arc shifted by an off-lattice tilt origin) by up
        // to 0.5 um, so the reopened path would differ from the
        // session's and save-load-save would not be byte-identical. A
        // non-finite center is still refused at load (validate.rs,
        // `Move::is_finite`).
        let mut m = m;
        m.arc = self.arc.map(|a| {
            crate::cl::ArcMove::in_plane(
                Point2::new(a.center[0], a.center[1]),
                a.ccw,
                a.plane.to_plane(),
            )
        });
        // VERBATIM, not `with_axis`: the file's numbers are the law -
        // re-normalizing on load would move a saved axis by bits and
        // break the save-load-save byte identity (from_move writes
        // the session's exact components, #5790).
        let mut m = m.attach_axis(self.axis);
        // Verbatim too: the stored angle is the session's.
        m.rotary = self.rotary.filter(|c| c.is_finite());
        m
    }
}

impl PathDto {
    pub(super) fn from_cache(t: &ToolpathCache) -> Self {
        PathDto {
            moves: t.path.moves.iter().map(MoveDto::from_move).collect(),
            warnings: t.warnings.clone(),
            cycles: t.path.cycles.iter().map(CycleDto::from_cycle).collect(),
            notes: t.path.notes.clone(),
            comps: t.path.comps.iter().map(CompSpanDto::from_span).collect(),
            threads: t.path.threads.iter().map(super::thread_dto::ThreadCycleDto::from_cycle).collect(),
            probes: t.path.probes.iter().map(super::touch_dto::ProbeTouchDto::from_touch).collect(),
            breaks: t.path.breaks.iter().map(super::break_dto::EdgeBreakDto::from_break).collect(),
            plasma: t.path.plasma.as_ref().map(super::plasma_dto::PlasmaCutDto::from_cut),
            skipped: t.path.skipped,
            lost: t.path.lost.clone(),
        }
    }

    pub(super) fn to_cache(&self) -> ToolpathCache {
        let mut path = Toolpath::new(self.moves.iter().map(|m| m.to_move()).collect());
        path.cycles = self.cycles.iter().copied().map(CycleDto::to_cycle).collect();
        path.notes = self.notes.clone();
        // A span that does not chain onto the loaded moves is not
        // trusted (the dump refuses it by name too): the file's bytes
        // are the law, the sanity door is the reader's.
        path.comps = self
            .comps
            .iter()
            .map(CompSpanDto::to_span)
            .filter(|c| c.is_sane(&path.moves))
            .collect();
        path.probes = super::touch_dto::load(&self.probes, &path.moves);
        path.threads = self.threads.iter().filter_map(|t| t.to_cycle(&path.moves)).collect();
        path.breaks = super::break_dto::load(&self.breaks);
        path.plasma = self.plasma.as_ref().and_then(|p| p.load(&path.moves));
        path.skipped = self.skipped;
        path.lost = self.lost.clone();
        ToolpathCache::new(path, self.warnings.clone())
    }
}

#[derive(Serialize, Deserialize)]
pub struct EntityDto {
    pub name: String,
    pub translation: [f64; 3],
    /// Unit quaternion (x, y, z, w). Defaulted so v1 files parse; the v1 -> v2
    /// migration below makes that choice explicit rather than implicit.
    #[serde(default = "identity_rotation")]
    pub rotation: [f64; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facets: Option<Vec<[[f64; 3]; 3]>>, // a, b, c per triangle
    /// Geometry-revision counter (M3.1, `schema::Revision`). Absent means 0,
    /// which is what every pre-v20 file held; a model always carries >= 1
    /// (import stamps the first landing), so this key never appears on
    /// setup furniture and a v20 save of a pre-M3.1 document is byte-shape
    /// identical to its v19 save.
    #[serde(default, skip_serializing_if = "is_unrevised")]
    pub rev: u64,
    /// The chord error (mm) of a model imported coarser than the STEP
    /// importer promises (#864, `schema::ReducedFidelity`), and of a
    /// stock copied from one (#1056: the copy carries it). Absent on
    /// every other entity, so a document without such a model - and every
    /// file from before the key existed - saves byte for byte as it did
    /// and loads as full fidelity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coarse_mm: Option<f64>,
    /// Only file tolerance caused the recorded chord. Missing means strict.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub file_tolerance: bool,
    /// #4670 (v95): why a STEP import kept a coarser mesh. Absent means general.
    #[serde(default, skip_serializing_if = "crate::schema::CoarseCause::is_default")]
    pub coarse_cause: crate::schema::CoarseCause,
    /// #1056 (v59): this mesh's fidelity is not known - a model or stock
    /// copy from a file saved before CamCraft recorded it. Its operations
    /// are refused at the post until the model is re-imported. Absent is
    /// false; never written beside `coarse_mm`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fidelity_unknown: bool,
    /// #1610: the hole of a model imported from a STEP closed shell that
    /// meshes open (`schema::MeshOpen`), written only beside
    /// `fidelity_unknown` on such a model or (#1700) a stock copied from it. An old reader dropping it keeps the mark and
    /// still refuses every operation on the model; only the words go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_open: Option<String>,
    /// #917: the closed solids of a model's facets, `[start, end)` index
    /// pairs (`schema::SolidRanges`), written only for two or more.
    /// Absent is one soup - every older file - so no version step: an old
    /// reader that drops it reads the soup, and refuses by name where it
    /// is non-manifold. Pairs that do not tile the facets are dropped at
    /// load with a logged note, never trusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solids: Option<Vec<[usize; 2]>>,
    /// #1339: who vouched for this model's mesh while its fidelity was
    /// unknown (`schema::FidelityVouched`), written only on a model with
    /// no fidelity flag. An old reader dropping it loads the same
    /// unmarked model; only the name goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fidelity_vouched: Option<super::VouchDto>,
    /// The STEP facet budget a model was imported under when it is not the
    /// default (#1054, `schema::StepBudget`). Absent everywhere else, so a
    /// file from before the key existed - and every default import - reads
    /// as `step_budget::DEFAULT` and saves byte for byte as it did. An old
    /// reader dropping it loses only the record: the facets are stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet_budget: Option<u64>,
    /// Raw STEP text preserved on entities imported from STEP (#744).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_source: Option<String>,
    /// #2463 (v72): the file a linked model was imported from and its
    /// SHA-256. Absent: not linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<super::SourceDto>,
    /// #3915: SolidCraft's face names of a model imported from a `.sc`
    /// file, and the facets each named face became (`schema::SourceFaces`).
    /// No version step (the `solids` precedent): an old reader drops it
    /// and only loses the follow by name at the next re-import. A record
    /// that does not read or does not tile the facets is dropped at load.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::source_faces_dto::lenient")]
    pub source_faces: Option<super::source_faces_dto::SourceFacesDto>,
    /// #6594: a STEP model's B-rep face table (`schema::BrepFaces`). No version step: an older build ignores
    /// the key (no `deny_unknown_fields`). A table that does not read, tile or fit its facets is dropped at load.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::brep_faces_dto::lenient")]
    pub brep_faces: Option<super::brep_faces_dto::BrepFacesDto>,
    /// #6374: the modeled threads a STEP import found (`modeled_threads`). No version step: an old reader drops it and reads the model as threads not checked. A record that does not read or is not valid is dropped at load.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::modeled_threads_dto::lenient")]
    pub modeled_threads: Option<super::modeled_threads_dto::ModeledThreadsDto>,
    /// Absent means Model; only non-model entities carry the tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<EntityKind>,
    /// Stock parameters; present exactly when `kind == Some(Stock)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<StockDto>,
    /// #7741: additive (no version step): true on a setup stock cloned by
    /// `CreateSetup` before any explicit `SetStock` on that setup.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub copied_stock: bool,
    /// #1094: a from-model stock's source model is raw stock only, not
    /// judged as the part. Absent is false - every older file judges it,
    /// and an older reader that drops the key judges more, never less.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raw_stock_only: bool,
    /// #1094: the fingerprint of the source model's geometry the mark was
    /// set on (`stock_print::to_text`). The mark loads only with it; a
    /// flag without it (an early file, or by hand) loads unmarked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_stock_print: Option<String>,
    /// #2015 (v64): the stock's workpiece material word, which picks
    /// the tools' cutting-data rows for its setup. Absent states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_material: Option<super::StockMaterialWord>,
    /// Tool definition; present exactly when `kind == Some(Tool)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolDto>,
    /// Operation definition (+ cached path); present exactly when
    /// `kind == Some(Operation)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<OperationDto>,
    /// Setup definition; present exactly when `kind == Some(Setup)`
    /// (M3.2 A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<SetupDto>,
    /// Fixture marker (M3.2 B); present exactly on an UNTAGGED-kind
    /// (Model) entity - a fixture is a model that collision checks
    /// respect, so it borrows the model row's geometry, never a kind
    /// of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<FixtureDto>,
    /// A Pause / Home entry (#155); present exactly when
    /// `kind == Some(Entry)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<super::program_entry_dto::ProgramEntryDto>,
    /// A pattern folder (#3012); present exactly when
    /// `kind == Some(Pattern)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<super::pattern_dto::PatternDto>,
    /// A persistent model group (#4596); present exactly when
    /// `kind == Some(ModelGroup)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_group: Option<super::model_group_dto::ModelGroupDto>,
    /// A shared geometry (#5985); present exactly when
    /// `kind == Some(Geometry)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<super::shared_geometry_dto::SharedGeometryDto>,
    /// A DXF profile's drawing (#1862); present exactly when
    /// `kind == Some(Sketch)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<super::sketch_dto::SketchDto>,
    /// #1720 (v67): a WCS row's flipped axes; present only on a WCS
    /// with at least one axis flipped. Absent is no flip - every older
    /// file. The post mirrors a flipped X or Y (#1649).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip: Option<WcsFlipDto>,
}
