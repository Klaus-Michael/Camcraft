//! The post script host: boa_engine with our own JS prelude.
//!
//! Provenance: the lifecycle-hook *contract* follows the published
//! Fusion 360 post architecture (behavior only, per the Clean-Room
//! Protocol); everything below - the shim text, the property names, the
//! `OUT` buffer design - is ours, written for this repo. No vendor
//! script text or engine code is reproduced.
//!
//! Design note: boa's host functions cannot capture environment
//! (`NativeFunction::from_fn_ptr` is a bare `fn`), so the prelude is
//! pure JS and the Rust side *pulls*: it sets the globals
//! (`properties`, `currentPosition`, `machine`), calls the hooks, and
//! reads the output buffer back as JSON. One direction per seam. The
//! one exception is a pure function with no state: `__tiltJoints`
//! (#4417, `tilt_chain`), JSON in and out, so that the post and the
//! machine check share one tilt-chain rule.

use super::{rotary_a::ROTARY_A_JS, PostError};
use boa_engine::context::ContextBuilder;
use boa_engine::{Context, JsString, JsValue, NativeFunction, Source};
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

#[path = "js_limits.rs"]
pub mod limits;
pub use super::js_host::{is_false, is_true, ProgramId, HOOKS, PRELUDE};

/// Minimum line budget; program runs also allow expansion of their input records.
pub const MAX_OUTPUT_LINES: usize = 100_000;

/// One loaded post script.
pub struct Script {
    ctx: Context,
    present: Vec<(&'static str, bool)>,
    /// The `coolantModes = true` manifest flag (#150): the script reads
    /// `PARAM Coolant`. Without it a non-Flood ask is refused by name.
    coolant_modes: bool,
    /// The `liveTooling = true` manifest flag (issue #33): the script
    /// voices C-axis live-tool sections. Without it a `PARAM LiveTool`
    /// section is refused by name.
    live_tooling: bool,
    /// The `afterModes = true` manifest flag (#110): the script reads
    /// `PARAM AfterOperation`. Without it a section asking a stop or a
    /// trip home is refused by name - the script would run straight on.
    after_modes: bool,
    /// Explicit floating-holder tapping, rather than legacy rigid TAP (#51).
    floating_tapping: bool,
    /// The `fineBoring = true` manifest flag (#1445): the script writes
    /// the fine-boring cycle with an oriented spindle stop and the shift
    /// words. Without it a fine bore is refused by name - the chain as
    /// plain moves would shift a turning tool into the finished wall.
    fine_boring: bool,
    /// The `axisInversion = true` manifest flag (#374): the script's
    /// output is verified (goldens + the equivalence test) on the
    /// engine's mirrored stream for an inverted X / Y axis. Without it a
    /// machine with an inverted axis is refused by name.
    axis_inversion: bool,
    /// The `probeAxisInversion = true` manifest flag (#392): the script's
    /// probing blocks (skip move, trip read, back-off, deviation, work
    /// offset write) are verified on the mirrored stream by a macro
    /// interpreter on a simulated inverted machine. Without it probing
    /// on an inverted axis is refused by name.
    probe_axis_inversion: bool,
    /// The `threadHands = true` manifest flag (issue #629): the script
    /// reads `PARAM SpindleDirection` and states the thread's hand.
    /// Without it a thread that needs the spindle reversed is refused
    /// by name - the script would cut it the other hand under M03.
    thread_hands: bool,
    /// The `continuousThreading = true` manifest flag (issue #419): the
    /// script posts a thread's passes as one continuous synchronized
    /// chain per pass, chip-break dips included, on a control whose
    /// manual states that consecutive threading blocks keep sync.
    /// Without it a `PARAM ChipBreakDips` section is refused by name.
    continuous_threading: bool,
    /// The `millSpindleReverse = true` manifest flag (#988): the script
    /// reads `PARAM MillSpindle reverse` and starts the spindle M04 for
    /// a left-hand-cut mill. Without it such a section is refused.
    mill_spindle_reverse: bool,
    /// The `leftHandTapping = true` manifest flag (#5137): the script
    /// reads `PARAM TapHand left` and writes a left-hand tapping cycle
    /// (G74). Without it such a section is refused by name.
    left_hand_tapping: bool,
    /// The `wireEdm = true` manifest flag (#533): the script voices a
    /// wire EDM section (`PARAM EdmCondition`). Without it such a
    /// section is refused by name - a cutting post would write a wire
    /// path with no condition, threading or wire words.
    wire_edm: bool,
    /// Latches once any output-limit check trips so caught exceptions cannot pass truncated output.
    pub(crate) output_budget: super::js_host::OutputBudget,
    /// The `wcsRotation = true` manifest flag (#760): the script writes
    /// controller coordinate rotation (`G68 X0. Y0. R` / `G69` or
    /// `ROT RPL=` / `ROT`) when requested in `Control` mode.
    wcs_rotation: bool,
}

impl Script {
    /// Load the prelude plus one `.cps` text. A syntax error is a clean
    /// refusal, never a half-defined script.
    pub fn load(cps: &str) -> Result<Self, PostError> {
        Self::load_metered(cps, &mut 0)
    }

    /// [`Self::load`], which also gives the VM steps that the top-level code
    /// used (after a refusal too), so that a folder listing can add them up.
    pub fn load_metered(cps: &str, spent: &mut u64) -> Result<Self, PostError> {
        Self::load_inner(cps, 0, "program initialization", spent)
    }

    pub(crate) fn load_for_program(cps: &str, records: usize, operation: &str) -> Result<Self, PostError> {
        Self::load_inner(cps, records, operation, &mut 0)
    }

    fn load_inner(cps: &str, records: usize, operation: &str, spent: &mut u64) -> Result<Self, PostError> {
        let output_budget = super::js_host::OutputBudget::new(records, operation);
        let mut ctx = ContextBuilder::new().host_hooks(Rc::new(limits::NoDynamicCode)).build().map_err(|e| PostError::Script(format!("{e}")))?;
        // Apply the same Boa limits on desktop and wasm, including top-level code.
        let limits = ctx.runtime_limits_mut();
        limits.set_loop_iteration_limit(1_000_000);
        limits.set_recursion_limit(64);
        limits.set_stack_size_limit(4096);
        // #4417: the one tilt-chain rule, shared with the machine check.
        ctx.register_global_callable(JsString::from(super::tilt_chain::HOST_CALL), 1, NativeFunction::from_fn_ptr(super::tilt_chain::host_call)).map_err(|e| PostError::Script(format!("{e}")))?;
        let host = format!(
            "var _maxOutputLines = {}; var _maxLineBytes = {}; var _maxOutputBytes = {}; var _maxMessages = {}; var _maxMessageBytes = {}; var _maxMessageTotalBytes = {}; var _outputOperation = {};\n{PRELUDE}\n{guards}\n{cb_guards}\n{}\n{tilt_chain}\n{}\n{}\n{}\n{cut_resume}\n{program_lines}\n{ROTARY_A_JS}\n{}",
            output_budget.max, super::js_host::MAX_LINE_BYTES, output_budget.max_bytes, super::js_host::MAX_MESSAGES, super::js_host::MAX_MESSAGE_BYTES, super::js_host::MAX_MESSAGE_TOTAL_BYTES, serde_json::to_string(operation)?,
            super::rotary_cap::ROTARY_CAP, super::arc_guard::ARC_GUARD_JS, super::arc_fit::ARC_FIT_JS, super::wire_offset::WIRE_OFFSET_JS, super::explain::EXPLAIN_JS,
            guards = limits::BUILTIN_GUARDS_JS, cb_guards = limits::CALLBACK_GUARDS_JS, tilt_chain = super::tilt_chain::TILT_CHAIN_JS, cut_resume = super::cut_resume::CUT_RESUME_JS, program_lines = super::program_lines::PROGRAM_LINES_JS,
        );
        ctx.eval(Source::from_bytes(host.as_bytes()).with_path(std::path::Path::new("host.js"))).map_err(|e| PostError::Script(format!("{e}")))?;
        // A separate source keeps user diagnostics exactly 1-based, without offsets.
        limits::eval_top_level(&mut ctx, cps, limits::TOP_LEVEL_STEPS, spent)?;
        let mut s = Self {
            ctx, present: Vec::new(), coolant_modes: false, live_tooling: false, after_modes: false,
            floating_tapping: false, fine_boring: false, axis_inversion: false, probe_axis_inversion: false,
            thread_hands: false, continuous_threading: false, mill_spindle_reverse: false, left_hand_tapping: false,
            wire_edm: false, output_budget, wcs_rotation: false,
        };
        let mut present = Vec::new();
        for h in HOOKS {
            let yes = s
                .eval(&format!("typeof {h} === \"function\""))
                .map(|v| is_true(&v))
                .unwrap_or(false);
            present.push((*h, yes));
        }
        s.present = present;
        s.coolant_modes = s.flag("coolantModes");
        s.live_tooling = s.flag("liveTooling");
        s.after_modes = s.flag("afterModes");
        s.floating_tapping = s.flag("floatingTapping");
        s.fine_boring = s.flag("fineBoring");
        s.mill_spindle_reverse = s.flag("millSpindleReverse");
        s.left_hand_tapping = s.flag("leftHandTapping");
        s.thread_hands = s.flag("threadHands");
        s.axis_inversion = s.flag("axisInversion");
        s.probe_axis_inversion = s.flag("probeAxisInversion");
        s.continuous_threading = s.flag("continuousThreading");
        s.wire_edm = s.flag("wireEdm");
        s.output_budget.check(&mut s.ctx)?;
        s.wcs_rotation = s.flag("wcsRotation");
        Ok(s)
    }

    fn flag(&mut self, name: &str) -> bool {
        self.eval(&format!("typeof {name} !== \"undefined\" && {name} === true"))
            .map(|v| is_true(&v))
            .unwrap_or(false)
    }

    fn has(&self, name: &str) -> bool {
        self.present.iter().any(|(h, yes)| *h == name && *yes)
    }

    /// Evaluate a manifest read (#931, `work_offset`) in the script's
    /// context.
    pub(super) fn eval_src(&mut self, src: &str) -> Result<JsValue, PostError> {
        self.eval(src)
    }

    fn eval(&mut self, src: &str) -> Result<JsValue, PostError> {
        crate::watch::eval(&mut self.ctx, src, self.output_budget.watch.as_deref())
    }

    /// Publish the flattened machine object once.
    pub fn set_machine(&mut self, m: &Value) -> Result<(), PostError> {
        self.eval(&format!("machine = {m};"))?;
        Ok(())
    }

    /// Publish the program's identity (#258) before `onOpen` reads it:
    /// the `program` global and `programNumber` beside it.
    pub fn set_program(&mut self, id: &ProgramId) -> Result<(), PostError> {
        let obj = serde_json::json!({ "number": id.number, "numbered": id.numbered, "comment": id.comment });
        self.eval(&format!("program = {obj}; programNumber = {};", id.number))?;
        Ok(())
    }

    /// A top-level string the script states (a manifest entry such as
    /// `extension`), or `None` when it states none.
    pub fn string_global(&mut self, name: &str) -> Result<Option<String>, PostError> {
        let v = self.eval(&format!("(typeof {name} === \"string\") ? {name} : null"))?;
        Ok(v.as_string().map(|s| s.to_std_string_escaped()))
    }

    /// A top-level array of strings (or one string) the script states,
    /// e.g. the manifest's `serves`; `None` when it states none. Any
    /// non-string entry makes it `None` too (read as not stated is
    /// wrong - it is returned as an error by the caller's word check),
    /// so entries are stringified and the caller validates the words.
    pub fn words_global(&mut self, name: &str) -> Result<Option<Vec<String>>, PostError> {
        let v = self.eval(&format!(
            "(typeof {name} === \"undefined\") ? null : (Array.isArray({name}) ? JSON.stringify({name}.map(function (w) {{ return String(w); }})) : \
             ((typeof {name} === \"string\") ? JSON.stringify([{name}]) : null))"
        ))?;
        let Some(text) = v.as_string().map(|s| s.to_std_string_escaped()) else {
            return Ok(None);
        };
        serde_json::from_str::<Vec<String>>(&text)
            .map(Some)
            .map_err(|e| PostError::Script(format!("{name}: {e}")))
    }

    /// A top-level number the script states (the manifest's
    /// `capabilities` mask), or `None` when it states none.
    pub fn number_global(&mut self, name: &str) -> Result<Option<f64>, PostError> {
        let v = self.eval(&format!("(typeof {name} === \"number\") ? {name} : null"))?;
        Ok(v.as_number())
    }

    /// Arm `explain()` (#1386) with the manifest's comment form; until
    /// armed the helper says nothing.
    pub fn arm_explain(&mut self, f: super::explain::Form) -> Result<(), PostError> {
        self.eval(&format!("_explainForm = {{ semi: {}, max: {} }};", f.semi, f.max))?;
        Ok(())
    }

    /// Why the script's own word meanings (#1399) cannot be used, or
    /// `None` when they can (or it states none).
    pub fn explain_refusal(&mut self) -> Result<Option<String>, PostError> {
        let v = self.eval("_explainCheck()")?;
        Ok(v.as_string().map(|s| s.to_std_string_escaped()).filter(|s| !s.is_empty()))
    }

    /// Publish the document's post options once (issue #34).
    pub fn set_options(&mut self, o: &Value) -> Result<(), PostError> {
        self.eval(&format!("postOptions = {o};"))?;
        Ok(())
    }

    /// Publish this record's property object (params + record +
    /// position keys), keeping the `W` alias honest.
    pub fn set_properties(&mut self, props: &BTreeMap<String, Value>) -> Result<(), PostError> {
        if let Some(operation) = props.get("OperationName").and_then(Value::as_str) {
            self.output_budget.operation = operation.to_owned();
        }
        let obj: serde_json::Map<String, Value> =
            props.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        self.eval(&format!(
            "properties = {}; W = properties;",
            Value::Object(obj)
        ))?;
        Ok(())
    }

    pub fn set_current(&mut self, x: f64, y: f64, z: f64) -> Result<(), PostError> {
        self.eval(&format!(
            "currentPosition = {{ X: {}, Y: {}, Z: {} }};",
            lit(x),
            lit(y),
            lit(z)
        ))?;
        Ok(())
    }

    /// Call a hook by name with raw argument text ("" for none); the
    /// missing-hook case is a no-op returning undefined. A JS throw is
    /// a `Script` error - the Prime Directive's refusal shape.
    pub fn call(&mut self, name: &str, args: &str) -> Result<JsValue, PostError> {
        self.output_budget.check(&mut self.ctx)?;
        if !self.has(name) {
            return Ok(JsValue::undefined());
        }
        let res = self.eval(&format!("{name}({args})"));
        self.output_budget.check(&mut self.ctx)?;
        res
    }

    /// True when `name` exists (used for the onPlunge preference).
    pub fn hook_exists(&self, name: &str) -> bool {
        self.has(name)
    }

    /// True when the script declares `coolantModes = true` - it reads
    /// the section's `PARAM Coolant` (#150).
    pub fn reads_coolant(&self) -> bool {
        self.coolant_modes
    }

    /// True when the script declares `threadHands = true` - it reads
    /// `PARAM SpindleDirection` and voices a thread's hand (#629).
    pub fn voices_thread_hands(&self) -> bool {
        self.thread_hands
    }

    /// True when the script declares `millSpindleReverse = true` (#988).
    pub fn voices_mill_spindle_reverse(&self) -> bool {
        self.mill_spindle_reverse
    }

    /// True when the script declares `leftHandTapping = true` (#5137).
    pub fn voices_left_hand_tapping(&self) -> bool {
        self.left_hand_tapping
    }

    /// True when the script declares `wireEdm = true` - it voices a
    /// wire EDM section (#533).
    pub fn voices_wire_edm(&self) -> bool {
        self.wire_edm
    }

    /// True when the script declares `liveTooling = true` - it voices
    /// a C-axis live-tool section (issue #33).
    pub fn voices_live_tooling(&self) -> bool {
        self.live_tooling
    }

    /// True when the script declares `afterModes = true` - it reads
    /// `PARAM AfterOperation` and writes the stop or home (#110).
    pub fn reads_after_operation(&self) -> bool {
        self.after_modes
    }

    pub fn voices_floating_tapping(&self) -> bool {
        self.floating_tapping
    }

    /// True when the script declares `fineBoring = true` (#1445).
    pub fn voices_fine_boring(&self) -> bool {
        self.fine_boring
    }

    /// True when the script declares `axisInversion = true` - verified
    /// on the engine's mirrored stream for an inverted axis (#374).
    pub fn translates_inverted_axes(&self) -> bool {
        self.axis_inversion
    }

    /// True when the script declares `probeAxisInversion = true` - its
    /// probing blocks are verified on the mirrored stream (#392).
    pub fn translates_inverted_probing(&self) -> bool {
        self.probe_axis_inversion
    }

    /// True when the script declares `continuousThreading = true` - it
    /// posts chip-break dips inside one G32 chain (issue #419).
    pub fn voices_continuous_threading(&self) -> bool {
        self.continuous_threading
    }

    /// True when the script declares `wcsRotation = true` - it writes
    /// controller coordinate rotation (`G68` / `ROT`) in `Control` mode (#760).
    #[must_use]
    pub fn voices_wcs_rotation(&self) -> bool {
        self.wcs_rotation
    }

    /// Lines flushed so far (the driver's section boundary marker).
    /// Open partial lines count as flushed: a hook that ends a record
    /// mid-line still wrote a line of the program.
    pub fn out_len(&mut self) -> Result<usize, PostError> {
        self.output_budget.out_len(&mut self.ctx)
    }

    /// Pull the finished line buffer and the `message()` log.
    pub fn drain(&mut self) -> Result<(Vec<String>, Vec<String>), PostError> {
        self.output_budget.drain_verified(&mut self.ctx)
    }
}

/// A finite f64 as JS literal text; a non-finite one is the driver's
/// bug, surfaced as zero rather than as invalid JS (`NaN` parses, but
/// `null` is the honest CAM-side shape for "no value").
fn lit(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}
