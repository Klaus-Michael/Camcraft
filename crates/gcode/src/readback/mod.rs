//! Read-back of a posted program: the expected plan of the CL path, and the rules that hold the program to it.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556), ISO 6983 and HEIDENHAIN Klartext (iTNC 530 user's manual 533 190-22) program semantics and machine-tool handbook practice for clearance planes and rapid traverse; CamCraft's own CL contract (crates/cl).

mod check;
mod compared;
mod coverage;
mod flatten;
mod known;
mod matcher;
mod matcher_holes;
mod plan;
mod rapid_path;
mod report;
mod rules_motion;
mod rules_tolerance;
mod rules_travel;
mod space;
mod trace;
mod trace_klartext;

pub use check::{check, Cancelled, CheckInput, Limits, OpContext, StockBox, READBACK_TRAVERSE_END_Z};
pub use compared::{Compared, PlanValue, Quantity};
pub use flatten::{match_tol, unit_word, Unit, CHORD_TOL_MM, MATCH_TOL_MM_INCH, MATCH_TOL_MM_METRIC, WINDOW, Z_EPS};
pub use plan::{
    plan_op, Envelope, ExpectedPlan, OpFacts, OpPlan, PlanCycle, PlanError, PlanFrame, PlanKind, PlanMove,
};
pub use rules_travel::{half_step, HALF_STEP_MM_INCH, HALF_STEP_MM_METRIC};
pub use report::{Check, Finding, Report, RuleId, Status, REPORT_CAP};
pub use trace::machine_frame_words;
