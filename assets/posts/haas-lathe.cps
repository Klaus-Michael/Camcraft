// Haas 2-axis LATHE post (classic and Next Generation Control / NGC) (#6330).
// Built as a Haas dialect layer on top of CamCraft's Fanuc lathe post
// (fanuc-lathe.cps): Fanuc lathe G-code system A (G18 ZX, diameter X,
// G96/G97/G50 spindle control, G98/G99 feed modes, Txxyy tool/offset)
// with Haas-specific framing, safe start, decimal-point rules, single-M
// per block, M88/M89 coolant discipline, G81-G89/G74 cycles, and one-block
// Haas G76 threading.
//
// Provenance: original clean-room work from public RS-274 / ISO 6983
// conventions and the published Haas lathe manuals (behavior only; no
// vendor post text or manual text copied):
//  - Haas Lathe Operator's Manual (classic control), publication 96-8700,
//    revision Y, December 2009 (OM).
//  - Haas Lathe Programming Workbook, January 2005 (WB).
//  - Haas IPS Lathe Document, ES0609 revision D (IPS).
//  - Haas Lathe Operator's Manual, Next Generation Control, 2025 (NGC).
// The hook contract is the one assets/posts/AGENTS.md states.
description = "Haas lathe (classic and NGC: G18 ZX, diameter X, G96/G97/G50, G99, G81/G82/G83/G84/G85/G74, G32 or one-block G76 threading)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 2; // turning (bit 2)
coolantModes = true;
afterModes = true;
threadHands = true;
workOffsetIndex = true;
workOffsetMax = 105; // G54-G59 (1-6), G154 P1-P99 (7-105); classic requires software v5.02+ for >6
programUnits = "mm inch";
endUnits = "note"; // G20/G21 check Setting 9 and alarm on mismatch; note once when asked to switch

// Explain G-code (#1399): Haas lathe word meanings where mill defaults differ.
explains = "paren";
commentMax = 60;
explainBlockMax = 80;
explainWords = {
  G98: "FEED PER MINUTE",
  G99: "FEED PER REVOLUTION",
  G50: { said: "SPINDLE SPEED LIMIT", takes: "S" },
  G172: "DIAMETER MODE",
  M23: "THREAD CHAMFER ON",
  M24: "THREAD CHAMFER OFF",
  M88: "HIGH PRESSURE COOLANT ON",
  M89: "HIGH PRESSURE COOLANT OFF"
};
explainTool = "station-offset";

// Live tooling, C-axis, Y-axis, secondary spindle, left-hand tapping, and
// continuous threading dips are NOT declared here; the engine and script
// refuse them by name until a later issue specifies them (#6330).

declaredOptions = {
  control: {
    type: "enum",
    title: "Control generation",
    group: "Behavior",
    description: "Haas lathe control variant: from machine file, NGC (Next Generation Control), or Classic (pre-NGC)",
    choices: [
      { id: "machine", title: "From machine" },
      { id: "ngc", title: "NGC (Next Generation Control)" },
      { id: "classic", title: "Classic (pre-NGC)" }
    ],
    default: "machine"
  },
  programNumberDigits: {
    type: "enum",
    title: "Program number digits",
    group: "Format",
    description: "Number of digits in the O word: 5 digits (default, NGC and newer classic) or 4 digits (older classic)",
    choices: [
      { id: "5", title: "5 digits (O00001-O99999)" },
      { id: "4", title: "4 digits (O0001-O9999)" }
    ],
    default: "5"
  },
  safeRetract: {
    type: "enum",
    title: "Safe retract method",
    group: "Behavior",
    description: "Home move before tool change and at program end",
    choices: [
      { id: "G28", title: "G28 U0 / G28 W0" },
      { id: "G53", title: "G53 G00 X0. / G53 G00 Z0." }
    ],
    default: "G28"
  },
  feedMode: {
    type: "enum",
    title: "Feed mode",
    group: "Behavior",
    description: "Section feed mode: G99 (feed per revolution, default) or G98 (feed per minute)",
    choices: [
      { id: "G99", title: "G99 feed per revolution" },
      { id: "G98", title: "G98 feed per minute" }
    ],
    default: "G99"
  },
  setting9Units: {
    type: "enum",
    title: "Setting 9 (control units)",
    group: "Machine settings",
    description: "Expected Setting 9 unit on the control; auto matches the document unit, unstated refuses",
    choices: [
      { id: "auto", title: "Match document units" },
      { id: "mm", title: "Metric (G21)" },
      { id: "inch", title: "Inch (G20)" },
      { id: "unstated", title: "Unstated (refuse)" }
    ],
    default: "auto"
  },
  setting33Mode: {
    type: "enum",
    title: "Setting 33 (coordinate system)",
    group: "Machine settings",
    description: "Control coordinate mode (Setting 33); only FANUC mode is supported",
    choices: [
      { id: "fanuc", title: "FANUC" },
      { id: "yasnac", title: "YASNAC (refuse)" }
    ],
    default: "fanuc"
  },
  setting285Mode: {
    type: "enum",
    title: "Setting 285 (NGC X mode)",
    group: "Machine settings",
    description: "NGC Setting 285 radius/diameter X mode; radius mode requires G172",
    choices: [
      { id: "diameter", title: "Diameter" },
      { id: "radius", title: "Radius" }
    ],
    default: "diameter"
  },
  ngcDiameterCode: {
    type: "boolean",
    title: "Write G172 on NGC",
    group: "Machine settings",
    description: "Write G172 in each NGC safe start line to force diameter X programming",
    default: true
  },
  classicExtendedOffsets: {
    type: "boolean",
    title: "Classic software v5.02+ (G154)",
    group: "Machine settings",
    description: "Enable G154 P1-P99 work offsets (7-105) on the classic control (requires software v5.02 or later)",
    default: false
  },
  rigidTapping: {
    type: "boolean",
    title: "Rigid tapping option",
    group: "Machine settings",
    description: "Machine has the Haas rigid tapping option for G84; without it, tapping is refused",
    default: false
  },
  turretStations: {
    type: "integer",
    title: "Turret station capacity",
    group: "Machine settings",
    description: "Maximum turret station number (0 uses the machine file's max_tool_number, or 50 when unstated)",
    min: 0,
    max: 50,
    default: 0
  },
  peckDrillCycle: {
    type: "enum",
    title: "Peck drill cycle",
    group: "Cycles",
    description: "Cycle for on-axis peck drilling: G83 with Q peck or G74 centre-line peck with K",
    choices: [
      { id: "G83", title: "G83 peck drill (Q)" },
      { id: "G74", title: "G74 centre-line peck (K)" }
    ],
    default: "G83"
  },
  threadExitChamfer: {
    type: "enum",
    title: "Thread exit chamfer",
    group: "Cycles",
    description: "Thread exit chamfer mode written before G76 (M23 on, M24 off, or none)",
    choices: [
      { id: "M23", title: "M23 chamfer on" },
      { id: "M24", title: "M24 chamfer off" },
      { id: "none", title: "Omit M23/M24" }
    ],
    default: "M23"
  },
  g76InfeedMethod: {
    type: "enum",
    title: "G76 infeed method",
    group: "Cycles",
    description: "Haas one-block G76 P word (P1/P2 constant cut amount, P3/P4 constant depth; P1/P3 single flank, P2/P4 alternating)",
    choices: [
      { id: "P1", title: "P1 (single flank, constant amount)" },
      { id: "P2", title: "P2 (alternating flank, constant amount)" },
      { id: "P3", title: "P3 (single flank, constant depth)" },
      { id: "P4", title: "P4 (alternating flank, constant depth)" }
    ],
    default: "P1"
  },
  dncMode: {
    type: "boolean",
    title: "DNC transfer mode",
    group: "Behavior",
    description: "Program runs over DNC (G70-G73 stock removal cycles are refused)",
    default: false
  },
  maxBlockLength: {
    type: "integer",
    title: "Maximum block length",
    group: "Format",
    description: "Refuse any NC block longer than this character limit (0 uses 255)",
    min: 0,
    max: 512,
    default: 0
  }
};

// ---------------------------------------------------------------- state
var wcsWord = "G54";
var wcsIndex = 1;
var sRpm = 0;
var sCss = 0;
var sMax = 0;
var clampS = 0;
var cssOn = false;
var spindleWait = false;
var toolWait = false;
var tNo = 0;
var tOff = 0;              // tool offset number (defaults to tNo)
var lastTNo = 0;           // last posted station, to know when turret indexes
var inCycle = false;
var cycleOneShot = false;  // G74 is group 00 one-shot (no G80 needed)
var cycX = 0, cycY = 0, cycR = 0;
var seatKnown = false;
var sectionOpen = false;
var coolant = "";
var hpcOn = false;         // M88 high pressure coolant active (must M89 before turret index)
var coolantAsk = "flood";
var afterAsk = "";
var homedAt = -1;
var coolantOp = "";
var orgX = 0, orgY = 0, orgZ = 0;
var clampDone = false;
var inThread = false;
var threadSeen = false;
var modalR = 0;
var lastR = null;          // last posted radius (origin-relative, mm)
var lastZ = null;          // last posted Z (world mm)
var spinRev = false;
var tapLeft = false;
var liveAsk = false;
var secondaryAsk = false;
var stockRemovalAsk = "";
var compG = "";            // pending G41/G42/G40 for next G00/G01
var compOn = false;        // nose compensation currently engaged
var compRadius = 0;        // nose radius (mm) for 2*R departure check
var refused = {};
var EPS = 0.0005;
var inch = false;
var activeFeedMode = "G99";
var endUnitsNoted = false;

// ------------------------------------------------------------ options
function opt(name, def) {
  if (typeof postOptions !== "undefined" && postOptions && postOptions[name] !== undefined && postOptions[name] !== null) {
    return postOptions[name];
  }
  return def;
}
function isClassic() {
  var c = String(opt("control", "machine"));
  if (c === "machine") return typeof machine !== "undefined" && machine && machine.haasControl === "classic";
  return c === "classic";
}
function controlCheck() {
  var c = (typeof postOptions !== "undefined" && postOptions) ? postOptions.control : undefined;
  if (c === undefined || c === null || c === "machine") return;
  if (c !== "ngc" && c !== "classic") {
    throw new Error("post option control '" + c + "' is not a Haas control generation; expected machine, ngc or classic");
  }
}
function hasRigidTapping() {
  if (opt("rigidTapping", false) === true) return true;
  if (typeof machine !== "undefined" && machine && machine.rigidTappingStated === true) return true;
  return false;
}
function turretLimit() {
  var o = Number(opt("turretStations", 0));
  if (o > 0) return Math.floor(o);
  if (typeof machine !== "undefined" && machine && Number(machine.toolNumberMax) > 0) {
    return Math.floor(Number(machine.toolNumberMax));
  }
  return 50;
}
function blockLimit() {
  var n = Number(opt("maxBlockLength", 0));
  return n > 0 ? Math.floor(n) : 255;
}

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function pad2(n) { n = Math.round(Number(n) || 0); return n < 10 ? "0" + n : String(n); }
function len(v) { return inch ? Number(v) / 25.4 : Number(v); }
function fixed(v, dp) {
  if (!has(v)) return "0";
  var s = Number(v).toFixed(dp);
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// Every length, feed, arc and dwell word carries its decimal point so
// Setting 162 and Setting 77 cannot alter how the control reads the value.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) { return has(v) ? fixed(len(v), inch ? 4 : 3) : "0"; }
function fu(v) { return pt(fn(v)); }
function fr(v) { return pt(has(v) ? fixed(len(v), 4) : "0"); }
function fm(v) { return pt(has(v) ? fixed(len(v), inch ? 4 : 3) : "0"); }
function fl(v) { return pt(has(v) ? fixed(len(v), inch ? 6 : 4) : "0"); }
function fsec(s) { return pt(has(s) ? fixed(Number(s), 3) : "0"); }
function ff(v) { return has(v) && v > 0 ? String(Math.round(v)) : "0"; }

function msg(s) { if (typeof message === "function") message(s); else writeln("(" + clean(s) + ")"); }
function refuse(why) {
  if (!refused[why]) { refused[why] = true; msg(why); }
  return null;
}

function block(words) {
  var a = [];
  var mCount = 0;
  for (var i = 0; i < words.length; i++) {
    var w = words[i];
    if (w !== "" && w !== null && w !== undefined) {
      var s = String(w);
      if (/^M\d+/i.test(s)) mCount += 1;
      a.push(s);
    }
  }
  if (a.length === 0) return;
  if (mCount > 1) {
    refuse("more than one M code in a single block (" + a.join(" ") + ") - Haas allows one M code per block");
    return;
  }
  var line = a.join(" ");
  var lim = blockLimit();
  if (line.length > lim) {
    refuse("NC block length " + line.length + " exceeds maximum block length " + lim);
    return;
  }
  var c = explain(a);
  if (c && line.length + 1 + c.length <= Math.min(explainBlockMax, lim)) line += " " + c;
  writeln(line);
}

function radiusOf(x, y, what) {
  var dx = has(x) ? x - orgX : 0;
  var dy = has(y) ? y - orgY : 0;
  if (Math.abs(dx) <= EPS) return dy;
  if (Math.abs(dy) <= EPS) return dx;
  return refuse(what + " off the spindle axis meridian (both X and Y move) - milling work or Y-axis work is not supported on this 2-axis lathe post");
}
function xWord(r) { return has(r) ? "X" + fu(2 * r) : ""; }
function zWord(z) { return has(z) ? "Z" + fu(z - orgZ) : ""; }
function feedWord(f) {
  if (!has(f) || f <= 0) return "";
  if (activeFeedMode === "G98") {
    var wm = fm(f);
    if (Number(wm) === 0) { refuse("feed per minute under the program's least increment (F0)"); return ""; }
    return "F" + wm;
  }
  if (!(sRpm > 0)) { refuse("feed per revolution needs a spindle speed - none stated"); return ""; }
  var w = fr(f / sRpm);
  if (Number(w) === 0) { refuse("feed per revolution under the program's least increment (F0) - refused, never posted as no feed"); return ""; }
  return "F" + w;
}
function ensureFeedMode(mode) {
  if (activeFeedMode !== mode) {
    block([mode]);
    activeFeedMode = mode;
  }
}
function posed(p) {
  if (has(p.A) || has(p.B) || has(p.C)) {
    refuse("posed move (A/B/C words) on a 2-axis Haas lathe - C-axis, Y-axis and secondary spindle work are not supported");
    return true;
  }
  return false;
}

// ------------------------------------------------------------ coolant
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "high-pressure", "through-spindle", "through-tool"];
function coolantWho() { return coolantOp ? "operation " + coolantOp + ": " : ""; }
function normCoolant(c) {
  return String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
}
function padMCode(code) {
  var m = /^M(\d+)$/i.exec(String(code || "").trim());
  if (!m) return String(code || "").trim();
  var n = Number(m[1]);
  return n < 10 ? "M0" + n : "M" + n;
}
function coolantCode() {
  var cs = (typeof machine !== "undefined" && machine && machine.coolants) || [];
  var other = "", floodNamed = false;
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = normCoolant(c);
    if (name === "flood") { if (code) return padMCode(code); floodNamed = true; continue; }
    if (code && !other && COOLANT_KINDS.indexOf(name) < 0) other = padMCode(code);
  }
  if (other || floodNamed) return other;
  if (cs.length > 0) msg(coolantWho() + "the machine states no flood coolant code - pick another coolant for the operation (Off cuts dry) or add a Flood entry to the machine");
  return "";
}
function coolantFor(ask) {
  if (ask === "off") return "";
  if (!ask || ask === "flood") return coolantCode();
  if (ask === "through-tool" || ask === "through-spindle") {
    msg(coolantWho() + "through-tool coolant is not supported on a Haas turret lathe - pick flood, high-pressure, air, or off");
    return "";
  }
  var want = ask === "mist" ? ["mist"]
    : (ask === "air" ? ["air", "air-blast"]
    : (ask === "high-pressure" ? ["high-pressure"] : []));
  if (want.length === 0) { msg(coolantWho() + "unknown coolant ask " + ask); return ""; }
  var cs = (typeof machine !== "undefined" && machine && machine.coolants) || [];
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    if (code && want.indexOf(normCoolant(c)) >= 0) return padMCode(code);
  }
  msg(coolantWho() + "the machine states no " + ask + " coolant code - pick another coolant for the operation or add it to the machine");
  return "";
}
function coolantOffCode(onCode) {
  var n = /^M0*(\d+)$/i.exec(String(onCode || "").trim());
  if (!n) return "M09";
  var num = Number(n[1]);
  if (num === 88) return "M89";
  if (num === 12) return "M13";
  return "M09";
}

// ------------------------------------------------------------ header / comments
function progNo() {
  var n = typeof program !== "undefined" ? program.number : (typeof programNumber !== "undefined" ? programNumber : 1);
  return Math.round(Number(n) || 1);
}
function progComment() { return clean(typeof program !== "undefined" ? program.comment : ""); }
function oWord() {
  var digits = opt("programNumberDigits", "5") === "4" ? 4 : 5;
  var maxN = digits === 4 ? 9999 : 99999;
  var n = progNo();
  if (n < 1 || n > maxN) {
    throw new Error("program number " + n + " is outside O" + (digits === 4 ? "0001-O9999" : "00001-O99999") + ", the Haas lathe program number range");
  }
  var t = String(n);
  while (t.length < digits) t = "0" + t;
  return "O" + t;
}

var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0, toolQ = 0;
function clean(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = t.replace(/[()%;]/g, " ").replace(/[^\x20-\x7E]/g, "?").replace(/\s+/g, " ").trim();
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
function joinDash(parts) {
  var a = [];
  for (var i = 0; i < parts.length; i++) if (parts[i]) a.push(parts[i]);
  return a.join(" - ");
}
function note(s) { block(["(" + clean(s) + ")"]); }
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
function tWord() { return "T" + pad2(tNo) + pad2(tOff > 0 ? tOff : tNo); }
function toolNote() {
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0 && BLADE_KINDS.indexOf(toolKind) < 0) desc.push("D" + fn(toolDia));
  if (toolCr > 0) desc.push("R" + fn(toolCr));
  if (toolQ > 0) desc.push("ORIENTATION " + toolQ);
  note(joinDash([tWord() + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolCr = 0; toolQ = 0;
}

function safeStartBlock() {
  activeFeedMode = opt("feedMode", "G99");
  var words = ["G00", "G18", inch ? "G20" : "G21", "G40", "G80", activeFeedMode];
  if (!isClassic() && opt("ngcDiameterCode", true)) words.push("G172");
  block(words);
}

function writeHome() {
  if (opt("safeRetract", "G28") === "G53") {
    block(["G53", "G00", "X0."]);
    block(["G53", "G00", "Z0."]);
  } else {
    block(["G28", "U0"]);
    block(["G28", "W0"]);
  }
}

function onOpen() {
  controlCheck();
  var uRaw = (typeof postOptions !== "undefined" && postOptions) ? postOptions.Units : undefined;
  if (uRaw === "") {
    refuse("document units are not stated - set document units to mm or inch so G20/G21 matches Setting 9");
  }
  inch = uRaw === "inch";

  var s9 = String(opt("setting9Units", "auto"));
  if (s9 === "unstated" || (typeof machine !== "undefined" && machine && machine.setting9 === "unstated")) {
    refuse("machine Setting 9 (units) is not stated - state Setting 9 so G20/G21 matches the control");
  } else if (s9 === "inch" && !inch) {
    refuse("document units are mm (G21) but Setting 9 is inch - change Setting 9 or document units");
  } else if (s9 === "mm" && inch) {
    refuse("document units are inch (G20) but Setting 9 is mm - change Setting 9 or document units");
  }

  var s33 = String(opt("setting33Mode", "fanuc"));
  if (s33 !== "fanuc" || (typeof machine !== "undefined" && machine && String(machine.setting33 || "fanuc").toLowerCase() !== "fanuc")) {
    refuse("Setting 33 is not FANUC mode - YASNAC mode is not supported by the Haas lathe post");
  }

  if (!isClassic()) {
    var s285 = String(opt("setting285Mode", "diameter"));
    if (s285 === "radius" && !opt("ngcDiameterCode", true)) {
      refuse("NGC Setting 285 is radius X while G172 is disabled - enable G172 or set Setting 285 to diameter");
    }
  }

  var nm = (typeof machine !== "undefined" && machine && machine.name) || "HAAS LATHE";
  writeln("%");
  block([oWord()]);
  note(progComment() || clean(nm) || "HAAS LATHE");
}

// ------------------------------------------------------------ work offsets
function workOffsetName(n) {
  if (!(n >= 1 && n <= 105 && n === Math.floor(n))) return "";
  return n <= 6 ? "G" + (53 + n) : "G154 P" + (n - 6);
}
function offsetWord(value) {
  var n = Number(value);
  var w = workOffsetName(n);
  if (!w) {
    msg("work offset " + value + " - Haas lathe supports work offsets 1-105 (G54-G59, G154 P1-P99) only");
    return wcsWord;
  }
  if (n > 6 && isClassic() && !opt("classicExtendedOffsets", false)) {
    refuse("work offset " + n + " (" + w + ") on classic Haas lathe requires software v5.02 or later - enable Classic software v5.02+ or use G54-G59");
    return wcsWord;
  }
  wcsIndex = n;
  return w;
}

// ------------------------------------------------------------ nose comp
function onRadiusCompensation(side) {
  var p = properties || {};
  var ct = String(p.CompensationType || "control").toLowerCase();
  if (side !== "off" && ct !== "control") {
    refuse("tool nose compensation type '" + ct + "' is not supported - choose In control or In computer");
    return;
  }
  if (side === "left") {
    compG = "G41";
    compRadius = has(p.CompensationRadius) ? Math.abs(Number(p.CompensationRadius)) : 0;
  } else if (side === "right") {
    compG = "G42";
    compRadius = has(p.CompensationRadius) ? Math.abs(Number(p.CompensationRadius)) : 0;
  } else if (side === "off") {
    compG = "G40";
  } else {
    refuse("unknown radius compensation side '" + side + "'");
  }
}

function applyComp(r, z) {
  if (!compG) return "";
  var g = compG;
  if (g === "G41" || g === "G42") {
    if (!(tNo > 0)) {
      refuse("tool nose compensation (" + g + ") requires an active tool offset from a T word");
      compG = "";
      return "";
    }
    compOn = true;
    compG = "";
    return g;
  }
  // G40 departure: must be at least twice the nose radius (WB p75; NGC p228).
  if (compOn && compRadius > 0 && lastR !== null && lastZ !== null) {
    var dr = r - lastR;
    var dz = z - lastZ;
    var dist = Math.sqrt(dr * dr + dz * dz);
    if (dist + EPS < 2 * compRadius) {
      refuse("nose-compensated departure move (" + fn(dist) + (inch ? " in" : " mm") + ") is shorter than twice the nose radius (" + fn(2 * compRadius) + (inch ? " in" : " mm") + ") - part would be overcut");
      compG = "";
      return "";
    }
  }
  compOn = false;
  compG = "";
  return g;
}

// ------------------------------------------------------------ parameters / tool / spindle
function onParameter(name, value) {
  commentParam(name, value);
  if (name === "OperationName") coolantOp = String(value || "");
  if (name === "LiveTool") { liveAsk = true; return; }
  if (name === "SecondarySpindle" || name === "SubSpindle") { secondaryAsk = true; return; }
  if (name === "StockRemovalCycle") { stockRemovalAsk = String(value || ""); return; }
  if (name === "TapHand") { tapLeft = String(value || "").toLowerCase() === "left"; return; }
  if (name === "Coolant") { coolantAsk = String(value || "flood"); return; }
  if (name === "AfterOperation") { afterAsk = String(value || ""); return; }
  if (name === "ToolOffset" && has(value)) { tOff = Math.round(Number(value)); return; }
  if (name === "WorkOffset" && value) wcsWord = offsetWord(value);
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OriginZ" && has(value)) orgZ = Number(value);
  else if (name === "SurfaceSpeed" && has(value)) sCss = Number(value);
  else if (name === "MaxSpindleSpeed" && has(value)) sMax = Number(value);
  else if (name === "SpindleDirection") setDirection(String(value || "") === "reverse");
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
  if (typeof machine !== "undefined" && machine && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    msg("spindle rpm over machine maximum");
  }
}

function onToolChange(number, name) {
  toolName = clean(name);
  tNo = number;
  toolWait = true;
}

function validateTool() {
  var stMax = turretLimit();
  var off = tOff > 0 ? tOff : tNo;
  if (!has(tNo) || tNo < 1 || Math.round(tNo) !== Number(tNo) || tNo > stMax) {
    refuse("turret station " + tNo + " exceeds turret capacity (1-" + stMax + ")");
    return false;
  }
  if (!has(off) || off < 1 || Math.round(off) !== Number(off) || off > 50) {
    refuse("tool offset number " + off + " is outside Haas lathe offset range (1-50)");
    return false;
  }
  return true;
}

function cssCap() {
  var mm = (typeof machine !== "undefined" && machine && machine.spindleMax > 0) ? machine.spindleMax : 0;
  var tm = sMax > 0 ? sMax : 0;
  if (mm > 0 && tm > 0) return Math.min(mm, tm);
  return mm > 0 ? mm : tm;
}
var UNCLAMPED = "constant surface speed (G96) with no rpm clamp - state a machine spindle maximum or tool max rpm";

function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (liveAsk) {
    refuse(coolantWho() + "live tooling / C-axis work is not supported on this Haas 2-axis lathe post (M133-M135, G112, G195-G196, G241-G249)");
    return;
  }
  if (secondaryAsk) {
    refuse(coolantWho() + "secondary spindle work is not supported on this Haas 2-axis lathe post (M143-M145, G14, G199)");
    return;
  }
  if (stockRemovalAsk) {
    if (opt("dncMode", false)) {
      refuse(coolantWho() + "stock removal cycle " + stockRemovalAsk + " (G70-G73) cannot run in DNC mode");
    } else {
      refuse(coolantWho() + "stock removal cycle " + stockRemovalAsk + " (G70-G73) is not supported by this post");
    }
    return;
  }
  opNotes();
  if (toolWait) {
    if (hpcOn) {
      block(["M89"]); // M89 must be active before a turret index (OM p239; NGC p476)
      hpcOn = false;
    }
    if (lastTNo > 0 && linesWritten() !== homedAt) {
      writeHome();
    }
    if (validateTool()) {
      toolNote();
      block([tWord()]);
      lastTNo = tNo;
    }
    tOff = 0;
    toolWait = false;
  }
  safeStartBlock();
  block([wcsWord]);
  if (!clampDone && typeof machine !== "undefined" && machine && machine.spindleMax > 0) {
    block(["G50", "S" + ff(machine.spindleMax)]);
    clampS = machine.spindleMax;
    clampDone = true;
  }
  if (spindleWait) {
    var m = spinRev ? "M04" : "M03";
    if (spinRev) note("SPINDLE M04 - REVERSE ROTATION");
    if (sCss > 0) {
      var cap = cssCap();
      if (!(cap > 0)) refuse(UNCLAMPED);
      else {
        if (cap !== clampS) { block(["G50", "S" + ff(cap)]); clampS = cap; }
        block(["G96", "S" + ff(inch ? sCss / 0.3048 : sCss), m]);
        cssOn = true;
      }
    } else {
      if (clampS > 0 && typeof machine !== "undefined" && machine && machine.spindleMax > 0 && clampS !== machine.spindleMax) {
        block(["G50", "S" + ff(machine.spindleMax)]);
        clampS = machine.spindleMax;
      }
      block(["G97", "S" + ff(sRpm), m]);
    }
    spindleWait = false;
  }
  coolant = coolantFor(coolantAsk);
  if (coolant) {
    block([coolant]);
    if (/^M0*88$/i.test(coolant)) hpcOn = true;
  }
}

function afterOp() {
  var ask = afterAsk;
  afterAsk = "";
  if (!ask) return;
  if (ask === "optional-stop") { block(["M01"]); return; }
  if (ask === "stop") { block(["M00"]); return; }
  if (ask === "home") {
    writeHome();
    homedAt = linesWritten();
    return;
  }
  msg(coolantWho() + "unknown after-operation ask " + ask);
}

function endPreamble() {
  if (!sectionOpen) return;
  sectionOpen = false;
  if (inCycle && !cycleOneShot) block(["G80"]);
  inCycle = false;
  cycleOneShot = false;
  if (coolant) {
    var off = coolantOffCode(coolant);
    block([off]);
    if (off === "M89") hpcOn = false;
  }
  coolant = "";
  coolantAsk = "flood";
  sCss = 0;
  sMax = 0;
  if (!liveAsk && !secondaryAsk && !stockRemovalAsk) {
    block(["M05"]);
    if (cssOn) block(["G97"]);
    cssOn = false;
    spinRev = false;
  }
  liveAsk = false;
  secondaryAsk = false;
  stockRemovalAsk = "";
  tapLeft = false;
  spindleWait = false;
  compOn = false;
  compG = "";
  compRadius = 0;
  afterOp();
}

function onPartLoading() {
  var a = properties.Advance;
  note("PART LOAD" + (has(a) && a > 0 ? " ADVANCE " + fn(a) + (inch ? " IN" : " MM") : ""));
}
function onPartUnloading() { note("PART UNLOAD"); }
function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { endPreamble(); }
function onComment(s) { block(["(" + commentText(s) + ")"]); }
function onDwell(s) {
  startPreamble();
  if (inCycle) return;
  if (has(s) && s > 0) block(["G04", "P" + fsec(s)]);
}

// ------------------------------------------------------------- motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}
function chainRapid(p) {
  if (!inCycle) return false;
  if (onHole(p)) return true;
  if (!cycleOneShot) block(["G80"]);
  inCycle = false;
  cycleOneShot = false;
  return false;
}
function chainCut(p) {
  if (!inCycle) return false;
  if (!onHole(p)) refuse("a cutting move leaves its hole inside a face-cycle group");
  return true;
}

function onRapid() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (liveAsk || secondaryAsk || stockRemovalAsk || posed(p) || inThread || chainRapid(p)) return;
  var r = radiusOf(p.X, p.Y, "rapid");
  if (r === null) return;
  var cg = applyComp(r, p.Z);
  modalR = r;
  lastR = r;
  lastZ = p.Z;
  block(["G00", cg, xWord(r), zWord(p.Z)]);
}

function onLinear() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (liveAsk || secondaryAsk || stockRemovalAsk || posed(p) || inThread || chainCut(p)) return;
  var r = radiusOf(p.X, p.Y, "feed move");
  if (r === null) return;
  var cg = applyComp(r, p.Z);
  ensureFeedMode(opt("feedMode", "G99"));
  modalR = r;
  lastR = r;
  lastZ = p.Z;
  block(["G01", cg, xWord(r), zWord(p.Z), feedWord(p.FeedRate)]);
}

function meridianArc(p) {
  if (compG) {
    refuse("G02/G03 arc in the block that turns tool nose compensation (" + compG + ") on or off - use G00 or G01");
    compG = "";
    return;
  }
  var c = p.IJKIncrement || {};
  var yz = p.CircularPlane === "YZ";
  var r0 = radiusOf(p.StartX, p.StartY, "arc start");
  var r1 = radiusOf(p.X, p.Y, "arc end");
  var rc = yz ? radiusOf(orgX, c.J, "arc centre") : radiusOf(c.I, orgY, "arc centre");
  if (r0 === null || r1 === null || rc === null) return;
  if (!has(c.K)) { refuse("arc without a K centre word"); return; }

  // Full-circle meridian arc: start equals end with nonzero radius.
  var rad0 = Math.sqrt(Math.pow(r0 - rc, 2) + Math.pow(p.StartZ - c.K, 2));
  var fullCircle = Math.abs(r1 - r0) <= EPS && Math.abs(p.Z - p.StartZ) <= EPS && rad0 > EPS;
  var cw = p.CircularDirection === "CW";
  if (yz) cw = !cw;
  if (fullCircle) {
    if (isClassic()) {
      refuse("full-circle arc in one block is not confirmed on the classic Haas lathe control - split the arc");
      return;
    }
    ensureFeedMode(opt("feedMode", "G99"));
    // Split full circle into two 180-degree arcs on NGC for safety on both controls.
    var midR = 2 * rc - r0;
    var midZ = 2 * c.K - p.StartZ;
    block([cw ? "G02" : "G03", xWord(midR), zWord(midZ), "I" + fu(rc - r0), "K" + fu(c.K - p.StartZ), feedWord(p.FeedRate)]);
    block([cw ? "G02" : "G03", xWord(r1), zWord(p.Z), "I" + fu(rc - midR), "K" + fu(c.K - midZ), feedWord(p.FeedRate)]);
    modalR = r1; lastR = r1; lastZ = p.Z;
    return;
  }

  var shape = {
    plane: "XZ", ccw: !cw, rotary: false,
    start: { X: r0, Y: 0, Z: p.StartZ }, end: { X: r1, Y: 0, Z: p.Z }, center: { X: rc, Y: 0, Z: c.K }
  };
  function posWord(k, v) { return k === "X" ? xWord(v) : (k === "Z" ? zWord(v) : ""); }
  var step = inch ? 0.0001 : 0.001;
  var fit = arcCentreFit(shape, {
    word: posWord, fmt: fu, rel: function (k, v) { return k === "Z" ? v - orgZ : v; },
    unit: inch ? 25.4 : 1, step: step, tol: step * 1.01,
    scale: function (k) { return k === "X" ? 2 : 1; }
  });
  var fate = arcFateOf(shape, posWord, fit ? fit.inc : function (k, d) { return (k === "X" ? 2 : 1) * _arcWordNum(fu(d)); });
  if (fate !== "arc") {
    modalR = r1; lastR = r1; lastZ = p.Z;
    if (fate === "linear") block(["G01", xWord(r1), zWord(p.Z), feedWord(p.FeedRate)]);
    return;
  }
  if (fit && !fit.ok) {
    refuse("arc whose start radius and end radius do not agree to the output resolution (" + (inch ? "0.0001 in" : "0.001 mm") + ")");
    return;
  }
  modalR = r1; lastR = r1; lastZ = p.Z;
  ensureFeedMode(opt("feedMode", "G99"));
  block([
    cw ? "G02" : "G03",
    xWord(r1), zWord(p.Z),
    "I" + (fit ? fit.text.X : fu(rc - r0)),
    "K" + (fit ? fit.text.Z : fu(c.K - p.StartZ)),
    feedWord(p.FeedRate)
  ]);
}

function checkThreadFeed(leadMm) {
  if (cssOn || sCss > 0) {
    refuse("threading section in G96 (constant surface speed) is not allowed - use G97 constant rpm");
    return false;
  }
  if (compOn || compG === "G41" || compG === "G42") {
    refuse("cancel tool nose compensation (G40) before threading");
    return false;
  }
  if (sRpm > 0 && sRpm * (leadMm / 25.4) > 300.0 + 1e-6) {
    refuse("thread feed exceeds 300 in/min (" + fixed(sRpm * leadMm / 25.4, 2) + " in/min at " + ff(sRpm) + " rpm) - reduce spindle rpm");
    return false;
  }
  return true;
}

function threadHalfTurn(p) {
  var c = p.IJKIncrement || {};
  if (!has(c.I) || !has(c.J)) { refuse("arc in G17 (XY plane) requires live tooling - not supported on a 2-axis lathe"); return; }
  var ok = Math.abs(c.I - orgX) <= EPS && Math.abs(c.J - orgY) <= EPS;
  var ax = p.StartX - c.I, ay = p.StartY - c.J, bx = p.X - c.I, by = p.Y - c.J;
  var rho0 = Math.sqrt(ax * ax + ay * ay);
  var rho1 = Math.sqrt(bx * bx + by * by);
  ok = ok && Math.abs(ax * by - ay * bx) <= 0.002 * Math.max(rho0, rho1, 1) && ax * bx + ay * by < 0;
  if (!ok) {
    var dz0 = Math.abs(p.Z - p.StartZ);
    if (dz0 > EPS) {
      refuse("helical move is not supported on this Haas 2-axis lathe post");
    } else {
      refuse("arc in G17 (XY plane) requires live tooling - not supported on a 2-axis lathe");
    }
    return;
  }
  var dz = Math.abs(p.Z - p.StartZ);
  var lead = 2 * dz;
  if (!(lead > 0)) { refuse("thread half-turn with no lead"); return; }
  if (g76Wanted() && !threadSeen) {
    refuse("G76 threading cycle chosen but the stream carries no thread cycle record for these passes");
    return;
  }
  var cw = p.CircularDirection === "CW";
  if (cw === spinRev) {
    refuse("thread half-turn turns " + (cw ? "clockwise" : "counter-clockwise") + " seen from +Z but the spindle runs " + (spinRev ? "M04" : "M03"));
    return;
  }
  if (!checkThreadFeed(lead)) return;
  if (Math.abs(rho0 - rho1) > EPS) {
    refuse("continuous threading chip-break dip is not supported on the Haas lathe post");
    return;
  }
  ensureFeedMode("G99"); // G32 requires G99 (OM p184; NGC p373)
  var words = ["G32", zWord(p.Z), "F" + fl(lead)];
  if (has(p.StartAngle) && Number(p.StartAngle) !== 0) {
    var qa = Math.round(Number(p.StartAngle) * 1000);
    if (qa < 0 || qa > 360000) { refuse("thread start angle Q outside 0-360000"); return; }
    words.push("Q" + qa);
  }
  lastZ = p.Z;
  block(words);
}

function onCircular() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (liveAsk || secondaryAsk || stockRemovalAsk || posed(p) || inThread || chainCut(p)) return;
  if (p.CircularPlane === "XZ" || p.CircularPlane === "YZ") {
    meridianArc(p);
  } else {
    threadHalfTurn(p);
  }
}

// ---------------------------------------------------------- G76 (Haas one-block)
function g76Wanted() { return typeof postOptions !== "undefined" && postOptions && postOptions.Threading === "G76"; }

function g76Why(p, r0, r1) {
  var nums = [p.Lead, p.ThreadHeight, p.FirstDepth, p.InfeedAngle, p.MajorDiameter, p.MinorDiameter, p.Z, p.EndZ];
  for (var i = 0; i < nums.length; i++) if (!has(nums[i])) return "the thread record is missing a number";
  if (!(p.Lead > 0)) return "no lead";
  if (!(p.ThreadHeight > 0)) return "no thread height";
  if (!(p.FirstDepth > 0 && p.FirstDepth <= p.ThreadHeight + EPS)) return "first-pass depth outside the thread height";
  if (p.ChipBreakDips === true) return "chip-break dips are not a G76 cycle";
  var ang = Math.round(p.InfeedAngle);
  if (Math.abs(p.InfeedAngle - ang) > 1e-6 || ang < 0 || ang > 120) {
    return "infeed angle " + p.InfeedAngle + " is outside Haas G76 integer range 0-120";
  }
  if (!(p.MinorDiameter < p.MajorDiameter)) return "not an external thread (minor diameter at or over the major)";
  if (!(r0 * r1 > 0)) return "start and end stand on different sides of the axis";
  if (Math.abs(2 * Math.abs(r1) - p.MinorDiameter) > 2 * EPS) return "the end point does not stand on the minor diameter";
  if (!(Math.abs(r0) > p.MajorDiameter / 2)) return "the start point stands inside the crest";
  if (!(Math.abs(p.EndZ - p.Z) > EPS)) return "no thread length";
  if (p.Hand !== "right" && p.Hand !== "left") return "the thread record states no hand";
  var rev = (p.Hand === "right") === (p.EndZ > p.Z);
  if (rev !== spinRev) {
    return "a " + p.Hand + "-hand thread cut " + (p.EndZ < p.Z ? "toward" : "away from") + " the chuck needs " + (rev ? "M04" : "M03");
  }
  if (p.StartInAir !== true) {
    return "the start point is above material - start the thread in free air";
  }
  return null;
}

function onThreadCycle() {
  threadSeen = true;
  if (!g76Wanted()) return;
  startPreamble();
  var p = properties;
  if (liveAsk || secondaryAsk || stockRemovalAsk || posed(p)) return;
  var r0 = radiusOf(p.X, p.Y, "thread cycle start");
  var r1 = radiusOf(p.EndX, p.EndY, "thread cycle end");
  if (r0 === null || r1 === null) return;
  if (!checkThreadFeed(p.Lead)) return;
  var why = g76Why(p, r0, r1);
  if (why) { refuse("G76 threading cycle refused - " + why); return; }

  var exitM = String(opt("threadExitChamfer", "M23"));
  if (exitM === "M23" || exitM === "M24") block([exitM]);

  ensureFeedMode("G99"); // G76 requires G97 and G99 (NGC p406)
  block(["G00", xWord(r0), zWord(p.Z)]);
  var ang = Math.round(p.InfeedAngle);
  var pMethod = String(opt("g76InfeedMethod", "P1"));
  var pNum = /^P([1-4])$/.test(pMethod) ? pMethod : "P1";
  // Haas one-block G76: X (root dia), Z (end), K (thread height, radius),
  // D (first pass depth, radius), F (lead), A (integer 0-120), P (P1-P4),
  // optional Q (start angle integer 0-360000 in 0.001 deg).
  var words = [
    "G76",
    xWord(r1),
    zWord(p.EndZ),
    "K" + fu(p.ThreadHeight),
    "D" + fu(p.FirstDepth),
    "A" + String(ang),
    pNum,
    "F" + fl(p.Lead)
  ];
  if (has(p.StartAngle) && Number(p.StartAngle) !== 0) {
    var qa = Math.round(Number(p.StartAngle) * 1000);
    if (qa < 0 || qa > 360000) { refuse("G76 start angle Q outside 0-360000"); return; }
    words.push("Q" + String(qa));
  }
  block(words);
  modalR = r1; lastR = r1; lastZ = p.EndZ;
  inThread = true;
}
function onThreadCycleEnd() { inThread = false; threadSeen = false; }

// ------------------------------------------------------- canned cycles
function cycleSeat(p, r) {
  var cp = (typeof currentPosition !== "undefined") ? currentPosition : {};
  var known = seatKnown && has(cp.X) && has(cp.Y) && has(cp.Z);
  var onAxis = known && Math.abs(cp.X - orgX) <= EPS && Math.abs(cp.Y - orgY) <= EPS;
  if (!has(p.R)) {
    if (onAxis) return true;
    refuse("a face cycle with no R level starts off the spindle axis - the post cannot seat it");
    return false;
  }
  var lo = known && cp.Z < p.R - EPS;
  var hi = known && cp.Z > p.R + EPS;
  if (onAxis && !lo && !hi) return true;
  if (!known) {
    refuse("a face cycle is its section's first motion - approach the hole first");
    return false;
  }
  if (!(has(p.Z) && p.Z < p.R - EPS)) {
    refuse("a face cycle whose bottom is not below its R level");
    return false;
  }
  if (inCycle && !cycleOneShot) block(["G80"]);
  inCycle = false;
  cycleOneShot = false;
  if (lo) block(["G00", zWord(p.R)]);
  if (!onAxis) block(["G00", xWord(r)]);
  if (hi) block(["G00", zWord(p.R)]);
  return true;
}

function onCycle() {
  startPreamble();
  var p = properties;
  if (liveAsk) { refuse("a drilling or tapping cycle on a live tool is not supported (G84/G184 are not for live tools)"); return; }
  if (secondaryAsk || stockRemovalAsk) return;
  var r = radiusOf(p.X, p.Y, "cycle");
  if (r === null) return;
  if (Math.abs(r) > EPS) { refuse("drilling cycle off the spindle axis - a 2-axis lathe drills on centre only"); return; }

  var ct = String(p.CycleType || "DRILL");
  var dwellSec = has(p.P) && Number(p.P) > 0 ? Number(p.P) : 0;

  if (ct === "BACKBORE") { refuse("back-boring cycle - no such face cycle on a Haas 2-axis lathe"); return; }
  if (ct === "TAP") {
    if (cssOn || sCss > 0) {
      refuse("tapping (G84) in G96 (constant surface speed) is not allowed - use G97 constant rpm");
      return;
    }
    if (tapLeft || spinRev) {
      refuse("left-hand tapping is not supported on this Haas lathe post");
      return;
    }
    if (!hasRigidTapping()) {
      refuse("tapping (G84) requires the Haas rigid tapping option - enable rigidTapping or use a machine that states it");
      return;
    }
  }
  if (ct === "PECK" || ct === "DEEP") {
    if (has(p.Q) && (has(p.I) || has(p.J) || has(p.K))) {
      refuse("G83 peck drill cannot combine Q with I, J, or K");
      return;
    }
    if (!has(p.Q) || !(Number(p.Q) > 0)) {
      refuse("peck drill requires a positive peck depth Q");
      return;
    }
  }

  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    refuse("canned cycle has no feed rate - refused: without F the control drills at the last modal feed");
    return;
  }
  if (!cycleSeat(p, r)) return;

  var rVal = has(p.R) ? Number(p.R) : (has(currentPosition && currentPosition.Z) ? Number(currentPosition.Z) : 0);

  // G74 centre-line peck drill (one-shot, no I, no D)
  if ((ct === "PECK" || ct === "DEEP") && opt("peckDrillCycle", "G83") === "G74") {
    if (compOn) { refuse("cancel tool nose compensation (G40) before G74"); return; }
    ensureFeedMode(opt("feedMode", "G99"));
    block(["G74", xWord(r), zWord(p.Z), "K" + fu(p.Q), feedWord(p.FeedRate)]);
    cycX = p.X; cycY = p.Y; cycR = rVal;
    seatKnown = true;
    inCycle = true;
    cycleOneShot = true;
    return;
  }

  var g = "G81";
  if (ct === "TAP") g = "G84";
  else if (ct === "PECK" || ct === "DEEP") g = "G83";
  else if (ct === "BORE" || ct === "REAM") g = dwellSec > 0 ? "G89" : "G85";
  else if (dwellSec > 0) g = "G82";

  ensureFeedMode(g === "G84" ? "G99" : opt("feedMode", "G99"));
  var words = [g, xWord(r), zWord(p.Z), "R" + fu(rVal - orgZ)];
  if (g === "G83") words.push("Q" + fu(p.Q));
  if (dwellSec > 0 && g !== "G84") words.push("P" + fsec(dwellSec));
  words.push(feedWord(p.FeedRate));
  block(words);

  cycX = p.X; cycY = p.Y; cycR = rVal;
  seatKnown = true;
  inCycle = true;
  cycleOneShot = false;
}

// ------------------------------------------------------------ footer
function onClose() {
  endPreamble();
  if (hpcOn) {
    block(["M89"]);
    hpcOn = false;
  }
  if (typeof postOptions !== "undefined" && postOptions && postOptions.EndUnits && !endUnitsNoted) {
    note("END UNITS: SETTING 9 SELECTS UNITS ON HAAS LATHE");
    endUnitsNoted = true;
  }
  if (linesWritten() !== homedAt) {
    writeHome();
  }
  block(["M30"]);
  writeln("%");
}
