use super::*;

use crate::machining2d::FaceHoles;

// #6509 review: the tilt record lives in its own file (the 400-line law).
#[path = "tilt_dto.rs"]
mod tilt_dto;
pub use tilt_dto::TiltDto;
#[path = "finish_pattern_dto.rs"]
mod finish_pattern_dto;
pub use finish_pattern_dto::FinishPatternDto;
// #3482: the drill cycle record and its two conversions (the 400-line law).
#[path = "cycle_dto.rs"]
mod cycle_dto;
pub use cycle_dto::CycleChoiceDto;

/// #1864: per-chain side and direction override row inside `ParamsDto::Contour`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ChainOverrideDto {
    pub entity: String,
    pub chain: ChainIdDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ChainSideDto>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse: bool,
}

impl ChainOverrideDto {
    pub(super) fn from_op(o: &crate::operation::ChainOverride) -> Self {
        Self {
            entity: o.entity.clone(),
            chain: ChainIdDto(o.chain),
            side: o.side.map(area::chain_side_dto),
            reverse: o.reverse,
        }
    }

    pub(super) fn to_op(&self) -> crate::operation::ChainOverride {
        crate::operation::ChainOverride {
            entity: self.entity.clone(),
            chain: self.chain.0,
            side: self.side.map(area::chain_side_of),
            reverse: self.reverse,
        }
    }
}

/// Which point of a twist drill `break_through` is measured from (#2441).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BreakThroughFromDto {
    #[default]
    FullDiameter,
    Tip,
}

/// The file mirror of `operation::OpParams`, tool-free by the same rule as
/// the domain type: the diameter lives in the tool, never a parameter.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ParamsDto {
    Face {
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        floor_stock: f64,
        stepover: f64,
        clearance_z: HeightDto,
        cut_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// Declared at v5, wired in step 4: absent (or the defaults) is
        /// exactly the legacy single-level face.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top_z: Option<HeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepdown: Option<f64>,
        /// #2832 equal-steps ladder: absent (and written only when ON)
        /// is the remainder ladder every earlier file held - no version
        /// step, the same pure default as `blend_turns`.
        #[serde(default, skip_serializing_if = "is_false")]
        equal_steps: bool,
        /// M11.1 A turning-point blends: absent (and written only when
        /// ON) is the sharp serpentine every earlier file held - no
        /// version step, the same pure default as `tilt`.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        /// #1759 arc radius: absent on every earlier file - no version
        /// step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// M13.11 hole law: absent (and written only when not the
        /// default) is `lift` - a file that predates the word lifts
        /// over its holes, the safe reading; no version step.
        #[serde(default, skip_serializing_if = "FaceHolesDto::is_default")]
        holes: FaceHolesDto,
        /// Declared at v22-era M5.1 B: absent is no index - the
        /// prismatic op every earlier file held.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    Contour {
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        floor_stock: f64,
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        retract_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        lead: LeadDto,
        tolerance: f64,
        tab_count: u32,
        tab_width: f64,
        tab_height: f64,
        /// Declared at v7, wired with the side feature: absent is exactly
        /// `auto`, the choice every pre-v7 contour file silently had -
        /// Auto resolves at generate, so the stored path never changes.
        #[serde(default)]
        side: SideDto,
        /// Absent means `plunge` - the graze at the lead-in every
        /// contour posted before M8.2 A gave the wall ladder an entry
        /// field at all (additive defaults: the format version does
        /// not move).
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; absent means the seed's
        /// 1.0 mm, the same default the pockets carry.
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// M11.1 B turning-point blends: absent (written only when ON)
        /// is the sharp walk every earlier file held - no version step.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        /// #1759 arc radius: absent on every earlier file - no version
        /// step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// Level to level: absent is `retract_reenter`, the transition
        /// every earlier file posted - written only when the user picks
        /// the stay-down ramp, so no version step.
        #[serde(default, skip_serializing_if = "LevelLinkDto::is_default")]
        level_link: LevelLinkDto,
        /// The stay-down ramp's maximum angle, degrees; absent is the
        /// 3 deg default, written only when it differs.
        #[serde(
            default = "default_level_ramp_angle",
            skip_serializing_if = "is_default_level_ramp"
        )]
        ramp_angle: f64,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        /// #1864: optional per-chain side and direction overrides for DXF
        /// sketch contours; absent on every pre-v74 file.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        chain_overrides: Vec<ChainOverrideDto>,
        /// #4303: the radial finish sequence; absent is the single pass
        /// of every earlier file. A file that holds it says v90.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finish: Option<ContourFinishDto>,
        /// #4303: the finish feed override; absent follows `feed`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finish_feed: Option<f64>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    Pocket {
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        floor_stock: f64,
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        strategy: StrategyDto,
        /// Declared at v5, wired in step 5: absent is exactly "hop to
        /// clearance", the behavior every pre-v5 pocket had.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        /// Absent means `plunge` - the climb-and-dive every pocket
        /// posted before M5.1 H gave the planar ladder an entry field
        /// at all (additive defaults: the format version does not move).
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; absent means the seed's
        /// 1.0 mm, the same default the 3-D pocket carries.
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// Read only when `strategy` is Adaptive; absent means the
        /// law's 45° (`pocket3d`'s law, same word). Pre-H files that
        /// stored Adaptive meant the waterline alias - they now ring
        /// at r(1 - cos 45); RECOMMENDED.md owns that statement.
        /// The pre-M11.4 word: the contact angle in degrees. Still READ
        /// (absent meant the law's 45 deg), converted to `optimal_load`
        /// in memory on load - exact, `crate::load` - and never written
        /// again: a saved file carries `optimal_load` instead (additive,
        /// the format version does not move; M11.4 B).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_engagement: Option<f64>,
        /// M11.4 B: the adaptive optimal load, radial width as a fraction
        /// of the tool diameter (ae/D; the page shows it in % of D).
        /// Absent on every older file, which reads `max_engagement`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        optimal_load: Option<f64>,
        /// M11.1 C turning-point blends: absent (written only when ON)
        /// is the sharp walk every earlier file held - no version step.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        /// #1733 corner arc radius: absent (the tool radius) on every
        /// earlier file - no version step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// #1489 rest machining: absent is off on every earlier file -
        /// no version step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<RestDto>,
        /// #2400 corner relief: absent is off on every earlier file - no version step.
        #[serde(default, skip_serializing_if = "CornerReliefDto::is_default")]
        corner_relief: CornerReliefDto,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        /// #3354 where each level's rings start (the 2D Offset key of
        /// #3316): absent is `auto` on every earlier file - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// 2D Adaptive (M2.4 A): the pocket arm without the strategy tag -
    /// the kind fixes the ladder; every default the pocket needs, this
    /// arm states (the fields arrived with the kind, v43).
    Adaptive2D {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        #[serde(default)]
        entry: EntryDto,
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// Pre-M11.4 Spiral files stored the contact angle in `max_engagement`
        /// with `optimal_load` absent (converted via `load_from_file`). For
        /// M11.4+ files (`optimal_load` present), this holds #1588's
        /// Trochoidal engagement limit (deg; absent means 90 deg).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_engagement: Option<f64>,
        /// M11.4 B: the adaptive optimal load, radial width as a fraction
        /// of the tool diameter (ae/D; the page shows it in % of D).
        /// Absent on every older file, which reads `max_engagement`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        optimal_load: Option<f64>,
        /// #1509: how the region is cleared. Absent on every older file,
        /// which reads as `spiral` - the path those files always cut.
        #[serde(default)]
        method: AdaptiveMethodDto,
        /// #1588: return between trochoidal loops (`auto`, `microlift`,
        /// `retract`); absent reads as `auto`.
        #[serde(default, rename = "return")]
        troch_return: AdaptiveTrochReturnDto,
        /// #1588: microlift height (mm); read when `return` is `microlift`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lift: Option<f64>,
        /// #1588: return feed (mm/min); absent uses cutting `feed`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        return_feed: Option<f64>,
        /// #1588: loop width (mm); absent uses all medial room.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        loop_width: Option<f64>,
        /// #1733 arc turns: absent (written only when ON) is the sharp
        /// walk every earlier file held - no version step.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        /// #1733 corner arc radius: absent (the tool radius) on every
        /// earlier file - no version step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// #1446 rest machining: absent is off on every earlier file -
        /// no version step. Only `source: previous_operations` is taken.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<RestDto>,
        /// #2400 corner relief: absent is off on every earlier file.
        #[serde(default, skip_serializing_if = "CornerReliefDto::is_default")]
        corner_relief: CornerReliefDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        /// #3355 where each level's passes start: absent is `auto`, the
        /// order every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// 2D Offset (M2.4 A): the same arm minus the engagement door -
    /// style-A rings are spaced by the stepover alone.
    Offset2D {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        #[serde(default)]
        entry: EntryDto,
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// #1733 arc turns: absent (written only when ON) is the sharp
        /// walk every earlier file held - no version step.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        /// #1733 corner arc radius: absent (the tool radius) on every
        /// earlier file - no version step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// #2400 corner relief: absent is off on every earlier file.
        #[serde(default, skip_serializing_if = "CornerReliefDto::is_default")]
        corner_relief: CornerReliefDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        /// #3316 where each level's rings start: absent is `auto`, the
        /// order every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Engraving (M2.4 B): the trace arm verbatim under the new tag -
    /// the twin law again, so the arms state the same shape by
    /// construction (the fields arrived with the kind, v44).
    Engrave {
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        /// #2832 equal-steps ladder: absent (and written only when ON)
        /// is the remainder ladder every earlier file held - no version
        /// step, the same pure default as `blend_turns`.
        #[serde(default, skip_serializing_if = "is_false")]
        equal_steps: bool,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// V-carve (#1443): a new arm, appended. An older build refuses a
    /// file with this arm by its name (the sinker side burn's law); no
    /// version step.
    VCarve {
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        flat_clear: bool,
        flat_stepover: f64,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// 2D chamfer (M2.4 B): the two authored face numbers and three
    /// heights - no bottom key exists, because the face's depth is
    /// derived (the variant docs' law: a second number for the same
    /// line could only disagree with the first). The tag follows the
    /// 2D family's shipped grammar (`adaptive2_d`, `offset2_d`), not
    /// the `pocket3d` rename - the twins' word shape is the newer
    /// precedent the table already speaks.
    Chamfer2D {
        width: f64,
        angle_deg: f64,
        /// #3153: an absent key is the ideal-tip cone band, which is
        /// exactly what every older chamfer project used.
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        minimum_cone_radius: f64,
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default)]
        side: SideDto,
        tolerance: f64,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Circular pocket / vault (M2.4 B): the pocket's arm with the
    /// authored disk's two numbers in place of a picked region -
    /// `center` rides the wire like the slot's endpoints, as `vault`
    /// is the dome law's one bool (the fields arrived with the
    /// kind, v44).
    Circular {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        center: [f64; 2],
        radius: f64,
        vault: bool,
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default)]
        entry: EntryDto,
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    Slot {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        a: [f64; 2],
        b: [f64; 2],
        width: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        stepover: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// Absent means `plunge` - the wall dive at the pass start
        /// every slot posted before M8.2 C gave the ladder an entry
        /// field at all (additive defaults: the format version does
        /// not move).
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; absent means the seed's
        /// 1.0 mm, the same default the pockets carry.
        #[serde(default = "default_helix_radius")]
        helix_radius: f64,
        /// #1759 arc turns at the row ends and their radius: absent
        /// (written only when set) on every earlier file - no version
        /// step.
        #[serde(default, skip_serializing_if = "is_false")]
        blend_turns: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blend_radius: Option<f64>,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        /// #1731: how far the pass runs past `a` / past `b`, mm. Absent
        /// (and not written) when zero, so earlier files and saves stay
        /// byte-identical.
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        extend_start: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        extend_end: f64,
        /// #4741: absent is the flat floor of every earlier file.
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        floor_radius: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    Trace {
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        /// #2832 equal-steps ladder: absent (and written only when ON)
        /// is the remainder ladder every earlier file held - no version
        /// step, the same pure default as `blend_turns`.
        #[serde(default, skip_serializing_if = "is_false")]
        equal_steps: bool,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// 3+2 index; see the Face arm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tilt: Option<TiltDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
        /// #6509: the edge-follow record (v100).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge: Option<super::edge_follow_dto::EdgeFollowDto>,
    },
    /// Declared at v10 with the drilling operation. The hole list is
    /// params data, not a live query: what recognition (or a typed edit)
    /// produced is what the file holds, and the source digest makes a
    /// moved model mark the op Stale beside it.
    Drill {
        clearance_z: HeightDto,
        /// Absent means the hop-to-clearance every drilling default
        /// uses, like the pocket family's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        /// The whole-pattern depth override; absent is each hole's own
        /// floor - the normal shape, so `skip_serializing_if` keeps the
        /// common file lean.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bottom_z: Option<HeightDto>,
        cycle: CycleChoiceDto,
        peck: f64,
        dwell: f64,
        feed: f64,
        plunge_feed: f64,
        holes: Vec<HoleDto>,
        /// The radial list (M5.2 F2). Absent - the common shape, since
        /// a mill document's list is empty and `skip` keeps the file
        /// byte-identical to a pre-v40 one - is "no cross holes".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cross: Vec<CrossHoleDto>,
        /// #1557 (v63): the through-hole break-through, mm. Absent - every
        /// older file - is the kind's own default; written only when stated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        break_through: Option<f64>,
        /// #2441 (v68): `break_through` measures from the full diameter (`"full_diameter"`, new default) or the tip (`"tip"`, key absent before v68).
        #[serde(default)]
        break_through_from: Option<BreakThroughFromDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
        /// #4095 (v108): the deep-hole pecking group; absent is off, and the file keeps its version.
        #[serde(default, skip_serializing_if = "Option::is_none")] deep_peck: Option<super::deep_peck_dto::DeepPeckDto>,
    },
    /// Declared at v11 with the 3-D pocket. No footprint on the wire:
    /// a 3-D op's machine area is the model's silhouette at generation
    /// time (the level law reads the mesh, not picks), and the source
    /// digest is what marks a moved model Stale beside it. The rename
    /// states the tag - the automatic snake_case of `Pocket3D` would be
    /// `pocket3_d`, and a file contract deserves the cleaner word.
    #[serde(rename = "pocket3d")]
    Pocket3D {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        strategy: StrategyDto,
        /// Absent means hop-to-clearance, the pocket family's law.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; a stored number is the
        /// user's choice, never a stale derivation from the tool.
        helix_radius: f64,
        /// Absent means off: the v11 files predate the rest pass, and
        /// the plain level ladder is exactly what they generated.
        #[serde(default)]
        rest_rough: bool,
        /// #1591: how an Adaptive level is cleared. Absent on every
        /// older file, which reads as `spiral` - the path those files
        /// always cut. Written as a word, like 2D Adaptive's (#1509), so
        /// an MCP patch can name either value.
        #[serde(default)]
        method: AdaptiveMethodDto,
        /// (v13: read only when `strategy` is `Adaptive`; v12 files can
        /// carry no Adaptive ring family to feed it.)
        /// The pre-M11.4 word: the contact angle in degrees. Still READ
        /// (absent meant the law's 45 deg), converted to `optimal_load`
        /// in memory on load - exact, `crate::load` - and never written
        /// again: a saved file carries `optimal_load` instead (additive,
        /// the format version does not move; M11.4 B).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_engagement: Option<f64>,
        /// M11.4 B: the adaptive optimal load, radial width as a fraction
        /// of the tool diameter (ae/D; the page shows it in % of D).
        /// Absent on every older file, which reads `max_engagement`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        optimal_load: Option<f64>,
        /// Absent means off: v13 files posted every F word at the
        /// programmed feed, which is exactly what "no modulation"
        /// means for them.
        #[serde(default)]
        feed_opt: bool,
        /// Absent means off: the offset-shell roughing (M2.5 F)
        /// arrived after every stored file, and the level ladder is
        /// exactly what they generated. An append-only key - the
        /// version stands, per the step-up law for keys whose absence
        /// IS the old behavior.
        #[serde(default)]
        shell: bool,
        /// #3361 where each level's rings start: absent is `auto`, the
        /// order every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v15 with the waterline. The rename states the tag
    /// for the same reason `pocket3d` does - the automatic snake_case
    /// of `Finish3D` would be `finish3_d`, and a file contract
    /// deserves the cleaner word. A ball's stepdown is no key: the
    /// scallop law derives it from tolerance and tool, so storing one
    /// could only disagree with the two numbers that author it (#1531's
    /// `stepdown` is a flat or bull-nose Waterline's, which no law
    /// derives). v16 added the
    /// pattern (absent means `waterline`, what every v15 file ran)
    /// and the raster stepover - the one number the law does not
    /// author, because a stored override states a machinist's
    /// decision, not the tolerance's derivation.
    #[serde(rename = "finish3d")]
    Finish3D {
        /// Absent means Waterline (the v15 truth).
        #[serde(default)]
        pattern: FinishPatternDto,
        /// Absent means 0 degrees, along +X.
        #[serde(default)]
        direction_angle: f64,
        /// Absent follows the stepover cos-law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        tolerance: f64,
        /// #4627: absent means Auto - the cusp height's quarter split of
        /// every older file. A stated value is the largest error a fitted
        /// line or arc may leave. Absent spells None like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        #[serde(default, skip_serializing_if = "is_zero_f64")] // #8072: 0 stays unwritten
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// Absent means hop-to-clearance, the pocket family's law.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        /// Absent means no ramping - the hop, what every pre-v17 file
        /// ran (M2.2e). Written always, like `climb`.
        #[serde(default)]
        ramp: bool,
        /// Absent means the march's own floor (delta0/4096), what
        /// every pre-v18 file ran (M2.2e surface finish). Absent
        /// spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_step: Option<f64>,
        /// Absent means 45 degrees - the slope limit the raster's
        /// shallow jurisdiction already grants, hence exactly what
        /// v17's chain certified (M2.2e surface finish). Written
        /// always, like `ramp`.
        #[serde(default = "default_ramp_angle")]
        ramp_angle: f64,
        /// Absent means the vertical plunge - the tangent entry every
        /// pre-0.5 file cut, byte for byte (M8.2 B). Written always,
        /// like `ramp`.
        #[serde(default)]
        entry_ramp: bool,
        /// Absent means the scallop law `2√(r·tol)` spaces the ring
        /// ladder - what every v45 file and every pattern but Steep-
        /// and-shallow runs (M2.5 A). Absent spells None exactly like
        /// `stepover`: the derived ladder is authored by the two
        /// numbers already in the file, not stored a third time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        steep_stepover: Option<f64>,
        /// Absent means "no reference ball was named": Pencil keeps
        /// every concave corner its locus rests on, Corner always cuts
        /// its own band (M2.5 B). Absent spells None exactly like
        /// `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pencil_reference: Option<f64>,
        /// Absent means no land model: the path rides the model's own
        /// surface, holes and all - what every older file ran (#1196).
        /// Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_openings: Option<f64>,
        /// Absent means `jump` - the retract/clearance hop every
        /// pre-gap-link file ran. Written always, like `ramp`;
        /// `jump` and `straight` are new words in an existing
        /// grammar, so no version step-up.
        #[serde(default)]
        gap_link: GapLinkDto,
        /// Absent means the waterline ring pass runs on steep flanks,
        /// what every older file ran (#2811). Written always, like `ramp`.
        #[serde(default = "default_true")]
        waterlines: bool,
        /// #1531: the stepdown of a flat or bull-nose Waterline. Absent
        /// spells None exactly like `stepover`: every older file, and
        /// every ball finish.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepdown: Option<f64>,
        /// #3362 where the nested offset loops start: absent is
        /// `auto`, the order every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        /// The holder tilt's widest lean, degrees: absent keeps the tool
        /// on the setup's axis, what every older file cut - no version
        /// step. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder_tilt: Option<f64>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
        /// #5591 the boundary pass and its feed: absent is off and the
        /// operation's feed, what every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "is_false")]
        boundary_pass: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        boundary_feed: Option<f64>,
    },
    /// Declared at v48 with the deburr ride (M2.5 E B). `Deburr`'s
    /// automatic snake_case tag IS the clean word - no rename needed -
    /// and the six keys are the kind's whole content: `width` is the
    /// one authored number (the tip's depth follows from it and the
    /// TOOL, never stored, per the tool-free rule), and the kernel
    /// hops every run to `clearance_z` itself, so there is no
    /// `retract_z` key to be absent. A v47 file cannot contain this
    /// variant (the arrival law).
    Deburr {
        width: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        /// #1888, additive: each key is absent at its rest value, so a
        /// file from before the keys reads as the ride it stored (no
        /// exclusion, every crease, every hole) and saves unchanged.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        exclude_edges: Vec<GeoSelDto>,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        min_edge_angle_deg: f64,
        #[serde(default, skip_serializing_if = "is_false")]
        exclude_holes: bool,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        hole_min_diameter: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        hole_max_diameter: f64,
        /// #1889: absent in each earlier file, which reads as the
        /// default (`skip_with_note`). Always written, so that an MCP
        /// patch and `list_operation_types` see the field.
        #[serde(default)]
        unreachable: UnreachableDto,
        /// #1890: absent in each file before v75, which reads as one
        /// Constant Width chamfer pass. Always written.
        #[serde(default)]
        break_mode: BreakModeDto,
        #[serde(default = "default_break_depth")]
        break_depth: f64,
        #[serde(default)]
        break_profile: BreakProfileDto,
        #[serde(default = "default_passes")]
        passes: u32,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v24 with the simultaneous-axis kinds (M5.1 stage
    /// C). The renames state the tags for the familiar reason - the
    /// automatic snake_case of `Contour5D` would be `contour5_d`,
    /// and a file contract deserves the cleaner word. No `pattern`
    /// key: the kind IS the choice of kinematic (the two-kinds-not-
    /// one-table decision), and no stepdown/ramp/min_step keys: the
    /// scallop law authors the ladder and the plunge owns the
    /// entry. The axis trio is written always - it is the whole
    /// content of the kind, and an absent lean would silently
    /// re-post someone's tilted program vertical.
    #[serde(rename = "contour5d")]
    Contour5D {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// Absent means hop-to-clearance, the pocket family's law.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// Absent means off - the pose law every v28 file ran (M5.1
        /// stage F).
        #[serde(default)]
        shank_avoid: bool,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v24, the parallel twin (M5.1 stage C). The one
    /// extra field is the raster's optional stepover, absent-means-
    /// derived exactly as the finish's.
    #[serde(rename = "parallel5d")]
    Parallel5D {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        /// Absent follows the stepover cos-law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// Absent means off, the contour's twin above.
        #[serde(default)]
        shank_avoid: bool,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v25 with the swarf family (M5.1 stage D). The
    /// parallel's shape field for field - the ruling is not a
    /// parameter but a reading of the model, and the file that
    /// carries no model can no more state it than a contour file
    /// can state an edge's hash that isn't there.
    #[serde(rename = "swarf")]
    Swarf {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        /// Absent follows the stepover cos-law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// The ladder's one extra word: the count of tolerance rungs,
    /// written always - the kind IS the ladder, and an absent count
    /// would silently re-post someone's roughing program as a
    /// single finish pass. The range 1..4 is the door's, at load.
    #[serde(rename = "advanced_swarf")]
    AdvancedSwarf {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        passes: u32,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v26 with the rotary twins (M5.1 stage E). The
    /// contour's shape field for field - the axis of revolution is a
    /// reading of the model, not a parameter, and the automatic
    /// snake_case needs no rename here: the names were never awkward.
    RotaryContour {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        /// #2774 (v85): the radial heights about the fitted axis. Absent
        /// is the Z-plane law every older file ran.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clearance_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bottom_r: Option<RadialHeightDto>,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        /// Absent means hop-to-clearance, the pocket family's law.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// #7479, additive (no version step, the serde-default law): the
        /// tangential lead of each pass. Absent (every older file) is off;
        /// written only when a lead is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass_lead: Option<RotaryLeadDto>,
        /// #2772 parts 1-2 (v81): the op's own stated rotation axis,
        /// a direction through the setup's work offset origin that
        /// overrides the machine's stated rotary line. Absent is what
        /// every v77 file stated: follow the machine, else fit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stated_axis: Option<[f64; 3]>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// The parallel twin's shape: the raster's optional stepover,
    /// absent-means-derived exactly as the finish's (M5.1 stage E).
    RotaryParallel {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        /// Absent follows the stepover cos-law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        /// #2774 (v85): the radial heights, absent on every older file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clearance_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bottom_r: Option<RadialHeightDto>,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// #7479, additive (no version step, the serde-default law): the
        /// tangential lead of each pass. Absent (every older file) is off;
        /// written only when a lead is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass_lead: Option<RotaryLeadDto>,
        /// #2772 parts 1-2 (v81): the op's own stated rotation axis -
        /// see `RotaryContour`'s `stated_axis`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stated_axis: Option<[f64; 3]>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
        /// #7409, additive (no version step-up, the GapLink law): the
        /// radial stock to leave, mm. Absent (every older file) is 0 - the
        /// program on the part. Written only when it is not 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stock_to_leave: Option<f64>,
        /// #7472, additive (no version step-up, the GapLink law; Rotary
        /// Flow's keys of #7470): the radial stepdown, mm. Absent (every
        /// older file) is one level at full depth. Written only when set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepdown: Option<f64>,
        /// #7472, additive: the cap on the stepdown's levels. Absent is
        /// no cap. Written only when it is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_passes: Option<u32>,
    },
    /// Declared at v27 with the wrap ladder (M5.1 stage E2). The
    /// pocket's shape, read the wrap's way - and deliberately no
    /// `retract_z` key: the kernel names its own rapids plane one
    /// infeed and a tool radius off the skin, so a stored hop height
    /// could only ever be ignored, and the file contract says what
    /// the machine hears.
    RotaryOffset {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        tolerance: f64,
        /// Developed arc-length spacing, a plain number like the
        /// pocket's - the ladder has no cos-law to derive from.
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        /// #2774 (v85): the clearance cylinder and the cut band's top,
        /// absent on every older file. No `retract_r` (the kernel names
        /// its own rapids plane) and no `bottom_r` (the rho ladder's floor
        /// is the part's skin).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clearance_r: Option<RadialHeightDto>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top_r: Option<RadialHeightDto>,
        /// Radial infeed per wrap level.
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        strategy: StrategyDto,
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; the pocket's law.
        helix_radius: f64,
        /// The pre-M11.4 word: the contact angle in degrees. Still READ
        /// (absent meant the law's 45 deg), converted to `optimal_load`
        /// in memory on load - exact, `crate::load` - and never written
        /// again: a saved file carries `optimal_load` instead (additive,
        /// the format version does not move; M11.4 B).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_engagement: Option<f64>,
        /// M11.4 B: the adaptive optimal load, radial width as a fraction
        /// of the tool diameter (ae/D; the page shows it in % of D).
        /// Absent on every older file, which reads `max_engagement`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        optimal_load: Option<f64>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// #2772 parts 1-2 (v81): the op's own stated rotation axis -
        /// see `RotaryContour`'s `stated_axis`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stated_axis: Option<[f64; 3]>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v28 with the stamped ladder (M5.1 stage E3). The
    /// pocket's shape field for field, minus the `rest_rough` and
    /// `feed_opt` switches the stamp has never been shown to commute
    /// with, plus the twins' pose trio and the verify budget - the
    /// file contract says what the generator reads, and the
    /// generator reads these and nothing else.
    MultiAxisRough {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        tolerance: f64,
        stepover: f64,
        stock_to_leave: f64,
        clearance_z: HeightDto,
        /// Absent means hop-to-clearance, the pocket family's law.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        strategy: StrategyDto,
        #[serde(default)]
        entry: EntryDto,
        /// Read only when `entry` is Helix; the pocket's law.
        helix_radius: f64,
        /// The pre-M11.4 word: the contact angle in degrees. Still READ
        /// (absent meant the law's 45 deg), converted to `optimal_load`
        /// in memory on load - exact, `crate::load` - and never written
        /// again: a saved file carries `optimal_load` instead (additive,
        /// the format version does not move; M11.4 B).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_engagement: Option<f64>,
        /// M11.4 B: the adaptive optimal load, radial width as a fraction
        /// of the tool diameter (ae/D; the page shows it in % of D).
        /// Absent on every older file, which reads `max_engagement`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        optimal_load: Option<f64>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// Absent means off, the twins' law - here it is the ladder's
        /// floors that answer to it, posed only when the shank speaks.
        #[serde(default)]
        shank_avoid: bool,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v31 with flowline finishing (M5.1 stage I). The
    /// parallel's shape field for field - the direction field is a
    /// reading of the model, not a parameter, exactly as the ruling
    /// and the rotary axis before it; the rename states the tag for
    /// the familiar reason - the automatic snake_case of `Flow5D`
    /// would be `flow5_d`.
    #[serde(rename = "flow5d")]
    Flow5D {
        tolerance: f64,
        /// #4627: absent means Auto - the chord budget follows the cusp
        /// height by the quarter split every file before #4627 cut, byte
        /// for byte. A stated value is the 2D tolerance's grammar: the
        /// largest error a fitted line or arc may leave against the
        /// model. Absent spells None exactly like `stepover`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chord_tolerance: Option<f64>,
        /// Absent follows the stepover cos-law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// Absent means off, the twins' law.
        #[serde(default)]
        shank_avoid: bool,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v32 with the drive-curve contour (M5.1 stage J).
    /// Flow's shape minus the stepover - the picked chains ARE the
    /// path, there is no spacing to author - and the automatic
    /// snake_case needs no rename here: `multi_axis_contour` is
    /// already the tag.
    MultiAxisContour {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// Absent means off, the twins' law.
        #[serde(default)]
        shank_avoid: bool,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v33 with the turning substrate (M5.2 stage A).
    /// Three heights, a radial infeed and two feeds - the whole
    /// authored shape of the facing ladder; the axis it rides is
    /// model data and needs no key. The automatic snake_case is
    /// already the tag.
    Facing {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v34 with the profile kinds (M5.2 stage B): the
    /// station window's three heights, the radial rung spacing, the
    /// leave and two feeds - the whole authored shape of the rough
    /// ladder; the silhouette it eats is model data.
    ProfileRough {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        stock_to_leave: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v34 (M5.2 stage B): the window and the feeds -
    /// one ride is the whole pattern.
    ProfileFinish {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v35 with the blade kinds (M5.2 stage C): the
    /// window's three heights, the rung infeed, the leave and two
    /// feeds - the blade's width rides the TOOL row, not a number
    /// here; the kerf's width IS the tool.
    GrooveRough {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        stock_to_leave: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v35 (M5.2 stage C): the window and the feeds -
    /// one plunge per center is the whole pattern.
    GrooveFinish {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v35 (M5.2 stage C): the bar's top and the parting
    /// plane (`bottom_z`'s name in this variant), the rung infeed
    /// and the feeds. The feeder signals grew in at v40 (M5.2 G.2)
    /// with `#[serde(default)]` — an old file steps up silent-off,
    /// no version bump: the same shape every grown field takes. The
    /// handoff step grew in the same way (M5.3 C): absence is a
    /// program that asks no transfer. So did the probe budget
    /// (M5.3 D): absence is 0, silence.
    Part {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default)]
        bar_load: bool,
        #[serde(default)]
        bar_advance: f64,
        #[serde(default)]
        bar_unload: bool,
        #[serde(default)]
        bar_transfer: bool,
        #[serde(default)]
        inspect_tol: f64,
        /// #3469: the piece kept. Absent is the cut-off piece - the
        /// #3452 kerf every earlier file cut; written only when not.
        #[serde(default, skip_serializing_if = "PartKeptDto::is_default")]
        kept: PartKeptDto,
        /// #3469: the back stock (mm) the kerf stands off the plane.
        /// Absent is 0; written only when not 0.
        #[serde(default, skip_serializing_if = "super::part_kerf_dto::no_back_stock")]
        back_stock: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v36 with the threading kind (M5.2 stage D): the
    /// window of turns' three heights and the wave's own numbers -
    /// pitch, depth, ladder infeed, feeds. The insert's V rides the
    /// TOOL row, the blade's width law again.
    Threading {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        pitch: f64,
        depth: f64,
        infeed: f64,
        feed: f64,
        plunge_feed: f64,
        /// #416 the infeed plan: absent (and written only when not the
        /// default) is the radial constant-depth ladder every earlier
        /// file cut - no version step, the approach precedent.
        #[serde(default, skip_serializing_if = "ThreadInfeedDto::is_default")]
        infeed_plan: ThreadInfeedDto,
        /// #629: the thread's hand, always written. Absent (every file
        /// before the key) reads right-hand - the hand the drawing
        /// meant; those files posted left-hand by the old bug, and
        /// load as the right-hand thread they modeled.
        #[serde(default)]
        hand: ThreadHandDto,
        /// #5564: selected library thread (ISO metric / ASME B1.1);
        /// absent (and omitted when `None`) for manual entry.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread_spec: Option<ThreadSpecDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Declared at v37 with the contour kinds (M5.2 stage E): the
    /// ride trio of heights and the kind's own promise-numbers -
    /// the authored angle, the authored diameters, the ladder
    /// numbers and the ride count. The nose that rides them rides
    /// the TOOL row, the profile kinds' law again.
    Chamfering {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        angle_deg: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// See [`Self::Chamfering`] - the taper's way.
    TaperTurning {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        bottom_dia: f64,
        top_dia: f64,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// See [`Self::Chamfering`] - the multi-pass ladder's way.
    MultiPassTurning {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        stepdown: f64,
        stock_to_leave: f64,
        passes: u32,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// See [`Self::Chamfering`] - the crown gauge's way: the window
    /// and the feeds, and no depth to file, because the model
    /// states it (M5.2 stage E2). The crown and the band ride the
    /// TOOL row - `nose_radius` and `width`, keys v37 files already
    /// carry.
    FormTurning {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// See [`Self::Chamfering`] - the boring bar's way (M5.2 stage
    /// F): the window, the tolerance and the two feeds, and no
    /// size to file, because the hole's wall is in the model and
    /// the nose that holds it to size is TOOL steel - `nose_radius`,
    /// a key v38 files already carry.
    BoringTurning {
        tolerance: f64,
        clearance_z: HeightDto,
        top_z: HeightDto,
        bottom_z: HeightDto,
        feed: f64,
        plunge_feed: f64,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Standalone boring (M2.4 C). The optional heights ride the
    /// drill's absent-means-law shape; the hole list is the drill's
    /// `HoleDto` verbatim - recognition data, editable, stamped.
    Bore {
        /// M11.2 level transitions and links: absent is the kind's earlier shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<LinksDto>,
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bottom_z: Option<HeightDto>,
        stock_to_leave: f64,
        stepdown: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        tolerance: f64,
        holes: Vec<HoleDto>,
        /// #1557 (v63): the through-hole break-through, mm. Absent - every
        /// older file - is the kind's own default; written only when stated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        break_through: Option<f64>,
        /// #2830, additive (no version step): one helix per hole in place
        /// of the ring ladder. Absent (every older file) is the ladder;
        /// written only when set.
        #[serde(default, skip_serializing_if = "is_false")]
        helical: bool,
        /// #2830, additive: a second floor circle after the helix. Read
        /// only with `helical`; written only when set.
        #[serde(default, skip_serializing_if = "is_false")]
        spring_pass: bool,
        /// #3360 where each level's rings start: absent is `auto`, the
        /// centre-out order every earlier file cut - no version step.
        #[serde(default, skip_serializing_if = "PassStartDto::is_auto")]
        pass_start: PassStartDto,
        /// Absent means `plunge`, the only entry every earlier file cut.
        #[serde(default, skip_serializing_if = "EntryDto::is_plunge")]
        entry: EntryDto,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// Helical thread milling (M2.4 C). The pitch rides no DTO -
    /// it lives on the tool, like every other tool number.
    Thread {
        clearance_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        top_z: HeightDto,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bottom_z: Option<HeightDto>,
        infeed: f64,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        holes: Vec<HoleDto>,
        /// #894, additive (no version step): the thread's pitch.
        /// Absent (every older file) is unstated - a multi-form
        /// mill's own pitch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pitch: Option<f64>,
        /// #894, additive: the thread's hand. Absent reads right-hand.
        #[serde(default)]
        hand: ThreadHandDto,
        /// #985, additive (no version step): external threads - the
        /// list holds bosses. Absent (every older file) is internal;
        /// written only when set.
        #[serde(default, skip_serializing_if = "is_false")]
        external: bool,
        /// #988, additive (no version step): pass control - schedule,
        /// finish and spring passes, allowance, spindle and cutter
        /// hand. Flattened keys, each absent when at the #894 default.
        #[serde(flatten)]
        passes: ThreadPassesDto,
        /// #1557 (v63): the through-hole break-through, mm. Absent - every
        /// older file - is the kind's own default; written only when stated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        break_through: Option<f64>,
        /// Additive (no version step): the wire thread insert the holes
        /// are prepared for. Absent - every older file - declares none;
        /// written only when declared.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        insert: Option<ThreadInsertDto>,
        #[serde(default, skip_serializing_if = "PathPicksDto::is_empty")]
        picks: PathPicksDto,
    },
    /// The probe (#108): an additive variant in the v50 grammar.
    Probe(ProbeDto),
    /// The plasma profile (#670): additive - no older file names it.
    PlasmaProfile(PlasmaDto),
    /// The wire EDM contour (#532): additive - no older file names it.
    WireContour(WireContourDto),
    /// The trochoidal slot (#220): an appended variant in the v58 grammar,
    /// like the probe - no format rung (a file holding one cannot have
    /// been written by a build without it).
    TrochoidalSlot(TrochoidDto),
    /// The sinker burn (#541): an appended variant, like the probe - no
    /// older file names it.
    SinkerBurn(SinkerDto),
    /// The sinker side burn (#545): appended the same way.
    SinkerSideBurn(SinkerSideDto),
    /// The slot undercut (#1444): appended the same way.
    SlotUndercut(SlotUndercutDto),
    /// The waterjet profile (#1883): additive - no older file names it.
    WaterjetProfile(WaterjetDto),
    /// The multi-axis deburr (#1894): appended the same way.
    MultiAxisDeburr(MultiAxisDeburrDto),
    /// The Rotary Flow band (#2826, declared at v82): the picked
    /// guide chains' kind - the parallel's shape minus the station
    /// window the picks replace, plus the op's own stated rotation
    /// axis (the twins' v79 key). The heights are the radii the
    /// kernel guards (see the wire grammar's refusal); absent
    /// `stated_axis` follows the machine, else the fit, exactly the
    /// twins' law.
    RotaryFlow {
        tolerance: f64,
        /// Absent follows the scallop law from the tolerance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepover: Option<f64>,
        /// Ball-center radius of the clearance cylinder about the
        /// stated axis, authored through the height references - a
        /// stock-top reference reads its radius above the stock's
        /// max radius on a centreline-anchored offset (#2774).
        clearance_z: HeightDto,
        /// Ball-center radius of the pass-link cylinder; absent links
        /// at clearance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retract_z: Option<HeightDto>,
        feed: f64,
        plunge_feed: f64,
        climb: bool,
        lead_deg: f64,
        lag_deg: f64,
        max_tilt_deg: f64,
        /// #6762 part 1b, additive (no version step-up, the GapLink
        /// law): the tangential lead, `{"tangential": {"radius": r}}`.
        /// Absent (every older file) is off - the radial plunge and
        /// lift. Written only when a lead is on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass_lead: Option<RotaryLeadDto>,
        /// #2772 parts 1-2 (v79): the op's own stated rotation axis -
        /// see `RotaryContour`'s `stated_axis`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stated_axis: Option<[f64; 3]>,
        /// #5084, additive (no version step-up, the GapLink law): how
        /// pass k reaches pass k + 1 inside a band. Absent (every
        /// older file) is `lift` - the retract hop every Rotary Flow
        /// program rode. Written only when it is not the default.
        #[serde(default, skip_serializing_if = "RotaryLinkStyleDto::is_default")]
        link_style: RotaryLinkStyleDto,
        /// #6037, additive (no version step-up, the GapLink law): the
        /// lateral tool shift, mm along `axis x radial`. Absent (every
        /// older file) is 0 - the unshifted program. Written only when
        /// it is not 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lateral_shift: Option<f64>,
        /// #7409, additive (no version step-up, the GapLink law): the
        /// radial stock to leave, mm. Absent (every older file) is 0 - the
        /// program on the part. Written only when it is not 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stock_to_leave: Option<f64>,
        /// #7470, additive (no version step-up, the GapLink law): the
        /// radial stepdown, mm. Absent (every older file) is one level
        /// at full depth. Written only when it is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stepdown: Option<f64>,
        /// #7470, additive: the cap on the stepdown's levels. Absent is
        /// no cap. Written only when it is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_passes: Option<u32>,
    },
    /// The laser profile (#4081): additive - no older file names it.
    LaserProfile(LaserDto),
    /// The center punch (#4587): additive - no older file names it.
    CenterPunch(CenterPunchDto),
    /// Rotary Guided (#6462): additive - no older file names it, and
    /// an older reader refuses the unknown arm by name.
    RotaryGuided(RotaryGuidedDto),
}

/// The angle an absent `ramp_angle` means: 45°, the ground the
/// raster's own law admits - every certifyable v17 chain already
/// descended no faster.
#[must_use]
pub fn default_ramp_angle() -> f64 {
    45.0
}

// #7472: the Rotary Flow link-style record lives in its own file (the
// 400-line law).
#[path = "rotary_link_style_dto.rs"]
mod rotary_link_style_dto;
pub use rotary_link_style_dto::RotaryLinkStyleDto;

// #6762 part 1b: the gap-link record lives in its own file (the
// 400-line law).
#[path = "gap_link_dto.rs"]
mod gap_link_dto;
pub use gap_link_dto::GapLinkDto;

/// The file's adaptive words to the in-memory load (M11.4 B): the new
/// key wins, else the legacy degree word converted exactly (its old door
/// verdict kept - `load_of_legacy_degrees`), else the 45 deg default
/// every pre-v13 file meant, as a load.
pub(super) fn load_from_file(optimal_load: Option<f64>, legacy_deg: Option<f64>) -> f64 {
    match (optimal_load, legacy_deg) {
        (Some(l), _) => l,
        (None, Some(d)) => crate::load::load_of_legacy_degrees(d),
        (None, None) => crate::load::DEFAULT_OPTIMAL_LOAD,
    }
}

/// The seed's helix centerline radius, mm (M5.1 H gave the planar
/// pocket an `entry` field; its files predate the number).
fn default_helix_radius() -> f64 {
    1.0
}

/// Serde's skip test for an opt-in flag (M11.1 A `blend_turns`): a
/// `false` is absent from the file, so legacy saves stay byte-identical.
fn is_false(b: &bool) -> bool {
    !*b
}

/// Default `true` for additive on-by-default flags (#2811 `waterlines`).
fn default_true() -> bool {
    true
}

/// Serde's skip test for an additive length that is zero by default
/// (#1731 slot end extensions): a zero is absent from the file.
fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// The facing hole law (M13.11): `lift` is the default and absent from
/// the file, so a legacy save stays byte-identical and reads as the
/// safe law; `cut_air` and `through` are the user's own choices.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FaceHolesDto {
    #[default]
    Lift,
    CutAir,
    Through,
}

impl FaceHolesDto {
    fn is_default(&self) -> bool {
        *self == FaceHolesDto::Lift
    }
}

impl From<FaceHoles> for FaceHolesDto {
    fn from(h: FaceHoles) -> Self {
        match h {
            FaceHoles::Lift => FaceHolesDto::Lift,
            FaceHoles::CutAir => FaceHolesDto::CutAir,
            FaceHoles::Through => FaceHolesDto::Through,
        }
    }
}

impl From<FaceHolesDto> for FaceHoles {
    fn from(h: FaceHolesDto) -> Self {
        match h {
            FaceHolesDto::Lift => FaceHoles::Lift,
            FaceHolesDto::CutAir => FaceHoles::CutAir,
            FaceHolesDto::Through => FaceHoles::Through,
        }
    }
}

/// The pre-M11.2 contour level-link word, still read and written (`links.rs`
/// migrates it in memory: stay_down_ramp = Keep down + Ramp); `default` is the
/// retract-and-re-enter transition every earlier contour posted.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LevelLinkDto {
    #[default]
    RetractReenter,
    StayDownRamp,
}

impl LevelLinkDto {
    fn is_default(&self) -> bool {
        *self == LevelLinkDto::RetractReenter
    }
}

/// An absent stay-down ramp angle: the generator's default.
fn default_level_ramp_angle() -> f64 {
    crate::machining2d::DEFAULT_LEVEL_RAMP_ANGLE
}

/// Serde's skip test for the ramp angle: the default stays out of the
/// file, so a contour that never touched it saves byte-identically.
fn is_default_level_ramp(a: &f64) -> bool {
    a.to_bits() == crate::machining2d::DEFAULT_LEVEL_RAMP_ANGLE.to_bits()
}

/// The file mirror of `machining3d::Entry3D`; `default` is Plunge, the
/// engagement every pre-3-D op had and the one no legality gate can
/// refuse.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EntryDto {
    #[default]
    Plunge,
    Ramp,
    Helix,
    /// The circular ramp (M11.1). Appended: the file word is new, so no
    /// earlier file can hold it and every earlier word reads as before.
    Arc,
}

impl EntryDto {
    /// The default word, left out of a file (additive: no version step).
    #[must_use]
    pub fn is_plunge(&self) -> bool {
        *self == Self::Plunge
    }
}

/// One hole of a drill op's list, on the wire: world XY, the model's
/// hole radius, the entry surface and floor it was recognized between,
/// and `through` - stored, because it selects the exit allowance at
/// generation and a live re-query of the mesh would let a model edit
/// silently redefine a hole nobody re-detected.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct HoleDto {
    pub xy: [f64; 2],
    pub radius: f64,
    pub entry_z: f64,
    pub floor_z: f64,
    pub through: bool,
    /// Recognition's counterbore witness (M8.3). Additive: a file
    /// written before the flag reads `false` - the pre-M8.3 truth,
    /// since nothing older than the flag's first commit could carry a
    /// stepped reading. No version bump.
    #[serde(default)]
    pub stepped: bool,
}

impl HoleDto {
    pub(super) fn from_hole(h: &Hole) -> Self {
        HoleDto {
            // The lattice snap is idempotent, and recognition's output is
            // already snapped; this only levels a typed value onto the
            // file's fixed-point law (see MoveDto).
            xy: [lattice(h.xy.x), lattice(h.xy.y)],
            radius: lattice(h.radius),
            entry_z: lattice(h.entry_z),
            floor_z: lattice(h.floor_z),
            through: h.through,
            stepped: h.stepped,
        }
    }

    pub(super) fn to_hole(self) -> Hole {
        Hole {
            xy: Point2::new(self.xy[0], self.xy[1]),
            radius: self.radius,
            entry_z: self.entry_z,
            floor_z: self.floor_z,
            through: self.through,
            stepped: self.stepped,
        }
    }
}

/// One RADIAL hole of a drill op's cross list, on the wire (M5.2 F2):
/// the mouth's world point, the plunge direction (recognition only
/// emits axis-aligned unit dirs), the hole's own radius, and the two
/// travels along that direction - `entry_d` (the mouth convention:
/// 0 at the surface the hole opens on) and `floor_d` (negative =
/// depth). `through` selects the exit allowance at generation, the
/// same stored-not-requeried law [`HoleDto`] keeps.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CrossHoleDto {
    pub origin: [f64; 3],
    pub dir: [f64; 3],
    pub radius: f64,
    pub entry_d: f64,
    pub floor_d: f64,
    pub through: bool,
}

impl CrossHoleDto {
    pub(super) fn from_hole(h: &CrossHole) -> Self {
        CrossHoleDto {
            origin: [
                lattice(h.origin.x),
                lattice(h.origin.y),
                lattice(h.origin.z),
            ],
            dir: [h.dir.x, h.dir.y, h.dir.z],
            radius: lattice(h.radius),
            entry_d: lattice(h.entry_d),
            floor_d: lattice(h.floor_d),
            through: h.through,
        }
    }

    pub(super) fn to_hole(self) -> CrossHole {
        CrossHole {
            origin: Point3::new(self.origin[0], self.origin[1], self.origin[2]),
            dir: Point3::new(self.dir[0], self.dir[1], self.dir[2]),
            radius: self.radius,
            entry_d: self.entry_d,
            floor_d: self.floor_d,
            through: self.through,
        }
    }
}

/// The reference part of a stored height. Serialized as a plain string;
/// `work_offset` is a one-key object. Before v52 it carried its own
/// `slot`; since #329 the slot is the setup's, so a v52 writer writes
/// `{"work_offset": {}}` and the loader lifts an older file's slots onto
/// their setups (`wcs_migrate`) or refuses by name - the key is read
/// only by that migration, never by the domain conversion below.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HeightRefDto {
    Fixed,
    TopOfStock,
    BottomOfStock,
    TopOfModel,
    BottomOfModel,
    WorkOffset {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<usize>,
    },
    /// The selection references (M11.3 A). Appended words: no earlier
    /// file can hold them and every earlier word reads as before, so
    /// the format version does not move (the EntryDto::Arc law).
    TopOfSelection,
    BottomOfSelection,
}

/// One stored height: `{"reference": ..., "offset": z}`. A bare number
/// still deserializes (`HeightWire`) as a `Fixed` expression carrying
/// exactly that number - the exact v5 value, so every pre-v6 file reads
/// unchanged with its saved z preserved to the bit. Writing always
/// produces the expression form.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct HeightDto {
    pub reference: HeightRefDto,
    pub offset: f64,
}

impl<'de> Deserialize<'de> for HeightDto {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        HeightWire::deserialize(deserializer).map(HeightDto::from)
    }
}

/// The two shapes a height takes on the wire. `Expr`'s fields are spelled
/// inline rather than nesting `HeightDto`, whose own `Deserialize` routes
/// back through here - the indirection must stay one-way, or parsing an
/// expression form recurses until the stack is gone.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum HeightWire {
    Legacy(f64),
    Expr {
        reference: HeightRefDto,
        #[serde(default)]
        offset: f64,
    },
}

impl From<HeightWire> for HeightDto {
    fn from(v: HeightWire) -> Self {
        match v {
            HeightWire::Legacy(z) => HeightDto {
                reference: HeightRefDto::Fixed,
                offset: z,
            },
            HeightWire::Expr { reference, offset } => HeightDto { reference, offset },
        }
    }
}

impl From<crate::operation::Height> for HeightDto {
    fn from(h: crate::operation::Height) -> Self {
        HeightDto {
            reference: h.reference.into(),
            offset: h.offset,
        }
    }
}

impl From<HeightDto> for crate::operation::Height {
    fn from(d: HeightDto) -> Self {
        crate::operation::Height {
            reference: d.reference.into(),
            offset: d.offset,
        }
    }
}

/// A rotary height on the wire (#2774): a source word plus an offset in mm,
/// read as a radius about the fitted axis. Declared at v85; absent on every
/// older file, which runs the Z-plane law unchanged.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct RadialHeightDto {
    pub source: RadialSourceDto,
    #[serde(default)]
    pub offset: f64,
}

/// The source part of a [`RadialHeightDto`], serialized as a plain
/// snake_case string - the same discipline as `HeightRefDto`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RadialSourceDto {
    StockOd,
    ModelMaxRadius,
    Absolute,
}

impl From<crate::operation::RadialHeight> for RadialHeightDto {
    fn from(h: crate::operation::RadialHeight) -> Self {
        RadialHeightDto {
            source: h.source.into(),
            offset: h.offset,
        }
    }
}

impl From<RadialHeightDto> for crate::operation::RadialHeight {
    fn from(d: RadialHeightDto) -> Self {
        crate::operation::RadialHeight {
            source: d.source.into(),
            offset: d.offset,
        }
    }
}

impl From<crate::operation::RadialSource> for RadialSourceDto {
    fn from(s: crate::operation::RadialSource) -> Self {
        use crate::operation::RadialSource as R;
        match s {
            R::StockOd => RadialSourceDto::StockOd,
            R::ModelMaxRadius => RadialSourceDto::ModelMaxRadius,
            R::Absolute => RadialSourceDto::Absolute,
        }
    }
}

impl From<RadialSourceDto> for crate::operation::RadialSource {
    fn from(s: RadialSourceDto) -> Self {
        match s {
            RadialSourceDto::StockOd => crate::operation::RadialSource::StockOd,
            RadialSourceDto::ModelMaxRadius => crate::operation::RadialSource::ModelMaxRadius,
            RadialSourceDto::Absolute => crate::operation::RadialSource::Absolute,
        }
    }
}

impl From<crate::operation::HeightReference> for HeightRefDto {
    fn from(r: crate::operation::HeightReference) -> Self {
        use crate::operation::HeightReference as R;
        match r {
            R::Fixed => HeightRefDto::Fixed,
            R::TopOfStock => HeightRefDto::TopOfStock,
            R::BottomOfStock => HeightRefDto::BottomOfStock,
            R::TopOfModel => HeightRefDto::TopOfModel,
            R::BottomOfModel => HeightRefDto::BottomOfModel,
            R::WorkOffset => HeightRefDto::WorkOffset { slot: None },
            R::TopOfSelection => HeightRefDto::TopOfSelection,
            R::BottomOfSelection => HeightRefDto::BottomOfSelection,
        }
    }
}

impl From<HeightRefDto> for crate::operation::HeightReference {
    fn from(d: HeightRefDto) -> Self {
        use crate::operation::HeightReference as R;
        match d {
            HeightRefDto::Fixed => R::Fixed,
            HeightRefDto::TopOfStock => R::TopOfStock,
            HeightRefDto::BottomOfStock => R::BottomOfStock,
            HeightRefDto::TopOfModel => R::TopOfModel,
            HeightRefDto::BottomOfModel => R::BottomOfModel,
            HeightRefDto::WorkOffset { .. } => R::WorkOffset,
            HeightRefDto::TopOfSelection => R::TopOfSelection,
            HeightRefDto::BottomOfSelection => R::BottomOfSelection,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LeadDto {
    None,
    Linear {
        length: f64,
    },
    Arc {
        radius: f64,
    },
    /// Added at v9 with the tangential lead: older files carry no key
    /// change at all (`lead` has been required since v1), only this new
    /// tag can appear in newer ones.
    Tangential {
        radius: f64,
    },
    /// M11.3 C: the perpendicular lead - appended, so no earlier file
    /// holds the tag and an older build refuses it as unknown (Corrupt),
    /// never misreads it.
    Perpendicular {
        length: f64,
    },
}

/// The file mirror of `machining2d::AdaptiveMethod` (#1509); `default`
/// is the spiral, the only method a file written before the word could
/// mean.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AdaptiveMethodDto {
    #[default]
    Spiral,
    Trochoidal,
}

/// The file mirror of 2D Adaptive Trochoidal's return choice (#1588);
/// `default` is `auto` (0.3 mm microlift when clearance room permits,
/// else retract).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AdaptiveTrochReturnDto {
    #[default]
    Auto,
    Microlift,
    Retract,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StrategyDto {
    Zigzag,
    Waterline,
    /// Added at v5 with the auto strategy: the choice itself is not
    /// stored - resolution runs at generate time - only that the user
    /// asked for it.
    Auto,
    /// Added at v13 with the constant-engagement ring strategy (the 3-D
    /// pocket's `Adaptive`; in the 2-D pocket it is the documented
    /// waterline alias - the geometry family has no engagement field to
    /// feed it).
    Adaptive,
    /// Added at v49 (M11.4 C): the pre-C Adaptive ring tiling, kept
    /// as an explicit choice when `adaptive` became the HSM plan.
    OffsetRings,
}

/// Which side of its geometry a contour runs, on the wire. Added at v7
/// with the contour side choice; like `StrategyDto::Auto` the stored
/// value is the user's ask, not the resolution - an absent key reads as
/// `auto` and the selection layer decides at generate time.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SideDto {
    /// Resolved by the selection layer: a lone ring bounding air
    /// machines inside, everything else outside.
    #[default]
    Auto,
    Inside,
    Outside,
}
