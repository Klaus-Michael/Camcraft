//! Step budget, built-in guards and Boa host hooks of the post script host (#8341).
//!
//! Provenance: original resource limits for our sandboxed Boa host.

use super::super::PostError;
use boa_engine::context::HostHooks;
use boa_engine::realm::Realm;
use boa_engine::{Context, JsNativeError, JsResult, JsString, Source};
use std::future::Future;
use std::path::Path;
use std::task::{Poll, Waker};

/// VM steps that the top-level code of one script can use. A count of steps,
/// not a time: the same script gets the same answer on a busy computer.
pub const TOP_LEVEL_STEPS: u64 = 200_000_000;
/// VM steps that all scripts of one folder listing can use together. Each
/// script still gets its own full [`TOP_LEVEL_STEPS`].
pub const LISTING_STEPS: u64 = 4 * TOP_LEVEL_STEPS;
/// VM steps between two reads of the budget.
const SLICE: u32 = 65_536;

/// Built-in wrappers capping single-call allocations that bypass Boa's loop
/// limit. The cap of `sort` and `toSorted` is in [`CALLBACK_GUARDS_JS`].
pub(crate) const BUILTIN_GUARDS_JS: &str = r#"
(function () {
  var _maxString = 1048576;
  function capped(name, size) {
    if (size > _maxString) {
      throw new RangeError("post script string " + name + " limit exceeded: max " + _maxString + " bytes");
    }
  }
  var _origRepeat = String.prototype.repeat;
  String.prototype.repeat = function (count) {
    var n = Number(count);
    if (!isFinite(n) || n < 0 || n >= 2147483648) return _origRepeat.call(this, count);
    capped("repeat", this.length * Math.floor(n));
    return _origRepeat.call(this, count);
  };
  ["padStart", "padEnd"].forEach(function (name) {
    var _orig = String.prototype[name];
    String.prototype[name] = function (width) {
      var n = Number(width);
      if (n > this.length) capped(name, n);
      return _orig.apply(this, arguments);
    };
  });
  var _origJoin = Array.prototype.join;
  Array.prototype.join = function () {
    if (this.length > 131072) {
      throw new RangeError("post script array join limit exceeded: max 131072 items");
    }
    var res = _origJoin.apply(this, arguments);
    if (res.length > 4194304) {
      throw new RangeError("post script array join byte limit exceeded: max 4194304 bytes");
    }
    return res;
  };
})();
"#;

#[path = "js_callbacks.rs"]
mod callbacks;
pub(crate) use callbacks::CALLBACK_GUARDS_JS;

/// Evaluate the user's top-level code in slices and stop it when it has used
/// `limit` VM steps. `spent` gets the steps used, also after a refusal. The
/// context of a stopped script is not usable: the caller drops it.
///
/// Boa counts the steps of the script, of the functions that it calls, and
/// of the pure-JS `Array` callback wrappers in [`CALLBACK_GUARDS_JS`] (#8430).
/// It does not count a function that a different native built-in starts
/// (`Function.prototype.call`, `Map.prototype.forEach`, a `toString`): there
/// only the loop limit of each call applies. The list of these is in
/// `docs/decisions/8430-post-js-callback-budget.md`.
pub(crate) fn eval_top_level(ctx: &mut Context, cps: &str, limit: u64, spent: &mut u64) -> Result<(), PostError> {
    let failed = |e: boa_engine::JsError| PostError::Script(format!("{e}"));
    let source = Source::from_bytes(cps.as_bytes()).with_path(Path::new("user.cps"));
    let script = boa_engine::Script::parse(source, None, ctx).map_err(failed)?;
    let mut run = std::pin::pin!(script.evaluate_async_with_budget(ctx, SLICE));
    let mut task = std::task::Context::from_waker(Waker::noop());
    let mut used = 0u64;
    loop {
        match run.as_mut().poll(&mut task) {
            Poll::Ready(done) => return done.map(|_| ()).map_err(failed),
            Poll::Pending => {
                used = used.saturating_add(u64::from(SLICE));
                *spent = spent.saturating_add(u64::from(SLICE));
                if used >= limit {
                    return Err(PostError::Script(format!("post script exceeded the evaluation limit of {limit} steps")));
                }
            }
        }
    }
}

/// Host hooks that refuse dynamic JS compilation (`eval`, `new Function`).
#[derive(Debug)]
pub(crate) struct NoDynamicCode;

impl HostHooks for NoDynamicCode {
    fn ensure_can_compile_strings(
        &self,
        _realm: Realm,
        _parameters: &[JsString],
        _body: &JsString,
        _direct: bool,
        _context: &mut Context,
    ) -> JsResult<()> {
        Err(JsNativeError::eval()
            .with_message("dynamic code compilation is disabled in post scripts")
            .into())
    }
}

pub(crate) fn check_bytes(kind: &str, items: &[String], per_item: usize, total_cap: usize, op: Option<&str>) -> Result<(), PostError> {
    let suffix = op.map_or_else(String::new, |o| format!(", operation {o}"));
    let mut total = 0usize;
    for item in items {
        if item.len() > per_item {
            return Err(PostError::Script(format!("{kind} byte limit exceeded: item limit {per_item}, reached {}{suffix}", item.len())));
        }
        total = total.saturating_add(item.len());
        if total > total_cap {
            return Err(PostError::Script(format!("{kind} byte limit exceeded: limit {total_cap}, reached {total}{suffix}")));
        }
    }
    Ok(())
}
