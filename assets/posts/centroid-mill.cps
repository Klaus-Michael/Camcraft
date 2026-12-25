// Centroid CNC12 / Acorn 3-axis MILL post (#6316).
// Provenance: clean-room implementation from public RS-274 / ISO 6983
// documentation and the maker's Centroid CNC12 manuals (behavior and page
// citations only; no vendor .cps text read, adapted or reproduced):
//  - Mill-Operator: Centroid CNC12 Mill Operator's Manual (G-code and M-code
//    chapters; CNC12 v4.14 or later, p. 192-282).
//  - Lathe-Codes: Centroid CNC12 Lathe G and M Codes (shared frame rules).
//  - Acorn-Macro: Centroid CNC12 / Acorn Macro Programming manual (v4.20+).
//  - PLC-rev8: Centroid PLC and CNC Functions Programming Manual, Revision 8.
// Status: drafted. Not yet verified on a Centroid CNC12 / Acorn machine.
description = "Centroid CNC12 / Acorn Mill (3-axis, G20/G21, G73/G74/G76/G81/G82/G83/G84/G85/G89, G2/G3 IJK)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1; // bit 1 = milling
coolantModes = true;
afterModes = true;
axisInversion = true;
workOffsetIndex = true;
workOffsetMax = 18; // G54..G59 (1-6) and G54 P1..P12 (7-18, option)
millSpindleReverse = true;
leftHandTapping = true;
fineBoring = true;
floatingTapping = true;
programUnits = "mm inch";
endUnits = "G20 G21";
explains = "semi";
commentMax = 60;
explainBlockMax = 80;

declaredOptions = {
  showSequenceNumbers: {
    type: "enum",
    title: "Sequence numbers",
    group: "Format",
    description: "Where to emit optional N-word line numbers",
    choices: [{ id: "off", title: "Off" }, { id: "every-block", title: "Every block" }, { id: "tool-change", title: "On tool change" }, { id: "op-start", title: "On operation start" }],
    default: "off",
  },
  sequenceNumberStart: { type: "integer", title: "First sequence number", group: "Format", description: "Starting N number", min: 1, max: 999999, default: 10 },
  sequenceNumberIncrement: { type: "integer", title: "Sequence number increment", group: "Format", description: "Step between sequence numbers", min: 1, max: 10000, default: 10 },
  trailingZeroes: { type: "boolean", title: "Trailing zeroes", group: "Format", description: "Write every decimal place (X8.000 in G21, X1.0000 in G20; F 1/2 and dwell 2 places) instead of X8.", default: false },
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write R instead of I/J/K on non-full-circle arcs (full circles with R are refused)", default: false },
  cycleRetract: {
    type: "enum",
    title: "Cycle retract level",
    group: "Cycles & arcs",
    description: "Canned-cycle retract plane: G99 (R plane) or G98 (initial Z)",
    choices: [
      { id: "G99", title: "G99 (return to R plane)" },
      { id: "G98", title: "G98 (return to initial Z)" },
    ],
    default: "G99",
  },
  safeRetract: {
    type: "enum",
    title: "Safe retract method",
    group: "Behavior",
    description: "Z retract command before tool changes and at program end",
    choices: [
      { id: "G28", title: "G28 G91 Z0." },
      { id: "G53", title: "G53 G00 Z (machine Z)" },
      { id: "M25", title: "M25 (reference 1 Z)" },
    ],
    default: "G28",
  },
};

// ---------------------------------------------------------------- state
var EPS = 1e-6;
var inch = false, padZeroes = false;
var seqNo = 10;
var seqStep = 10;
var seqMode = "off";
var wcsIndex = 1;
var wcsWord = "G54";
var sRpm = 0;
var spindleOn = false;
var spinRev = false;
var spindleWait = false;
var tNo = 0;
var loadedTool = 0;
var toolWait = false;
var coolant = "";
var coolantAsk = "flood";
var coolantOp = "";
var afterAsk = "";
var sectionOpen = false;
var firstSection = true;
var activePlane = "G17";
var feedKnown = false;
var lastFeed = 0;
var curX = 0, curY = 0, curZ = 0;
var xyKnown = false;
var zKnown = false;
var inCycle = false;
var cycleSig = "";
var cycX = 0, cycY = 0, cycR = 0;
var cycleInitZ = 0;
var seatKnown = false;
var tapLeft = false;
var compG = "";
var compD = "";
var compOn = false;
var orgX = 0, orgY = 0, orgZ = 0;
var smoothTol = 0;
var smoothMode = "";
var smoothNoted = false;
var smoothActive = false;  // #8273: this section wrote G64 ON
var wcsFlip = "";
var homedAt = -1;
var tiltRefused = false;
var feedRevRefused = false;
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

function writeComment(s) {
  var t = commentText(s);
  if (t) writeln("; " + t);
}
function onComment(s) { writeComment(s); }

// Decimal point rule (Mill-Operator p. 267): every length, cycle Q/P/L, and F word carries a decimal point.
// Trailing zeroes (#8274, option off by default): the manual's own examples use both forms, X2 and
// X2.0 (Mill-Operator v4.20 sec. 12.2 "G01 X2 Y3 Z4", sec. 12.3 "G02 X2.0 Y1.0 I-1.0 J0.0 Z0.0").
function scale(v) { return inch ? Number(v) / 25.4 : Number(v); }
function dec(v, dp) {
  var s = formatUnit(v, dp);
  if (padZeroes) s = Number(s).toFixed(dp);
  if (s.indexOf(".") < 0) s += ".";
  return s;
}
function flen(v) { return dec(scale(v), inch ? 4 : 3); }
function ffeed(v) { return dec(scale(v), inch ? 2 : 1); }
function fsec(v) { return dec(Number(v), 2); }
function wo(axis, v, org) { return axis + flen(Number(v) - org); }
function winc(axis, v) { return axis + flen(Number(v)); }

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

function safeRetractZ() {
  var mode = String(opt("safeRetract", "G28"));
  if (mode === "M25") {
    block(["M25"]);
  } else if (mode === "G53") {
    if (typeof machine === "undefined" || !machine || !has(machine.safeRetractZ)) {
      refuse("G53 safe retract needs machine safe_retract Z - state safe_retract in the machine file or pick G28/M25");
      return false;
    }
    block(["G53", "G00", "Z" + flen(machine.safeRetractZ)]);
  } else {
    block(["G91", "G28", "Z0."]);
    block(["G90"]);
  }
  zKnown = false;
  return true;
}

function checkRotary(p) {
  var hasRot = (has(p.A) && Math.abs(p.A) > EPS) || (has(p.B) && Math.abs(p.B) > EPS) || (has(p.C) && Math.abs(p.C) > EPS);
  if (hasRot) {
    if (!tiltRefused) {
      tiltRefused = true;
      refuse("rotary, tilted, or simultaneous multi-axis motion is not supported in Centroid CNC12 mill v1 (G43.4, G68.1, G173-G189 out of scope)");
    }
    return true;
  }
  return false;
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

function resolveCoolant() {
  var ask = String(coolantAsk || "flood").toLowerCase().replace(/[\s_]+/g, "-");
  if (ask === "off" || ask === "none") return "";
  if (ask === "through-tool" || ask === "through") {
    refuse("through-tool coolant is not supported on Centroid CNC12 (no through-tool coolant code in the manuals)");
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
  refuse("coolant mode " + coolantAsk + " is not supported on Centroid CNC12");
  return null;
}

function checkSpindleMax(rpm) {
  if (typeof machine !== "undefined" && machine && has(machine.spindleMax) && machine.spindleMax > 0 && rpm > machine.spindleMax + EPS) {
    refuse("spindle speed " + Math.round(rpm) + " rpm exceeds machine maximum " + Math.round(machine.spindleMax) + " rpm");
    return false;
  }
  return true;
}

function checkSpindleRunning(what) {
  if (!(sRpm > 0) || !spindleOn) {
    refuse(what + " with spindle stopped - state a positive spindle speed");
    return false;
  }
  return true;
}

// --------------------------------------------------------------- header
function onOpen() {
  inch = (typeof postOptions !== "undefined" && postOptions && postOptions.Units === "inch");
  seqMode = String(opt("showSequenceNumbers", "off"));
  seqNo = Number(opt("sequenceNumberStart", 10)) || 10;
  seqStep = Number(opt("sequenceNumberIncrement", 10)) || 10;
  padZeroes = Boolean(opt("trailingZeroes", false));

  if (typeof program !== "undefined" && program && program.numbered) {
    var num = Math.round(Number(program.number));
    if (num >= 9100 && num <= 9999) {
      refuse("program number O" + num + " is in reserved embedded subprogram range O9100-O9999 (Mill-Operator p. 193)");
    } else if (num > 0) {
      block(["O" + num]);
    }
  }
  var title = (typeof program !== "undefined" && program && program.comment) ? program.comment : ((typeof machine !== "undefined" && machine && machine.name) ? machine.name : "CENTROID CNC12 MILL");
  writeComment(title);
  writeComment("CENTROID CNC12 MILL - DRAFTED, AIR-CUT VERIFY");
  // Power-on unit is inch (Mill-Operator p. 239): always state G20 or G21 in the first lines.
  block([inch ? "G20" : "G21", "G17", "G40", "G49", "G80", "G90", "G94"]);
  activePlane = "G17";
  compOn = false;
  compG = "";
  compD = "";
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
  else if (name === "MillSpindle") { spinRev = String(value || "").toLowerCase() === "reverse"; }
  else if (name === "TapHand") { tapLeft = String(value || "right").toLowerCase() !== "right"; }
  else if (name === "Smoothing") { smoothTol = Number(value) || 0; }
  else if (name === "SmoothingMode") { smoothMode = String(value || ""); }
  else if (name === "WcsFlip") { wcsFlip = String(value || ""); }
  else if (name === "FeedMode") {
    var fm = String(value || "").toLowerCase().replace(/[\s_]+/g, "-");
    if (fm === "per-rev" || fm === "fpr" || fm === "rev" || fm === "g95" || fm === "g99") {
      feedRevRefused = true;
      refuse("feed per revolution (" + value + ") is not supported on Centroid CNC12 mill");
    }
  } else if (name === "FeedPerRev") {
    var fv = String(value || "").toLowerCase();
    if (value === true || (has(Number(value)) && Number(value) > 0) || fv === "true") {
      feedRevRefused = true;
      refuse("feed per revolution is not supported on Centroid CNC12 mill");
    }
  }
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
}

function onToolChange(number, name) {
  tNo = Math.round(Number(number) || 0);
  toolWait = true;
  if (name) writeComment("T" + tNo + " " + name);
}

// ------------------------------------------------------------- sections
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  feedKnown = false;
  smoothNoted = false;
  compOn = false;
  compG = "";
  compD = "";
  if (coolantOp) writeComment(coolantOp);
  if (wcsFlip) writeComment("WCS FLIP " + wcsFlip);
  if (!checkWcs()) return;
  var probeStop = spindleWait && !(sRpm > 0);
  var needTool = toolWait && tNo > 0 && tNo !== loadedTool;
  if (needTool) {
    if (!firstSection) {
      if (spindleOn) emitM05();
      if (coolant) emitM09();
      block(["G49"]);
      if (!safeRetractZ()) return;
    }
    // T and M06 on separate lines (Mill-Operator p. 278: one M-function per line).
    // M06 moves Z home first (Mill-Operator p. 278): Z is unknown after M06.
    block(["T" + tNo], seqMode === "tool-change" || seqMode === "op-start");
    block(["M06"]);
    loadedTool = tNo;
    toolWait = false;
    zKnown = false;
    xyKnown = false;
  } else {
    if (toolWait && tNo > 0) toolWait = false;
    if (seqMode === "op-start") {
      block([wcsWord], true);
    }
  }
  firstSection = false;
  if (needTool || seqMode !== "op-start") {
    block(["G90", wcsWord]);
  }
  if (loadedTool > 0) {
    block(["G43", "H" + loadedTool]);
  }
  if (spindleWait && sRpm > 0) {
    if (!checkSpindleMax(sRpm)) return;
    var mSpin = (spinRev || tapLeft) ? "M04" : "M03";
    block(["S" + Math.round(sRpm), mSpin]);
    spindleOn = true;
    spindleWait = false;
  } else if (probeStop) {
    // #574 / #6552: state spindle stopped before the first probe move,
    // both after a tool change and on a same-tool probe continuation.
    block(["M5"]);
    spindleOn = false;
    spindleWait = false;
  }
  var wantCool = probeStop ? "" : resolveCoolant();
  if (wantCool === null) return;
  if (wantCool && wantCool !== coolant) {
    block([wantCool]);
    coolant = wantCool;
  } else if (!wantCool && coolant) {
    emitM09();
  }
}

// #8273: per-operation smoothing (#616), only when the stream asks
// (PARAM Smoothing). CNC12 Mill Operator's Manual v4.20, section 12.23:
// G64 ON and G64 OFF switch smoothing for the job and change no
// parameter; G64 ON P1..P99 loads a preset into P220-P231, which stays
// after the job - never written. The deviation is the control's own
// setting, so the asked one is stated in a comment, not enforced.
// Written before the section's first G01/G02/G03 with the spindle on, not
// at its preamble: a section that turns into a canned cycle (drill, tap,
// bore) or a spindle-stopped probe never gets G64 ON (Centroid smoothing
// manual: no smoothing for drilling, tapping, thread milling).
function smoothOn() {
  if (!(smoothTol > 0) || smoothNoted) return;
  smoothNoted = true;
  writeComment("SMOOTHING " + (smoothMode ? smoothMode.toUpperCase() + " " : "") + flen(smoothTol) + (inch ? " IN" : " MM") + " ASKED - G64 ON USES THE CONTROL TOLERANCE");
  block(["G64", "ON"]);
  smoothActive = true;
}
function smoothOff() {
  if (smoothActive) block(["G64", "OFF"]);
  smoothActive = false;
}

function endPreamble() {
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
    feedKnown = false;
  }
  if (compOn) {
    block(["G40"]);
    compOn = false;
    compG = "";
    compD = "";
  }
  smoothOff();
  if (sectionOpen) {
    var ask = String(afterAsk || "").toLowerCase().replace(/[\s_]+/g, "-");
    if (ask === "optional-stop" || ask === "stop" || ask === "home") {
      if (spindleOn) emitM05();
      if (coolant) emitM09();
      if (ask === "home") {
        safeRetractZ();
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
  spinRev = false;
  tapLeft = false;
  smoothTol = 0;
  smoothMode = "";
  wcsFlip = "";
}

function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { endPreamble(); }

function onRadiusCompensation(side) {
  var s = String(side || "off").toLowerCase();
  if (s === "left") {
    compG = "G41";
    compD = "D" + (loadedTool > 0 ? loadedTool : 1);
  } else if (s === "right") {
    compG = "G42";
    compD = "D" + (loadedTool > 0 ? loadedTool : 1);
  } else {
    compG = "G40";
    compD = "";
  }
}

function onDwell(seconds) {
  if (inCycle) return;
  startPreamble();
  var s = Number(seconds);
  if (!(s >= 0.01 && s <= 327.67)) {
    refuse("G04 dwell " + s + " s is outside Centroid CNC12 range 0.01 to 327.67 s (Mill-Operator p. 244)");
    return;
  }
  block(["G04", "P" + fsec(s)]);
}

// -------------------------------------------------------------- motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}

function leaveCycleIfNeeded(p, isRapid) {
  if (!inCycle) return false;
  if (onHole(p)) return true;
  if (!isRapid) {
    refuse("cutting move leaves its hole inside a canned cycle group");
    return true;
  }
  block(["G80"]);
  inCycle = false;
  feedKnown = false;
  return false;
}

function restorePlane(want) {
  if (activePlane !== want) {
    block([want]);
    activePlane = want;
  }
}

function onRapid() {
  if (feedRevRefused) return;
  startPreamble();
  var p = properties;
  if (checkRotary(p)) return;
  if (leaveCycleIfNeeded(p, true)) return;
  seatKnown = true;

  var dx = xyKnown ? Math.abs(p.X - curX) : Infinity;
  var dy = xyKnown ? Math.abs(p.Y - curY) : Infinity;
  var dz = zKnown ? (p.Z - curZ) : 0;
  var xyMoves = !xyKnown || dx > EPS || dy > EPS;
  var zMoves = !zKnown || Math.abs(dz) > EPS;

  // Rapid Z order (Mill-Operator p. 241):
  // Split any rapid changing both Z and X/Y into two lines so the posted path
  // matches the control's real path: Z up first, or XY first before Z down.
  if (xyMoves && zMoves && zKnown) {
    if (dz > EPS) {
      block(["G00", wo("Z", p.Z, orgZ)]);
      var xyUp = ["G00"];
      if (compG) { xyUp.push(compG); if (compD) xyUp.push(compD); compOn = (compG !== "G40"); compG = ""; compD = ""; }
      xyUp.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY));
      block(xyUp);
    } else {
      var xyDn = ["G00"];
      if (compG) { xyDn.push(compG); if (compD) xyDn.push(compD); compOn = (compG !== "G40"); compG = ""; compD = ""; }
      xyDn.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY));
      block(xyDn);
      block(["G00", wo("Z", p.Z, orgZ)]);
    }
  } else if (xyMoves && !zKnown) {
    // After M06 (Z home), move XY first, then Z down to clearance/start.
    var xyFirst = ["G00"];
    if (compG) { xyFirst.push(compG); if (compD) xyFirst.push(compD); compOn = (compG !== "G40"); compG = ""; compD = ""; }
    xyFirst.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY));
    block(xyFirst);
    block(["G00", wo("Z", p.Z, orgZ)]);
  } else {
    var words = ["G00"];
    if (compG) { words.push(compG); if (compD) words.push(compD); compOn = (compG !== "G40"); compG = ""; compD = ""; }
    if (xyMoves) { words.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY)); }
    if (zMoves) { words.push(wo("Z", p.Z, orgZ)); }
    if (words.length > 1) block(words);
  }
  curX = p.X; curY = p.Y; curZ = p.Z;
  xyKnown = true; zKnown = true;
}

function onLinear() {
  if (feedRevRefused) return;
  startPreamble();
  var p = properties;
  if (checkRotary(p)) return;
  if (leaveCycleIfNeeded(p, false)) return;
  if (!checkSpindleRunning("linear cut")) return;
  seatKnown = true;

  var f = Number(p.FeedRate);
  if (!(f > 0)) {
    refuse("linear move has no positive feed rate");
    return;
  }
  smoothOn();
  var words = ["G01"];
  if (compG) { words.push(compG); if (compD) words.push(compD); compOn = (compG !== "G40"); compG = ""; compD = ""; }
  words.push(wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ));
  if (!feedKnown || Math.abs(f - lastFeed) > EPS) {
    words.push("F" + ffeed(f));
    lastFeed = f;
    feedKnown = true;
  }
  block(words);
  curX = p.X; curY = p.Y; curZ = p.Z;
  xyKnown = true; zKnown = true;
}

function onCircular() {
  if (feedRevRefused) return;
  startPreamble();
  var p = properties;
  if (checkRotary(p)) return;
  if (leaveCycleIfNeeded(p, false)) return;
  if (!checkSpindleRunning("circular cut")) return;
  seatKnown = true;

  var f = Number(p.FeedRate);
  if (!(f > 0)) {
    refuse("circular move has no positive feed rate");
    return;
  }
  smoothOn();
  var plane = p.CircularPlane || "XY";
  var planeG = plane === "XZ" ? "G18" : (plane === "YZ" ? "G19" : "G17");
  restorePlane(planeG);

  var c = p.IJKIncrement || {};
  var cw = p.CircularDirection === "CW";
  var g = cw ? "G02" : "G03";

  var sx = has(p.StartX) ? p.StartX : curX;
  var sy = has(p.StartY) ? p.StartY : curY;
  var sz = has(p.StartZ) ? p.StartZ : curZ;
  var ci = has(c.I) ? (c.I - sx) : 0;
  var cj = has(c.J) ? (c.J - sy) : 0;
  var ck = has(c.K) ? (c.K - sz) : 0;

  var fullCircle = false;
  if (plane === "XY") fullCircle = Math.abs(p.X - sx) <= EPS && Math.abs(p.Y - sy) <= EPS;
  else if (plane === "XZ") fullCircle = Math.abs(p.X - sx) <= EPS && Math.abs(p.Z - sz) <= EPS;
  else fullCircle = Math.abs(p.Y - sy) <= EPS && Math.abs(p.Z - sz) <= EPS;

  var useR = Boolean(opt("useRadiusArcs", false));
  if (useR && fullCircle) {
    refuse("full-circle arc with R is refused on Centroid CNC12 - full circles require I/J/K (Mill-Operator p. 242)");
    return;
  }

  var words = [g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ)];
  if (useR) {
    var rad, u0, v0, u1, v1;
    if (plane === "XY") {
      rad = Math.hypot(ci, cj);
      u0 = -ci; v0 = -cj;
      u1 = p.X - (sx + ci); v1 = p.Y - (sy + cj);
    } else if (plane === "XZ") {
      rad = Math.hypot(ci, ck);
      u0 = -ck; v0 = -ci;
      u1 = p.Z - (sz + ck); v1 = p.X - (sx + ci);
    } else {
      rad = Math.hypot(cj, ck);
      u0 = -cj; v0 = -ck;
      u1 = p.Y - (sy + cj); v1 = p.Z - (sz + ck);
    }
    var a0 = Math.atan2(v0, u0);
    var a1 = Math.atan2(v1, u1);
    var sweep = cw ? (a0 - a1) : (a1 - a0);
    while (sweep <= 0) sweep += 2 * Math.PI;
    // Mill-Operator p. 242: positive R gives <= 180 deg, negative R gives > 180 deg.
    var signedR = sweep > Math.PI + EPS ? -rad : rad;
    words.push(winc("R", signedR));
  } else if (plane === "XY") {
    words.push(winc("I", ci), winc("J", cj));
  } else if (plane === "XZ") {
    words.push(winc("I", ci), winc("K", ck));
  } else {
    words.push(winc("J", cj), winc("K", ck));
  }
  if (!feedKnown || Math.abs(f - lastFeed) > EPS) {
    words.push("F" + ffeed(f));
    lastFeed = f;
    feedKnown = true;
  }
  block(words);
  curX = p.X; curY = p.Y; curZ = p.Z;
  xyKnown = true; zKnown = true;
}

// -------------------------------------------------------- canned cycles
function onCycle() {
  if (feedRevRefused) return;
  startPreamble();
  restorePlane("G17");
  var p = properties;
  if (checkRotary(p)) return;
  if (!checkSpindleRunning("canned cycle")) return;
  smoothOff();          // #8273: no smoothing in a canned cycle section
  smoothNoted = true;

  var type = String(p.CycleType || "");
  var dwell = has(p.P) && Number(p.P) > 0 ? Number(p.P) : 0;
  var floating = String(p.TappingMode || "") === "floating" || type === "FLOATINGTAP";
  var g = "";

  if (type === "SPOT" || type === "DRILL") {
    g = dwell > 0 ? "G82" : "G81";
  } else if (type === "PECK") {
    g = "G73";
  } else if (type === "DEEP") {
    g = "G83";
  } else if (type === "TAP" || type === "FLOATINGTAP") {
    g = tapLeft ? "G74" : "G84";
  } else if (type === "REAM") {
    g = dwell > 0 ? "G89" : "G85";
  } else if (type === "BACKBORE") {
    g = dwell > 0 ? "G89" : "G85";
  } else if (type === "FINEBORE") {
    g = "G76";
  } else if (type === "BORE" || type === "G86" || type === "G87" || type === "G88") {
    refuse("boring cycle " + type + " (G86/G87/G88) is not in the Centroid CNC12 cycle list (Mill-Operator p. 260)");
    return;
  } else {
    refuse("canned cycle " + type + " is not supported on Centroid CNC12");
    return;
  }

  if (g === "G76") {
    if (typeof machine === "undefined" || !machine || machine.spindleOrientation !== true) {
      refuse("G76 fine bore requires spindle orientation (spindle.orientation: true in the machine file, Mill-Operator p. 263)");
      return;
    }
    if (!(has(p.ShiftX) && has(p.ShiftY) && Math.hypot(p.ShiftX, p.ShiftY) > EPS)) {
      refuse("G76 fine bore requires a non-zero shift (Q)");
      return;
    }
  }

  if ((g === "G84" || g === "G74") && !floating) {
    if (typeof machine !== "undefined" && machine && machine.rigidTapping === false) {
      refuse("rigid tapping (" + g + ") is refused because machine states spindle.rigid_tapping: false (requires Parameter 36, Mill-Operator p. 270)");
      return;
    }
  }

  if ((g === "G73" || g === "G83") && !(has(p.Q) && Number(p.Q) > 0)) {
    refuse("canned cycle " + g + " requires a positive peck depth Q (Mill-Operator p. 261, 267)");
    return;
  }

  var f = Number(p.FeedRate);
  if (!(f > 0)) {
    refuse("canned cycle " + g + " has no positive feed rate");
    return;
  }

  var retractG = String(opt("cycleRetract", "G99")) === "G98" ? "G98" : "G99";
  if (!inCycle) {
    cycleInitZ = zKnown ? curZ : Number(p.R);
  }
  var tapLead = (g === "G84" || g === "G74") && !floating && sRpm > 0 ? (f / sRpm) : 0;
  var sig = g + "|" + retractG + "|" + p.Z + "|" + p.R + "|" + p.Q + "|" + dwell + "|" + f + "|" + (floating ? "fl" : "rg");
  if (g === "G76") sig += "|" + p.ShiftX + "|" + p.ShiftY;

  if (inCycle && sig === cycleSig) {
    // Mill-Operator p. 260: X and/or Y must be on each hole line; Q for rigid tap is not modal.
    var hole = [wo("X", p.X, orgX), wo("Y", p.Y, orgY)];
    if (tapLead > 0) hole.push(winc("Q", tapLead));
    block(hole);
  } else {
    if (inCycle) block(["G80"]);
    var words = [retractG, g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if ((g === "G73" || g === "G83") && has(p.Q) && Number(p.Q) > 0) {
      words.push(winc("Q", p.Q));
    }
    if (g === "G83" && dwell > 0) {
      // Mill-Operator p. 267: G83 bottom dwell is L, not P; omit L for no dwell.
      words.push("L" + fsec(dwell));
    }
    if ((g === "G82" || g === "G89" || g === "G76" || g === "G84" || g === "G74") && dwell > 0) {
      words.push("P" + fsec(dwell));
    }
    if (g === "G76") {
      words.push(winc("Q", Math.hypot(p.ShiftX, p.ShiftY)));
    }
    if (tapLead > 0) {
      words.push(winc("Q", tapLead));
    }
    words.push("F" + ffeed(f));
    block(words);
    cycleSig = sig;
    lastFeed = f;
    feedKnown = true;
  }

  cycX = p.X; cycY = p.Y; cycR = p.R;
  curX = p.X; curY = p.Y; curZ = (retractG === "G98") ? cycleInitZ : Number(p.R);
  xyKnown = true; zKnown = true; seatKnown = true;
  inCycle = true;
}

// --------------------------------------------------------------- footer
function onClose() {
  endPreamble();
  if (linesWritten() !== homedAt) {
    safeRetractZ();
  }
  var eu = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : "";
  if (eu === "inch") block(["G20"]);
  else if (eu === "mm") block(["G21"]);
  // Mill-Operator p. 278-282: end with M05, M09, M30, each on its own line.
  if (!m05Written) emitM05();
  if (!m09Written) emitM09();
  block(["M30"]);
}
