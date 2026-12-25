## #8430 - Count `Array` built-in callback steps under the top-level Boa budget

**Decided:** Add `crates/post/src/post/js_callbacks.rs` (`CALLBACK_GUARDS_JS`), loaded immediately after `BUILTIN_GUARDS_JS` in `js.rs`. It replaces the callback-taking `Array` built-ins (`forEach`, `map`, `filter`, `some`, `every`, `find`, `findIndex`, `findLast`, `findLastIndex`, `flatMap`, `reduce`, `reduceRight`, `sort`, `toSorted`, and `Array.from` with a mapper) with pure-JS implementations (stable merge sort for `sort`/`toSorted`, with the cap of 16,384 items as before).

**The rule:** a wrapper gives the value of the native built-in, or it throws. `js_callbacks_tests.rs` runs one table of expressions on a bare Boa context and on a context with the wrappers, and compares the two. From this rule:
- The `this` of a callback comes from `bind`. No property goes onto the object of the script, so a frozen or sealed `thisArg` works.
- The wrappers are strict code: `sort` of a frozen array throws, as the native one does.
- The wrappers keep their own copy of each global that they use, because a script can define its own `Number` or `Math.floor`.
- `sort` asks "is the later item less" and counts only a result under 0, as the native sort does. Thus a comparator that gives a boolean (`a < b`) leaves the order as it is, as before this change.

**Why:** Reading `boa_engine-0.21.1/src/vm/mod.rs` and `src/builtins/function/mod.rs` confirmed that `Script::evaluate_async_with_budget` counts every VM instruction executed on the top-level VM loop, and skips nested calls re-entered from native Rust built-ins (including `Function.prototype.call`/`apply` as well as native `Array` iterators). Running `Array` callback iteration in JS and calling the callback directly, or its bound form, keeps every instruction inside the callback (including the issue's `[0].forEach(function () { for (var j = 0; j < 1000; j++) f(); })` example, which invokes the callback only once) on the budgeted VM loop deterministically with zero new dependencies.

**Dropped:**
- Counting only how many times a callback is invoked: does not stop the `#8430` example where a single callback executes 900M loop iterations internally.
- Calling `fn.call(thisArg, ...)` inside the JS wrappers: `boa_engine-0.21.1`'s `Function.prototype.call` calls `func.call(...)` in Rust and bypasses `evaluate_async_with_budget`.
- A call through a private `Symbol` slot on `thisArg`: it cannot work on a frozen object, and the script can see the slot.
- Enabling Boa's `fuzz` feature: pulls in the new crate `arbitrary` (explicitly dropped in `#8341`).
- Wall-clock timeouts: rejected in `#8341` due to flakiness on busy machines.

**What changes for a post:** two limits of the host apply to a wrapper, because it is script code. Each one is a visible refusal.
- Recursion: a wrapper is one more script call for each level. A recursive `forEach` walks 30 levels and is refused at 40 (recursion limit 64). The native `forEach` walked 62.
- Loop limit: one call over more than 1,000,000 items is refused. `Array.from` without a mapper stays native.

**Remaining / Cost to change later:** Boa 0.21.1 does not count a function that a different native built-in starts. There only the loop limit of each call applies. Known cases:
- `Function.prototype.call` and `apply`, and `Reflect.apply`. This includes `Array.prototype.forEach.call(list, f)`, a usual form in older posts.
- `Map.prototype.forEach`, `Set.prototype.forEach`, and the callback built-ins of typed arrays (`Float64Array.prototype.map`, `sort`).
- `String.prototype.replace` and `replaceAll` with a function, `JSON.parse` revivers, `JSON.stringify` replacers.
- A `toString` or `valueOf` that an operator or a default `sort` starts, getters and Proxy traps that native code starts, and the iterator of `Array.from(iterable)` without a mapper.

Thus #8430 stays open for these. If a future Boa version has a step budget across nested VM runs, `js_callbacks.rs` can be removed cleanly.
