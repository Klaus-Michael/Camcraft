// Siemens Sinumerik 801T and 808D 2-axis turning post (Siemens mode).
// Provenance: original clean-room implementation from public Siemens
// programming manuals (behavior only, per this repo's Clean-Room Protocol;
// no vendor post script text and no manual text copied):
// - Sinumerik 801, Operation and Programming, Turning, A5E00702070,
//   edition 11/2005 (801T).
// - Sinumerik 808D, Programming and Operating Manual (Turning),
//   6FC5398-5DP10-0BA7, edition 07/2018 (808T).
// - Sinumerik 808D ADVANCED, Programming and Operating Manual
//   (ISO Turning/Milling), turning part, edition 12/2018 (ISO).
// Frame and word formatting follow our own sinumerik.cps; lathe meridian
// structure follows our own fanuc-lathe.cps. Decisions are recorded in
// docs/decisions/6332-siemens-sinumerik-turning-post.md.

description = "Siemens Sinumerik lathe (801T / 808D Siemens mode, G18 ZX, diameter X, G95, CR= arcs, G33 / CYCLE99 threading)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "mpf";
setCodePage = "utf-8";
capabilities = 2; // bit 2 = turning
coolantModes = true;
afterModes = true;
threadHands = true;
floatingTapping = true;
workOffsetIndex = true;
workOffsetMax = 32; // 801T caps at 4 (G54-G57); 808D caps at 6 (G54-G59) or MD28080 (up to G532)
programUnits = "mm inch";
explains = "semi";
commentMax = 60;
explainWords = {
  G23: "DIAMETER MODE",
  G33: "THREAD CUTTING",
  G70: "INCH GEOMETRY INPUT",
  G71: "MM GEOMETRY INPUT",
  G75: "FIXED POINT APPROACH",
  G94: "FEED PER MINUTE",
  G95: "FEED PER REVOLUTION",
  G96: "CONSTANT SURFACE SPEED",
  G97: "CONSTANT SPINDLE SPEED",
  G290: "SIEMENS MODE",
  G700: "INCH LENGTHS AND FEEDS",
  G710: "MM LENGTHS AND FEEDS"
};

declaredOptions = {
  variant: {
    type: "enum",
    default: "808d",
    title: "Control variant",
    description: "Target Sinumerik turning control in Siemens mode (808D or 801T; 808D ISO dialect and 802 are refused)",
    group: "Control",
    choices: [
      { id: "808d", title: "Sinumerik 808D (Siemens mode)" },
      { id: "801t", title: "Sinumerik 801T (Siemens mode)" },
      { id: "808d-iso", title: "Sinumerik 808D ISO dialect (unsupported)" },
      { id: "802", title: "Sinumerik 802 (unsupported)" }
    ]
  },
  useIsoDialect: {
    type: "boolean",
    default: false,
    title: "808D ISO dialect mode (G291, unsupported)",
    description: "Refused until a dedicated ISO dialect variant is specified",
    group: "Control"
  },
  useSequenceNumbers: {
    type: "boolean",
    default: true,
    title: "Write N sequence numbers",
    description: "Prefix executable blocks with N10, N20, ... in steps of 10",
    group: "Formatting"
  },
  toolChangeMode: {
    type: "enum",
    default: "from-machine",
    title: "Tool change mode",
    description: "Whether T changes the tool directly or preselects for M6 (must be stated here or in the machine file)",
    group: "Tooling",
    choices: [
      { id: "from-machine", title: "From machine file" },
      { id: "direct", title: "Direct on T (T n D m)" },
      { id: "m6", title: "Preselect T with M6 (T n D m M6)" }
    ]
  },
  toolChangeFixedPoint: {
    type: "enum",
    default: "from-machine",
    title: "Safe tool change position (G75)",
    description: "Machine fixed point for G75 before tool change (must be stated here or in the machine file)",
    group: "Tooling",
    choices: [
      { id: "from-machine", title: "From machine file" },
      { id: "fp1", title: "Fixed point 1 (FP=1)" },
      { id: "fp2", title: "Fixed point 2 (FP=2)" },
      { id: "fp3", title: "Fixed point 3 (FP=3)" },
      { id: "fp4", title: "Fixed point 4 (FP=4)" },
      { id: "none", title: "Not stated (refuse tool change)" }
    ]
  },
  toolOffsetNumber: {
    type: "integer",
    default: 1,
    min: 0,
    max: 99,
    title: "Cutting edge offset (D)",
    description: "Cutting edge number D1-D9 (default D1; values above 9 are refused)",
    group: "Tooling"
  },
  turretSize: {
    type: "integer",
    default: 0,
    min: 0,
    max: 32000,
    title: "Turret size (0 = control limit)",
    description: "Maximum turret station number; 0 uses the machine file or control tool memory limit",
    group: "Tooling"
  },
  workOffsetCount: {
    type: "integer",
    default: 0,
    min: 0,
    max: 32,
    title: "Settable work offsets (808D MD28080)",
    description: "Number of settable work offsets on 808D (0 = default 6; >6 enables G507-G532)",
    group: "Control"
  },
  feedMode: {
    type: "enum",
    default: "g95",
    title: "Cutting feed mode",
    description: "Default feed mode for cutting moves (G95 feed/rev or G94 feed/min; threads and taps use G95)",
    group: "Motion",
    choices: [
      { id: "g95", title: "G95 (feed per revolution)" },
      { id: "g94", title: "G94 (feed per minute)" }
    ]
  },
  pathControl: {
    type: "enum",
    default: "g60",
    title: "Path control mode",
    description: "G60 exact stop (default) or G64 continuous-path mode (emits a corner-rounding note)",
    group: "Motion",
    choices: [
      { id: "g60", title: "G60 (exact stop)" },
      { id: "g64", title: "G64 (continuous path)" }
    ]
  },
  threadingMode: {
    type: "enum",
    default: "cycle99",
    title: "Threading output (808D)",
    description: "CYCLE99 multi-pass cycle or explicit G33 passes on 808D (801T always writes G33)",
    group: "Threading",
    choices: [
      { id: "cycle99", title: "CYCLE99 cycle (808D)" },
      { id: "g33", title: "G33 passes" }
    ]
  },
  useSpindleEncoder: {
    type: "enum",
    default: "from-machine",
    title: "Spindle encoder",
    description: "Required for G33, CYCLE99, and CYCLE840 with ENC=0",
    group: "Spindle",
    choices: [
      { id: "from-machine", title: "From machine file" },
      { id: "yes", title: "Present" },
      { id: "no", title: "Absent" }
    ]
  },
  positionControlledSpindle: {
    type: "enum",
    default: "from-machine",
    title: "Position-controlled spindle",
    description: "Required for CYCLE84 rigid tapping",
    group: "Spindle",
    choices: [
      { id: "from-machine", title: "From machine file" },
      { id: "yes", title: "Present" },
      { id: "no", title: "Absent" }
    ]
  },
  useCycles: {
    type: "boolean",
    default: true,
    title: "Use 808D drilling cycles (CYCLE81-840)",
    description: "Emit CYCLE81/82/83/84/840/85 on 808D (801T always writes plain moves)",
    group: "Cycles"
  },
  lcycOutput: {
    type: "boolean",
    default: false,
    title: "801T LCYC output (unsupported)",
    description: "Refused on 801T until a later issue specifies LCYC and R parameters",
    group: "Cycles"
  },
  cycle83Frf: {
    type: "number",
    default: 1.0,
    min: -10.0,
    max: 10.0,
    title: "CYCLE83 first-depth feed factor (FRF)",
    description: "Feed factor for the first drilling depth (valid range 0.001 to 1)",
    group: "Cycles"
  },
  cycle840Sdr: {
    type: "integer",
    default: 0,
    min: 0,
    max: 9,
    title: "CYCLE840 retract direction (SDR)",
    description: "0 automatic (with encoder), or 3/4 (required without encoder)",
    group: "Cycles"
  },
  cycle99Iang: {
    type: "number",
    default: 0.0,
    min: -90.0,
    max: 90.0,
    title: "CYCLE99 infeed angle (IANG)",
    description: "Infeed angle in degrees (must not exceed half the tool flank angle)",
    group: "Threading"
  },
  cycle99FlankAngle: {
    type: "number",
    default: 60.0,
    min: 1.0,
    max: 120.0,
    title: "Thread tool flank angle (deg)",
    description: "Included angle of the threading insert for CYCLE99 IANG validation",
    group: "Threading"
  },
  basicSystem801t: {
    type: "enum",
    default: "mm",
    title: "801T basic system",
    description: "The control's basic measuring system (MD 10240). On 801T, G70/G71 do not switch F, so feeds post in this unit",
    group: "Control",
    choices: [
      { id: "mm", title: "Metric" },
      { id: "inch", title: "Inch" }
    ]
  },
  inch801tMode: {
    type: "enum",
    default: "refuse",
    title: "801T inch document handling",
    description: "On 801T with a metric basic system, refuse inch documents or convert output to metric G71",
    group: "Control",
    choices: [
      { id: "refuse", title: "Refuse inch on metric 801T" },
      { id: "convert-mm", title: "Convert inch to metric (G71)" }
    ]
  },
  coolantOffCode: {
    type: "string",
    default: "",
    title: "Coolant off M code",
    description: "Override coolant off M code (empty uses machine off code or M9; 'none' refuses)",
    group: "Tooling"
  }
};

// ---------------------------------------------------------------- state
var variant = "808d";
var useN = true;
var nLine = 0;
var inch = false;
var outputInch = false; // differs from inch when 801T converts inch -> mm
var feedInch = false;   // on 801T, feed units follow machine basic system (G70/G71 do not convert F)
var wcsWord = "G54";
var wcsIndex = 1;
var sRpm = 0;
var sCss = 0;
var sMax = 0;
var cssOn = false;
var spindleOn = false;
var spindleWait = false;
var spinRev = false;
var toolWait = false;
var tNo = 0;
var seenTools = {};
var seenToolCount = 0;
var sectionOpen = false;
var g290Written = false;
var coolant = "";
var coolantOff = "";
var coolantAsk = "flood";
var afterAsk = "";
var coolantOp = "";
var orgX = 0, orgY = 0, orgZ = 0;
var hopZ = null;
var clearZ = null;
var inCycle = false;
var inCycleHook = false;
var cycX = 0, cycY = 0, cycR = 0;
var plainCycleDwell = 0;
var plainCycleFloor = null;
var plainCycleIgnore = false;
var seatKnown = false;
var inDrillPlane = false;
var sectionMotionKindKnown = false;
var pendingRapids = [];
var inThread = false;
var threadSeen = false;
var threadLead = 0;
var g33Pass = null;
var modalR = 0;
var activeFeedMode = "G95";
var configFeedMode = "G95";
var needFeedWord = true;
var compG = "";
var compOn = false;
var compRadius = 0;
var compNonContour = 0;
var compNoted = false;
var refused = {};
var EPS = 0.0005;
var MAX_BLOCK_CHARS = 127; // 801T p. 95 (including LF); applied to both variants
var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0, toolQ = 0;

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function opt(name, fallback) {
  if (typeof postOptions !== "undefined" && postOptions !== null && postOptions[name] !== undefined) {
    return postOptions[name];
  }
  return fallback;
}
function is801t() { return variant === "801t"; }
function msg(s) { if (typeof message === "function") message(s); else writeln("; " + sanitizeComment(s)); }
function refuse(why) {
  if (!refused[why]) { refused[why] = true; msg(why); }
  return null;
}

// Strip reserved characters: %, &, ', ?, !, tab (and $ on 801T), plus non-ASCII.
function sanitizeComment(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = t.replace(/\t/g, " ");
  t = t.replace(/[%&'?!;]/g, " ");
  if (is801t()) t = t.replace(/\$/g, " ");
  t = t.replace(/[^\x20-\x7E]/g, " ").replace(/\s+/g, " ").trim();
  return t;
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
function writeWrappedNote(text) {
  if (!text) return;
  var maxText = MAX_BLOCK_CHARS - 3; // "; " + payload + LF <= 127
  var rest = text;
  while (rest.length > maxText) {
    var cut = rest.lastIndexOf(" ", maxText);
    if (cut < 1) cut = maxText;
    writeln("; " + rest.substring(0, cut).trim());
    rest = rest.substring(cut).trim();
  }
  if (rest) writeln("; " + rest);
}
function note(s) {
  writeWrappedNote(sanitizeComment(s));
}

function lenVal(v) { return outputInch ? Number(v) / 25.4 : Number(v); }
function feedLenVal(v) { return feedInch ? Number(v) / 25.4 : Number(v); }
function fmtLen(v) {
  if (!has(v)) return outputInch ? "0.0000" : "0.000";
  var dp = outputInch ? 4 : 3;
  var n = lenVal(v);
  if (Math.abs(n) < (outputInch ? 5e-5 : 5e-4)) n = 0;
  return n.toFixed(dp);
}
function fmtFeed(v) {
  if (!has(v)) return feedInch ? "0.0000" : "0.000";
  var dp = feedInch ? 4 : 3;
  var n = feedLenVal(v);
  if (Math.abs(n) < (feedInch ? 5e-5 : 5e-4)) n = 0;
  return n.toFixed(dp);
}
function fmtLead(v) {
  if (!has(v)) return outputInch ? "0.0000" : "0.000";
  var dp = outputInch ? 4 : 3;
  var n = lenVal(v);
  if (Math.abs(n) < (outputInch ? 5e-5 : 5e-4)) n = 0;
  return n.toFixed(dp);
}
function fmtNum(v, dp) {
  if (!has(v)) return "0";
  var s = Number(v).toFixed(dp);
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
function ni(v) { return has(v) ? String(Math.round(Number(v))) : "0"; }

function checkNonContourAfterComp(isContourMove) {
  if (!compOn) return true;
  if (isContourMove) {
    compNonContour = 0;
    return true;
  }
  compNonContour += 1;
  var limit = is801t() ? 1 : 5;
  if (compNonContour > limit) {
    refuse("more than " + limit + " non-contour block(s) after G41/G42 on " + (is801t() ? "801T" : "808D"));
    return false;
  }
  return true;
}

function countMCodes(words) {
  var c = 0;
  for (var i = 0; i < words.length; i++) {
    if (/^M\d+$/.test(words[i])) c += 1;
  }
  return c;
}

function block(words, isContourMove) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(String(words[i]));
  }
  if (a.length === 0) return false;
  if (countMCodes(a) > 5) {
    refuse("block has more than 5 M functions - control limit is 5 M functions per block");
    return false;
  }
  if (!checkNonContourAfterComp(Boolean(isContourMove))) return false;
  var body = a.join(" ");
  if (useN) {
    nLine += 10;
    if (nLine > 99999999) {
      refuse("sequence number exceeds 99999999");
      return false;
    }
    body = "N" + nLine + " " + body;
  }
  var c = explain(a);
  if (c) {
    c = "; " + sanitizeComment(c.replace(/^;\s*/, ""));
    if (body.length + 1 + c.length + 1 <= MAX_BLOCK_CHARS) {
      body += " " + c;
    }
  }
  // 801T p. 95: at most 127 characters including LF.
  if (body.length + 1 > MAX_BLOCK_CHARS) {
    refuse("block exceeds 127-character limit (including LF): " + body.substring(0, 40) + "...");
    return false;
  }
  writeln(body);
  return true;
}

function radiusOf(x, y, what) {
  var dx = has(x) ? x - orgX : 0;
  var dy = has(y) ? y - orgY : 0;
  if (Math.abs(dx) <= EPS) return dy;
  if (Math.abs(dy) <= EPS) return dx;
  return refuse(what + " off the spindle axis meridian (both X and Y move) - milling work, not turning");
}
function xWord(r) {
  if (!has(r)) return "";
  var d = lenVal(2 * r);
  if (Math.abs(d) > 99999.999) {
    refuse("X diameter " + d.toFixed(3) + " exceeds control axis range (+/-99999.999)");
    return "";
  }
  return "X" + fmtLen(2 * r);
}
function zWord(z) {
  if (!has(z)) return "";
  var zv = lenVal(z - orgZ);
  if (Math.abs(zv) > 99999.999) {
    refuse("Z coordinate " + zv.toFixed(3) + " exceeds control axis range (+/-99999.999)");
    return "";
  }
  return "Z" + fmtLen(z - orgZ);
}

function posed(p) {
  if (has(p.A) || has(p.B) || has(p.C)) {
    refuse("live tool / C axis / rotary move (A/B/C words) is not supported on this turning post");
    return true;
  }
  return false;
}

// ------------------------------------------------------------ machine checks
function machineModelText() {
  if (typeof machine === "undefined" || !machine) return "";
  var idModel = (machine.controllerIdentity && machine.controllerIdentity.model) ? String(machine.controllerIdentity.model) : "";
  return [machine.model || "", machine.name || "", idModel].join(" ");
}

function checkUnsupportedControl() {
  if (opt("useIsoDialect", false) === true || variant === "808d-iso" ||
      (typeof machine !== "undefined" && machine && machine.capabilities && machine.capabilities.isoDialect === true)) {
    refuse("808D ISO dialect (G291) is refused - use Siemens mode (G290) until a dedicated ISO turning variant is specified");
    return false;
  }
  if (variant === "802" || /\b802[a-z]?\b/i.test(machineModelText())) {
    refuse("Sinumerik 802 turning control is not supported - no 802 turning manual facts are verified");
    return false;
  }
  if (variant !== "808d" && variant !== "801t") {
    refuse("unknown Sinumerik turning variant: " + variant);
    return false;
  }
  return true;
}

function resolveToolChangeMode() {
  var o = opt("toolChangeMode", "from-machine");
  if (o === "direct" || o === "m6") return o;
  var caps = (typeof machine !== "undefined" && machine && machine.capabilities) || {};
  if (caps.toolChangeMode === "direct" || caps.toolChangeMode === "m6") return caps.toolChangeMode;
  return "";
}

function resolveFixedPoint() {
  var o = opt("toolChangeFixedPoint", "from-machine");
  if (o === "none") return null;
  var fp = null;
  if (o === "fp1") fp = 1;
  else if (o === "fp2") fp = 2;
  else if (o === "fp3") fp = 3;
  else if (o === "fp4") fp = 4;
  else {
    var caps = (typeof machine !== "undefined" && machine && machine.capabilities) || {};
    if (has(caps.toolChangeFixedPoint) && caps.toolChangeFixedPoint >= 1 && caps.toolChangeFixedPoint <= 4) {
      fp = Math.round(caps.toolChangeFixedPoint);
    }
  }
  if (fp !== null && is801t() && fp !== 1) {
    refuse("801T G75 does not support numbered fixed points FP=" + fp + " - use fp1 or machine-data fixed point");
    return null;
  }
  return fp;
}

function hasSpindleEncoder() {
  var o = opt("useSpindleEncoder", "from-machine");
  if (o === "yes") return true;
  if (o === "no") return false;
  if (typeof machine !== "undefined" && machine) {
    if (machine.rigidTappingStated === true) return true;
    if (machine.capabilities && machine.capabilities.spindleEncoder === true) return true;
  }
  return false;
}

function hasPositionControlledSpindle() {
  var o = opt("positionControlledSpindle", "from-machine");
  if (o === "yes") return true;
  if (o === "no") return false;
  if (typeof machine !== "undefined" && machine) {
    if (machine.rigidTappingStated === true) return true;
    if (machine.capabilities && machine.capabilities.positionControlledSpindle === true) return true;
  }
  return false;
}

function machineRapidMax() {
  if (typeof machine === "undefined" || !machine) return 0;
  return has(machine.rapidRate) && machine.rapidRate > 0 ? Number(machine.rapidRate) : 0;
}

function turretLimit() {
  var o = Number(opt("turretSize", 0)) || 0;
  if (o > 0) return Math.round(o);
  if (typeof machine !== "undefined" && machine) {
    if (has(machine.toolNumberMax) && machine.toolNumberMax > 0) return Math.round(machine.toolNumberMax);
    if (machine.capabilities && has(machine.capabilities.turretSize) && machine.capabilities.turretSize > 0) {
      return Math.round(machine.capabilities.turretSize);
    }
  }
  return 0;
}

function toolMemoryLimit() { return is801t() ? 8 : 64; }

function resolveWorkOffsetMax() {
  if (is801t()) return 4;
  var o = Number(opt("workOffsetCount", 0)) || 0;
  if (o > 0) return Math.min(Math.round(o), 32);
  if (typeof machine !== "undefined" && machine) {
    if (machine.capabilities && has(machine.capabilities.md28080) && machine.capabilities.md28080 > 0) {
      var md = Math.round(machine.capabilities.md28080);
      return Math.min(Math.max(md - 1, 4), 32);
    }
    if (has(machine.workOffsetMax) && machine.workOffsetMax > 0) {
      return Math.min(Math.round(machine.workOffsetMax), 32);
    }
  }
  return 6;
}

function workOffsetName(n) {
  if (!(n >= 1 && n <= 32 && n === Math.floor(n))) return "";
  return n <= 6 ? "G" + (53 + n) : "G" + (500 + n);
}

function validateAndSetWorkOffset(value) {
  var n = Number(value);
  if (!(n >= 1 && n === Math.floor(n))) {
    refuse("work offset " + value + " is not a valid work offset number");
    return wcsWord;
  }
  var max = resolveWorkOffsetMax();
  if (is801t() && n > 4) {
    refuse("work offset " + n + " exceeds 801T limit of 4 (G54-G57)");
    return wcsWord;
  }
  if (!is801t() && n > max) {
    if (max === 6) {
      refuse("work offset " + n + " on 808D requires MD28080 to be stated in the machine file (default G54-G59)");
    } else {
      refuse("work offset " + n + " exceeds MD28080 work offset count " + max);
    }
    return wcsWord;
  }
  var w = workOffsetName(n);
  if (!w) {
    refuse("work offset " + n + " is outside supported range");
    return wcsWord;
  }
  wcsIndex = n;
  return w;
}

// ------------------------------------------------------------ coolant
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "through-spindle", "through-tool"];
function coolantWho() { return coolantOp ? "operation " + coolantOp + ": " : ""; }

function validSingleMCode(code) {
  return /^M\d{1,2}$/.test(code);
}

function coolantFor(ask) {
  if (ask === "off") return { on: "", off: "" };
  var cs = (typeof machine !== "undefined" && machine && machine.coolants) || [];
  if (cs.length === 0) {
    refuse(coolantWho() + "coolant request (" + (ask || "flood") + ") refused - machine file does not state coolant M codes");
    return { on: "", off: "" };
  }
  var offOpt = String(opt("coolantOffCode", "") || "").trim();
  if (offOpt.toLowerCase() === "none") {
    refuse(coolantWho() + "coolant request (" + (ask || "flood") + ") refused - no coolant off M code stated");
    return { on: "", off: "" };
  }
  var offCode = (offOpt || ((typeof machine !== "undefined" && machine && machine.capabilities && machine.capabilities.coolantOff) ? String(machine.capabilities.coolantOff) : "M9")).trim().toUpperCase();
  if (!validSingleMCode(offCode)) {
    refuse(coolantWho() + "invalid coolant off M code \"" + offCode + "\" - must be a single M0-M99 word");
    return { on: "", off: "" };
  }
  var want = (!ask || ask === "flood") ? ["flood"] :
    (ask === "mist" ? ["mist"] :
      (ask === "air" ? ["air", "air-blast"] :
        (ask === "through-tool" ? ["through-spindle", "through-tool"] : [])));
  if (want.length === 0) {
    refuse(coolantWho() + "unknown coolant ask " + ask);
    return { on: "", off: "" };
  }
  var other = "";
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : String(c.mCode || "").trim().toUpperCase();
    var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (code && want.indexOf(name) >= 0) {
      if (!validSingleMCode(code)) {
        refuse(coolantWho() + "invalid coolant M code \"" + code + "\" - must be a single M0-M99 word");
        return { on: "", off: "" };
      }
      return { on: code, off: offCode };
    }
    if ((!ask || ask === "flood") && code && !other && COOLANT_KINDS.indexOf(name) < 0) other = code;
  }
  if (other) {
    if (!validSingleMCode(other)) {
      refuse(coolantWho() + "invalid coolant M code \"" + other + "\" - must be a single M0-M99 word");
      return { on: "", off: "" };
    }
    return { on: other, off: offCode };
  }
  refuse(coolantWho() + "coolant request (" + (ask || "flood") + ") refused - machine file does not state a matching coolant M code");
  return { on: "", off: "" };
}

// ------------------------------------------------------------ program name
function progNameRaw() {
  if (typeof program !== "undefined" && program && program.comment) return String(program.comment).trim();
  return "";
}

function validateProgramName(raw) {
  if (!raw) {
    return is801t() ? "CAMCRAFT" : "CAMCRAFT.MPF";
  }
  if (is801t()) {
    var up = raw.toUpperCase();
    if (up.length > 8 || !/^[A-Z]{2}[A-Z0-9_]*$/.test(up)) {
      refuse("801T program name \"" + raw + "\" violates 801T naming rules (at most 8 chars, first two letters, letters/digits/underscore only, no separators)");
      return "";
    }
    return up;
  }
  // 808D: at most 24 characters without extension, .MPF extension, no special characters
  var base = raw.toUpperCase();
  if (/\.MPF$/i.test(base)) base = base.substring(0, base.length - 4);
  if (base.length === 0 || base.length > 24 || !/^[A-Z0-9_]+$/.test(base)) {
    refuse("808D program name \"" + raw + "\" violates 808D naming rules (at most 24 chars without extension, letters/digits/underscore only)");
    return "";
  }
  return base + ".MPF";
}

// ------------------------------------------------------------ feed mode
function ensureFeedMode(mode) {
  if (activeFeedMode !== mode) {
    block([mode]);
    activeFeedMode = mode;
    needFeedWord = true;
  }
}

function feedWord(f, forceMode) {
  var mode = forceMode || configFeedMode;
  ensureFeedMode(mode);
  if (!has(f) || f <= 0) {
    if (needFeedWord) {
      refuse("feed rate is required after a feed mode change (" + mode + ")");
    }
    return "";
  }
  var val = 0;
  if (mode === "G95") {
    if (!(sRpm > 0)) {
      refuse("feed per revolution (G95) needs a spindle speed - none stated");
      return "";
    }
    val = f / sRpm; // mm/rev
  } else {
    val = f; // mm/min
  }
  var outVal = feedLenVal(val);
  if (!(outVal >= 0.001 && outVal <= 99999.999)) {
    refuse("feed value " + outVal.toFixed(4) + " is outside control F range 0.001 to 99999.999");
    return "";
  }
  needFeedWord = false;
  return "F" + fmtFeed(val);
}

// ------------------------------------------------------------ lifecycle
function onOpen() {
  variant = String(opt("variant", "808d")).toLowerCase();
  useN = opt("useSequenceNumbers", true) !== false;
  configFeedMode = String(opt("feedMode", "g95")).toLowerCase() === "g94" ? "G94" : "G95";
  activeFeedMode = configFeedMode;

  if (!checkUnsupportedControl()) return;

  if (is801t() && opt("lcycOutput", false) === true) {
    refuse("801T LCYC cycles and R parameter output are refused until a later issue specifies them");
    return;
  }
  if (opt("WcsRotation", "") === "control") {
    refuse("programmable frame commands (G158, TRANS, ATRANS, ROT, SCALE, MIRROR) are not supported");
    return;
  }

  // Document units check
  var unitOpt = (typeof postOptions !== "undefined" && postOptions !== null) ? postOptions.Units : undefined;
  if (unitOpt === "" || (unitOpt !== undefined && unitOpt !== "mm" && unitOpt !== "inch")) {
    refuse("document units are not stated or invalid (" + String(unitOpt) + ")");
    return;
  }
  inch = unitOpt === "inch";
  outputInch = inch;
  // The 801T basic system is a control setting, stated as a post option:
  // a shipped post never takes a unit from the machine file (#902).
  var mchUnits = String(opt("basicSystem801t", "mm")) === "inch" ? "inch" : "mm";
  feedInch = is801t() ? (mchUnits === "inch") : outputInch;

  if (is801t() && inch) {
    if (mchUnits === "inch") {
      outputInch = true;
    } else if (opt("inch801tMode", "refuse") === "convert-mm") {
      outputInch = false;
    } else {
      refuse("801T inch document with metric basic system - G70 does not convert F on 801T; set the 801T basic system option to inch or convert to metric");
      return;
    }
  }

  var pName = validateProgramName(progNameRaw());
  if (pName) note(pName);
  var nm = (typeof machine !== "undefined" && machine && machine.name) ? clean(machine.name) : "";
  if (nm) note("MACHINE: " + nm);
  if (String(opt("pathControl", "g60")).toLowerCase() === "g64") {
    note("DIAGNOSTIC: G64 CONTINUOUS-PATH MODE CAN ROUND NON-TANGENTIAL CORNERS");
  }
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
function toolNote(dNum) {
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0 && BLADE_KINDS.indexOf(toolKind) < 0) desc.push("D" + fmtLen(toolDia));
  if (toolCr > 0) desc.push("R" + fmtLen(toolCr));
  if (toolQ > 0) desc.push("ORIENTATION " + toolQ);
  note(joinDash(["T" + ni(tNo) + " D" + ni(dNum) + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolCr = 0; toolQ = 0;
}

function onComment(s) {
  var raw = typeof commentText === "function" ? commentText(s) : s;
  writeWrappedNote(sanitizeComment(raw));
}

function onParameter(name, value) {
  commentParam(name, value);
  if (name === "OperationName") coolantOp = String(value || "");
  if (name === "RetractPlane") { hopZ = has(value) ? Number(value) : null; return; }
  if (name === "ClearancePlane") { clearZ = has(value) ? Number(value) : null; return; }
  if (name === "LiveTool") {
    refuse("live tool / C axis work is not supported on this turning post");
    return;
  }
  if (name === "Transmit" || name === "Tracyl" || name === "Setms" || name === "SynchronousSpindle") {
    refuse(name + " is not supported on this turning post");
    return;
  }
  if (name === "WcsRotationMode" && String(value || "") === "control") {
    refuse("programmable frame commands (G158, TRANS, ATRANS, ROT, SCALE, MIRROR) are not supported");
    return;
  }
  if (name === "FrameCommand" || name === "G158" || name === "Trans" || name === "Atrans") {
    refuse("programmable frame commands (G158, TRANS, ATRANS, ROT, SCALE, MIRROR) are not supported");
    return;
  }
  if (name === "Coolant") { coolantAsk = String(value || "flood"); return; }
  if (name === "AfterOperation") { afterAsk = String(value || ""); return; }
  if (name === "WorkOffset" && value !== null && value !== undefined && value !== "") {
    wcsWord = validateAndSetWorkOffset(value);
  }
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OriginZ" && has(value)) orgZ = Number(value);
  else if (name === "SurfaceSpeed" && has(value)) sCss = Number(value);
  else if (name === "MaxSpindleSpeed" && has(value)) sMax = Number(value);
  else if (name === "SpindleDirection") spinRev = String(value || "") === "reverse";
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  if (typeof machine !== "undefined" && machine && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    refuse("spindle rpm " + sRpm + " exceeds machine maximum " + machine.spindleMax);
    return;
  }
  if (sectionOpen && !cssOn && sRpm > 0) {
    if (!(sRpm >= 0.001 && sRpm <= 99999.999)) {
      refuse("spindle speed S" + sRpm + " is outside control range 0.001 to 99999.999");
    } else {
      block(["G97", "S" + fmtNum(sRpm, 3)]);
    }
    spindleWait = false;
    return;
  }
  spindleWait = true;
}

function onToolChange(number, name) {
  toolName = clean(name);
  tNo = Number(number);
  toolWait = true;
}

function onRadiusCompensation(side) {
  var s = String(side || properties.Compensation || "off");
  if (s === "off") {
    compG = compOn ? "G40" : "";
    compRadius = 0;
    return;
  }
  if (inCycle) {
    refuse("nose compensation inside a canned-cycle group is refused");
    return;
  }
  compG = (s === "left") ? "G41" : "G42";
  compRadius = has(properties.CompensationRadius) ? Number(properties.CompensationRadius) : 0;
  if (properties.CompensationType === "wear" && !compNoted) {
    note("WEAR COMP - OFFSET HOLDS WEAR DELTA ONLY");
    compNoted = true;
  }
}

function emitG75ToolChangeMove() {
  var fp = resolveFixedPoint();
  if (fp === null) {
    refuse("tool change refused - machine file does not state a safe tool change position (fixed point for G75)");
    return false;
  }
  if (cssOn) {
    if (!(sRpm > 0)) {
      refuse("G97 needs a stated spindle speed before the tool change");
      return false;
    }
    block(["G97", "S" + fmtNum(sRpm, 3)]);
    cssOn = false;
  }
  if (is801t()) {
    block(["G75", "X0.000", "Z0.000"]);
  } else {
    block(["G75", "FP=" + ni(fp), "X=0", "Z=0"]);
  }
  return true;
}

function emitToolCall() {
  var tcMode = resolveToolChangeMode();
  if (!tcMode) {
    refuse("tool change mode (T direct or M6) is not stated by the machine file or post options");
    return false;
  }
  if (!(tNo >= 1 && tNo <= 32000 && tNo === Math.floor(tNo))) {
    refuse("tool number " + tNo + " is outside 1-32000");
    return false;
  }
  var tLim = turretLimit();
  if (tLim > 0 && tNo > tLim) {
    refuse("tool number T" + ni(tNo) + " exceeds turret size " + tLim);
    return false;
  }
  var key = String(Math.round(tNo));
  if (!seenTools[key]) {
    seenTools[key] = true;
    seenToolCount += 1;
    if (seenToolCount > toolMemoryLimit()) {
      refuse("program uses more than " + toolMemoryLimit() + " tools (" + (is801t() ? "801T" : "808D") + " tool memory limit)");
      return false;
    }
  }
  var dNum = Number(opt("toolOffsetNumber", 1));
  if (typeof machine !== "undefined" && machine && machine.dNumber === "tool-number") {
    dNum = tNo;
  }
  if (!(dNum >= 1 && dNum <= 9 && dNum === Math.floor(dNum))) {
    refuse("tool offset D" + dNum + " is outside D1-D9");
    return false;
  }
  if (!emitG75ToolChangeMove()) return false;
  toolNote(dNum);
  var words = ["T" + ni(tNo), "D" + ni(dNum)];
  if (tcMode === "m6") words.push("M6");
  block(words);
  return true;
}

function isDrillToolOrOp() {
  var ok = opKind;
  if (ok === "DRILL" || ok === "DRILLING" || ok === "SPOT" || ok === "PECK" || ok === "DEEP" ||
      ok === "TAP" || ok === "TAPPING" || ok === "FLOATINGTAP" || ok === "REAM" || ok === "REAMING") {
    return true;
  }
  var tk = toolKind;
  if (tk === "DRILL" || tk === "TWIST DRILL" || tk === "SPOT DRILL" || tk === "CENTER DRILL" ||
      tk === "CENTRE DRILL" || tk === "TAP" || tk === "REAMER") {
    return true;
  }
  return false;
}

function flushPendingRapids() {
  sectionMotionKindKnown = true;
  if (pendingRapids.length === 0) return;
  var list = pendingRapids;
  pendingRapids = [];
  for (var i = 0; i < list.length; i++) {
    block(["G0", xWord(list[i].r), zWord(list[i].z)], true);
  }
}

function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  var sectionIsDrill = isDrillToolOrOp();
  opNotes();

  // Reset nose compensation state at section start after G40.
  compOn = false;
  compG = "";
  compRadius = 0;
  compNonContour = 0;
  compNoted = false;

  // Safe start line
  if (!is801t()) {
    block(["G290"]); // ISO p. 7: G290 alone in its block
    g290Written = true;
  }
  var unitCode = is801t() ? (outputInch ? "G70" : "G71") : (outputInch ? "G700" : "G710");
  var diamCode = is801t() ? "G23" : "DIAMON";
  var pathCode = String(opt("pathControl", "g60")).toLowerCase() === "g64" ? "G64" : "G60";
  block(["G18", "G90", diamCode, configFeedMode, "G40", pathCode, unitCode, wcsWord]);
  activeFeedMode = configFeedMode;
  needFeedWord = true;

  if (toolWait) {
    emitToolCall();
    toolWait = false;
  }

  if (spindleWait) {
    var mSpin = spinRev ? "M4" : "M3";
    if (spinRev) note("SPINDLE M4 - REVERSE ROTATION");
    if (sCss > 0) {
      if (configFeedMode === "G94") {
        refuse("G96 constant surface speed cannot be used with G94 feed per minute - use G95 feed per revolution");
      } else {
        var mMax = (typeof machine !== "undefined" && machine && machine.spindleMax > 0) ? Number(machine.spindleMax) : 0;
        var tMax = sMax > 0 ? Number(sMax) : 0;
        if (tMax > 0 && mMax > 0 && tMax > mMax) {
          refuse("LIMS=" + tMax + " exceeds machine maximum spindle speed " + mMax);
        } else {
          var lims = tMax > 0 ? tMax : mMax;
          if (!(lims > 0)) {
            refuse("G96 constant surface speed without a maximum spindle speed (LIMS)");
          } else if (!(lims >= 0.001 && lims <= 99999.999)) {
            refuse("LIMS=" + lims + " is outside control range 0.001 to 99999.999");
          } else {
            var surf = outputInch ? (sCss / 0.3048) : sCss;
            block(["G96", "S" + fmtNum(surf, 3), "LIMS=" + fmtNum(lims, 3)]);
            block([mSpin]);
            cssOn = true;
            spindleOn = true;
          }
        }
      }
    } else if (sRpm > 0) {
      if (!(sRpm >= 0.001 && sRpm <= 99999.999)) {
        refuse("spindle speed S" + sRpm + " is outside control range 0.001 to 99999.999");
      } else {
        block(["G97", "S" + fmtNum(sRpm, 3)]);
        block([mSpin]);
        cssOn = false;
        spindleOn = true;
      }
    }
    spindleWait = false;
  }

  var cool = coolantFor(coolantAsk);
  coolant = cool.on;
  coolantOff = cool.off;
  if (coolant) block([coolant]);

  // 801T p. 137; 808T p. 123: for a drill/tap/reamer on the centre line,
  // select G17 before the first Z move so the tool length acts along Z.
  inDrillPlane = false;
  sectionMotionKindKnown = false;
  pendingRapids = [];
  if (sectionIsDrill) {
    block(["G17"], false);
    inDrillPlane = true;
    sectionMotionKindKnown = true;
  }
}

function flushG33Pass() {
  if (!g33Pass) return;
  var p = g33Pass;
  g33Pass = null;
  block(["G33", zWord(p.z), "K" + fmtLead(p.lead)], true);
}

function afterOp() {
  var ask = afterAsk;
  afterAsk = "";
  if (!ask) return;
  if (ask === "optional-stop") { block(["M1"]); return; }
  if (ask === "stop") { block(["M0"]); return; }
  if (ask === "home") {
    emitG75ToolChangeMove();
    return;
  }
  refuse(coolantWho() + "unknown after-operation ask " + ask);
}

function endPreamble() {
  if (!sectionOpen) return;
  flushG33Pass();
  flushPendingRapids();
  if (inDrillPlane) {
    // 801T p. 137; 808T p. 123: restore G18 after the last retract.
    block(["G18"], false);
    inDrillPlane = false;
  }
  sectionOpen = false;
  sectionMotionKindKnown = false;
  inCycle = false;
  plainCycleDwell = 0;
  plainCycleFloor = null;
  plainCycleIgnore = false;
  if (compOn || compG) {
    refuse("nose compensation still engaged at section end - cancel with G40 on a linear move first");
    compOn = false;
    compG = "";
    compRadius = 0;
    compNonContour = 0;
  }
  if (coolant) block([coolantOff || "M9"]);
  coolant = "";
  coolantOff = "";
  coolantAsk = "flood";
  sCss = 0;
  sMax = 0;
  if (spindleOn) {
    block(["M5"]);
    spindleOn = false;
  }
  if (cssOn) {
    block(["G97"]);
    cssOn = false;
  }
  spinRev = false;
  afterOp();
}

function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { endPreamble(); hopZ = null; clearZ = null; }

// ------------------------------------------------------------- motions
function onHole(p) {
  return Math.abs(p.X - cycX) <= EPS && Math.abs(p.Y - cycY) <= EPS && p.Z <= cycR + EPS;
}
function chainRapid(p) {
  if (!inCycle) return false;
  if (onHole(p)) return true;
  inCycle = false;
  return false;
}
function chainCut(p) {
  if (!inCycle) return false;
  if (!onHole(p)) refuse("a cutting move leaves its hole inside a canned-cycle group");
  return true;
}

function emitDwell(seconds) {
  if (!(has(seconds) && seconds >= 0.001 && seconds <= 99999.999)) {
    refuse("dwell time " + seconds + " is outside G4 F range 0.001 to 99999.999 seconds");
    return;
  }
  // G4 F must be alone in its block (801T p. 99; 808T p. 106).
  block(["G4", "F" + fmtNum(seconds, 3)], false);
}

function onDwell(seconds) {
  startPreamble();
  if (inCycle || inCycleHook) return; // 808D cycle carries DTB; 801T plain move dwells at floor
  flushPendingRapids();
  emitDwell(seconds);
}

function onRapid() {
  startPreamble();
  flushG33Pass();
  var p = properties;
  seatKnown = true;
  if (posed(p) || inThread || plainCycleIgnore || chainRapid(p)) return;
  var r = radiusOf(p.X, p.Y, "rapid");
  if (r === null) return;
  modalR = r;
  var cg = compG;
  if (cg) {
    flushPendingRapids();
    if (cg === "G40") { compOn = false; compNonContour = 0; }
    else { compOn = true; compNonContour = 0; }
    compG = "";
    // 801T p. 138, 141; 808T p. 124, 126: write both X and Z on G41/G42/G40.
    block(["G0", cg, xWord(r), zWord(p.Z)], true);
    return;
  }
  if (!sectionMotionKindKnown) {
    // Validate axis range now so refusals fire immediately, then hold the
    // approach rapid until onCycle or a turning move settles G17 vs G18.
    var xw = xWord(r);
    var zw = zWord(p.Z);
    if (!xw && !zw) return;
    pendingRapids.push({ r: r, z: p.Z });
    return;
  }
  block(["G0", xWord(r), zWord(p.Z)], true);
}

function onLinear() {
  startPreamble();
  flushG33Pass();
  var p = properties;
  seatKnown = true;
  if (posed(p) || inThread || plainCycleIgnore || chainCut(p)) return;
  flushPendingRapids();
  var r = radiusOf(p.X, p.Y, "feed move");
  if (r === null) return;
  modalR = r;
  var cg = compG;
  var fw = feedWord(p.FeedRate, configFeedMode);
  if (cg) {
    if (cg === "G40") { compOn = false; compNonContour = 0; }
    else { compOn = true; compNonContour = 0; }
    compG = "";
    block(["G1", cg, xWord(r), zWord(p.Z), fw], true);
  } else {
    block(["G1", xWord(r), zWord(p.Z), fw], true);
  }
  if (plainCycleDwell > 0 && has(plainCycleFloor) && Math.abs(p.Z - plainCycleFloor) <= EPS) {
    onDwell(plainCycleDwell);
    plainCycleDwell = 0;
    plainCycleFloor = null;
  }
}

// ------------------------------------------------------------- arcs (CR=, quadrant split)
function emitQuadrantCrArcs(cw, z0, r0, z1, r1, zc, rc, feedRate) {
  // Check start and end radius agreement to output resolution (801T p. 114; 808T p. 94).
  var rs = Math.sqrt((z0 - zc) * (z0 - zc) + (r0 - rc) * (r0 - rc));
  var re = Math.sqrt((z1 - zc) * (z1 - zc) + (r1 - rc) * (r1 - rc));
  var resMm = outputInch ? (0.0001 * 25.4) : 0.001;
  if (Math.abs(rs - re) > resMm + 1e-9) {
    refuse("arc start radius (" + rs.toFixed(4) + " mm) and end radius (" + re.toFixed(4) + " mm) do not agree to output resolution");
    return;
  }
  var rad = 0.5 * (rs + re);
  var crOut = lenVal(rad);
  if (!(crOut >= 0.010 && crOut <= 99999.999)) {
    refuse("arc radius CR=" + crOut.toFixed(4) + " is outside control range 0.010 to 99999.999");
    return;
  }

  // Full circle check (start == end in plane)
  if (Math.abs(z0 - z1) <= EPS && Math.abs(r0 - r1) <= EPS) {
    refuse("full circle in one block is not supported - split arcs at quadrants");
    return;
  }

  // Angles in right-handed G18 plane (u = Z, v = X radius):
  // In G18 viewed from +Y, CCW increases angle atan2(r - rc, z - zc).
  var a0 = Math.atan2(r0 - rc, z0 - zc);
  var a1 = Math.atan2(r1 - rc, z1 - zc);
  var TWO_PI = 2 * Math.PI;
  var HALF_PI = Math.PI / 2;

  // Build intermediate quadrant angles strictly between a0 and a1 in travel direction.
  var pts = [];
  if (!cw) {
    // CCW: increasing angle
    var endA = a1;
    while (endA <= a0 + 1e-9) endA += TWO_PI;
    var q = Math.floor(a0 / HALF_PI + 1e-9) * HALF_PI + HALF_PI;
    while (q < endA - 1e-6) {
      pts.push({ z: zc + rad * Math.cos(q), r: rc + rad * Math.sin(q) });
      q += HALF_PI;
    }
  } else {
    // CW: decreasing angle
    var endA2 = a1;
    while (endA2 >= a0 - 1e-9) endA2 -= TWO_PI;
    var q2 = Math.ceil(a0 / HALF_PI - 1e-9) * HALF_PI - HALF_PI;
    while (q2 > endA2 + 1e-6) {
      pts.push({ z: zc + rad * Math.cos(q2), r: rc + rad * Math.sin(q2) });
      q2 -= HALF_PI;
    }
  }
  pts.push({ z: z1, r: r1 });

  var gWord = cw ? "G2" : "G3";
  var crWord = "CR=" + fmtLen(rad);
  for (var i = 0; i < pts.length; i++) {
    var fw = feedWord(feedRate, configFeedMode);
    block([gWord, xWord(pts[i].r), zWord(pts[i].z), crWord, fw], true);
  }
}

function meridianArc(p) {
  var c = p.IJKIncrement || {};
  var yz = p.CircularPlane === "YZ";
  // Check helical move: any out-of-meridian displacement is refused.
  var startOff = yz ? Math.abs((has(p.StartX) ? p.StartX : orgX) - orgX) : Math.abs((has(p.StartY) ? p.StartY : orgY) - orgY);
  var endOff = yz ? Math.abs((has(p.X) ? p.X : orgX) - orgX) : Math.abs((has(p.Y) ? p.Y : orgY) - orgY);
  if (startOff > EPS || endOff > EPS) {
    refuse("arc in G19 or helical move off the turning meridian is not supported");
    return;
  }
  var r0 = radiusOf(p.StartX, p.StartY, "arc start");
  var r1 = radiusOf(p.X, p.Y, "arc end");
  var rc = yz ? radiusOf(orgX, c.J, "arc centre") : radiusOf(c.I, orgY, "arc centre");
  if (r0 === null || r1 === null || rc === null) return;
  if (!has(c.K)) { refuse("arc without a K centre word"); return; }

  var cw = p.CircularDirection === "CW";
  if (yz) cw = !cw;
  modalR = r1;
  emitQuadrantCrArcs(cw, p.StartZ, r0, p.Z, r1, c.K, rc, p.FeedRate);
}

function checkThreadSafety(leadMm) {
  if (cssOn) {
    refuse("threading in G96 (constant surface speed) is refused - use G97 constant rpm");
    return false;
  }
  if (!hasSpindleEncoder()) {
    refuse("threading requires a spindle encoder stated by the machine file");
    return false;
  }
  if (!(sRpm > 0)) {
    refuse("threading requires a positive spindle speed");
    return false;
  }
  var leadOut = lenVal(leadMm);
  if (!(leadOut >= 0.001 && leadOut <= 2000.000)) {
    refuse("thread lead " + leadOut.toFixed(4) + " is outside control range 0.001 to 2000.000");
    return false;
  }
  var rapid = machineRapidMax();
  var axisSpeed = sRpm * leadMm;
  if (rapid > 0 && axisSpeed > rapid + 1e-6) {
    refuse("thread axis speed (S * lead = " + axisSpeed.toFixed(1) + " mm/min) exceeds axis rapid speed " + rapid + " mm/min");
    return false;
  }
  return true;
}

function threadHalfTurn(p) {
  var c = p.IJKIncrement || {};
  if (!has(c.I) || !has(c.J)) {
    refuse("arc in G17 (XY) plane is not supported on a turning control");
    return;
  }
  var ok = Math.abs(c.I - orgX) <= EPS && Math.abs(c.J - orgY) <= EPS;
  var ax = p.StartX - c.I, ay = p.StartY - c.J, bx = p.X - c.I, by = p.Y - c.J;
  var rho0 = Math.sqrt(ax * ax + ay * ay);
  var rho1 = Math.sqrt(bx * bx + by * by);
  ok = ok && Math.abs(ax * by - ay * bx) <= 0.002 * Math.max(rho0, rho1, 1) && ax * bx + ay * by < 0;
  if (!ok) {
    refuse("arc in G17 (XY) plane is not supported on a turning control");
    return;
  }
  var dz = Math.abs(p.Z - p.StartZ);
  var lead = threadLead > 0 ? threadLead : 2 * dz;
  if (!(lead > 0)) { refuse("thread half-turn with no lead"); return; }
  if (!checkThreadSafety(lead)) return;

  var cw = p.CircularDirection === "CW";
  if (cw === spinRev) {
    refuse("thread half-turn hand disagrees with spindle direction " + (spinRev ? "M4" : "M3"));
    return;
  }
  if (Math.abs(rho0 - rho1) > EPS) {
    refuse("tapered or chip-break thread half-turn is not supported");
    return;
  }
  ensureFeedMode("G95");
  if (g33Pass && Math.abs(g33Pass.r - rho0) <= EPS && Math.abs(g33Pass.lead - lead) <= EPS) {
    g33Pass.z = p.Z;
  } else {
    flushG33Pass();
    g33Pass = { r: rho0, z: p.Z, lead: lead };
  }
}

function onCircular() {
  startPreamble();
  var p = properties;
  seatKnown = true;
  if (compG) {
    refuse("G2/G3 arc in the block that turns nose compensation on or off is refused");
    compG = "";
    compOn = false;
    return;
  }
  if (posed(p) || inThread || plainCycleIgnore || chainCut(p)) return;
  flushPendingRapids();
  if (p.CircularPlane === "XZ" || p.CircularPlane === "YZ") {
    flushG33Pass();
    meridianArc(p);
  } else {
    threadHalfTurn(p);
  }
}

// ---------------------------------------------------------- CYCLE99 (808D)
function useCycle99() {
  return !is801t() && String(opt("threadingMode", "cycle99")).toLowerCase() === "cycle99";
}

// Check every field of the ThreadCycle record before any CYCLE99 block is
// written. Returns null on pass or a named refusal string (way out:
// threadingMode=g33).
function cycle99Plan(p, r0, r1) {
  var nums = [
    p.Lead, p.ThreadHeight, p.FirstDepth, p.MinimumDepth, p.FinishAllowance,
    p.InfeedAngle, p.SpringPasses, p.PullOut, p.MajorDiameter, p.MinorDiameter,
    p.Z, p.EndZ
  ];
  for (var i = 0; i < nums.length; i++) {
    if (!has(nums[i])) return "the thread record is missing a required number - choose threadingMode=g33";
  }
  // #2878: CYCLE99 rapids the insert to pass depth at the approach start.
  if (p.StartInAir !== true) {
    return "StartInAir is not true (start point stands above material and CYCLE99 moves to pass depth at rapid) - start the thread in free air or choose threadingMode=g33";
  }
  if (p.Alternating === true) {
    return "Alternating flank infeed is not supported in CYCLE99 - choose threadingMode=g33";
  }
  if (p.RepeatEachDepth === true) {
    return "RepeatEachDepth is not supported in CYCLE99 (the cycle cuts each roughing depth once) - choose threadingMode=g33";
  }
  if (p.ChipBreakDips === true) {
    return "ChipBreakDips is not supported in CYCLE99 (the cycle states no chip-break dips) - choose threadingMode=g33";
  }
  if (has(p.Taper) && Math.abs(Number(p.Taper)) > 1e-9) {
    return "Taper (" + p.Taper + ") is not supported in CYCLE99 (longitudinal place 28 = 0 only) - choose threadingMode=g33";
  }
  if (!(p.ThreadHeight > 0)) {
    return "ThreadHeight (TDEP) must be positive - choose threadingMode=g33";
  }
  if (!(p.MajorDiameter > 0 && p.MinorDiameter > 0 && p.MinorDiameter < p.MajorDiameter)) {
    return "MajorDiameter/MinorDiameter (DM1/DM2) must be positive with MinorDiameter < MajorDiameter - choose threadingMode=g33";
  }
  if (!(r0 * r1 > 0)) {
    return "start and end points stand on different sides of the spindle axis - choose threadingMode=g33";
  }
  var isInternal = Math.abs(r0) < Math.abs(r1);
  if (!isInternal && Math.abs(r0) <= p.MajorDiameter / 2 - EPS) {
    return "external thread start point stands inside MajorDiameter - choose threadingMode=g33";
  }
  if (isInternal && Math.abs(r0) >= p.MinorDiameter / 2 + EPS) {
    return "internal thread start point stands outside MinorDiameter - choose threadingMode=g33";
  }
  if (!(p.FinishAllowance >= 0 && p.FinishAllowance < p.ThreadHeight - EPS)) {
    return "FinishAllowance (" + p.FinishAllowance + ") must be in [0, ThreadHeight) (one-pass thread cannot use CYCLE99) - choose threadingMode=g33";
  }
  if (!(p.FirstDepth > 0 && p.FirstDepth <= p.ThreadHeight + EPS)) {
    return "FirstDepth (" + p.FirstDepth + ") is outside (0, ThreadHeight] - choose threadingMode=g33";
  }
  if (!(p.MinimumDepth > 0 && p.MinimumDepth <= p.FirstDepth + EPS)) {
    return "MinimumDepth (" + p.MinimumDepth + ") is outside (0, FirstDepth] - choose threadingMode=g33";
  }
  if (!(p.SpringPasses >= 0 && p.SpringPasses <= 98 && Math.round(p.SpringPasses) === p.SpringPasses)) {
    return "SpringPasses (" + p.SpringPasses + ") must be an integer in 0..98 - choose threadingMode=g33";
  }
  if (!(p.PullOut >= 0)) {
    return "PullOut (" + p.PullOut + ") must not be negative - choose threadingMode=g33";
  }
  // Thread hand vs cut direction and spindle rotation (808T p. 224-225).
  if (p.Hand !== "right" && p.Hand !== "left") {
    return "Hand is not stated on the thread record - choose threadingMode=g33";
  }
  var span = Math.abs(p.EndZ - p.Z);
  if (!(span > EPS)) {
    return "zero thread length - choose threadingMode=g33";
  }
  var rev = (p.Hand === "right") === (p.EndZ > p.Z);
  if (rev !== spinRev) {
    return "Hand (" + p.Hand + ") cut " + (p.EndZ < p.Z ? "toward" : "away from") + " the chuck needs " + (rev ? "M4" : "M3") + ", but spindle runs " + (spinRev ? "M4" : "M3") + " - choose threadingMode=g33";
  }

  // InfeedAngle (included angle) -> IANG (half-angle from radial, 808T p. 226).
  var flank = Number(opt("cycle99FlankAngle", 60));
  var optIang = Number(opt("cycle99Iang", 0));
  if (Math.abs(optIang) > flank / 2 + 1e-9) {
    return "IANG option (" + optIang + " deg) exceeds half the tool flank angle (" + (flank / 2) + " deg) - choose threadingMode=g33";
  }
  if (p.InfeedAngle < 0) {
    return "InfeedAngle (" + p.InfeedAngle + " deg) must not be negative - choose threadingMode=g33";
  }
  var iang = Number(p.InfeedAngle) / 2;
  if (iang > flank / 2 + 1e-9) {
    return "InfeedAngle (" + p.InfeedAngle + " deg, IANG=" + iang + " deg) exceeds half the tool flank angle (" + (flank / 2) + " deg) - choose threadingMode=g33";
  }
  if (optIang !== 0 && Math.abs(optIang - iang) > 1e-6) {
    return "cycle99Iang option (" + optIang + " deg) disagrees with thread record InfeedAngle (IANG=" + iang + " deg) - choose threadingMode=g33";
  }

  // VARI (808T p. 227): 300101/300102 constant depth; 300103/300104 constant area.
  var roughDepth = p.ThreadHeight - p.FinishAllowance;
  var vari = 0;
  var nrc = 1;
  if (Math.abs(p.MinimumDepth - p.FirstDepth) <= EPS) {
    vari = isInternal ? 300102 : 300101;
    nrc = Math.max(1, Math.ceil(roughDepth / p.FirstDepth - 1e-9));
  } else {
    vari = isInternal ? 300104 : 300103;
    nrc = Math.max(1, Math.round((roughDepth / p.FirstDepth) * (roughDepth / p.FirstDepth)));
    if (nrc > 1) {
      var minStep = roughDepth * (1 - Math.sqrt((nrc - 1) / nrc));
      if (minStep < p.MinimumDepth - EPS) {
        return "MinimumDepth (" + p.MinimumDepth + " mm) clamps the constant-area roughing ladder (CYCLE99 last step " + minStep.toFixed(4) + " mm < MinimumDepth, and CYCLE99 has no minimum-depth parameter) - choose threadingMode=g33";
      }
    }
  }

  // Bound APP and ROP strictly inside the checked [p.Z, p.EndZ] span so
  // CYCLE99 never rapids or decelerates outside the verified approach/span.
  var app = Number(p.Lead);
  var rop = Number(p.PullOut);
  if (app + rop >= span - EPS) {
    return "APP (" + app + " mm) + ROP (" + rop + " mm) exceeds or equals the checked thread span (" + span.toFixed(3) + " mm) - choose threadingMode=g33";
  }
  var dir = p.EndZ < p.Z ? -1 : 1;
  var spl = (p.Z - orgZ) + dir * app;
  var fpl = (p.EndZ - orgZ) - dir * rop;
  var dm = isInternal ? p.MinorDiameter : p.MajorDiameter;

  return {
    spl: spl,
    fpl: fpl,
    dm: dm,
    app: app,
    rop: rop,
    iang: iang,
    nrc: nrc,
    nid: Math.round(p.SpringPasses),
    fal: Number(p.FinishAllowance),
    vari: vari,
    pit: Number(p.Lead)
  };
}

function onThreadCycle() {
  threadSeen = true;
  var p = properties;
  threadLead = has(p.Lead) ? Number(p.Lead) : 0;
  if (!useCycle99()) return;
  startPreamble();
  if (posed(p)) return;
  if (!checkThreadSafety(p.Lead)) return;

  var r0 = radiusOf(p.X, p.Y, "thread cycle start");
  var r1 = radiusOf(p.EndX, p.EndY, "thread cycle end");
  if (r0 === null || r1 === null) return;

  var plan = cycle99Plan(p, r0, r1);
  if (typeof plan === "string") {
    refuse("CYCLE99 threading cycle refused - " + plan);
    return;
  }

  flushPendingRapids();
  ensureFeedMode("G95");
  block(["G0", xWord(r0), zWord(p.Z)], true);
  // 808T p. 223-224: 28 parameters (places 17-23 and 25-27 are 0, place 24 is PITA=1, place 28 is 0 longitudinal)
  var params = [
    fmtLen(plan.spl), fmtLen(plan.dm), fmtLen(plan.fpl), fmtLen(plan.dm),
    fmtLen(plan.app), fmtLen(plan.rop), fmtLen(p.ThreadHeight), fmtLen(plan.fal),
    fmtNum(plan.iang, 3), "0", ni(plan.nrc), ni(plan.nid),
    fmtNum(plan.pit, 4), ni(plan.vari), "1", "0",
    "0", "0", "0", "0", "0", "0", "0",
    "1",
    "0", "0", "0",
    "0"
  ];
  block(["CYCLE99(" + params.join(",") + ")"], false);
  inThread = true;
}

function onThreadCycleEnd() {
  flushG33Pass();
  inThread = false;
  threadSeen = false;
  threadLead = 0;
}

// ------------------------------------------------------- canned cycles
function onCycle() {
  inCycleHook = true;
  startPreamble();
  flushG33Pass();
  var p = properties;
  if (posed(p)) return;

  var r = radiusOf(p.X, p.Y, "cycle");
  if (r === null) return;
  if (Math.abs(r) > EPS) {
    refuse("drilling cycle off the spindle axis - a lathe without driven tools drills on the centre line only");
    return;
  }

  var ctype = String(p.CycleType || "DRILL");
  if (ctype === "BORE" || ctype === "BACKBORE" || ctype === "FINEBORE") {
    refuse("CYCLE86 boring cycle is not supported on a lathe without TRANSMIT and a driven tool");
    return;
  }

  if (is801t() && opt("lcycOutput", false) === true) {
    refuse("801T LCYC cycles and R parameter output are refused until a later issue specifies them");
    return;
  }
  if (opt("WcsRotation", "") === "control") {
    refuse("programmable frame commands (G158, TRANS, ATRANS, ROT, SCALE, MIRROR) are not supported");
    return;
  }

  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    refuse("drilling cycle has no feed rate");
    return;
  }

  var rfp = has(p.R) ? Number(p.R) : null;
  var dp = has(p.Z) ? Number(p.Z) : null;
  if (rfp === null || dp === null) {
    refuse("drilling cycle is missing RFP or DP");
    return;
  }
  var rtp = has(hopZ) ? Number(hopZ) : (has(clearZ) ? Number(clearZ) : (rfp + 2.0));
  if (!(rtp > rfp + EPS)) {
    refuse("drilling cycle RTP (" + rtp + ") must be strictly above RFP (" + rfp + ")");
    return;
  }
  if (!(dp < rfp - EPS)) {
    refuse("drilling cycle DP (" + dp + ") must be below RFP (" + rfp + ")");
    return;
  }

  var dwell = has(p.P) ? Number(p.P) : 0;
  if (dwell < 0) {
    refuse("drilling cycle dwell must not be negative");
    return;
  }

  if (ctype === "PECK" || ctype === "DEEP") {
    if (!(has(p.Q) && p.Q > 0)) {
      refuse("drilling cycle peck depth must be positive");
      return;
    }
  }

  var isFloatingTap = (ctype === "FLOATINGTAP") || (ctype === "TAP" && String(p.TappingMode || "") === "floating");
  var isRigidTap = (ctype === "TAP" && !isFloatingTap);
  var isTap = isRigidTap || isFloatingTap;
  if (isTap && cssOn) {
    refuse("tapping while G96 constant surface speed is active is refused - use G97 constant rpm");
    return;
  }
  if (isRigidTap && !hasPositionControlledSpindle()) {
    refuse("rigid tap (CYCLE84) requires a position-controlled spindle stated by the machine file");
    return;
  }

  // 801T (or 808D with useCycles=false): plain G0/G1 moves (no LCYC, no R parameters).
  if (is801t() || opt("useCycles", true) === false) {
    if (isTap && !(sRpm > 0)) {
      refuse("tapping requires a positive spindle speed");
      return;
    }
    // 801T p. 137; 808T p. 123: select G17 before the first Z move so the
    // drill/tap/reamer length offset acts along Z; endPreamble restores G18.
    if (!inDrillPlane) {
      block(["G17"], false);
      inDrillPlane = true;
    }
    flushPendingRapids();
    if (isTap) {
      var pitch = p.FeedRate / sRpm;
      ensureFeedMode("G95");
      block(["G0", xWord(0), zWord(rfp)], true);
      block(["G1", zWord(dp), "F" + fmtFeed(pitch)], true);
      if (dwell > 0) emitDwell(dwell);
      block([spinRev ? "M3" : "M4"], false);
      block(["G1", zWord(rfp), "F" + fmtFeed(pitch)], true);
      block([spinRev ? "M4" : "M3"], false);
      cycX = p.X; cycY = p.Y; cycR = rfp;
      inCycle = true;
      return;
    }
    plainCycleDwell = dwell;
    plainCycleFloor = dp;
    plainCycleIgnore = false;
    inCycle = false;
    return;
  }

  // 808D standard cycles (CYCLE81, CYCLE82, CYCLE83, CYCLE84, CYCLE840, CYCLE85)
  // Validate all cycle-specific parameters BEFORE emitting G17 or approach moves.
  var rtpW = fmtLen(rtp - orgZ);
  var rfpW = fmtLen(rfp - orgZ);
  var sdisW = fmtLen(0);
  var dpW = fmtLen(dp - orgZ);

  var frf = 1.0;
  var pitch84 = 0;
  var enc = 0;
  var sdr = 0;
  var pitch840 = 0;
  if (ctype === "PECK" || ctype === "DEEP") {
    frf = Number(opt("cycle83Frf", 1.0));
    if (!(frf >= 0.001 && frf <= 1.0)) {
      refuse("CYCLE83 FRF (" + frf + ") must be in 0.001 to 1");
      return;
    }
  } else if (isRigidTap) {
    if (outputInch) {
      refuse("CYCLE84 rigid tap in inch mode (G700) is refused because the 808D manual sheet (808T p. 175, p. 177) states PIT in mm without confirming G700 scaling - use useCycles=false or metric units (mm)");
      return;
    }
    if (!(sRpm > 0)) {
      refuse("CYCLE84 rigid tap requires a positive spindle speed");
      return;
    }
    pitch84 = p.FeedRate / sRpm;
    if (!(pitch84 >= 0.001 && pitch84 <= 2000.0)) {
      refuse("CYCLE84 pitch " + pitch84.toFixed(4) + " is outside valid range 0.001 to 2000");
      return;
    }
  } else if (isFloatingTap) {
    enc = hasSpindleEncoder() ? 0 : 1;
    sdr = Math.round(Number(opt("cycle840Sdr", 0)));
    if (sdr !== 0 && sdr !== 3 && sdr !== 4) {
      refuse("CYCLE840 SDR (" + sdr + ") must be 0, 3 or 4");
      return;
    }
    if (enc === 1 && sdr !== 3 && sdr !== 4) {
      refuse("CYCLE840 tap without spindle encoder requires SDR=3 or SDR=4");
      return;
    }
    if (enc === 0) {
      if (outputInch) {
        refuse("CYCLE840 tap with encoder in inch mode (G700) is refused because the 808D manual sheet does not confirm G700 scaling for PIT - use useCycles=false or metric units (mm)");
        return;
      }
      if (!(sRpm > 0)) {
        refuse("CYCLE840 tap with encoder requires a positive spindle speed");
        return;
      }
      pitch840 = p.FeedRate / sRpm;
      if (!(pitch840 >= 0.001 && pitch840 <= 2000.0)) {
        refuse("CYCLE840 pitch " + pitch840.toFixed(4) + " is outside valid range 0.001 to 2000");
        return;
      }
    }
  } else if (ctype !== "DRILL" && ctype !== "SPOT" && ctype !== "REAM") {
    refuse("unsupported drilling cycle type: " + ctype);
    return;
  }

  // 808T p. 123: select G17 before the first Z move so the drill/tap/reamer
  // length offset acts along Z across approach, cycle, and final retract.
  // endPreamble() restores G18 after the last retract.
  if (!inDrillPlane) {
    block(["G17"], false);
    inDrillPlane = true;
  }
  flushPendingRapids();

  if (ctype === "DRILL" || ctype === "SPOT") {
    var fw = feedWord(p.FeedRate, configFeedMode);
    block(["G0", xWord(0), zWord(rfp), fw], true);
    if (dwell > 0) {
      block(["CYCLE82(" + [rtpW, rfpW, sdisW, dpW, "", fmtNum(dwell, 3)].join(",") + ")"], false);
    } else {
      block(["CYCLE81(" + [rtpW, rfpW, sdisW, dpW].join(",") + ")"], false);
    }
  } else if (ctype === "PECK" || ctype === "DEEP") {
    var fdep = Math.max(dp, rfp - p.Q);
    var vari = ctype === "DEEP" ? 1 : 0;
    var fw83 = feedWord(p.FeedRate, configFeedMode);
    block(["G0", xWord(0), zWord(rfp), fw83], true);
    // 17 parameters (808T p. 171-174); AXN=3 selects Z (3rd axis) under G17.
    var p83 = [
      rtpW, rfpW, sdisW, dpW, "",
      fmtLen(fdep - orgZ), "", "0",
      fmtNum(dwell, 3), "0", fmtNum(frf, 3), ni(vari),
      "3", "", "0", "0", "0"
    ];
    block(["CYCLE83(" + p83.join(",") + ")"], false);
  } else if (isRigidTap) {
    ensureFeedMode("G95");
    var signedPit = spinRev ? -pitch84 : pitch84;
    var sdac = spinRev ? 4 : 3;
    block(["G0", xWord(0), zWord(rfp)], true);
    // 18 parameters (808T p. 175-177): MPIT omitted, PIT signed in mm, AXN=3 selects Z under G17, PSYS places 14 & 15 = 0.
    var p84 = [
      rtpW, rfpW, sdisW, dpW, "",
      fmtNum(dwell, 3), ni(sdac), "", fmtNum(signedPit, 4),
      "0", fmtNum(sRpm, 3), "0",
      "3", "0", "0", "0", "0", "0"
    ];
    block(["CYCLE84(" + p84.join(",") + ")"], false);
  } else if (isFloatingTap) {
    var sdac840 = spinRev ? 4 : 3;
    ensureFeedMode("G95");
    var pit840 = "";
    if (enc === 0) {
      pit840 = fmtNum(pitch840, 4);
      block(["G0", xWord(0), zWord(rfp)], true);
    } else {
      // Without encoder: set path feed before call and leave MPIT and PIT empty (808T p. 182).
      var fw840 = feedWord(p.FeedRate, "G95");
      block(["G0", xWord(0), zWord(rfp), fw840], true);
    }
    // 12 parameters (808T p. 179-182); AXN=3 selects Z under G17.
    var p840 = [
      rtpW, rfpW, sdisW, dpW, "",
      fmtNum(dwell, 3), ni(sdr), ni(sdac840), ni(enc),
      "", pit840, "3"
    ];
    block(["CYCLE840(" + p840.join(",") + ")"], false);
  } else if (ctype === "REAM") {
    var fw85 = feedWord(p.FeedRate, configFeedMode);
    var feedNum = (activeFeedMode === "G95" && sRpm > 0) ? fmtFeed(p.FeedRate / sRpm) : fmtFeed(p.FeedRate);
    block(["G0", xWord(0), zWord(rfp), fw85], true);
    // CYCLE85(RTP, RFP, SDIS, DP, DPR, DTB, FFR, RFF) (808T p. 183-184)
    var p85 = [rtpW, rfpW, sdisW, dpW, "", fmtNum(dwell, 3), feedNum, feedNum];
    block(["CYCLE85(" + p85.join(",") + ")"], false);
  }

  cycX = p.X; cycY = p.Y; cycR = rfp;
  seatKnown = true;
  inCycle = true;
}

function onCycleEnd() {
  inCycleHook = false;
}

// ------------------------------------------------------------ unsupported ops
function onTouch() { refuse("probing is not supported by this Sinumerik turning post"); }
function onRetreat() { refuse("probing is not supported by this Sinumerik turning post"); }
function onGuard() { refuse("probing is not supported by this Sinumerik turning post"); }

// ------------------------------------------------------------ footer
function onClose() {
  endPreamble();
  block(["M2"]);
}
