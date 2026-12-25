// Centroid CNC12 / Acorn 2-axis LATHE post (#6316).
// Provenance: clean-room implementation from public RS-274 / ISO 6983
// documentation and the maker's Centroid CNC12 manuals (behavior and page
// citations only; no vendor .cps text read, adapted or reproduced):
//  - Lathe-Codes: Centroid CNC12 Lathe G and M Codes (chapters 11 and 12,
//    p. 1-35: G18, G20/G21, G32, G40/G41/G42, G50 S, G54 P1-P12, G80,
//    G83/G84/G85, G96/G97, G98/G99, M03/M04/M05, M07/M08/M09, M29 P1, M30).
//  - Mill-Operator: Centroid CNC12 Mill Operator's Manual (shared frame:
//    semicolon comments, O9100-O9999 subprogram range, one M-function/line).
//  - Acorn-Macro: Centroid CNC12 / Acorn Macro Programming manual (v4.20+,
//    cnctch.mac tool change).
//  - PLC-rev8: Centroid PLC and CNC Functions Programming Manual, Revision 8.
// Status: drafted. Not yet verified on a Centroid CNC12 / Acorn lathe.
description = "Centroid CNC12 / Acorn Lathe (2-axis turning, G18 ZX, diameter X, G96/G97/G50, G98/G99, G32, G83/G84/G85)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 2; // bit 2 = turning
coolantModes = true;
afterModes = true;
threadHands = true;
leftHandTapping = true;
floatingTapping = true;
workOffsetIndex = true;
workOffsetMax = 18; // G54..G59 (1-6) and G54 P1..P12 (7-18, option)
programUnits = "mm inch";
endUnits = "G20 G21";
explains = "semi";
commentMax = 60;
explainBlockMax = 80;
explainWords = {
  G98: "FEED PER MINUTE",
  G99: "FEED PER REVOLUTION",
  G50: { said: "SPINDLE SPEED LIMIT", takes: "S" }
};
explainTool = "station-offset";
// liveTooling is NOT declared: live tooling on Centroid CNC12 lathe is out of scope (#6316 Refusal 10).

declaredOptions = {
  showSequenceNumbers: {
    type: "enum",
    title: "Sequence numbers",
    group: "Format",
    description: "Where to emit optional N-word line numbers",
    choices: [
      { id: "off", title: "Off" },
      { id: "every-block", title: "Every block" },
      { id: "tool-change", title: "On tool change" },
      { id: "op-start", title: "On operation start" },
    ],
    default: "off",
  },
  sequenceNumberStart: { type: "integer", title: "First sequence number", group: "Format", description: "Starting N number", min: 1, max: 999999, default: 10 },
  sequenceNumberIncrement: { type: "integer", title: "Sequence number increment", group: "Format", description: "Step between sequence numbers", min: 1, max: 10000, default: 10 },
  splitArcsAbove180: { type: "boolean", title: "Split lathe arcs over 180 deg", group: "Cycles & arcs", description: "Split meridian arcs over 180 degrees into <= 180 degree arcs (Lathe-Codes p. 4); when off, refuse them", default: true },
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write R instead of I/K on <= 180 deg arcs (arcs > 180 deg with R are refused)", default: false },
};

// ---------------------------------------------------------------- state
var EPS = 1e-6;
var inch = false;
var seqNo = 10;
var seqStep = 10;
var seqMode = "off";
var wcsIndex = 1;
var wcsWord = "G54";
var sRpm = 0;
var cssSpeed = 0;
var maxRpmTool = 0;
var cssActive = false;
var spindleOn = false;
var spinRev = false;
var spindleWait = false;
var tNo = 0;
var loadedTool = 0;
var toolWait = false;
var toolOrient = 0;
var coolant = "";
var coolantAsk = "flood";
var coolantOp = "";
var afterAsk = "";
var sectionOpen = false;
var firstSection = true;
var feedMode = "G99"; // power-on default is G99 feed per rev (Lathe-Codes p. 1, 27)
var compG = "";
var compOn = false;
var orgX = 0, orgY = 0, orgZ = 0;
var inCycle = false;
var cycX = 0, cycY = 0, cycR = 0;
var seatKnown = false;
var tapLeft = false;
var inThread = false;
var chainOn = false;
var modalR = 0;
var homedAt = -1;
var m05Written = false;
var m09Written = false;

// -------------------------------------------------------------- helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function opt(k, def) { return (typeof postOptions !== "undefined" && postOptions && postOptions[k] !== undefined) ? postOptions[k] : def; }
function who() { return coolantOp ? ("operation " + coolantOp + ": ") : ""; }
function refuse(reason) { message(who() + reason); }

function workOffsetName(n) {
  if (n >= 1 && n <= 6) return "G" + (53 + n);
  if (n >= 7 && n <= 18) return "G54 P" + (n - 6);
  return "G54";
}

function pad2(n) {
  var k = Math.max(0, Math.round(Number(n) || 0));
  return k < 10 ? "0" + k : String(k);
}

function writeComment(s) {
  var t = commentText(s);
  if (t) writeln("; " + t);
}
function onComment(s) { writeComment(s); }

function scale(v) { return inch ? Number(v) / 25.4 : Number(v); }
function dec(v, dp) {
  var s = formatUnit(v, dp);
  if (s.indexOf(".") < 0) s += ".";
  return s;
}
function flen(v) { return dec(scale(v), inch ? 4 : 3); }
function ffpr(v) { return dec(scale(v), inch ? 4 : 4); }
function flead(v) { return dec(scale(v), inch ? 6 : 4); }
function fsec(v) { return dec(Number(v), 2); }
function xWord(r) { return "X" + flen(2 * Number(r)); }
function zWord(z) { return "Z" + flen(Number(z) - orgZ); }

function nextSeq() {
  var n = "N" + seqNo;
  seqNo += seqStep;
  return n;
}

function block(words, forceSeq) {
  var parts = [];
  if (seqMode === "every-block" || forceSeq) parts.push(nextSeq());
  for (var i = 0; i < words.length; i++) {
    var w = words[i];
    if (w !== undefined && w !== null && w !== "") parts.push(String(w));
  }
  if (parts.length === 0) return;
  var line = parts.join(" ");
  if (typeof explain === "function") {
    var ex = explain(words);
    if (ex && (line.length + 1 + ex.length) <= 80) line = line + " " + ex;
  }
  writeln(line);
  m05Written = false;
  m09Written = false;
}

function ensureFeedMode(mode) {
  if (feedMode !== mode) {
    block([mode]);
    feedMode = mode;
  }
}

function emitM05() {
  block(["M05"]);
  spindleOn = false;
  m05Written = true;
}

function emitM09() {
  block(["M09"]);
  coolant = "";
  m09Written = true;
}

function checkWcs() {
  if (wcsIndex > 6) {
    var maxMch = (typeof machine !== "undefined" && machine && has(machine.workOffsetMax)) ? Number(machine.workOffsetMax) : 0;
    if (!(maxMch >= wcsIndex)) {
      refuse("work offset " + wcsIndex + " (" + workOffsetName(wcsIndex) + ") requires the extended WCS option (state controller.work_offset_max >= " + wcsIndex + " in the machine file)");
      return false;
    }
  }
  return true;
}

function checkRotary(p) {
  if ((has(p.A) && Math.abs(p.A) > EPS) || (has(p.B) && Math.abs(p.B) > EPS) || (has(p.C) && Math.abs(p.C) > EPS)) {
    refuse("rotary, tilted, or live-tool C-axis motion is not supported in Centroid CNC12 lathe v1");
    return true;
  }
  return false;
}

function radiusOf(x, y, what) {
  var dx = Number(x) - orgX;
  var dy = Number(y) - orgY;
  if (Math.abs(dx) > EPS && Math.abs(dy) > EPS) {
    refuse(what + " leaves every meridian (X=" + formatUnit(dx, 3) + ", Y=" + formatUnit(dy, 3) + ") - milling work is refused on Centroid CNC12 lathe");
    return null;
  }
  return Math.abs(dx) >= Math.abs(dy) ? dx : dy;
}

function feedWordPerRev(fMmMin) {
  var f = Number(fMmMin);
  if (!(f > 0)) {
    refuse("feed move has no positive feed rate");
    return null;
  }
  if (!(sRpm > 0)) {
    refuse("feed per revolution (G99) needs a spindle speed");
    return null;
  }
  ensureFeedMode("G99");
  return "F" + ffpr(f / sRpm);
}

function checkSpindleRunning(what) {
  if (!spindleOn || (!(sRpm > 0) && !cssActive)) {
    refuse(what + " with spindle stopped - needs a spindle speed");
    return false;
  }
  return true;
}

function resolveCoolant() {
  var ask = String(coolantAsk || "flood").toLowerCase().replace(/[\s_]+/g, "-");
  if (ask === "off" || ask === "none") return "";
  if (ask === "through-tool" || ask === "through") {
    refuse("through-tool coolant is not supported on Centroid CNC12 lathe (no through-tool coolant code in the manuals)");
    return null;
  }
  if (ask === "mist") {
    if (typeof machine !== "undefined" && machine && Array.isArray(machine.coolants) && machine.coolants.length > 0) {
      var foundMist = false;
      for (var j = 0; j < machine.coolants.length; j++) {
        var cm = machine.coolants[j];
        var mn = String(typeof cm === "string" ? cm : (cm && cm.name) || "").toLowerCase();
        if (mn.indexOf("mist") >= 0) { foundMist = true; break; }
      }
      if (!foundMist) {
        refuse("mist coolant is not listed on this machine");
        return null;
      }
    }
    return "M07";
  }
  if (ask === "flood") {
    if (typeof machine !== "undefined" && machine && Array.isArray(machine.coolants) && machine.coolants.length > 0) {
      var found = false;
      for (var i = 0; i < machine.coolants.length; i++) {
        var c = machine.coolants[i];
        var cn = String(typeof c === "string" ? c : (c && c.name) || "").toLowerCase();
        if (cn.indexOf("flood") >= 0) { found = true; break; }
      }
      if (!found) {
        refuse("flood coolant is not listed on this machine");
        return null;
      }
    }
    return "M08";
  }
  refuse("coolant mode " + coolantAsk + " is not supported on Centroid CNC12 lathe");
  return null;
}

// --------------------------------------------------------------- header
function onOpen() {
  inch = (typeof postOptions !== "undefined" && postOptions && postOptions.Units === "inch");
  seqMode = String(opt("showSequenceNumbers", "off"));
  seqNo = Number(opt("sequenceNumberStart", 10)) || 10;
  seqStep = Number(opt("sequenceNumberIncrement", 10)) || 10;

  if (typeof program !== "undefined" && program && program.numbered) {
    var num = Math.round(Number(program.number));
    if (num >= 9100 && num <= 9999) {
      refuse("program number O" + num + " is in reserved embedded subprogram range O9100-O9999 (Mill-Operator p. 193)");
    } else if (num > 0) {
      block(["O" + num]);
    }
  }
  var title = (typeof program !== "undefined" && program && program.comment) ? program.comment : ((typeof machine !== "undefined" && machine && machine.name) ? machine.name : "CENTROID CNC12 LATHE");
  writeComment(title);
  writeComment("CENTROID CNC12 LATHE - DRAFTED, AIR-CUT VERIFY");
  // Power-on unit is inch (Lathe-Codes p. 1): always state G20 or G21 in the first lines.
  block([inch ? "G20" : "G21", "G18", "G40", "G80", "G99"]);
  feedMode = "G99";
  compOn = false;
  compG = "";
}

// ----------------------------------------------------------- parameters
function onParameter(name, value) {
  if (name === "WorkOffset") {
    var idx = Number(value);
    if (isFinite(idx) && idx >= 1) {
      wcsIndex = Math.round(idx);
      wcsWord = workOffsetName(wcsIndex);
    }
  } else if (name === "OriginX") { orgX = Number(value) || 0; }
  else if (name === "OriginY") { orgY = Number(value) || 0; }
  else if (name === "OriginZ") { orgZ = Number(value) || 0; }
  else if (name === "OperationName") { coolantOp = String(value || ""); }
  else if (name === "Coolant") { coolantAsk = String(value || "flood"); }
  else if (name === "AfterOperation") { afterAsk = String(value || ""); }
  else if (name === "SurfaceSpeed") { cssSpeed = Number(value) || 0; }
  else if (name === "MaxSpindleSpeed") { maxRpmTool = Number(value) || 0; }
  else if (name === "SpindleDirection") { setDirection(String(value || "").toLowerCase() === "reverse"); }
  else if (name === "TapHand") { tapLeft = String(value || "right").toLowerCase() !== "right"; }
  else if (name === "ToolOrientation") { toolOrient = Math.round(Number(value) || 0); }
  else if (name === "LiveTool") {
    refuse("live tooling on the lathe is not supported in Centroid CNC12 lathe v1");
  }
}

// #8549: M03 / M04 is written once, as the section opens. A change after
// that would be lost, so it is refused and the running direction stands.
function setDirection(rev) {
  if (sectionOpen && rev !== spinRev) {
    refuse("spindle direction change to " + (rev ? "M04" : "M03") + " inside an open section - the section's spindle runs " + (spinRev ? "M04" : "M03") + "; state the direction before the section");
    return;
  }
  spinRev = rev;
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
}

function onToolChange(number, name) {
  tNo = Math.round(Number(number) || 0);
  toolWait = true;
  if (name) writeComment("T" + pad2(tNo) + pad2(tNo) + " " + name + (toolOrient > 0 ? " ORIENT " + toolOrient : ""));
}

// ------------------------------------------------------------- sections
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (coolantOp) writeComment(coolantOp);
  if (!checkWcs()) return;

  // Reset nose-comp state after G40 in preamble.
  if (compOn) {
    block(["G40"]);
  }
  compOn = false;
  compG = "";

  var needTool = toolWait && tNo > 0 && tNo !== loadedTool;
  if (needTool) {
    if (!firstSection) {
      if (spindleOn) emitM05();
      if (coolant) emitM09();
      if (cssActive) { block(["G97"]); cssActive = false; }
      block(["G28", "U0.", "W0."]);
    }
    // Lathe-Codes p. 29: an M-function cannot share a line with tool change T.
    block(["T" + pad2(tNo) + pad2(tNo)], seqMode === "tool-change" || seqMode === "op-start");
    loadedTool = tNo;
    toolWait = false;
  } else if (seqMode === "op-start") {
    block([wcsWord], true);
  }
  firstSection = false;
  if (needTool || seqMode !== "op-start") {
    block([wcsWord]);
  }
  ensureFeedMode("G99");

  var mSpin = spinRev ? "M04" : "M03";
  if (cssSpeed > 0) {
    var mMax = (typeof machine !== "undefined" && machine && has(machine.spindleMax) && machine.spindleMax > 0) ? Number(machine.spindleMax) : 0;
    var clamp = 0;
    if (mMax > 0 && maxRpmTool > 0) clamp = Math.min(mMax, maxRpmTool);
    else if (mMax > 0) clamp = mMax;
    else if (maxRpmTool > 0) clamp = maxRpmTool;
    if (!(clamp > 0)) {
      refuse("constant surface speed (G96) needs a maximum spindle speed clamp (G50 S) from the machine or tool");
      return;
    }
    block(["G50", "S" + Math.round(clamp)]);
    var sVal = inch ? (cssSpeed / 0.3048) : cssSpeed;
    block(["G96", "S" + Math.round(sVal)]);
    block([mSpin]);
    cssActive = true;
    spindleOn = true;
    spindleWait = false;
  } else if ((spindleWait || !spindleOn) && sRpm > 0) {
    if (typeof machine !== "undefined" && machine && has(machine.spindleMax) && machine.spindleMax > 0 && sRpm > machine.spindleMax + EPS) {
      refuse("spindle speed " + Math.round(sRpm) + " rpm exceeds machine maximum " + Math.round(machine.spindleMax) + " rpm");
      return;
    }
    block(["G97", "S" + Math.round(sRpm)]);
    block([mSpin]);
    cssActive = false;
    spindleOn = true;
    spindleWait = false;
  }

  var wantCool = resolveCoolant();
  if (wantCool === null) return;
  if (wantCool && wantCool !== coolant) {
    block([wantCool]);
    coolant = wantCool;
  } else if (!wantCool && coolant) {
    emitM09();
  }
}

function endPreamble() {
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
  }
  if (compOn) {
    block(["G40"]);
    compOn = false;
    compG = "";
  }
  if (sectionOpen) {
    var ask = String(afterAsk || "").toLowerCase().replace(/[\s_]+/g, "-");
    if (cssActive) {
      if (spindleOn) emitM05();
      block(["G97"]);
      cssActive = false;
    }
    if (ask === "optional-stop" || ask === "stop" || ask === "home") {
      if (spindleOn) emitM05();
      if (coolant) emitM09();
      if (ask === "home") {
        block(["G28", "U0.", "W0."]);
        homedAt = linesWritten();
      } else if (ask === "optional-stop") {
        block(["M01"]);
      } else if (ask === "stop") {
        block(["M00"]);
      }
    }
  }
  sectionOpen = false;
  coolantAsk = "flood";
  afterAsk = "";
  cssSpeed = 0;
  maxRpmTool = 0;
  spinRev = false;
  tapLeft = false;
  toolOrient = 0;
  chainOn = false;
}

function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { endPreamble(); }

function onRadiusCompensation(side) {
  var s = String(side || "off").toLowerCase();
  if (s === "left") compG = "G41";
  else if (s === "right") compG = "G42";
  else compG = "G40";
}

function onDwell(seconds) {
  if (inCycle) return;
  startPreamble();
  var s = Number(seconds);
  if (!(s >= 0.01 && s <= 327.67)) {
    refuse("G04 dwell " + s + " s is outside Centroid CNC12 lathe range 0.01 to 327.67 s (Lathe-Codes p. 4)");
    return;
  }
  block(["G04", "P" + fsec(s)]);
}

// -------------------------------------------------------------- motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}

function leaveCycle(p, isRapid) {
  if (!inCycle) return false;
  if (onHole(p)) return true;
  if (!isRapid) {
    refuse("cutting move leaves its hole inside a lathe canned cycle group");
    return true;
  }
  block(["G80"]);
  inCycle = false;
  return false;
}

function onRapid() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (checkRotary(p) || inThread || leaveCycle(p, true)) return;
  var r = radiusOf(p.X, p.Y, "rapid");
  if (r === null) return;
  chainOn = false;
  modalR = r;
  var words = ["G00"];
  if (compG) { words.push(compG); compOn = (compG !== "G40"); compG = ""; }
  words.push(xWord(r), zWord(p.Z));
  block(words);
}

function onLinear() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (checkRotary(p) || inThread || leaveCycle(p, false)) return;
  var r = radiusOf(p.X, p.Y, "feed move");
  if (r === null) return;
  if (!checkSpindleRunning("linear cut")) return;
  var fw = feedWordPerRev(p.FeedRate);
  if (fw === null) return;
  chainOn = false;
  modalR = r;
  var words = ["G01"];
  if (compG) { words.push(compG); compOn = (compG !== "G40"); compG = ""; }
  words.push(xWord(r), zWord(p.Z), fw);
  block(words);
}

function emitMeridianArcSegment(g, r0, z0, r1, z1, rc, kc, fw, useR, rad) {
  if (useR) {
    block([g, xWord(r1), zWord(z1), "R" + flen(rad), fw]);
  } else {
    // Lathe-Codes p. 4: I is incremental X distance from start to centre in RADIUS units.
    block([g, xWord(r1), zWord(z1), "I" + flen(rc - r0), "K" + flen(kc - z0), fw]);
  }
}

function meridianArc(p) {
  var c = p.IJKIncrement || {};
  var yz = p.CircularPlane === "YZ";
  var r0 = radiusOf(p.StartX, p.StartY, "arc start");
  var r1 = radiusOf(p.X, p.Y, "arc end");
  var rc = yz ? radiusOf(orgX, c.J, "arc centre") : radiusOf(c.I, orgY, "arc centre");
  if (r0 === null || r1 === null || rc === null) return;
  if (!has(c.K)) { refuse("arc without a K centre word"); return; }
  if (!checkSpindleRunning("circular cut")) return;
  var fw = feedWordPerRev(p.FeedRate);
  if (fw === null) return;

  var cw = p.CircularDirection === "CW";
  if (yz) cw = !cw;
  var g = cw ? "G02" : "G03";

  // Compute sweep angle in the (Z, R) plane where CW from +Y has angle = atan2(r - rc, z - kc).
  var a0 = Math.atan2(r0 - rc, p.StartZ - c.K);
  var a1 = Math.atan2(r1 - rc, p.Z - c.K);
  var rad = Math.hypot(r0 - rc, p.StartZ - c.K);
  var full = Math.abs(r1 - r0) <= EPS && Math.abs(p.Z - p.StartZ) <= EPS;
  var sweep;
  if (full) {
    sweep = 2 * Math.PI;
  } else if (cw) {
    // In (Z, R) right-handed (Z horizontal right, R vertical up): G02 CW decreases angle.
    sweep = a0 - a1;
    while (sweep <= 0) sweep += 2 * Math.PI;
  } else {
    sweep = a1 - a0;
    while (sweep <= 0) sweep += 2 * Math.PI;
  }

  var useR = Boolean(opt("useRadiusArcs", false));
  var split = Boolean(opt("splitArcsAbove180", true));
  chainOn = false;
  modalR = r1;

  if (sweep > Math.PI + 1e-5) {
    if (!split || useR) {
      refuse("lathe arc exceeds 180 degrees (" + Math.round(sweep * 180 / Math.PI) + " deg) - Centroid CNC12 lathe maximum arc is 180 degrees (Lathe-Codes p. 4)");
      return;
    }
    // Split into two equal arcs <= 180 degrees each.
    var half = sweep / 2;
    var am = cw ? (a0 - half) : (a0 + half);
    var rm = rc + rad * Math.sin(am);
    var zm = c.K + rad * Math.cos(am);
    emitMeridianArcSegment(g, r0, p.StartZ, rm, zm, rc, c.K, fw, false, rad);
    emitMeridianArcSegment(g, rm, zm, r1, p.Z, rc, c.K, fw, false, rad);
    return;
  }
  emitMeridianArcSegment(g, r0, p.StartZ, r1, p.Z, rc, c.K, fw, useR, rad);
}

function threadHalfTurn(p) {
  var c = p.IJKIncrement || {};
  if (!has(c.I) || !has(c.J)) { refuse("thread half-turn without an I J centre"); return; }
  var ok = Math.abs(c.I - orgX) <= EPS && Math.abs(c.J - orgY) <= EPS;
  var ax = p.StartX - c.I, ay = p.StartY - c.J, bx = p.X - c.I, by = p.Y - c.J;
  var rho0 = Math.hypot(ax, ay);
  var rho1 = Math.hypot(bx, by);
  ok = ok && Math.abs(ax * by - ay * bx) <= 0.002 * Math.max(rho0, rho1, 1) && ax * bx + ay * by < 0;
  if (!ok) { refuse("XY arc that is not a thread half-turn about the spindle axis"); return; }
  var dz = Math.abs(p.Z - p.StartZ);
  var lead = 2 * dz;
  if (!(lead > 0)) { refuse("thread half-turn with no lead"); return; }
  var cw = p.CircularDirection === "CW";
  if (cw === spinRev) {
    refuse("thread half-turn direction disagrees with spindle rotation (" + (spinRev ? "M04" : "M03") + ")");
    return;
  }
  if (Math.abs(rho0 - rho1) > EPS) {
    refuse("variable-radius chip-break dip in G32 threading is not verified for Centroid CNC12 lathe");
    return;
  }
  if (!checkSpindleRunning("threading cut")) return;
  // Safety-floor: ensure feed-per-rev (G99) is active before G32 threading.
  ensureFeedMode("G99");
  chainOn = true;
  block(["G32", zWord(p.Z), "F" + flead(lead)]);
}

function onCircular() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (checkRotary(p) || inThread || leaveCycle(p, false)) return;
  if (p.CircularPlane === "XZ" || p.CircularPlane === "YZ") meridianArc(p);
  else threadHalfTurn(p);
}

function onThreadCycle() {
  if (typeof postOptions !== "undefined" && postOptions && postOptions.Threading === "G76") {
    refuse("Centroid CNC12 lathe G76 multi-pass threading cycle is not yet implemented - choose G32 passes");
    inThread = true;
    return;
  }
}
function onThreadCycleEnd() { inThread = false; }

// -------------------------------------------------------- canned cycles
function onCycle() {
  startPreamble();
  var p = properties;
  if (checkRotary(p)) return;
  chainOn = false;

  var r = radiusOf(p.X, p.Y, "cycle");
  if (r === null) return;
  if (Math.abs(r) > EPS) {
    refuse("drilling cycle off the spindle axis - Centroid CNC12 2-axis lathe drills on centre (X0) only");
    return;
  }

  var type = String(p.CycleType || "");
  var floating = String(p.TappingMode || "") === "floating" || type === "FLOATINGTAP";
  var g = "G83";
  if (type === "TAP" || type === "FLOATINGTAP") g = "G84";
  else if (type === "BORE" || type === "REAM") g = "G85";
  else if (type === "BACKBORE" || type === "FINEBORE") {
    refuse("lathe cycle " + type + " is not supported on Centroid CNC12 2-axis lathe");
    return;
  }

  if (g === "G84") {
    if (cssActive) {
      refuse("tapping (G84) under constant surface speed (G96) is refused - use constant rpm (G97)");
      return;
    }
    if (!floating && typeof machine !== "undefined" && machine && machine.rigidTapping === false) {
      refuse("rigid tapping (G84) is refused because machine states spindle.rigid_tapping: false (requires Parameter 36)");
      return;
    }
  }

  if (!checkSpindleRunning("canned cycle " + g)) return;
  var fw = feedWordPerRev(p.FeedRate);
  if (fw === null) return;

  if (inCycle) { block(["G80"]); inCycle = false; }

  // Lathe-Codes p. 22, 32: M29 P1 on its own line selects left-hand tap for G84.
  if (g === "G84" && tapLeft) {
    block(["M29", "P1"]);
  }

  var words = [g, xWord(0), zWord(p.Z)];
  if (has(p.R)) words.push("R" + flen(Number(p.R) - orgZ));
  if (g === "G83" && has(p.Q) && Number(p.Q) > 0) {
    words.push("Q" + flen(p.Q));
  }
  if (g === "G84" && !floating && sRpm > 0) {
    // Lathe-Codes p. 22: Q is the rigid-tap lead (not modal).
    words.push("Q" + flead(Number(p.FeedRate) / sRpm));
  }
  words.push(fw);
  block(words);

  cycX = p.X; cycY = p.Y; cycR = has(p.R) ? Number(p.R) : Infinity;
  seatKnown = true;
  inCycle = true;
}

// --------------------------------------------------------------- footer
function onClose() {
  endPreamble();
  if (linesWritten() !== homedAt) {
    block(["G28", "U0.", "W0."]);
  }
  var eu = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : "";
  if (eu === "inch") block(["G20"]);
  else if (eu === "mm") block(["G21"]);
  // Lathe-Codes p. 29-32: end with M05, M09, M30, each on its own line.
  if (!m05Written) emitM05();
  if (!m09Written) emitM09();
  block(["M30"]);
}
