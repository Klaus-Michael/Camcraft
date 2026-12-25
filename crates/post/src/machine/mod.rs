//! The machine-definition seam: `.mch` grammar as data (`def`) and the
//! file's reader (`parse`) - the same facts `post::machine::mirror`
//! restates for scripts. Pure serde; no world, no units glue (that is
//! the app's `machine` module, which re-exports all of this).
//! [`MachineCheck`] judges program values without a document or ECS world.

pub mod def;
mod default_coolant;
mod direction;
pub mod edm;
pub mod edm_codes;
mod edm_conditions;
pub mod edm_dielectric;
mod edm_named;
pub mod edm_taper;
pub mod envelope;
mod operator_side;
pub use operator_side::OperatorSide;
mod kind;
pub mod marking_head;
pub use marking_head::MarkingHead;
pub(crate) mod installation;
pub use installation::{
    ChangeCall, ControllerIdentity, DNumberRule, GCodeSystem, GrblControl, HaasControl,
    ManualChangeVerified, SinumerikLanguage, ToolChangeMode,
};
mod no_spindle;
mod parse;
mod parse_parts;
mod plasma;
mod post_name;
mod waterjet;
pub use waterjet::waterjet_refusals;
mod laser;
pub use laser::laser_refusals;
mod limits;
mod readout;
mod rows;
mod stated_travel;
mod swing;
pub mod tilt_chain;
pub use swing::{turns_work, work_length_refusals, WORK_LENGTHS};
mod tooling;
pub mod reservations;
mod tree;
mod trunnion;
mod urdf;
mod urdf_keys;

pub use def::*;
pub use direction::{inverted_axis_line, inverted_motion, inverted_phrase, untranslated_inversion, AxisDirection};
pub use edm::{edm_refusals, Edm, OrbitWord, ORBIT_KINDS, SINKER_KEYS, WIRE_KEYS};
pub use edm_codes::SINKER_CODES;
pub use edm_dielectric::{Flushing, Tank, FLUSHING_WORDS, TANK_WORDS};
pub use edm_conditions::{
    condition_refusal, id_key as condition_id_key, wear_rate_ok, Condition, ConditionField, CONDITION_KEYS, CONDITION_ROLES,
    MAX_WIRE_MM, WIRE_MATCH_MM,
};
pub use edm_taper::{AngleSide, TaperAngle, TaperCorner};
pub use parse::{parse_mch, parse_mch_with};
pub use default_coolant::default_coolant_refusal;
pub use plasma::plasma_refusals;
pub use post_name::{parse_post_name, post_name_refusal};
pub use tooling::{mount_check, tooling_refusals, HolderInfo, HolderLookup, SPINDLE_MOUNTS};
pub use tree::{parse_mch_tree, MachineTree, MovingSide, PartKind, SpindleBody, ToolStation, TreePart};
pub use trunnion::{trunnion_refusals, RotarySignConvention};
pub use urdf::{urdf_refusals, urdf_text_refusals, UrdfJointMap, UrdfRootFrame, UrdfSpec};

mod check;
mod feed_share;
mod judge;
mod span;
pub use span::Extent;
pub use check::{spindle_range_warning, MachineCheck, SourceLocation, REPORT_CAP, SPINDLE_FIX};
// Shared with the app-specific plasma, waterjet, EDM and posted-lathe checks.
pub use judge::{fine_bore_gate, move_extremes, say, slowest_axis, tap_gate};
// #6981: each axis against its own share of a move's feed.
pub use feed_share::{axis_shares, feed_problem, feed_problem_in, path_posed, MoveFeedCeiling};
