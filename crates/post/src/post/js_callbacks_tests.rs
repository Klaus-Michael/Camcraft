//! #8430: each JS wrapper gives the value of the native Boa built-in, or the
//! same kind of error. One table of expressions runs two times: on a bare Boa
//! context (native) and on a context with [`CALLBACK_GUARDS_JS`].
//! Provenance: our own expressions; the native Boa result is the reference.

use super::CALLBACK_GUARDS_JS;
use boa_engine::{Context, Source};

/// Writes a value with all that a script can see: type, holes, `undefined`,
/// the class of the object, and the kind of an error.
const SHOW: &str = r#"
function show(v) {
  if (v === undefined) return "undefined";
  if (v === null) return "null";
  if (typeof v === "string") return JSON.stringify(v);
  if (typeof v === "function") return "function";
  if (typeof v !== "object") return typeof v + ":" + (Object.is(v, -0) ? "-0" : String(v));
  var out = [], i, keys;
  if (Array.isArray(v)) {
    for (i = 0; i < v.length; i++) out.push(i in v ? show(v[i]) : "hole");
    return (v.constructor ? v.constructor.name : "?") + "[" + out.join(",") + "]";
  }
  keys = Object.keys(v);
  for (i = 0; i < keys.length; i++) out.push(keys[i] + "=" + show(v[keys[i]]));
  return Object.prototype.toString.call(v) + "{" + out.join(",") + "}";
}
function seen(run) {
  try { return show(run()); } catch (e) { return "throws " + e.name; }
}
"#;

/// The body of one function each. `log` collects what a callback gets.
const TABLE: &[&str] = &[
    // `this` of the callback: the blocker of the review of #8599, and its class.
    "[1].forEach(function () { log.push(this.z); }, Object.freeze({z: 5})); return log;",
    "return [1].map(function () { return this.z; }, Object.seal({z: 5}));",
    "return [1].map(function () { return this.z; }, Object.preventExtensions({z: 5}));",
    "return Array.from([1], function () { return this.z; }, Object.freeze({z: 5}));",
    "return [1].map(function () { 'use strict'; return typeof this; }, 7);",
    "return [1].map(function () { 'use strict'; return this; }, null);",
    "return [1].map(function () { 'use strict'; return this; }, false);",
    "return [1].map(function () { 'use strict'; return this; });",
    "return [1].map(function () { return typeof this; }, 7);",
    "return [1].map(function () { return this === globalThis; });",
    "return [1].map(function () { return this === globalThis; }, null);",
    "return [1].map(() => 4, {z: 5});",
    "var t = {z: 5}; [1].forEach(function () { log.push(Reflect.ownKeys(this).length); }, t); return log;",
    "return [1, 2].filter(function (v) { return v === this.z; }, Object.freeze({z: 2}));",
    "return [1, 2].some(function (v) { return v === this.z; }, Object.freeze({z: 2}));",
    "return [1, 2].every(function (v) { return v < this.z; }, Object.freeze({z: 9}));",
    "return [1, 2].find(function (v) { return v === this.z; }, Object.freeze({z: 2}));",
    "return [1, 2].findIndex(function (v) { return v === this.z; }, Object.freeze({z: 2}));",
    "return [1, 2].findLast(function (v) { return v === this.z; }, Object.freeze({z: 2}));",
    "return [1, 2].findLastIndex(function (v) { return v === this.z; }, Object.freeze({z: 1}));",
    "return [1].flatMap(function () { return [this.z]; }, Object.freeze({z: 2}));",
    // What the callback gets.
    "[4, , 6].forEach(function () { log.push([].slice.call(arguments, 0, 2), arguments.length); }); return log;",
    "Array.from([4, 5], function () { log.push([].slice.call(arguments)); }); return log;",
    "[4, 5].reduce(function () { log.push([].slice.call(arguments)); return 9; }); return log;",
    "[4, 5].reduceRight(function () { log.push([].slice.call(arguments)); return 9; }, 0); return log;",
    "return ['1', '2', '3'].map(parseInt);",
    "return Array.from(['1', '2', '3'], parseInt);",
    "return ['a', 'b'].map(String.prototype.toUpperCase.call, String.prototype.toUpperCase);",
    // Holes and `undefined`.
    "return [1, , 3].map(function (v) { return v; });",
    "return [1, , 3].filter(function () { return true; });",
    "return [1, , 3].every(function (v) { return v; });",
    "return [1, , 3].some(function (v) { return v === undefined; });",
    "return [1, , 3].find(function (v) { return v === undefined; });",
    "return [1, , 3].findIndex(function (v) { return v === undefined; });",
    "return [1, , 3].findLastIndex(function (v) { return v === undefined; });",
    "return [1].flatMap(function () { return [1, , 3]; });",
    "return [1, , 2].flatMap(function (v) { return [[v]]; });",
    "return [, 1, , 2].reduce(function (a, b) { return a + '|' + b; });",
    "return [, 1, , 2, , ].reduceRight(function (a, b) { return a + '|' + b; });",
    "return [3, , undefined, 1, , 2].sort();",
    "return [3, , undefined, 1, , 2].toSorted();",
    "return Array.from([1, , 3], function (v) { return v; });",
    // Empty and odd receivers.
    "return [].reduce(function () {});",
    "return [, ].reduceRight(function () {});",
    "return [].reduce(function () {}, undefined);",
    "return Array.prototype.map.call('abc', function (c) { return c + c; });",
    "return Array.prototype.map.call({length: '2', 0: 1, 1: 2}, function (c) { return c; });",
    "return Array.prototype.map.call({length: -1}, function (c) { return c; });",
    "return Array.prototype.map.call({length: 2.9, 0: 1}, function (c) { return c; });",
    "return Array.prototype.forEach.call(null, function () {});",
    "return Array.prototype.sort.call(undefined);",
    "return Array.prototype.sort.call({length: 3, 0: 'c', 2: 'a'});",
    "return Array.prototype.toSorted.call({length: 3, 0: 'c', 2: 'a'});",
    "return [1].map.call({length: Symbol()}, function () {});",
    // A wrong callback.
    "return [].map();",
    "return [].forEach({});",
    "return [].reduce(1, 1);",
    "return [2, 1].sort(null);",
    "return [2, 1].sort({});",
    "return Array.from([1], null);",
    "return Array.from(null, function () {});",
    "return Array.from(undefined);",
    // A callback that changes the array.
    "var a = [1, 2, 3]; a.forEach(function (v) { log.push(v); if (v < 3) a.push(v); }); return [log, a];",
    "var a = [1, 2, 3]; a.forEach(function (v) { log.push(v); a.pop(); }); return [log, a];",
    // Sort.
    "return [10, 9, 1, 2].sort();",
    "return ['b', undefined, 'a', null].sort();",
    "return [3, 1, 2].sort(function (a, b) { return b - a; });",
    "return [1, 2, 3, 4, 5].sort(function (a, b) { return a < b; });",
    "return [3, 1, 2].sort(function (a, b) { return a > b; });",
    "return [3, 1, 2].sort(function () { return NaN; });",
    "return [3, 1, 2].sort(function (a, b) { return String(a - b); });",
    "return [[1, 'a'], [0, 'b'], [1, 'c'], [0, 'd'], [1, 'e']].sort(function (a, b) { return a[0] - b[0]; });",
    "return [1, Symbol()].sort();",
    "return Object.freeze([3, 1, 2]).sort();",
    "return Object.freeze([3, 1, 2]).toSorted();",
    "var a = [2, 1]; return [a.sort() === a, a.toSorted() === a];",
    "return [2, 1].sort(function () { throw new RangeError('x'); });",
    "var a = []; for (var i = 0; i < 100; i++) a.push((i * 37) % 101); return a.sort(function (x, y) { return x - y; });",
    // The class of the result.
    "class P extends Array {} var p = P.of(1, 2); return [p.map(String), p.filter(Boolean), p.flatMap(Number), p.toSorted()];",
    "class P extends Array {} return [P.from([1, 2], String), P.from({length: 1}, String), P.from([1])];",
    "class P extends Array { static get [Symbol.species]() { return Array; } } return P.of(1).map(String);",
    "var a = [1]; a.constructor = undefined; return a.map(String);",
    "var a = [1]; a.constructor = 5; return a.map(String);",
    // Array.from sources.
    "return Array.from('a\\u{1F600}b', function (c) { return c.length; });",
    "return Array.from(new Set([1, 2]), function (v) { return v * 2; });",
    "return Array.from(new Map([[1, 2]]), function (v) { return v; });",
    "return Array.from({length: 3}, function (v, i) { return i; });",
    "return Array.from({length: 2, 0: 'x'});",
    "return Array.from(5, function (v) { return v; });",
    "function* g() { try { yield 1; yield 2; } finally { log.push('closed'); } } \
     try { Array.from(g(), function () { throw new Error('x'); }); } catch (e) {} return log;",
    "var from = Array.from; return from([1, 2], function (v) { return v; });",
    // A script that defines its own function with the name of a global.
    "Math.floor = function () { return 0; }; Array.isArray = function () { return false; }; Array.prototype.push = function () {}; \
     return [[2, 1].map(function (v) { return v; }), [1].flatMap(function (v) { return [v, 8]; }), [2, 1].sort()].join(';');",
    "Object = Number = String = null; return [[2, 1].map(function (v) { return v + 1; }), [2, 1].sort()].join(';');",
    // Nothing new shows in a `for in` of an array.
    "for (var k in [7]) log.push(k); return log;",
];

fn run(guards: &str, body: &str) -> String {
    let mut ctx = Context::default();
    let src = format!("{guards}\n{SHOW}\nvar log = [];\nseen(function () {{ {body} }});");
    match ctx.eval(Source::from_bytes(src.as_bytes())) {
        Ok(v) => v.as_string().map_or_else(|| "not a string".into(), |s| s.to_std_string_escaped()),
        Err(e) => format!("outside of the case: {e}"),
    }
}

#[test]
fn each_wrapper_gives_the_value_of_the_native_built_in() {
    let mut wrong = Vec::new();
    for body in TABLE {
        let (native, wrapped) = (run("", body), run(CALLBACK_GUARDS_JS, body));
        assert!(!native.starts_with("outside") && native != "not a string", "the case itself is bad: {body}: {native}");
        if native != wrapped {
            wrong.push(format!("{body}\n   native  {native}\n   wrapper {wrapped}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}
