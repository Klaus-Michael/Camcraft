// Doosan / DN Solutions Puma lathe post (2-axis X/Z, single turret, main spindle).
// Provenance:
// - Doosan Puma TC programming manual for the FANUC 31i, revision 4
//   (document id PUMA-TC-Prog-rev4-31i, short name TC):
//   * G18/G97/G99 power-on states, G40/G80 safe start, spindle P11 (p. 11),
//     inch feed modes (p. 11-12), G40 minimum departure (p. 26), G18 only on
//     2-axis lathe (p. 35), M codes (p. 47-49), two-block G76 with integer
//     P/Q/R words and hand rules (p. 51-54), protected O8000-O9999 (p. 61),
//     G54-G59 and G54.1 P1-P48/P300 work offsets (p. 72), G41/G42 before
//     G71-G73 not inside contour (p. 90).
// - Doosan Puma MX and TT series programming manual (document id MXTTPGE68,
//   short name MT):
//   * O1-O9999 and reserved O9000-O9999 (p. 9), DPI parameter 3401 bit 0 and
//     integer-only words (p. 20), G-code system A (parameter 3401 bits 6-7,
//     X/U Z/W, no G90/G91 mode, p. 22-23), G00/G01/G02/G03/G04 P ms/G28/G30
//     (p. 27-31), G98/G99 feed modes (p. 32), G50 S clamp (p. 34), G96/G97
//     (p. 35-36), 4- and 5-digit T words (p. 38), M codes (p. 46-55), G92
//     thread cycle and F*S <= 4800 limit (p. 60), two-block G76 (p. 79-80),
//     G32 and multi-start Q angle in 0.001 deg (p. 86, p. 90), G34/G35/G36
//     refusal rules (p. 89, p. 94), nose comp rules (p. 101-107), G83/G84/M29
//     rigid tap rules (p. 111-117), keep relays K2.6/K4.2/K10.1 and alarm
//     2095 (p. 178-179, p. 191).
// - Doosan Puma TT series programming manual for the FANUC 31i (document id
//   TT31iPGE90-ba3, short name TT):
//   * G-code system A (p. 16, p. 31-32), spindle P word (p. 18), G50/G96/G97
//     (p. 27-29), G04 P ms (p. 36), G28/G30 (p. 37), G92 F*S <= 4800 (p. 42),
//     two-block G76 (p. 61), Q start angle 0-360000 (p. 72), G83/G84/M29
//     (p. 94-99), keep relays K2.6/K4.2/K10.1 (p. 178-181).
// - Doosan eZ Guide i lathe manual, 2015 edition (document id
//   eZGuide-i-Lathe-2015, short name EZ):
//   * Plain ISO NC output only; never emit 4-digit eZ Guide i G codes, G500
//     or G600 (p. 3, p. 94, p. 104, p. 107).
// - Public RS-274 / ISO 6983 for shared G-code syntax.
// Clean-Room Protocol: Original clean-room work built on CamCraft's own
// Fanuc lathe post pattern with a Doosan Puma dialect layer. Behavior only;
// copies no vendor post and no manual text.
description = "Doosan / DN Solutions Puma lathe (2-axis X/Z, single turret, main spindle, FANUC system A, G18, G97/G96, G99/G98, G83, M29+G84, G32/G92/two-block G76)";
vendor = "Camcraft";
legal = "Original clean-room work; public Doosan Puma & Fanuc documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 2; // bit 2 = turning
coolantModes = true;
afterModes = true;
threadHands = true;
workOffsetIndex = true;
workOffsetMax = 306; // 6 standard (G54-G59) + up to 300 extended (G54.1 P1-P300); enforced by extendedOffsets
programUnits = "mm inch";
explains = "paren";
commentMax = 60;
explainBlockMax = 80;
explainWords = {
  G98: "FEED PER MINUTE",
  G99: "FEED PER REVOLUTION",
  G50: { said: "SPINDLE SPEED LIMIT", takes: "S" },
  M29: "RIGID TAPPING MODE"
};
explainTool = "station-offset";

// Machine-file properties with no default: each required property defaults to
// "unset" and is refused by name in onOpen() until the machine configuration
// states it explicitly.
declaredOptions = {
  gcodeSystem: {
    type: "enum",
    title: "G-code system (Param 3401 bits 6-7)",
    group: "Machine configuration",
    description: "Control G-code system. Only system A is supported (MT p. 22).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "A", title: "System A (X/U, Z/W)" },
      { id: "B", title: "System B (unsupported)" },
      { id: "C", title: "System C (unsupported)" }
    ],
    default: "unset"
  },
  machineUnits: {
    type: "enum",
    title: "Machine units",
    group: "Machine configuration",
    description: "Machine unit system used with least input increment (MT p. 20).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "mm", title: "Metric (mm, G21)" },
      { id: "inch", title: "Inch (in, G20)" }
    ],
    default: "unset"
  },
  dpiMode: {
    type: "enum",
    title: "DPI setting (Param 3401 bit 0)",
    group: "Machine configuration",
    description: "Decimal point input mode: 0 = least input increment, 1 = whole mm/inch/sec (MT p. 20).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "0", title: "DPI = 0 (least input increment)" },
      { id: "1", title: "DPI = 1 (conventional)" }
    ],
    default: "unset"
  },
  leastInputIncrement: {
    type: "enum",
    title: "Least input increment",
    group: "Machine configuration",
    description: "Control least input increment for integer-only cycle words (MT p. 20; TC p. 52).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "0.001mm", title: "0.001 mm (IS-B metric)" },
      { id: "0.0001mm", title: "0.0001 mm (IS-C metric)" },
      { id: "0.0001in", title: "0.0001 in (IS-B inch)" },
      { id: "0.00001in", title: "0.00001 in (IS-C inch)" }
    ],
    default: "unset"
  },
  tWordDigits: {
    type: "enum",
    title: "T-word digit count (Param 3032)",
    group: "Machine configuration",
    description: "Tool word length: 4 digits (T0101) or 5 digits (T01001) (MT p. 38).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "4", title: "4 digits (Txxyy)" },
      { id: "5", title: "5 digits (Txxyyy)" }
    ],
    default: "unset"
  },
  spindlePWord: {
    type: "enum",
    title: "Spindle P-word scheme",
    group: "Machine configuration",
    description: "P word on M03/M04/M05 for the main spindle: none or P11 (TC p. 11; TT p. 18).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "none", title: "None (M03/M04/M05)" },
      { id: "P11", title: "P11 (M03 P11 / M04 P11 / M05 P11)" }
    ],
    default: "unset"
  },
  extendedOffsets: {
    type: "enum",
    title: "Extended work offset count (G54.1)",
    group: "Machine configuration",
    description: "Number of G54.1 P extended offsets fitted on the control: 0, 48, or 300 (TC p. 72).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "0", title: "0 (G54-G59 only)" },
      { id: "48", title: "48 (G54.1 P1-P48)" },
      { id: "300", title: "300 (G54.1 P1-P300)" }
    ],
    default: "unset"
  },
  rigidTapOption: {
    type: "enum",
    title: "Rigid tap option (M29)",
    group: "Machine configuration",
    description: "Whether the machine has the M29 rigid tapping option (MT p. 116; TT p. 99).",
    choices: [
      { id: "unset", title: "Not stated (refuse tapping)" },
      { id: "enabled", title: "Enabled (M29 + G84)" },
      { id: "disabled", title: "Disabled (refuse tapping)" }
    ],
    default: "unset"
  },
  g76Format: {
    type: "enum",
    title: "G76 threading format",
    group: "Machine configuration",
    description: "Only two-block G76 is supported; one-block TAPE-F format is refused (TC p. 51, p. 54).",
    choices: [
      { id: "unset", title: "Not stated (refuse)" },
      { id: "two-block", title: "Two-block G76" },
      { id: "one-block", title: "One-block TAPE-F (unsupported)" }
    ],
    default: "unset"
  },
  toolChangeRetract: {
    type: "enum",
    title: "Tool change retract",
    group: "Behavior",
    description: "Reference return written before each T word (MT p. 31, p. 55).",
    choices: [
      { id: "G28", title: "G28 U0 / G28 W0" },
      { id: "G30", title: "G30 U0 / G30 W0" }
    ],
    default: "G28"
  },
  feedMode: {
    type: "enum",
    title: "Turning feed mode",
    group: "Behavior",
    description: "Feed mode for turning cuts (G99 per rev recommended; threading always uses G99, rigid tap always uses G98).",
    choices: [
      { id: "G99", title: "G99 (feed per revolution)" },
      { id: "G98", title: "G98 (feed per minute)" }
    ],
    default: "G99"
  },
  g83PeckMode: {
    type: "enum",
    title: "G83 peck retract mode (Param 5101/5102 RTR)",
    group: "Machine configuration",
    description: "Control RTR bit for G83 peck drilling (MT p. 112; TT p. 95).",
    choices: [
      { id: "unset", title: "Not stated" },
      { id: "high-speed", title: "High-speed peck (RTR = 0)" },
      { id: "full-retract", title: "Full-retract peck (RTR = 1)" }
    ],
    default: "unset"
  },
  m07Meaning: {
    type: "enum",
    title: "M07 coolant meaning",
    group: "Model M codes",
    description: "Model-specific meaning of M07: high-pressure coolant on TC (p. 47) or bed shower on MX (p. 46).",
    choices: [
      { id: "none", title: "None (do not write M07)" },
      { id: "high-pressure-coolant", title: "High-pressure coolant (Puma TC)" },
      { id: "bed-shower", title: "Bed shower coolant (Puma MX)" }
    ],
    default: "none"
  },
  chuckPressureK26: {
    type: "boolean",
    title: "Require chuck pressure code before spindle start (K2.6)",
    group: "Model M codes",
    description: "When keep relay K2.6 = 1, write M66 or M67 before the first M03/M04 (MT p. 178).",
    default: false
  },
  chuckPressureCode: {
    type: "enum",
    title: "Chuck pressure M code (K2.6)",
    group: "Model M codes",
    description: "Chuck pressure code written before first spindle start when K2.6 is set.",
    choices: [
      { id: "none", title: "None" },
      { id: "M66", title: "M66 (low chuck pressure)" },
      { id: "M67", title: "M67 (high chuck pressure)" }
    ],
    default: "none"
  },
  optionalMCodes: {
    type: "string",
    title: "Model optional M-code list",
    group: "Model M codes",
    description: "Comma-separated M codes fitted on this model (e.g. M10,M11,M50,M78,M79) for parts catcher, bar feeder, tailstock, steady rest (TC p. 47-49).",
    default: ""
  }
};

// ---------------------------------------------------------------- state
var openRefused = false;
var inch = false;
var incrScale = 1000;      // counts per mm
var coordDp = 3;           // decimal places for length words
var resMm = 0.001;         // output resolution in mm
var tDigits = 4;           // 4 or 5
var spPWord = "";          // "" or "P11"
var extOffsetCount = 0;    // 0, 48, or 300
var rigidTapOk = false;
var retractCode = "G28";   // "G28" or "G30"
var configuredFeedMode = "G99";
var activeFeedMode = "G99";
var m07Kind = "none";
var chuckK26 = false;
var chuckCode = "";
var chuckCodeSent = false;
var optMCodes = {};

var wcsWord = "G54";
var wcsIndex = 1;
var sRpm = 0;
var sCss = 0;
var sMax = 0;
var clampS = 0;
var cssOn = false;
var spindleRunning = false;
var spindleWait = false;
var toolWait = false;
var toolOffsetActive = false;
var atHome = false;
var tNo = 0;
var inCycle = false;
var inTapCycle = false;
var cycX = 0, cycY = 0, cycR = 0;
var seatKnown = false;
var curZ = 0;
var sectionOpen = false;
var coolant = "";
var coolantAsk = "flood";
var afterAsk = "";
var homedAt = -1;
var coolantOp = "";
var orgX = 0, orgY = 0, orgZ = 0;
var inThread = false;
var threadSeen = false;
var threadStarts = 1;
var chainOn = false;
var modalR = 0;
var spinRev = false;
var tapLeft = false;
var compOn = false;
var compG = "";
var compPending = "";
var compRadius = 0;
var refused = {};
var EPS = 0.0005;

// ------------------------------------------------------------ helpers
function opt(name, fallback) {
  if (typeof postOptions !== "undefined" && postOptions !== null && postOptions[name] !== undefined && postOptions[name] !== null) {
    return postOptions[name];
  }
  return fallback;
}
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function padN(n, width) {
  var s = String(Math.round(Number(n) || 0));
  while (s.length < width) s = "0" + s;
  return s;
}
function pad2(n) { return padN(n, 2); }
function len(v) { return inch ? Number(v) / 25.4 : Number(v); }
function fixed(v, dp) {
  if (!has(v)) return "0";
  var s = Number(v).toFixed(dp);
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) { return has(v) ? fixed(len(v), coordDp) : "0"; }
function fu(v) { return pt(fn(v)); }
function fr(v) { return pt(has(v) ? fixed(len(v), 4) : "0"); }
function fm(v) { return pt(has(v) ? fixed(len(v), inch ? 4 : 3) : "0"); }
function fl(v) { return pt(has(v) ? fixed(len(v), inch ? 6 : 4) : "0"); }
function incr(mm) { return Math.round(Number(mm) * incrScale); }
function incrStr(mm) { return String(incr(mm)); }
function ff(v) { return has(v) && v > 0 ? String(Math.round(v)) : "0"; }

function msg(s) { if (typeof message === "function") message(s); else writeln("; " + s); }
function refuse(why) {
  if (!refused[why]) { refused[why] = true; msg(why); }
  return null;
}

// One M code in each block (TC p. 47). Split if more than one M word ever appears.
function isMWord(w) { return /^M\d+$/.test(w); }
function emitLine(a) {
  if (a.length === 0) return;
  var line = a.join(" "), c = explain(a);
  if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
  writeln(line);
}
function block(words) {
  var a = [], mCount = 0;
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) {
      a.push(words[i]);
      if (isMWord(words[i])) mCount++;
    }
  }
  if (a.length === 0) return;
  if (mCount <= 1) { emitLine(a); return; }
  var nonM = [], ms = [];
  for (var j = 0; j < a.length; j++) {
    if (isMWord(a[j])) ms.push(a[j]);
    else nonM.push(a[j]);
  }
  if (nonM.length > 0) emitLine(nonM.concat([ms[0]]));
  else emitLine([ms[0]]);
  for (var k = 1; k < ms.length; k++) emitLine([ms[k]]);
}

function spindleBlock(words) {
  if (spPWord) words.push(spPWord);
  block(words);
}

function formatTWord(n) {
  if (!has(n) || Math.round(n) <= 0) {
    refuse("all-zero or invalid tool number T" + (tDigits === 5 ? "00000" : "0000") + " alarms in automatic mode (MT p. 179)");
    return "";
  }
  var num = Math.round(n);
  if (num > 99) {
    refuse("tool station number " + num + " exceeds 2-digit station range 1-99 (MT p. 38)");
    return "";
  }
  return tDigits === 5 ? ("T" + pad2(num) + padN(num, 3)) : ("T" + pad2(num) + pad2(num));
}

function radiusOf(x, y, what) {
  var dx = has(x) ? x - orgX : 0;
  var dy = has(y) ? y - orgY : 0;
  if (Math.abs(dx) <= EPS) return dy;
  if (Math.abs(dy) <= EPS) return dx;
  return refuse(what + " off the spindle axis meridian (both X and Y move) - Y-axis or milling work is refused on a 2-axis Puma lathe");
}
function xWord(r) { return has(r) ? "X" + fu(2 * r) : ""; }
function zWord(z) { return has(z) ? "Z" + fu(z - orgZ) : ""; }

function ensureFeedMode(want) {
  if (activeFeedMode !== want) {
    block([want]);
    activeFeedMode = want;
  }
}

function feedWordForMode(mode, f) {
  if (!has(f) || f <= 0) {
    refuse("cutting move has no positive feed rate");
    return null;
  }
  if (mode === "G98") {
    var wm = fm(f);
    if (Number(wm) === 0) { refuse("feed per minute under output resolution (F0)"); return null; }
    return "F" + wm;
  }
  if (!(sRpm > 0)) { refuse("feed per revolution (G99) needs a spindle speed - none stated"); return null; }
  var w = fr(f / sRpm);
  if (Number(w) === 0) { refuse("feed per revolution under the program's least increment (F0)"); return null; }
  return "F" + w;
}

function feedWord(f) {
  return feedWordForMode(activeFeedMode, f);
}

function tapPitchHolds(feed, fWord) {
  var speed = Math.round(sRpm);
  var written = Number(fm(feed)) * (inch ? 25.4 : 1);
  var want = sRpm > 0 ? feed / sRpm : 0;
  var got = speed > 0 ? written / speed : 0;
  if (!(want > 0 && Math.abs(got - want) / want <= 1e-4)) {
    refuse("canned cycle G84 (tap) feed " + feed + " mm/min at " + sRpm +
      " rpm posts as " + fWord + " S" + speed + " - refused: the written pitch differs by more than 0.01 percent");
    return false;
  }
  return true;
}

function posed(p) {
  if (has(p.A) || has(p.B) || has(p.C)) {
    refuse("posed move (A/B/C words) is refused - Y-axis, B-axis, C-axis and live-tool work are out of scope for the 2-axis Puma lathe post");
    return true;
  }
  return false;
}

function parseOptionalMCodes(raw) {
  var map = {};
  var parts = String(raw || "").split(/[\s,;]+/);
  for (var i = 0; i < parts.length; i++) {
    var tok = parts[i].trim().toUpperCase();
    if (/^M\d+$/.test(tok)) {
      var n = parseInt(tok.substring(1), 10);
      map["M" + n] = true;
      map["M" + pad2(n)] = true;
    }
  }
  return map;
}
function hasOptM(code) {
  var c = String(code || "").trim().toUpperCase();
  return optMCodes[c] === true;
}

// ------------------------------------------------------------ coolant
function coolantWho() { return coolantOp ? "operation " + coolantOp + ": " : ""; }
function normalizeMCode(raw) {
  var s = String(raw || "").trim().toUpperCase();
  if (s === "M8") return "M08";
  if (s === "M7") return "M07";
  if (s === "M9") return "M09";
  return s;
}
function coolantCodeFor(ask) {
  if (ask === "off") return "";
  if (ask === "through-tool") {
    refuse(coolantWho() + "through-tool coolant on the turret is refused on this Puma lathe post");
    return "";
  }
  if (!ask || ask === "flood") {
    var cs = (typeof machine !== "undefined" && machine.coolants) || [];
    for (var i = 0; i < cs.length; i++) {
      var c = cs[i];
      var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
      var code = (typeof c === "string") ? "" : normalizeMCode(c.mCode || "");
      if (name === "flood") {
        if (code === "M07" && m07Kind === "none") {
          refuse(coolantWho() + "M07 coolant is refused unless m07Meaning names its model meaning (TC p. 47; MT p. 46)");
          return "";
        }
        return code || "";
      }
    }
    if (cs.length === 0) return "M08";
    refuse(coolantWho() + "the machine states no flood coolant code");
    return "";
  }
  if (ask === "high-pressure") {
    if (m07Kind === "high-pressure-coolant") return "M07";
    refuse(coolantWho() + "high-pressure coolant requires m07Meaning=high-pressure-coolant (got '" + m07Kind + "'; TC p. 47; MT p. 46)");
    return "";
  }
  if (ask === "bed-shower") {
    if (m07Kind === "bed-shower") return "M07";
    refuse(coolantWho() + "bed-shower coolant requires m07Meaning=bed-shower (got '" + m07Kind + "'; TC p. 47; MT p. 46)");
    return "";
  }
  if (ask === "mist") {
    refuse(coolantWho() + "mist coolant is not mapped to M07 on this Puma model - set high-pressure or bed-shower matching m07Meaning (TC p. 47; MT p. 46)");
    return "";
  }
  refuse(coolantWho() + "unsupported coolant ask " + ask);
  return "";
}

function setCoolant(nextCode) {
  if (nextCode === coolant) return;
  // Keep relay K4.2 = 0: write M09 before any coolant mode change (MT p. 178; TT p. 179).
  if (coolant) {
    block(["M09"]);
    coolant = "";
  }
  if (nextCode) {
    block([nextCode]);
    coolant = nextCode;
  }
}

// -------------------------------------------------------------- header
function progNo() {
  var raw = typeof program !== "undefined"
    ? program.number
    : (typeof programNumber !== "undefined" ? programNumber : undefined);
  if (raw === undefined || raw === null) return 1;
  return raw;
}
function progComment() { return clean(typeof program !== "undefined" ? program.comment : ""); }
function oWord() {
  var n = progNo();
  if (typeof n !== "number" || !isFinite(n) || n !== Math.floor(n) || n < 1 || n >= 8000) {
    refuse("program number " + n + " is outside O0001-O7999 (O8000-O9999 are protected or Doosan macro programs; MT p. 9; TC p. 61)");
    return "";
  }
  return "O" + padN(n, 4);
}

// ------------------------------------------------------------ comments
var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0, toolQ = 0;
function sanitizeComment(s) {
  var t = String(s === null || s === undefined ? "" : s);
  return t.replace(/[()%;]/g, " ").replace(/[^\x20-\x7E]/g, "?").replace(/\s+/g, " ").trim();
}
function clean(s) {
  var t = sanitizeComment(s);
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
function joinDash(parts) {
  var a = [];
  for (var i = 0; i < parts.length; i++) if (parts[i]) a.push(parts[i]);
  return a.join(" - ");
}
function note(s) {
  var t = sanitizeComment(s);
  if (t) block(["(" + t + ")"]);
}
function commentParam(name, value) {
  if (name === "SetupName") setupName = clean(value);
  else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") opKind = clean(value).toUpperCase();
  else if (name === "ToolKind") toolKind = clean(value).toUpperCase();
  else if (name === "ToolDiameter" && has(value)) toolDia = Number(value);
  else if (name === "ToolCornerRadius" && has(value)) toolCr = Number(value);
  else if (name === "ToolOrientation" && has(value)) toolQ = Math.round(Number(value));
}
function opNotes() {
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + joinDash([opName, opKind, wcsWord]));
  opName = ""; opKind = "";
}
var BLADE_KINDS = ["TURNING INSERT", "GROOVING BLADE", "THREADING INSERT", "FORM GAUGE", "BORING BAR"];
function toolNote(tWord) {
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0 && BLADE_KINDS.indexOf(toolKind) < 0) desc.push("D" + fn(toolDia));
  if (toolCr > 0) desc.push("R" + fn(toolCr));
  if (toolQ > 0) desc.push("ORIENTATION " + toolQ);
  note(joinDash([tWord + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolCr = 0; toolQ = 0;
}

function safeStartBlock(spindleModeWord) {
  block(["G18", inch ? "G20" : "G21", "G40", "G80", spindleModeWord, configuredFeedMode]);
  activeFeedMode = configuredFeedMode;
  compOn = false;
  compG = "";
  compPending = "";
  compRadius = 0;
}

function onOpen() {
  // Multi-path / sub-spindle machine check.
  if (typeof machine !== "undefined" && has(machine.spindles) && Number(machine.spindles) > 1) {
    refuse("multi-spindle or multi-path Puma machine (" + machine.spindles + " spindles) is refused - first scope is single-turret main spindle only (MT p. 46)");
    openRefused = true;
  }

  // Required machine-file properties (no default).
  var gsys = String(opt("gcodeSystem", "unset"));
  if (gsys === "unset" || gsys === "") {
    refuse("machine file does not state G-code system - state G-code system A (parameter 3401 bits 6-7; MT p. 22)");
    openRefused = true;
  } else if (gsys !== "A") {
    refuse("G-code system " + gsys + " is refused - this post supports G-code system A only (MT p. 22)");
    openRefused = true;
  }

  var docInch = typeof postOptions !== "undefined" && postOptions.Units === "inch";
  var mUnits = String(opt("machineUnits", "unset"));
  if (mUnits === "unset" || mUnits === "") {
    refuse("machine file does not state units (mm or inch) - required for integer-only words (MT p. 20)");
    openRefused = true;
  } else if (mUnits !== "mm" && mUnits !== "inch") {
    refuse("invalid machineUnits '" + mUnits + "' - state mm or inch (MT p. 20)");
    openRefused = true;
  } else {
    inch = mUnits === "inch";
    if (typeof postOptions !== "undefined" && postOptions.Units !== undefined && docInch !== inch) {
      refuse("machine units (" + mUnits + ") disagree with document units (" + postOptions.Units + ")");
      openRefused = true;
    }
  }

  var dpi = String(opt("dpiMode", "unset"));
  if (dpi !== "0" && dpi !== "1") {
    refuse("machine file does not state DPI setting (parameter 3401 bit 0: 0 or 1; MT p. 20)");
    openRefused = true;
  }

  var inc = String(opt("leastInputIncrement", "unset"));
  if (inc === "0.001mm") {
    if (mUnits === "inch") { refuse("least input increment 0.001mm does not match inch machine units (MT p. 20)"); openRefused = true; }
    incrScale = 1000; coordDp = 3; resMm = 0.001;
  } else if (inc === "0.0001mm") {
    if (mUnits === "inch") { refuse("least input increment 0.0001mm does not match inch machine units (MT p. 20)"); openRefused = true; }
    incrScale = 10000; coordDp = 4; resMm = 0.0001;
  } else if (inc === "0.0001in") {
    if (mUnits === "mm") { refuse("least input increment 0.0001in does not match metric machine units (MT p. 20)"); openRefused = true; }
    incrScale = 10000 / 25.4; coordDp = 4; resMm = 0.0001 * 25.4;
  } else if (inc === "0.00001in") {
    if (mUnits === "mm") { refuse("least input increment 0.00001in does not match metric machine units (MT p. 20)"); openRefused = true; }
    incrScale = 100000 / 25.4; coordDp = 5; resMm = 0.00001 * 25.4;
  } else {
    refuse("machine file does not state least input increment (0.001mm, 0.0001mm, 0.0001in, or 0.00001in; MT p. 20)");
    openRefused = true;
  }

  var td = String(opt("tWordDigits", "unset"));
  if (td === "4") tDigits = 4;
  else if (td === "5") tDigits = 5;
  else {
    refuse("machine file does not state T-word digit count (4 or 5; MT p. 38)");
    openRefused = true;
  }

  var sp = String(opt("spindlePWord", "unset"));
  if (sp === "none") spPWord = "";
  else if (sp === "P11") spPWord = "P11";
  else {
    refuse("machine file does not state spindle P-word scheme (none or P11; TC p. 11; TT p. 18)");
    openRefused = true;
  }

  var ext = String(opt("extendedOffsets", "unset"));
  if (ext === "0" || ext === "48" || ext === "300") extOffsetCount = parseInt(ext, 10);
  else {
    refuse("machine file does not state extended work offset count (0, 48, or 300; TC p. 72)");
    openRefused = true;
  }

  var g76f = String(opt("g76Format", "unset"));
  if (g76f === "one-block") {
    refuse("one-block G76 (TAPE-F) format is refused - this post supports two-block G76 only (TC p. 54)");
    openRefused = true;
  } else if (g76f !== "two-block") {
    refuse("machine file does not state G76 format (two-block only; TC p. 51, p. 54)");
    openRefused = true;
  }

  var rt = String(opt("rigidTapOption", "unset"));
  rigidTapOk = rt === "enabled";

  retractCode = String(opt("toolChangeRetract", "G28")) === "G30" ? "G30" : "G28";
  configuredFeedMode = String(opt("feedMode", "G99")) === "G98" ? "G98" : "G99";
  m07Kind = String(opt("m07Meaning", "none"));
  chuckK26 = opt("chuckPressureK26", false) === true;
  chuckCode = String(opt("chuckPressureCode", "none"));
  if (chuckK26 && chuckCode !== "M66" && chuckCode !== "M67") {
    refuse("keep relay K2.6 is enabled, but no chuck pressure code (M66 or M67) is stated (MT p. 178)");
    openRefused = true;
  }
  optMCodes = parseOptionalMCodes(opt("optionalMCodes", ""));

  var ow = oWord();
  if (!ow) openRefused = true;
  if (openRefused) return;

  var nm = (typeof machine !== "undefined" && machine.name) || "DOOSAN PUMA";
  writeln("%");
  block([ow, "(" + (progComment() || clean(nm) || "DOOSAN PUMA") + ")"]);
  safeStartBlock("G97");
}

// ------------------------------------------------ nose compensation
function onRadiusCompensation(side) {
  if (openRefused) return;
  var s = String(side || "").toLowerCase();
  if (s === "left" || s === "right") {
    var want = s === "left" ? "G41" : "G42";
    if (!toolOffsetActive) {
      refuse("cannot engage nose compensation (" + want + ") without an active tool offset (T word)");
      return;
    }
    var ctype = (typeof properties !== "undefined" && properties.CompensationType) ? String(properties.CompensationType).toLowerCase() : "control";
    if (ctype !== "control" && ctype !== "") {
      refuse("nose compensation type '" + ctype + "' is refused - only in-control G41/G42 side passes are supported (TC p. 90)");
      return;
    }
    if (compOn || compPending) {
      refuse("cannot command " + want + " while " + (compG || compPending) + " is active - cancel with G40 first (MT p. 103; TT p. 86)");
      return;
    }
    compPending = want;
    compRadius = (typeof properties !== "undefined" && has(properties.CompensationRadius)) ? Number(properties.CompensationRadius) : 0;
  } else if (s === "off") {
    if (compOn || compPending === "G41" || compPending === "G42") {
      compPending = "G40";
    }
  } else {
    refuse("unknown nose compensation side '" + side + "'");
  }
}

function consumeCompForMove(r, z) {
  if (!compPending) return "";
  if (compPending === "G41" || compPending === "G42") {
    if (!toolOffsetActive) {
      refuse("cannot engage nose compensation (" + compPending + ") without an active tool offset (T word)");
      compPending = "";
      return null;
    }
    var g = compPending;
    compOn = true;
    compG = g;
    compPending = "";
    return g;
  }
  if (compPending === "G40") {
    var dist = Math.sqrt((r - modalR) * (r - modalR) + (z - curZ) * (z - curZ));
    if (compRadius > 0 && dist < 2 * compRadius - EPS) {
      refuse("nose-compensated G40 departure (" + fn(dist) + ") is shorter than twice the nose radius (" + fn(2 * compRadius) + "; TC p. 26)");
      compPending = "";
      return null;
    }
    compOn = false;
    compG = "";
    compPending = "";
    compRadius = 0;
    return "G40";
  }
  return "";
}

// -------------------------------------------------------- work offsets
function workOffsetName(n) {
  if (n !== Math.floor(n) || n < 1) return "";
  if (n <= 6) return "G" + (53 + n);
  var p = n - 6;
  if (p <= extOffsetCount) return "G54.1 P" + p;
  return "";
}
function offsetWord(value) {
  var n = Number(value);
  var w = workOffsetName(n);
  if (!w) {
    var maxAllowed = 6 + extOffsetCount;
    refuse("work offset " + value + " exceeds the machine file's offset count (1-" + maxAllowed + "; TC p. 72)");
    return wcsWord;
  }
  wcsIndex = n;
  return w;
}

// ------------------------------------------------------ parameters
function onParameter(name, value) {
  commentParam(name, value);
  if (name === "OperationName") coolantOp = String(value || "");
  if (name === "WorkOffset" && value) {
    if (!openRefused) wcsWord = offsetWord(value);
    return;
  }
  if (name === "Coolant") { coolantAsk = String(value || "flood"); return; }
  if (name === "AfterOperation") { afterAsk = String(value || ""); return; }
  if (name === "OriginX" && has(value)) { orgX = Number(value); return; }
  if (name === "OriginY" && has(value)) { orgY = Number(value); return; }
  if (name === "OriginZ" && has(value)) { orgZ = Number(value); return; }
  if (name === "SurfaceSpeed" && has(value)) { sCss = Number(value); return; }
  if (name === "MaxSpindleSpeed" && has(value)) { sMax = Number(value); return; }
  if (name === "SpindleDirection") { setDirection(String(value || "") === "reverse"); return; }
  if (name === "TapHand") { tapLeft = String(value || "").toLowerCase() === "left"; return; }
  if (name === "ThreadStarts" && has(value)) { threadStarts = Math.round(Number(value)); return; }
  if (name === "Dwell" && has(value)) {
    if (!openRefused) {
      startPreamble();
      emitDwell(Number(value));
    }
    return;
  }

  // Out-of-scope / refused dialect features (Refusals section of #6331).
  if (name === "LiveTool" && value) {
    refuse("live-tool / C-axis work (M35/M135, M33/M34) is refused - first scope is 2-axis X/Z main spindle only (TC p. 6-35)");
    return;
  }
  if (name === "MultiPath" || name === "Path" || name === "WaitingMCode" || name === "BalanceCut" || name === "SyncControl") {
    refuse("multi-path program (" + name + ") is refused - TT/MX upper/lower units, waiting M codes, balance cut, and sync control are out of scope (MT p. 127-129; TT p. 112-121)");
    return;
  }
  if (name === "SubSpindle" || name === "PartTransfer" || name === "TorqueSkip" || name === "TorqueControl" || name === "CutOffConfirm") {
    refuse("sub-spindle / transfer feature (" + name + ", G350) is refused - main spindle only in first scope (MT p. 138-151; TT p. 126-137)");
    return;
  }
  if (name === "Spindle" && String(value || "").toLowerCase() !== "main" && String(value || "") !== "1") {
    refuse("spindle '" + value + "' is refused - main spindle only in first scope (TC p. 11; TT p. 18)");
    return;
  }
  if (name === "PolarInterpolation" || name === "CylindricalInterpolation") {
    refuse("C-axis interpolation (" + name + ", G12.1/G07.1) is refused - 2-axis X/Z only (TC p. 21-29)");
    return;
  }
  if (name === "PolygonTurning") {
    refuse("polygon turning (G51.2/G50.2) is refused (TT p. 169)");
    return;
  }
  if (name === "VariableLead" || name === "CircularThread" || name === "AutoToolComp") {
    refuse("G34/G35/G36/G37 output (" + name + ") is refused (MT p. 89, p. 94)");
    return;
  }
  if (name === "EzGuide" || name === "ConversationalCode") {
    refuse("eZ Guide i 4-digit G code, G500 or G600 (" + name + ") is refused - plain ISO NC only (EZ p. 107)");
    return;
  }
  if (name === "ContourCycle") {
    refuse("G71-G73 contour cycle with G41/G42 inside contour is refused - first scope posts plain G00/G01/G02/G03 moves (TC p. 90)");
    return;
  }
  if (name === "BarFeeder" || name === "SteadyRest" || name === "Tailstock" || name === "PartsCatcher") {
    var reqCode = String(value || "").trim().toUpperCase();
    if (!reqCode || !hasOptM(reqCode)) {
      refuse(name + " code '" + reqCode + "' is not listed in the machine file's optional M-code list (TC p. 47-49)");
    } else if (!openRefused) {
      startPreamble();
      block([reqCode]);
    }
    return;
  }
}

// #8549: a change while the section's spindle runs would post no M03 / M04,
// so it is refused and the running direction stands. Before the spindle
// starts (emitSpindleIfPending), the section can still state its direction.
function setDirection(rev) {
  if (sectionOpen && spindleRunning && rev !== spinRev) {
    refuse("spindle direction change to " + (rev ? "M04" : "M03") + " inside an open section - the section's spindle runs " + (spinRev ? "M04" : "M03") + "; state the direction before the section");
    return;
  }
  spinRev = rev;
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  if (typeof machine !== "undefined" && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    refuse("spindle rpm over machine maximum");
  }
}

function onToolChange(number, name) {
  if (sectionOpen && number !== tNo) {
    refuse("tool change (T" + number + ") inside an open section (active T" + tNo + ") is refused - end the section before changing tools");
    return;
  }
  toolName = clean(name);
  tNo = number;
  toolWait = true;
}

function cssCap() {
  var mm = (typeof machine !== "undefined" && machine.spindleMax > 0) ? machine.spindleMax : 0;
  var tm = sMax > 0 ? sMax : 0;
  if (mm > 0 && tm > 0) return Math.min(mm, tm);
  return mm > 0 ? mm : tm;
}

function emitSpindleIfPending() {
  if (!spindleWait) return;
  if (chuckK26 && !chuckCodeSent) {
    block([chuckCode]);
    chuckCodeSent = true;
  }
  var m = spinRev ? "M04" : "M03";
  if (spinRev) note("SPINDLE M04 - REVERSE ROTATION");
  if (sCss > 0) {
    var cap = cssCap();
    if (!(cap > 0)) {
      refuse("constant surface speed (G96) with no rpm clamp (G50 S) - state machine spindle max or tool max rpm");
    } else {
      // G50 S alone in its block before G96 (MT p. 34; TT p. 27).
      block(["G50", "S" + ff(cap)]);
      clampS = cap;
      spindleBlock(["G96", "S" + ff(inch ? sCss / 0.3048 : sCss), m]);
      cssOn = true;
      spindleRunning = true;
    }
  } else if (!(sRpm > 0)) {
    refuse("spindle start (G97) requires a positive spindle speed (S > 0)");
  } else {
    spindleBlock(["G97", "S" + ff(sRpm), m]);
    cssOn = false;
    spindleRunning = true;
  }
  spindleWait = false;
}

function writeRefReturn() {
  // Clear X before Z so the tool leaves a bore or shoulder before Z moves.
  block([retractCode, "U0"]);
  block([retractCode, "W0"]);
  toolOffsetActive = false;
  atHome = true;
}

function startPreamble() {
  if (openRefused) return;
  if (sectionOpen) {
    emitSpindleIfPending();
    return;
  }
  sectionOpen = true;
  opNotes();
  // Safe start line at the start of each section (does not depend on clear state, MT p. 23).
  safeStartBlock("G97");
  if (toolWait) {
    var tWord = formatTWord(tNo);
    toolWait = false;
    if (!tWord) return;
    toolNote(tWord);
    // Reference return before each T word (G28 cancels offset/nose comp, so never after T; MT p. 31, p. 55).
    if (!atHome) writeRefReturn();
    block([tWord]);
    toolOffsetActive = true;
  } else if (!toolOffsetActive && has(tNo) && Math.round(tNo) > 0) {
    var tWordRestore = formatTWord(tNo);
    if (!tWordRestore) return;
    if (!atHome) writeRefReturn();
    block([tWordRestore]);
    toolOffsetActive = true;
  }
  block([wcsWord]);
  emitSpindleIfPending();
  var nextCoolant = coolantCodeFor(coolantAsk);
  setCoolant(nextCoolant);
}

function afterOp() {
  var ask = afterAsk;
  afterAsk = "";
  if (!ask) return;
  if (ask === "optional-stop") { block(["M01"]); return; }
  if (ask === "stop") { block(["M00"]); return; }
  if (ask === "home") {
    writeRefReturn();
    homedAt = linesWritten();
    return;
  }
  refuse(coolantWho() + "unknown after-operation ask " + ask);
}

function endPreamble() {
  if (openRefused || !sectionOpen) return;
  sectionOpen = false;
  chainOn = false;
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
    if (inTapCycle) {
      inTapCycle = false;
      ensureFeedMode(configuredFeedMode);
    }
  }
  if (compOn || compPending) {
    refuse("nose compensation (" + (compG || compPending) + ") is still active at section end - cancel with G40 on a linear departure move before section end (TC p. 26)");
    compOn = false;
    compG = "";
    compPending = "";
    compRadius = 0;
  }
  if (coolant) {
    block(["M09"]);
    coolant = "";
  }
  coolantAsk = "flood";
  sCss = 0;
  sMax = 0;
  threadStarts = 1;
  tapLeft = false;
  spindleBlock(["M05"]);
  spindleRunning = false;
  sRpm = 0;
  if (cssOn) {
    block(["G97"]);
    cssOn = false;
  }
  spinRev = false;
  afterOp();
}

function onPartLoading() {
  if (openRefused) return;
  if (!hasOptM("M50") && !hasOptM("M51")) {
    refuse("bar feeder load requested, but neither M50 nor M51 is listed in the machine file's optional M-code list (TC p. 44, p. 48)");
    return;
  }
  var a = properties.Advance;
  note("PART LOAD" + (a > 0 ? " ADVANCE " + (inch ? fn(a) + " IN" : fn(a)) : ""));
  block([hasOptM("M50") ? "M50" : "M51"]);
}

function onPartUnloading() {
  if (openRefused) return;
  if (!hasOptM("M10") || !hasOptM("M11")) {
    refuse("parts catcher unload requested, but M10/M11 are not listed in the machine file's optional M-code list (TC p. 47)");
    return;
  }
  note("PART UNLOAD");
  block(["M10"]);
  block(["M11"]);
}

function onPartTransfer() {
  if (openRefused) return;
  refuse("sub-spindle part transfer is refused - main spindle only in first scope (MT p. 138-151; TT p. 126-137)");
}

function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { endPreamble(); }
function onComment(s) {
  var t = (typeof commentText === "function") ? commentText(s) : s;
  note(t);
}

// -------------------------------------------------------------- dwell
function emitDwell(seconds) {
  if (!has(seconds) || seconds <= 0) {
    refuse("dwell time must be positive (G04 P<ms>; MT p. 30; TT p. 36)");
    return;
  }
  var ms = Math.round(seconds * 1000);
  if (ms < 1) {
    refuse("dwell time under 1 ms (G04 P0)");
    return;
  }
  // G04 P is an integer in milliseconds with no decimal point (MT p. 30; TT p. 36).
  block(["G04", "P" + String(ms)]);
}
function onDwell(seconds) {
  if (openRefused || inCycle) return;
  startPreamble();
  emitDwell(Number(seconds));
}

// ------------------------------------------------------------- motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}
function chainRapid(p) {
  if (!inCycle) return false;
  if (onHole(p)) return true;
  block(["G80"]);
  inCycle = false;
  if (inTapCycle) {
    inTapCycle = false;
    ensureFeedMode(configuredFeedMode);
  }
  return false;
}
function chainCut(p) {
  if (!inCycle) return false;
  if (!onHole(p)) refuse("a cutting move leaves its hole inside a face-cycle group");
  return true;
}

function onRapid() {
  if (openRefused) return;
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (posed(p) || inThread || chainRapid(p)) return;
  var r = radiusOf(p.X, p.Y, "rapid");
  if (r === null) return;
  if (!toolOffsetActive) {
    refuse("rapid move (G00) without an active tool offset (T word) - state a valid tool before moving");
    return;
  }
  var cg = consumeCompForMove(r, p.Z);
  if (cg === null) return;
  atHome = false;
  if (chainOn) {
    chainOn = false;
    ensureFeedMode(configuredFeedMode);
  }
  modalR = r;
  curZ = p.Z;
  block([cg, "G00", xWord(r), zWord(p.Z)]);
}

function onLinear() {
  if (openRefused) return;
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (posed(p) || inThread || chainCut(p)) return;
  var r = radiusOf(p.X, p.Y, "feed move");
  if (r === null) return;
  if (!spindleRunning) {
    refuse("cutting move (G01) with spindle stopped - needs a spindle speed and spindle start before cutting");
    return;
  }
  if (!toolOffsetActive) {
    refuse("cutting move (G01) without an active tool offset (T word) - state a valid tool before cutting");
    return;
  }
  var fw = feedWordForMode(configuredFeedMode, p.FeedRate);
  if (fw === null) return;
  var cg = consumeCompForMove(r, p.Z);
  if (cg === null) return;
  atHome = false;
  if (chainOn) {
    chainOn = false;
  }
  ensureFeedMode(configuredFeedMode);
  modalR = r;
  curZ = p.Z;
  // Never emit G01 corner words (I, K, R, C, A).
  block([cg, "G01", xWord(r), zWord(p.Z), fw]);
}

// G18 ZX-plane arc with I/K incremental radius centre. Never writes R arcs.
function meridianArc(p) {
  var c = p.IJKIncrement || {};
  var yz = p.CircularPlane === "YZ";
  if (yz) {
    refuse("G19 (YZ) arc is refused on a 2-axis Puma lathe - G18 (ZX) is the only arc plane (TC p. 35)");
    return;
  }
  if (!spindleRunning) {
    refuse("arc cut (G02/G03) with spindle stopped - start the spindle before cutting");
    return;
  }
  if (!toolOffsetActive) {
    refuse("arc cut (G02/G03) without an active tool offset (T word) - state a valid tool before cutting");
    return;
  }
  if (!has(c.I) || !has(c.K)) { refuse("arc without I/K centre words"); return; }
  var r0 = radiusOf(p.StartX, p.StartY, "arc start");
  var r1 = radiusOf(p.X, p.Y, "arc end");
  var rc = radiusOf(c.I, orgY, "arc centre");
  if (r0 === null || r1 === null || rc === null) return;

  // Helical check: any Y movement on an XZ arc is helical and refused.
  if (Math.abs((p.Y || 0) - (p.StartY || 0)) > EPS) {
    refuse("helical arc is refused on a 2-axis Puma lathe");
    return;
  }

  var ir = r0 - rc, iz = p.StartZ - c.K;
  var er = r1 - rc, ez = p.Z - c.K;
  var rad0 = Math.sqrt(ir * ir + iz * iz);
  var rad1 = Math.sqrt(er * er + ez * ez);
  if (!(rad0 > EPS) || !(rad1 > EPS)) {
    refuse("degenerate zero-radius arc");
    return;
  }
  // Start and end radii must agree to the output resolution.
  if (Math.abs(rad0 - rad1) > resMm + 1e-6) {
    refuse("arc start and end radii disagree by " + fixed(Math.abs(rad0 - rad1), 4) + " mm (exceeds output resolution " + resMm + " mm)");
    return;
  }

  if (compPending) {
    refuse("cannot engage or cancel nose compensation (" + compPending + ") on a circular arc (G02/G03) - apply on a linear move");
    compPending = "";
    return;
  }
  // Sweep angle in (Z, X_radius) plane: refuse full circles, arcs whose formatted
  // endpoints coincide, and arcs > 180 deg.
  var sameRaw = Math.abs(r1 - r0) <= 1e-9 && Math.abs(p.Z - p.StartZ) <= 1e-9;
  if (sameRaw) {
    refuse("full-circle arc in one block is refused - split into arcs of at most 180 degrees");
    return;
  }
  if (xWord(r1) === xWord(r0) && zWord(p.Z) === zWord(p.StartZ)) {
    refuse("arc endpoints coincide after rounding to output resolution - refused as degenerate full-circle risk");
    return;
  }
  var cw = p.CircularDirection === "CW";
  // In G18 (+Z right, +X up, viewed from +Y), CCW increases atan2(X, Z) and CW decreases it.
  var a0 = Math.atan2(ir, iz);
  var a1 = Math.atan2(er, ez);
  var sweep = cw ? (a0 - a1) : (a1 - a0);
  while (sweep <= 0) sweep += 2 * Math.PI;
  while (sweep > 2 * Math.PI) sweep -= 2 * Math.PI;
  if (sweep > Math.PI + 1e-4) {
    refuse("arc sweep (" + (sweep * 180 / Math.PI).toFixed(1) + " deg) exceeds 180 degrees in one block - split into arcs of at most 180 degrees");
    return;
  }

  var fw = feedWordForMode(configuredFeedMode, p.FeedRate);
  if (fw === null) return;

  atHome = false;
  if (chainOn) chainOn = false;
  ensureFeedMode(configuredFeedMode);
  modalR = r1;
  curZ = p.Z;
  block([
    cw ? "G02" : "G03",
    xWord(r1), zWord(p.Z),
    "I" + fu(rc - r0), "K" + fu(c.K - p.StartZ),
    fw
  ]);
}

function checkThreadLimits(leadMm) {
  if (!spindleRunning) {
    refuse("threading with spindle stopped - start the spindle before threading");
    return false;
  }
  if (cssOn) {
    refuse("threading in G96 (CSS) is refused - use G97 constant rpm (TC p. 53; MT p. 60)");
    return false;
  }
  if (!(sRpm > 0)) {
    refuse("threading needs a positive spindle speed (G97 S)");
    return false;
  }
  // MT p. 60; TT p. 42: F x S must not exceed 4800 (mm/min equivalent).
  if (leadMm * sRpm > 4800 + 1e-6) {
    refuse("thread F x S (" + (leadMm * sRpm).toFixed(1) + ") exceeds 4800 limit (MT p. 60; TT p. 42)");
    return false;
  }
  return true;
}

function threadHalfTurn(p) {
  var c = p.IJKIncrement || {};
  if (!has(c.I) || !has(c.J)) { refuse("G17 (XY) arc is refused on a 2-axis Puma lathe (TC p. 35)"); return; }
  var ok = Math.abs(c.I - orgX) <= EPS && Math.abs(c.J - orgY) <= EPS;
  var ax = p.StartX - c.I, ay = p.StartY - c.J, bx = p.X - c.I, by = p.Y - c.J;
  var rho0 = Math.sqrt(ax * ax + ay * ay);
  var rho1 = Math.sqrt(bx * bx + by * by);
  ok = ok && Math.abs(ax * by - ay * bx) <= 0.002 * Math.max(rho0, rho1, 1) && ax * bx + ay * by < 0;
  if (!ok) {
    var dzHelix = Math.abs((p.Z || 0) - (p.StartZ || 0));
    if (dzHelix > EPS) refuse("helical XY arc is refused on a 2-axis Puma lathe");
    else refuse("G17 (XY) arc is refused on a 2-axis Puma lathe - G18 (ZX) is the only arc plane (TC p. 35)");
    return;
  }
  var dz = Math.abs(p.Z - p.StartZ);
  var lead = 2 * dz;
  if (!(lead > 0)) { refuse("G17 (XY) arc with no Z lead is refused on a 2-axis Puma lathe (TC p. 35)"); return; }
  if (!checkThreadLimits(lead)) return;
  if (g76Wanted() && !threadSeen) {
    refuse("G76 threading cycle chosen but stream carries no thread cycle record");
    return;
  }
  var cw = p.CircularDirection === "CW";
  if (cw === spinRev) {
    refuse("thread half-turn disagrees with spindle direction (" + (spinRev ? "M04" : "M03") + ")");
    return;
  }
  if (!toolOffsetActive) {
    refuse("threading (G32) without an active tool offset (T word) - state a valid tool before cutting");
    return;
  }
  if (compOn || compPending) {
    refuse("nose compensation (" + (compG || compPending) + ") must be cancelled with G40 before G32 threading (TC p. 26)");
    return;
  }
  if (Math.abs(rho0 - rho1) > EPS) {
    refuse("chip-break dip inside G32 is not enabled on this Puma post");
    return;
  }
  atHome = false;
  ensureFeedMode("G99");
  chainOn = true;
  curZ = p.Z;
  block(["G32", zWord(p.Z), "F" + fl(lead)]);
}

function onCircular() {
  if (openRefused) return;
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (posed(p) || inThread || chainCut(p)) return;
  if (p.CircularPlane === "XZ" || p.CircularPlane === "YZ") meridianArc(p);
  else threadHalfTurn(p);
}

// --------------------------------------------------- G76 & G92 cycles
function g76Wanted() { return typeof postOptions !== "undefined" && postOptions.Threading === "G76"; }

function threadRecordWhy(p, r0, r1, cycleName, allowId) {
  var nums = [p.Lead, p.ThreadHeight, p.FirstDepth, p.MinimumDepth, p.FinishAllowance,
    p.InfeedAngle, p.SpringPasses, p.PullOut, p.MajorDiameter, p.MinorDiameter, p.Z, p.EndZ];
  for (var i = 0; i < nums.length; i++) if (!has(nums[i])) return "the thread record is missing a number";
  if (!(p.Lead > 0)) return "no lead";
  if (!(p.ThreadHeight > 0)) return "no thread height";
  if (Math.abs(p.MajorDiameter - p.MinorDiameter - 2 * p.ThreadHeight) > 5 * EPS) return "the diameters and the thread height disagree";
  if (p.Alternating === true) return "alternating flank infeed is not a " + cycleName + " cycle";
  if (p.RepeatEachDepth === true) return "repeat each roughing depth is not a " + cycleName + " cycle";
  if (p.ChipBreakDips === true) return "chip-break dips are not a " + cycleName + " cycle";
  if (!(p.FirstDepth > 0 && p.FirstDepth <= p.ThreadHeight + EPS)) return "first-pass depth outside the thread height";
  if (!(p.MinimumDepth > 0 && p.MinimumDepth <= p.ThreadHeight + EPS)) return "minimum depth outside the thread height";
  if (!(p.FinishAllowance >= 0 && p.FinishAllowance < p.ThreadHeight)) return "finish allowance outside the thread height";
  if (!(p.SpringPasses >= 0 && p.SpringPasses <= 98 && Math.round(p.SpringPasses) === p.SpringPasses)) return "spring passes outside 0..98";
  if (!(p.MinorDiameter < p.MajorDiameter)) return allowId ? "minor diameter is not less than major diameter" : "not an external thread";
  if (!(r0 * r1 > 0)) return "start and end stand on different sides of the axis";
  if (!(Math.abs(p.EndZ - p.Z) > EPS)) return "no thread length";
  var isOd = Math.abs(r1) < Math.abs(r0);
  var isId = allowId && Math.abs(r1) > Math.abs(r0);
  if (!isOd && !isId) {
    return allowId ? "thread start and end have the same radial distance" : "not an external thread";
  }
  if (isOd) {
    if (Math.abs(2 * Math.abs(r1) - p.MinorDiameter) > 3 * EPS) return "the end point does not stand on the minor diameter"; // #8548 / #5565: end radius and diameter round apart by 1 um
    if (!(Math.abs(r0) > p.MajorDiameter / 2)) return "the start point stands inside the crest";
  } else {
    if (Math.abs(2 * Math.abs(r1) - p.MajorDiameter) > 3 * EPS) return "the end point does not stand on the major diameter"; // #8548 / #5565: end radius and diameter round apart by 1 um
    if (!(Math.abs(r0) < p.MinorDiameter / 2)) return "the start point stands outside the minor diameter clearance";
  }
  if (p.Hand !== "right" && p.Hand !== "left") return "the thread record states no hand";
  var rev = (p.Hand === "right") === (p.EndZ > p.Z);
  if (rev !== spinRev) {
    return "thread hand disagrees with spindle direction (" + (spinRev ? "M04" : "M03") + ")";
  }
  if (p.StartInAir !== true) {
    return "the start point is above material (" + cycleName + " rapids to pass depth at start Z)";
  }
  return null;
}

function g76Why(p, r0, r1) {
  var shared = threadRecordWhy(p, r0, r1, "G76", false);
  if (shared) return shared;
  if (p.FinishAllowance >= p.ThreadHeight - EPS) return "a one-pass thread is not a G76 cycle";
  if ([0, 29, 30, 55, 60, 80].indexOf(Math.round(p.InfeedAngle)) < 0 || Math.abs(p.InfeedAngle - Math.round(p.InfeedAngle)) > 1e-6) {
    return "infeed angle " + p.InfeedAngle + " is not a G76 tool angle (0, 29, 30, 55, 60, 80)";
  }
  var r = Math.round(10 * p.PullOut / p.Lead);
  if (!(p.PullOut >= 0) || r > 99 || Math.abs(r * p.Lead / 10 - p.PullOut) > EPS) return "pull-out is not 0..9.9 leads in tenths";
  if (incr(p.MinimumDepth) < 1 || incr(p.ThreadHeight) < 1 || incr(p.FirstDepth) < 1) return "a depth under the least input increment";
  return null;
}

function g76Allowance(p) {
  var target = p.ThreadHeight - p.FinishAllowance;
  var prev = 0, N = 0, n, a;
  for (n = 1; n <= 1000; n++) {
    a = Math.max(p.FirstDepth * Math.sqrt(n), prev + p.MinimumDepth);
    if (a >= target - EPS) { N = n; break; }
    prev = a;
  }
  if (N === 0) return "the rough ladder takes over 1000 passes";
  var dd = incr(p.FirstDepth), dmin = incr(p.MinimumDepth), k = incr(p.ThreadHeight), f = incr(p.FinishAllowance);
  var lo = 0, hi = 0;
  prev = 0;
  for (n = 1; n <= N; n++) {
    a = Math.max(dd * Math.sqrt(n), prev + dmin);
    lo = prev; hi = a; prev = a;
  }
  var bottom = Math.floor(lo + 1e-6) + 1, top = Math.floor(hi + 1e-6);
  var t = Math.min(Math.max(k - f, bottom), top);
  var d = k - t;
  if (bottom > top || d < 0 || Math.abs(d - f) > 1) {
    return "rounded words Q" + dd + " Q" + dmin + " P" + k + " cannot match finish allowance " + f;
  }
  return d;
}

function emitMultiStartG92(p, r0, r1, starts) {
  var shared = threadRecordWhy(p, r0, r1, "G92", true);
  if (shared) {
    refuse("multi-start G92 thread refused - " + shared);
    return;
  }
  if (p.PullOut > EPS || p.PullOut < 0) {
    refuse("multi-start G92 thread refused - pull-out chamfer (" + p.PullOut + ") is not programmable on G92 (Parameter 5130)");
    return;
  }
  var sign = r0 < 0 ? -1 : 1;
  var isOd = Math.abs(r1) < Math.abs(r0);
  var crestR = p.MajorDiameter / 2;
  var minorR = p.MinorDiameter / 2;
  var target = p.ThreadHeight - p.FinishAllowance;
  var depths = [];
  var prev = 0;
  var reached = false;
  for (var n = 1; n <= 1000; n++) {
    var a = Math.max(p.FirstDepth * Math.sqrt(n), prev + p.MinimumDepth);
    if (a >= target - EPS) { depths.push(target); reached = true; break; }
    depths.push(a);
    prev = a;
  }
  if (!reached) {
    refuse("multi-start G92 rough ladder exceeds 1000 passes");
    return;
  }
  if (p.FinishAllowance > EPS) depths.push(p.ThreadHeight);
  for (var sp = 0; sp < Math.round(p.SpringPasses || 0); sp++) depths.push(p.ThreadHeight);

  if (compOn || compPending) {
    refuse("nose compensation (" + (compG || compPending) + ") must be cancelled with G40 before multi-start G92 threading (TC p. 26)");
    return;
  }
  atHome = false;
  ensureFeedMode("G99");
  chainOn = false;
  for (var s = 0; s < starts; s++) {
    var qAngle = Math.round((s * 360000) / starts);
    block(["G00", xWord(r0), zWord(p.Z)]);
    for (var i = 0; i < depths.length; i++) {
      var passR = isOd ? (sign * (crestR - depths[i])) : (sign * (minorR + depths[i]));
      // Q start angle in 0.001 deg, integer, no decimal point, one-shot (MT p. 90; TT p. 72).
      block(["G92", xWord(passR), zWord(p.EndZ), "F" + fl(p.Lead), "Q" + String(qAngle)]);
    }
  }
  modalR = r1;
  curZ = p.EndZ;
  inThread = true;
}

function onThreadCycle() {
  if (openRefused) return;
  threadSeen = true;
  startPreamble();
  var p = properties;
  if (posed(p)) return;
  if (!checkThreadLimits(p.Lead)) return;
  if (!toolOffsetActive) {
    refuse("thread cycle without an active tool offset (T word) - state a valid tool before cutting");
    return;
  }
  if (compOn || compPending) {
    refuse("nose compensation (" + (compG || compPending) + ") must be cancelled with G40 before threading (TC p. 26)");
    return;
  }

  var starts = threadStarts > 1 ? threadStarts : 1;
  if (starts > 1) {
    if (g76Wanted()) {
      refuse("multi-start G76 is refused - two-block G76 has no Q start angle (MT p. 90; TT p. 72); use G92 with Q start angle");
      inThread = true;
      return;
    }
    var r0m = radiusOf(p.X, p.Y, "thread cycle start");
    var r1m = radiusOf(p.EndX, p.EndY, "thread cycle end");
    if (r0m === null || r1m === null) return;
    emitMultiStartG92(p, r0m, r1m, starts);
    return;
  }

  if (!g76Wanted()) return;
  var r0 = radiusOf(p.X, p.Y, "thread cycle start");
  var r1 = radiusOf(p.EndX, p.EndY, "thread cycle end");
  if (r0 === null || r1 === null) return;
  var why = g76Why(p, r0, r1);
  if (why) { refuse("G76 threading cycle refused - " + why); return; }
  var d = g76Allowance(p);
  if (typeof d === "string") { refuse("G76 threading cycle refused - " + d); return; }
  var m = Math.round(p.SpringPasses) + 1;
  var r = Math.round(10 * p.PullOut / p.Lead);
  atHome = false;
  ensureFeedMode("G99");
  chainOn = false;
  modalR = r1;
  curZ = p.EndZ;
  block(["G00", xWord(r0), zWord(p.Z)]);
  // Two-block G76: first-block Q and R, second-block P and Q are all integers
  // in the least input increment with NO decimal point (TC p. 51-52; MT p. 79; TT p. 61).
  block(["G76", "P" + pad2(m) + pad2(r) + pad2(Math.round(p.InfeedAngle)), "Q" + incrStr(p.MinimumDepth), "R" + String(d)]);
  block(["G76", xWord(r1), zWord(p.EndZ), "P" + incrStr(p.ThreadHeight), "Q" + incrStr(p.FirstDepth), "F" + fl(p.Lead)]);
  inThread = true;
}
function onThreadCycleEnd() {
  inThread = false;
  threadSeen = false;
  if (!openRefused && sectionOpen) ensureFeedMode(configuredFeedMode);
}

// ------------------------------------------------------- canned cycles
function seatForCycle(p, r) {
  var cp = (typeof currentPosition !== "undefined") ? currentPosition : {};
  var known = seatKnown && has(cp.X) && has(cp.Y) && has(cp.Z);
  var onAxis = known && Math.abs(cp.X - orgX) <= EPS && Math.abs(cp.Y - orgY) <= EPS;
  if (!has(p.R)) {
    if (onAxis) return { ok: true, initZ: cp.Z };
    refuse("a face cycle with no R level starts off the spindle axis - the post cannot seat it");
    return { ok: false, initZ: 0 };
  }
  if (!known) {
    refuse("a face cycle is its section's first motion - approach the hole on centre first");
    return { ok: false, initZ: 0 };
  }
  if (!(has(p.Z) && p.Z < p.R - EPS)) {
    refuse("a face cycle whose bottom is not below its R level");
    return { ok: false, initZ: 0 };
  }
  var zNow = inCycle ? curZ : cp.Z;
  if (inCycle) {
    block(["G80"]);
    inCycle = false;
    if (inTapCycle) { inTapCycle = false; ensureFeedMode(configuredFeedMode); }
  }
  if (zNow < p.R - EPS) {
    block(["G00", zWord(p.R)]);
    zNow = p.R;
  }
  if (!onAxis) {
    block(["G00", xWord(r)]);
  }
  modalR = r;
  curZ = zNow;
  return { ok: true, initZ: zNow };
}

function onCycle() {
  if (openRefused) return;
  startPreamble();
  var p = properties;
  chainOn = false;
  var r = radiusOf(p.X, p.Y, "cycle");
  if (r === null) return;
  if (Math.abs(r) > EPS) {
    refuse("drilling cycle off the spindle axis - a 2-axis Puma lathe drills on centre only");
    return;
  }
  if (p.CycleType === "BORE" || p.CycleType === "REAM" || p.CycleType === "BACKBORE") {
    refuse("canned cycle " + p.CycleType + " (G85/back-bore) is not supported in the first scope of the Puma lathe post (MT p. 115)");
    return;
  }
  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    refuse("canned cycle has no feed rate");
    return;
  }
  if (!spindleRunning) {
    refuse("canned cycle with spindle stopped - start the spindle before cutting");
    return;
  }
  if (!toolOffsetActive) {
    refuse("canned cycle without an active tool offset (T word) - state a valid tool before cutting");
    return;
  }
  if (compOn || compPending) {
    refuse("nose compensation (G41/G42) must be cancelled before canned cycle G83/G84");
    return;
  }

  var isTap = p.CycleType === "TAP";
  if (isTap) {
    if (!rigidTapOk) {
      refuse("tapping is refused because the machine file does not state the rigid tap option (M29; MT p. 116; TT p. 99)");
      return;
    }
    if (tapLeft || spinRev) {
      refuse("left-hand tapping is refused on the Puma lathe post (MT p. 116-117; TT p. 97)");
      return;
    }
    if (cssOn) {
      refuse("rigid tap (M29/G84) in G96 (CSS) is refused - alarm 2095 (MT p. 116, p. 191)");
      return;
    }
    if (!(sRpm > 0)) {
      refuse("rigid tap needs a positive spindle speed (G97 S)");
      return;
    }
    var tapFw = feedWordForMode("G98", p.FeedRate);
    if (tapFw === null) return;
    if (!tapPitchHolds(p.FeedRate, tapFw)) return;
    var seatedTap = seatForCycle(p, r);
    if (!seatedTap.ok) return;
    atHome = false;
    // Rigid tap requires G97 and G98 (feed per minute), M29 S alone, then G84, then G80 (MT p. 116; TT p. 99).
    ensureFeedMode("G98");
    block(["M29", "S" + ff(sRpm)]);
    var tapWords = ["G84", zWord(p.Z)];
    if (has(p.R)) tapWords.push("R" + fu(p.R - seatedTap.initZ));
    tapWords.push(tapFw);
    block(tapWords);
    cycX = p.X; cycY = p.Y; cycR = has(p.R) ? Number(p.R) : Infinity;
    seatKnown = true;
    inCycle = true;
    inTapCycle = true;
    return;
  }

  // Axial drilling: G83 without Q for plain drill, G83 with integer Q for peck drill.
  if (cssOn) {
    refuse("axial drilling in G96 (CSS) is refused - use G97 constant rpm (TC p. 11; MT p. 36)");
    return;
  }
  var isPeck = p.CycleType === "PECK" || p.CycleType === "DEEP";
  var qCounts = 0;
  if (isPeck) {
    var peckMode = String(opt("g83PeckMode", "unset"));
    if (peckMode !== "high-speed" && peckMode !== "full-retract") {
      refuse("peck drill (G83 Q) is refused because the machine file does not state g83PeckMode (Parameter 5101/5102 RTR: high-speed or full-retract; MT p. 112; TT p. 95)");
      return;
    }
    if (p.CycleType === "DEEP" && peckMode === "high-speed") {
      refuse("DEEP full-retract peck drill is refused when g83PeckMode is high-speed (RTR = 0) - set g83PeckMode to full-retract (MT p. 112)");
      return;
    }
    if (!(has(p.Q) && p.Q > 0)) {
      refuse("peck drill with zero or negative peck (Q) is refused");
      return;
    }
    qCounts = incr(p.Q);
    if (qCounts < 1) {
      refuse("peck drill Q (" + p.Q + " mm) rounds to 0 least input increments (Q0)");
      return;
    }
  }
  var drillFw = feedWordForMode("G99", p.FeedRate);
  if (drillFw === null) return;
  var seated = seatForCycle(p, r);
  if (!seated.ok) return;
  atHome = false;
  ensureFeedMode("G99");
  var ms = has(p.P) ? Math.round(p.P * 1000) : 0;
  var words = ["G83", zWord(p.Z)];
  if (has(p.R)) words.push("R" + fu(p.R - seated.initZ));
  if (isPeck) words.push("Q" + String(qCounts));
  if (ms > 0) words.push("P" + String(ms));
  words.push(drillFw);
  block(words);
  cycX = p.X; cycY = p.Y; cycR = has(p.R) ? Number(p.R) : Infinity;
  seatKnown = true;
  inCycle = true;
}

// ------------------------------------------------------------ footer
function onClose() {
  if (openRefused) return;
  endPreamble();
  if (linesWritten() !== homedAt) {
    writeRefReturn();
  }
  block(["M30"]);
  writeln("%");
}
