//! Pure-JS replacements for callback-taking `Array` built-ins (#8430).
//!
//! Boa 0.21.1's `Script::evaluate_async_with_budget` counts VM steps of the
//! top-level execution loop, not nested runs entered from native built-ins
//! (`Array.prototype.forEach`, `map`, `sort`, etc.). Running the loop in JS
//! keeps callback invocations on the same budgeted VM loop with zero new
//! crate dependencies.
//!
//! The rule of this file: a wrapper gives the value of the native built-in,
//! or it throws. `js_callbacks_tests.rs` compares the two on one table. For
//! this rule the wrappers are strict code (a write to a frozen array throws),
//! keep their own copy of each global that they use (a script can define a
//! function with the name `Number`), and never put a property on an object
//! of the script.
//!
//! Provenance: original JS from the public ECMAScript text (ECMA-262,
//! "Properties of the Array Prototype Object" and `Array.from`).

pub(crate) const CALLBACK_GUARDS_JS: &str = r#"
(function () {
  "use strict";
  var _maxSort = 16384;
  var _maxLen = 9007199254740991;
  var _Array = Array, _Object = Object, _TypeError = TypeError, _RangeError = RangeError;
  var _isArray = Array.isArray, _floor = Math.floor, _defineProperty = Object.defineProperty;
  var _iterator = Symbol.iterator, _species = Symbol.species;
  var _nativeFrom = Function.prototype.call.bind(Array.from);
  // Not `fn.call`: Boa does not count the steps of a function that `call`
  // starts. It counts the steps of a bound function.
  var _bind = Function.prototype.call.bind(Function.prototype.bind);
  function def(target, name, fn) {
    _defineProperty(target, name, { value: fn, writable: true, enumerable: false, configurable: true });
  }
  function toObj(v, name) {
    if (v === null || v === undefined) {
      throw new _TypeError("Array.prototype." + name + " called on null or undefined");
    }
    return _Object(v);
  }
  function toLen(v) {
    var n = +v;
    if (!(n > 0)) return 0;
    return n > _maxLen ? _maxLen : _floor(n);
  }
  // The function that a wrapper calls for each item. It has its `this` in it,
  // thus the wrapper calls it directly and uses one script call for a level.
  function callback(fn, thisArg, name) {
    if (typeof fn !== "function") {
      throw new _TypeError(name + " callback is not a function");
    }
    return thisArg === undefined ? fn : _bind(fn, thisArg);
  }
  // ArraySpeciesCreate: the result of `map` on a subclass is of that subclass.
  function likeOf(o, len) {
    if (!_isArray(o)) return new _Array(len);
    var C = o.constructor;
    if (C !== null && (typeof C === "object" || typeof C === "function")) {
      C = C[_species];
      if (C === null) C = undefined;
    }
    return C === undefined ? new _Array(len) : new C(len);
  }
  // True if `b` goes before `a`. The question is asked in this order, and only
  // "less than 0" counts, as in the native sort: thus a comparator that gives a
  // boolean leaves the order as it is, there and here.
  function before(b, a, cmp) {
    if (cmp !== undefined) return +cmp(b, a) < 0;
    return `${b}` < `${a}`;
  }
  // Stable merge sort of a plain array with no hole and no `undefined`.
  function mergeSort(arr, cmp) {
    var n = arr.length;
    var work = new _Array(n);
    for (var width = 1; width < n; width *= 2) {
      for (var lo = 0; lo < n; lo += 2 * width) {
        var mid = lo + width < n ? lo + width : n;
        var hi = lo + 2 * width < n ? lo + 2 * width : n;
        var i = lo, j = mid, k = lo;
        while (i < mid && j < hi) work[k++] = before(arr[j], arr[i], cmp) ? arr[j++] : arr[i++];
        while (i < mid) work[k++] = arr[i++];
        while (j < hi) work[k++] = arr[j++];
      }
      var tmp = arr;
      arr = work;
      work = tmp;
    }
    return arr;
  }
  function sortItems(self, cmp, name) {
    if (cmp !== undefined && typeof cmp !== "function") {
      throw new _TypeError("sort comparator must be a function");
    }
    var o = toObj(self, name);
    var len = toLen(o.length);
    if (len > _maxSort) {
      throw new _RangeError("post script array sort limit exceeded: max " + _maxSort + " items");
    }
    var copy = name === "toSorted";
    var vals = [], count = 0, undefs = 0;
    for (var i = 0; i < len; i++) {
      if (copy || i in o) {
        var v = o[i];
        if (v === undefined) undefs++; else vals[count++] = v;
      }
    }
    var sorted = mergeSort(vals, cmp);
    var out = copy ? new _Array(len) : o;
    var p = 0;
    while (p < count) { out[p] = sorted[p]; p++; }
    while (p < count + undefs) out[p++] = undefined;
    while (p < len) delete out[p++];
    return out;
  }
  def(_Array.prototype, "forEach", function (fn, thisArg) {
    var o = toObj(this, "forEach");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "forEach");
    for (var k = 0; k < len; k++) {
      if (k in o) f(o[k], k, o);
    }
  });
  def(_Array.prototype, "map", function (fn, thisArg) {
    var o = toObj(this, "map");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "map");
    var out = likeOf(o, len);
    for (var k = 0; k < len; k++) {
      if (k in o) out[k] = f(o[k], k, o);
    }
    return out;
  });
  def(_Array.prototype, "filter", function (fn, thisArg) {
    var o = toObj(this, "filter");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "filter");
    var out = likeOf(o, 0);
    var to = 0;
    for (var k = 0; k < len; k++) {
      if (k in o) {
        var v = o[k];
        if (f(v, k, o)) out[to++] = v;
      }
    }
    return out;
  });
  def(_Array.prototype, "some", function (fn, thisArg) {
    var o = toObj(this, "some");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "some");
    for (var k = 0; k < len; k++) {
      if (k in o && f(o[k], k, o)) return true;
    }
    return false;
  });
  def(_Array.prototype, "every", function (fn, thisArg) {
    var o = toObj(this, "every");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "every");
    for (var k = 0; k < len; k++) {
      if (k in o && !f(o[k], k, o)) return false;
    }
    return true;
  });
  // The four `find` built-ins read a hole as `undefined`, thus no `k in o`.
  def(_Array.prototype, "find", function (fn, thisArg) {
    var o = toObj(this, "find");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "find");
    for (var k = 0; k < len; k++) {
      var v = o[k];
      if (f(v, k, o)) return v;
    }
    return undefined;
  });
  def(_Array.prototype, "findIndex", function (fn, thisArg) {
    var o = toObj(this, "findIndex");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "findIndex");
    for (var k = 0; k < len; k++) {
      if (f(o[k], k, o)) return k;
    }
    return -1;
  });
  def(_Array.prototype, "findLast", function (fn, thisArg) {
    var o = toObj(this, "findLast");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "findLast");
    for (var k = len - 1; k >= 0; k--) {
      var v = o[k];
      if (f(v, k, o)) return v;
    }
    return undefined;
  });
  def(_Array.prototype, "findLastIndex", function (fn, thisArg) {
    var o = toObj(this, "findLastIndex");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "findLastIndex");
    for (var k = len - 1; k >= 0; k--) {
      if (f(o[k], k, o)) return k;
    }
    return -1;
  });
  def(_Array.prototype, "flatMap", function (fn, thisArg) {
    var o = toObj(this, "flatMap");
    var len = toLen(o.length);
    var f = callback(fn, thisArg, "flatMap");
    var out = likeOf(o, 0);
    var to = 0;
    for (var k = 0; k < len; k++) {
      if (k in o) {
        var r = f(o[k], k, o);
        if (_isArray(r)) {
          var n = toLen(r.length);
          for (var j = 0; j < n; j++) if (j in r) out[to++] = r[j];
        } else {
          out[to++] = r;
        }
      }
    }
    return out;
  });
  def(_Array.prototype, "reduce", function (fn) {
    var o = toObj(this, "reduce");
    var len = toLen(o.length);
    var f = callback(fn, undefined, "reduce");
    var k = 0, acc;
    if (arguments.length >= 2) {
      acc = arguments[1];
    } else {
      while (k < len && !(k in o)) k++;
      if (k >= len) throw new _TypeError("Reduce of empty array with no initial value");
      acc = o[k++];
    }
    for (; k < len; k++) {
      if (k in o) acc = f(acc, o[k], k, o);
    }
    return acc;
  });
  def(_Array.prototype, "reduceRight", function (fn) {
    var o = toObj(this, "reduceRight");
    var len = toLen(o.length);
    var f = callback(fn, undefined, "reduceRight");
    var k = len - 1, acc;
    if (arguments.length >= 2) {
      acc = arguments[1];
    } else {
      while (k >= 0 && !(k in o)) k--;
      if (k < 0) throw new _TypeError("Reduce of empty array with no initial value");
      acc = o[k--];
    }
    for (; k >= 0; k--) {
      if (k in o) acc = f(acc, o[k], k, o);
    }
    return acc;
  });
  def(_Array.prototype, "sort", function (cmp) {
    return sortItems(this, cmp, "sort");
  });
  def(_Array.prototype, "toSorted", function (cmp) {
    return sortItems(this, cmp, "toSorted");
  });
  def(_Array, "from", function (items, mapFn, thisArg) {
    if (mapFn === undefined) return _nativeFrom(this, items);
    var f = callback(mapFn, thisArg, "Array.from");
    var made = typeof this === "function";
    var k = 0, out;
    var iterator = items[_iterator];
    if (iterator !== undefined && iterator !== null) {
      out = made ? new this() : [];
      for (var v of items) {
        out[k] = f(v, k);
        k++;
      }
    } else {
      var o = _Object(items);
      var len = toLen(o.length);
      out = made ? new this(len) : new _Array(len);
      for (; k < len; k++) out[k] = f(o[k], k);
    }
    out.length = k;
    return out;
  });
})();
"#;

#[cfg(test)]
#[path = "js_callbacks_tests.rs"]
mod tests;
