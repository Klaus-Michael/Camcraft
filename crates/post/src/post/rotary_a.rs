//! The 4th-axis law of the Grbl-family posts (issue #8076): one rule, in
//! the prelude every post script sees, for a post that indexes one
//! work-turning A about +X and turns it in a cut in inverse-time feed.
//!
//! Provenance: original. The indexed A is the design of our own
//! linuxcnc.cps (#6743) and grblhal.cps (#714), the turning A (G93) that of
//! linuxcnc.cps; RS-274/NGC (NISTIR 6556) for G93 and G94. The code stood in
//! grbl.cps (slices 1 and 2 of #8076) and moved here when fluidnc.cps got
//! the same output. No firmware source was read. The decisions are
//! `docs/decisions/8076-grbl-indexed-a.md`, `8076-grbl-a-turning.md` and
//! `8076-fluidnc-a.md`.
//!
//! The helper writes the blocks of the axis (`G53 G0 Z`, `G0 A`, the way
//! back down, `G93 G1 .. F`, `G94`) through the script's own `block`, and
//! names each refusal. The model name that turns it on, the header notes and
//! the 3-axis moves are each dialect's own, in its post script.
//!
//! The law:
//! - Every section states its A at its first motion, 0 for an upright one:
//!   Z to the machine's stated safe height (G53), then `G0 A..` alone on its
//!   line, then X Y at that height. No section assumes where the last one, a
//!   jog or the last program left the table.
//! - Then the moves are 3-axis, in the turned frame: the tip relative to the
//!   work offset turned by -A about X. So Y0 Z0 is the A centerline.
//! - An operation that states the `SectionMode` `simultaneous 5-axis` (Rotary
//!   Parallel, Rotary Guided) may change its A after the index, on straight
//!   moves only. A rapid that turns A is an index: Z to the safe height, then
//!   `G0 A..` alone, within -180 to 180. Z stays up over a chain of them.
//!   X Y, then Z, go to the last one's end when the next move needs it.
//! - A feed that turns A is written in G93: the move takes 1/F minutes, and
//!   every G1 has its own F. F = the operation's feed / the length of the
//!   tip's path on the turning part, taken from the words as written. So a
//!   pure rotation is timed by the tip's arc. F is floored: never faster. In
//!   a cut A counts on past 180 (no rollover), inside the stated travel.
//! - X Y Z run straight while A turns, so the tip bows off the straight move
//!   on the part. The move is split until the bow is within `TURN_TOL`.
//! - G94 is stated again before any other motion and at the section's end,
//!   and the first feed after it must have its own F.
//! - What it cannot write is refused by name, once per program, and nothing
//!   posts after it.
//!
//! The use, from a post script:
//! - `var ax = rotaryANew({..});` once. `model` is the machine model name
//!   that turns the axis on and `post` the name for the refusals. `notes` and
//!   `cutNotes` are the header notes (`cutNotes` for a program that turns A in
//!   a cut). `block`, `note`, `refuse`, `len`, `feed` and `safeZ` are the
//!   script's own writers, `tiltOk(p)` its judgment on any other machine,
//!   `inch()` and `origin()` its unit and work offset. `lostXY()` is told that
//!   the turned frame has its own X Y.
//! - `onOpen`: `ax.notes()`. `onParameter`: `if (ax.param(name, value))
//!   return;`. The section's end: `ax.sectionEnd()`.
//! - each motion: `if (!ax.before(p, what)) return;` (`what` names a record
//!   that is no straight move, else `""`), then `if (ax.rapid(p)) return;` on
//!   a rapid and `if (!ax.feed(p)) return;` on a feed or an arc. When they let
//!   the record through, the script writes it with the words of `ax.xyz(p)`,
//!   or with its own when that is `null` (no A, or A0).
//! - the first X Y of a section: `ax.traverse(x, y, z)` and `ax.start(p)`.
//! - a cycle: `if (ax.cycleRefused()) return;`.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
pub const ROTARY_A_JS: &str = r#"
// #8076 (rotary_a.rs): the 4th-axis law of the Grbl-family posts.
function rotaryANew(h) {
  var A_TURNS = "simultaneous 5-axis"; // the SectionMode of an operation that turns A
  var A_EPS = 1e-6;
  var TURN_TOL = 0.005;    // mm (0.0002 in)
  var TURN_MAX = 256;      // pieces
  var THE_POST = "the " + h.post + " post";
  var aAxis;               // undefined: not judged; null: no A this post can turn
  var aWhy = "";           // why the A of a machine of this model cannot be turned
  var aSection = null;     // the angle this section is indexed to, degrees
  var previousA = 0;       // the last section's angle
  var sectionMode = "";    // PARAM SectionMode
  var partTurned = false;  // PARAM PartTurn: the setup turns the part
  var wcsYaw = 0;          // PARAM WcsYaw
  var statedStart = {};    // the PARAM StartX/Y/Z this section states itself
  var aRefused = false;    // one named refusal per program; nothing posts after it
  var aTurn = null;        // {cut, index}: the A of this record, when it turns A
  var aloft = null;        // the end of a rapid that turned A: Z is still at the safe height
  var g93 = false;         // the control is in G93
  var feedOwed = false;    // G93 has ended and no G94 feed has stated its F yet

  function has(v) { return v !== null && v !== undefined && isFinite(v); }
  function trim(s) {
    if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
    return s === "-0" ? "0" : s;
  }
  function w(letter, v) { return has(v) ? letter + h.len(v) : ""; }
  function fa(v) { return trim(Number(v).toFixed(3)); }  // degrees, never scaled
  function aRotary() {
    if (aAxis !== undefined) return aAxis;
    aAxis = null;
    var m = typeof machine !== "undefined" && machine ? machine : {};
    if (m.model !== h.model) return null;
    var rs = m.rotaries || [], r = rs[0] || {}, d = r.direction || [];
    if (rs.length !== 1 || String(r.name || "").toUpperCase() !== "A") aWhy = "the machine does not state one rotary, an A";
    else if (!(d[0] > 0) || Math.abs(d[1]) > A_EPS || Math.abs(d[2]) > A_EPS) aWhy = "its axis is not +X";
    else if (r.turnsPart !== true) aWhy = "it does not turn the part";
    else if (r.signConvention !== "tool_rh") aWhy = "its sign convention is " + r.signConvention + ", not tool_rh";
    else if (r.rollover === true) aWhy = "it rolls over";
    else if (r.parent || r.pivot || r.offset || r.zeroOffset || m.rtcp) aWhy = "it states a parent, a pivot, an offset or RTCP";
    else aAxis = { travel: r.travel };
    return aAxis;
  }
  function aRefuse(s) {
    if (!aRefused) h.refuse(s);
    aRefused = true;
    return false;
  }
  // The angle about X a stated pose stands for, null when no A about X
  // reaches it. The tool axis is Rz(C) Ry(B) Rx(A) Z; an A about X reaches
  // (0, -sin a, cos a) only.
  function toolAngle(a0, b0, c0) {
    if (Math.abs(c0) > A_EPS) return null;
    var r = Math.PI / 180, ca = Math.cos(a0 * r);
    if (Math.abs(ca * Math.sin(b0 * r)) > 1e-9) return null;
    var a = Math.atan2(Math.sin(a0 * r), ca * Math.cos(b0 * r)) / r;
    return a <= -180 + A_EPS ? 180 : a;  // one name for the face underneath
  }
  // Before every motion: true when the record may post. The section's first
  // motion indexes A. `what` names a record that is no straight move.
  // In an operation that turns A, a later record at another angle sets aTurn
  // for rapid / feed to post.
  function before(p, what) {
    aTurn = null;
    if (aRotary() === null) return h.tiltOk(p);
    if (aRefused) return false;
    if (partTurned) {
      return aRefuse("the setup turns the part - this post does not index a turned setup; tilt the operations of one setup instead, or post the setup on a machine file without an A and clamp the part again");
    }
    if (Math.abs(wcsYaw) > A_EPS) return aRefuse("a work offset turned about Z on a machine with an A about X - the A centerline would leave the X axis");
    var tilted = has(p.A) || has(p.B) || has(p.C), a = 0;
    if (tilted) {
      var a0 = Number(p.A) || 0, b0 = Number(p.B) || 0, c0 = Number(p.C) || 0;
      a = toolAngle(a0, b0, c0);
      if (a === null) return aRefuse("tilt A" + fa(a0) + " B" + fa(b0) + " C" + fa(c0) + " - an A about X cannot reach it, and " + THE_POST + " writes no B or C word");
      a = Number(fa(a));     // the frame turns by the angle that is written
    } else if (sectionMode === A_TURNS && aSection !== null && aSection !== 0) {
      // The app states A0 on the first upright move after a tilt. A move with
      // no angle holds the last one there, but is upright in a `.cl` text.
      return aRefuse((what || "move") + " without an A angle while A stands at A" + fa(aSection) + " in an operation that turns A - it can mean upright or the angle that stands; state A0 for an upright move");
    } else if (aSection !== null ? aSection !== 0 : (sectionMode === "3+2 indexed" || (previousA !== 0 && sectionMode !== "3-axis"))) {
      return aRefuse((what || "move") + " without an A angle in or after an indexed section - its pose is not stated");
    }
    if (aSection !== null) {
      // The short way from the angle that stands, so a cut counts on past 180.
      var d = a - aSection, to = Number(fa(aSection + d - 360 * Math.round(d / 360)));
      if (to !== aSection) {
        if (sectionMode !== A_TURNS) return aRefuse("A turns inside the operation - " + THE_POST + " turns A only in an operation that states the SectionMode " + A_TURNS);
        if (what) return aRefuse(what + " while A turns - " + THE_POST + " turns A on straight moves only");
        aTurn = { cut: to, index: a };
        return true;
      }
    }
    if (a !== 0 && what) return aRefuse("indexed " + what + " - " + THE_POST + " writes straight moves only on an indexed A");
    if (aSection !== null) return true;
    if (!travelOk(a, "")) return false;
    var z = h.safeZ();
    if (z === null) return aRefuse("the machine states no safe Z - A turns only at the Z axis's safe_retract (machine coordinates) of a machine that homes");
    h.block(["G53", "G0", "Z" + h.len(z)]);
    h.block(["G0", "A" + fa(a)]);
    aSection = a;
    h.lostXY();
    return true;
  }
  function travelOk(a, more) {
    var t = aRotary().travel;
    if (!t || !has(t[0]) || !has(t[1])) return aRefuse("the machine states no A travel - the post cannot check A" + fa(a));
    if (a < t[0] || a > t[1]) return aRefuse("A" + fa(a) + " is outside the stated A travel " + fa(t[0]) + " to " + fa(t[1]) + more);
    return true;
  }
  // The tip in the turned frame, relative to the work offset (mm).
  function turnedTip(x, y, z) { return tipAt(x, y, z, aSection); }
  function tipAt(x, y, z, a) {
    var t = a * Math.PI / 180, c = Math.cos(t), s = Math.sin(t), o = h.origin();
    return [x - o[0], (y - o[1]) * c + (z - o[2]) * s, (z - o[2]) * c - (y - o[1]) * s];
  }
  function xyz(p) {  // null: the script's own words are right
    if (!aSection) return null;
    var q = turnedTip(p.X, p.Y, p.Z);
    return [w("X", q[0]), w("Y", q[1]), w("Z", q[2])];
  }
  function notes() {  // the header, only on a machine this post indexes
    if (aRotary() === null) return;
    var said = h.notes;
    if (typeof programTurnsInCut !== "undefined" && programTurnsInCut) said = said.concat(h.cutNotes);
    for (var i = 0; i < said.length; i++) h.note(said[i]);
  }
  function param(name, value) {  // true: a PARAM of this axis only
    if (name === "SectionMode") sectionMode = String(value || "");
    else if (name === "PartTurn") partTurned = true;
    else if (name === "WcsYaw") wcsYaw = Number(value) || 0;
    else if (name === "StartX" || name === "StartY" || name === "StartZ") statedStart[name] = has(value);
    else return false;
    return true;
  }
  function g94() { if (g93) { h.block(["G94"]); g93 = false; feedOwed = true; } }
  function sectionEnd() {
    g94();                 // no section leaves G93 behind
    aloft = null;          // Z is up already, and the next section states its own X Y
    previousA = aSection || 0;
    aSection = null;
    sectionMode = "";
    partTurned = false;
    wcsYaw = 0;
    statedStart = {};
  }
  // The section's first X Y, at the machine Z where A was turned.
  function traverse(x, y, z) {  // false: this section indexes no A
    if (aSection === null) return false;
    var q = turnedTip(x, y, z);
    h.block(["G0", w("X", q[0]), w("Y", q[1])]);
    return true;
  }
  // The way to the start of a section that opens with a feed. The engine's
  // modal start is in the last section's frame, so the section must state its own.
  function start(p) {  // null: this section indexes no A; false: refused
    if (aSection === null) return null;
    if (sectionMode === A_TURNS) return aRefuse("the first move of an operation that turns A is a feed - the A angle of its start is not stated");
    if (!(statedStart.StartX && statedStart.StartY && statedStart.StartZ)) return aRefuse("the first move after the index is a feed, and the section states no start point");
    if (!(p.FeedRate > 0)) return aRefuse("the first move after the index is a feed with no feed rate");
    traverse(p.StartX, p.StartY, p.StartZ);
    h.block(["G1", w("Z", turnedTip(p.StartX, p.StartY, p.StartZ)[2]), "F" + h.feed(p.FeedRate)]);
    return true;
  }
  function rapid(p) {  // true: the record turned A, and it is written
    g94();
    if (aTurn === null) { land(); return false; }
    if (!travelOk(aTurn.index, "")) return true;
    if (aloft === null) h.block(["G53", "G0", "Z" + h.len(h.safeZ())]);
    h.block(["G0", "A" + fa(aTurn.index)]);
    aSection = aTurn.index;
    aloft = [p.X, p.Y, p.Z];
    return true;
  }
  function land() {  // from the safe height to the end of the last rapid
    if (aloft === null) return;
    var q = turnedTip(aloft[0], aloft[1], aloft[2]);
    aloft = null;
    h.block(["G0", w("X", q[0]), w("Y", q[1])]);
    h.block(["G0", w("X", q[0]), w("Y", q[1]), w("Z", q[2])]);
  }
  // A feed or an arc: true when the script writes it. Before a G94 feed come
  // G94, the height, and a feed rate of its own where the F that stands is
  // not one (it is a G93 F, or nobody stated it).
  function feed(p) {
    if (aRotary() === null) return true;
    if (aTurn !== null) { turnFeed(p); return false; }
    if ((feedOwed || g93 || sectionMode === A_TURNS) && !(p.FeedRate > 0 && h.feed(p.FeedRate) !== "0")) {
      return aRefuse("a feed move with no feed rate in or after an operation that turns A");
    }
    g94();
    feedOwed = false;
    land();
    return true;
  }
  function lerp3(a, b, u) { return [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]; }
  // The largest bow (mm) of the move s -> e turning a0 -> a1 split in n: the
  // distance on the part between the tip's path and the straight move.
  function turnBow(s, e, a0, a1, n) {
    var worst = 0;
    for (var i = 0; i < n; i++) {
      var u0 = i / n, u1 = (i + 1) / n, b0 = a0 + (a1 - a0) * u0, b1 = a0 + (a1 - a0) * u1;
      var p0 = lerp3(s, e, u0), p1 = lerp3(s, e, u1);
      var m0 = tipAt(p0[0], p0[1], p0[2], b0), m1 = tipAt(p1[0], p1[1], p1[2], b1);
      for (var k = 1; k <= 3; k++) {  // both in the frame at this angle
        var q = lerp3(p0, p1, k / 4), m = lerp3(m0, m1, k / 4), t = tipAt(q[0], q[1], q[2], b0 + (b1 - b0) * k / 4);
        var dx = m[0] - t[0], dy = m[1] - t[1], dz = m[2] - t[2], d = Math.sqrt(dx * dx + dy * dy + dz * dz);
        if (!(d <= worst)) worst = d;  // a NaN reads as the worst
      }
    }
    return worst;
  }
  // The length (mm) of the tip's path on the part while the machine runs
  // m0 -> m1 straight and A turns da degrees: the integral of |v + w x m|,
  // by Simpson's rule.
  function turnLength(m0, m1, da) {
    var r = da * Math.PI / 180, v = [m1[0] - m0[0], m1[1] - m0[1], m1[2] - m0[2]], sum = 0, N = 16;
    for (var i = 0; i <= N; i++) {
      var m = lerp3(m0, m1, i / N), dy = v[1] - r * m[2], dz = v[2] + r * m[1];
      sum += (i === 0 || i === N ? 1 : (i % 2 ? 4 : 2)) * Math.sqrt(v[0] * v[0] + dy * dy + dz * dz);
    }
    return sum / (3 * N);
  }
  // The speed of each axis on one G93 line, against the max_normal_speed that
  // the machine file states for it. The post does not slow the cut by itself.
  function rateOk(d, F, f) {
    var names = ["X", "Y", "Z", "A"], lf = machine.linearFeeds || {}, sp = machine.rotaries[0].speeds || {};
    for (var i = 0; i < 4; i++) {
      if (d[i] === 0) continue;
      var n = names[i], max = Number(n === "A" ? sp.normal : lf[n]), v = Math.abs(d[i]) * F;
      if (!(max > 0)) return aRefuse("a feed that turns A moves " + n + ", and the machine states no feed rate limit for " + n + " (max_normal_speed) - the post cannot check it");
      if (v > max * (1 + 1e-9)) {
        return aRefuse("a feed that turns A runs " + n + " at " + Math.ceil(v) + ", over the " + trim(max.toFixed(3)) + (n === "A" ? " deg/min" : " mm/min") +
          " that the machine states - at this move the feed can be " + Math.floor(f * max / v) + " mm/min at most");
      }
    }
    return true;
  }
  function turnFeed(p) {
    var f = Number(p.FeedRate), a0 = aSection, a1 = aTurn.cut, u = h.inch() ? 25.4 : 1;
    if (!(f > 0)) return aRefuse("a feed that turns A has no feed rate");
    if (Math.abs(a1 - a0) > 179.999) return aRefuse("a feed that turns A by a half turn in one move - its direction is not stated");
    if (!travelOk(a1, " - A does not roll over: in a cut it counts on past 180")) return false;
    var s = [p.StartX, p.StartY, p.StartZ], e = [p.X, p.Y, p.Z], n = 1;
    while (n < TURN_MAX && !(turnBow(s, e, a0, a1, n) <= TURN_TOL)) n *= 2;
    if (!(turnBow(s, e, a0, a1, n) <= TURN_TOL)) return aRefuse("a feed that turns A leaves its straight path by more than " + TURN_TOL + " mm in " + TURN_MAX + " pieces - shorten the moves of the toolpath");
    var from = null, lines = [];
    for (var i = 0; i <= n; i++) {
      var b = i === 0 ? a0 : (i === n ? a1 : Number(fa(a0 + (a1 - a0) * i / n)));
      var q = lerp3(s, e, i / n), m = tipAt(q[0], q[1], q[2], b), t = [h.len(m[0]), h.len(m[1]), h.len(m[2]), fa(b)];
      var at = [Number(t[0]) * u, Number(t[1]) * u, Number(t[2]) * u, Number(t[3])];
      if (from !== null) {
        var d = [at[0] - from[0], at[1] - from[1], at[2] - from[2], at[3] - from[3]];
        if (d[0] === 0 && d[1] === 0 && d[2] === 0 && d[3] === 0) continue;  // under the output step
        var L = turnLength(from, at, d[3]);
        if (!(L > 1e-9)) return aRefuse("a feed that turns A moves the tip no distance on the part (it is on the A centerline) - a feed in mm/min gives the turn no time");
        var F = Math.floor(f / L * 1000 + 1e-9) / 1000;
        if (!(F > 0) || !isFinite(F)) return aRefuse("a feed that turns A would take over 1000 minutes - its G93 F cannot be written");
        if (!rateOk(d, F, f)) return false;
        lines.push(["G1", "X" + t[0], "Y" + t[1], "Z" + t[2], "A" + t[3], "F" + trim(F.toFixed(3))]);
      }
      from = at;
    }
    land();
    for (var k = 0; k < lines.length; k++) {
      h.block((g93 ? [] : ["G93"]).concat(lines[k]));
      g93 = true;
    }
    aSection = a1;
    return true;
  }
  function cycleRefused() {
    if (aRotary() === null) return false;
    if (sectionMode === A_TURNS) { aRefuse("drill cycle in an operation that turns A - " + THE_POST + " turns A on straight moves only"); return true; }
    if (sectionMode === "3+2 indexed" || aSection) { aRefuse("indexed drill cycle - " + THE_POST + " writes straight moves only on an indexed A"); return true; }
    return false;
  }
  return {
    notes: notes, param: param, sectionEnd: sectionEnd, before: before, rapid: rapid, feed: feed, xyz: xyz,
    traverse: traverse, start: start, cycleRefused: cycleRefused,
    why: function () { return aWhy; },  // "" on a machine of another model
    turning: function () { return sectionMode === A_TURNS && aSection !== null; },
  };
}
"#;
