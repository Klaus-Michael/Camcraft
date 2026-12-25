// Brother HS series wire EDM post (#7518), written for the HS-70A. Its
// structure follows this repo's generic wire post (wire-iso.cps, #533).
// Provenance, behaviour only (no manual text is copied; the facts and
// their pages are in docs/decisions/7518-brother-hs-wire-post.md):
// - Brother HS-70A Wire EDM Safety and Operation Manual (2004): the start
//   point workflow (pp. 48-50), program selection by number (p. 51),
//   M02 / M30 end the run (p. 55);
// - Brother HS-50A Maintenance Manual (1999), alarm list: 128 characters
//   per block, one M code per block, comments open and close in one block,
//   no program without M02 / M30, I/J and R never together, offset and
//   taper start on a line, G40 / G250 at the threading point (pp. 109-122,
//   181), the condition call G210 U (p. 109, OCR of a scan);
// - Brother HS-300 Wire EDM User's Guide (1987): G01 / G02 / G03 with I J
//   from the arc start, G42 H, M00 hold, M02 end (pp. 35, 128-130), and a
//   dealer note bound in it (pp. 2-4): I J incremental, integer words on
//   the older controls, RS-232C 4800 8N1.
// Not verified on a control. The defaults are the most common ISO forms
// where the manuals say nothing; each such default is a declared option,
// and the open questions are in docs/user-guide/brother-hs70a-first-test.md.
description = "Brother HS wire EDM (HS-70A; RS-274 motion, G92 start point, conditions loaded at the control)";
vendor = "Camcraft";
legal = "Original clean-room work; Brother manuals for behaviour only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "ascii";
capabilities = 1;
wireEdm = true;            // voices PARAM EdmCondition
afterModes = true;         // reads PARAM AfterOperation (both stops are M00; home refused)
programUnits = "mm inch";  // #902: the document's unit (postOptions.Units)
explains = "paren";
lineEnding = "lf";         // onOpen sets "crlf" from the lineEnding option

declaredOptions = {
  numberFormat: {
    type: "enum", title: "Number format", group: "Brother",
    description: "Decimal point words (X12.5), or integer micrometre words (X12500) as the older HS controls read them (mm only)",
    choices: [{ id: "decimal", title: "Decimal point (X12.5)" }, { id: "micron", title: "Integer um (X12500)" }],
    default: "decimal",
  },
  startPoint: {
    type: "enum", title: "Start point", group: "Brother",
    description: "G92: the wire stands on the first start point at cycle start. Work offset: the control's work zero is set, and the program moves to the start point",
    choices: [{ id: "g92", title: "G92 X Y at the first start point" }, { id: "work-offset", title: "Work offset word (G54..)" }],
    default: "g92",
  },
  unitWord: { type: "boolean", title: "Write G21 / G20", group: "Brother", description: "Write the unit word in the header", default: true },
  programNumber: { type: "boolean", title: "Write the O line", group: "Brother", description: "Write O and the program number after the first %", default: true },
  conditionCall: {
    type: "enum", title: "Condition call", group: "Brother",
    description: "Stop: an M00 stop and a note, the operator loads the condition at the control. G210: G210 U<condition number> (not confirmed)",
    choices: [{ id: "stop", title: "M00 stop and note" }, { id: "g210", title: "G210 U<n>" }],
    default: "stop",
  },
  lineEnding: {
    type: "enum", title: "Line ending", group: "Format",
    description: "The end of each program line",
    choices: [{ id: "lf", title: "LF" }, { id: "crlf", title: "CR LF" }],
    default: "lf",
  },
};

// Determinism law: no timestamps, no randomness.

var BLOCK_MAX = 128;       // HS-50A alarm 8707

// ---------------------------------------------------------------- state
var inch = false, micron = false, g92 = true, g210 = false;
var wcsWord = "";
var orgX = 0, orgY = 0;
var opName = "", opKind = "", setupName = "";
var condition = "", side = "", afterOp = "";
var inSection = false;
var threaded = false;
var threadOutside = false;  // the section starts outside the stock (PARAM WireThreadOutside)
var started = false;       // the G92 start point is written
var cutZ = null;
var skim = 0;
var skimPending = false;
var taper = 0, fourAxis = "", dialect = "";
var uv = null, angleNext = null;
var WIRE_NUMBERS = ["WireTaper", "WirePlane", "WireAngle", "WireU", "WireV"];
var notFinite = "";
var machineOkay = false;
var refused = {};

// ------------------------------------------------------------ helpers
function has(v) { return typeof v === "number" && isFinite(v); }
function opt(key, dflt) {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions[key] : undefined;
  return o === undefined || o === null ? dflt : o;
}
function trim(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// A decimal word always carries its point: an HS control may read a word
// without one in micrometres. An integer word is whole micrometres.
function pt(s) {
  s = s.replace(/0+$/, "");
  return (s === "-0." || s === "-.") ? "0." : s;
}
function fu(v) {
  if (micron) {
    var n = Math.round(Number(v) * 1000);
    return String(n === 0 ? 0 : n);
  }
  return pt(Number(inch ? v / 25.4 : v).toFixed(inch ? 5 : 3));
}
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }
function arcWord(k, v) { return k === "Z" ? "" : wo(k, v, k === "X" ? orgX : orgY); }
function msg(s) { if (typeof message === "function") message(s); else writeln("(" + s + ")"); }
function refuse(key, s) {
  if (refused[key]) return;
  refused[key] = true;
  msg(s);
}
function who() { return opName ? "operation " + opName + ": " : ""; }
// One block: the words, the explain comment if it fits, and the control's
// two block laws - at most 128 characters, at most one M code.
function block(words, noExplain) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length === 0) return;
  var line = a.join(" ");
  var executable = line.replace(/\([^)]*\)/g, " ");
  var ms = executable.match(/(^|\s)M\d+/g);
  if (ms && ms.length > 1) {
    refuse("twom" + line, "block " + JSON.stringify(line) + " holds " + ms.length + " M codes - the Brother control reads one M code in a block");
    return;
  }
  var c = noExplain ? "" : explain(a);
  if (c && line.length + 1 + c.length <= 80) line += " " + c;
  if (line.length > BLOCK_MAX) {
    refuse("long" + line, "block of " + line.length + " characters - the Brother control reads at most " + BLOCK_MAX + " in a block");
    return;
  }
  writeln(line);
}
// A name or a comment: printable ASCII, no delimiters, one line.
function clean(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = t.replace(/[()%;]/g, " ").replace(/[^\x20-\x7E]/g, "?").replace(/\s+/g, " ").trim();
  return t.length > 100 ? t.substring(0, 100).trim() : t;
}
// A comment block, upper case (inside the 128-character block law).
function note(s) { block(["(" + clean(s).toUpperCase() + ")"], true); }
function onComment(s) { note(commentText(s)); }
function at(x, y) { return wo("X", x, orgX) + " " + wo("Y", y, orgY); }

// ------------------------------------------------------------- machine
function machineName() {
  var m = typeof machine !== "undefined" ? machine : null;
  return (m && (m.model || m.name)) || "no machine";
}
function machineOk() {
  var m = typeof machine !== "undefined" ? machine : null;
  if (!m || m.kind !== "wire_edm") {
    refuse("kind", "the Brother wire post writes wire words only a wire EDM reads - machine " + machineName() + " is not declared kind wire_edm");
    return false;
  }
  if (m.rotaries && m.rotaries.length > 0) {
    refuse("rotary", "machine " + machineName() + " states a rotary axis - this post writes a 2-axis wire cut only");
    return false;
  }
  if (m.edm && m.edm.awt === true) {
    // The HS-70A thread code (M522 on the HS-50A) and its wire cut code
    // are not confirmed: the operator threads and cuts at M00 stops.
    machineAwtNote = true;
  }
  return true;
}
var machineAwtNote = false;

// -------------------------------------------------------------- header
function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions && postOptions.Units === "inch";
  micron = opt("numberFormat", "decimal") === "micron";
  g92 = opt("startPoint", "g92") !== "work-offset";
  g210 = opt("conditionCall", "stop") === "g210";
  if (opt("lineEnding", "lf") === "crlf") lineEnding = "crlf";
  machineOkay = machineOk();
  if (micron && inch) {
    refuse("microninch", "number format Integer um writes micrometres - post this inch document with the Decimal point format");
    machineOkay = false;
  }
  writeln("%");
  if (opt("programNumber", true) !== false) {
    var n = typeof program !== "undefined" && program && has(program.number) ? program.number : 1;
    if (n < 1 || n > 9999 || Math.floor(n) !== n) {
      refuse("onum", "program number " + n + " - the O line holds 1 to 9999");
    } else {
      block(["O" + ("000" + n).slice(-4)], true);
    }
  }
  var title = typeof program !== "undefined" && program && program.comment ? program.comment : machineName();
  note(title);
  note("BROTHER HS WIRE POST - NOT VERIFIED ON A CONTROL - CHECK BEFORE CUTTING");
  note("WIRE NOT THREADED AT START");
  if (machineAwtNote) note("AWT CODES NOT CONFIRMED - THREAD AND CUT AT THE M00 STOPS");
  if (micron) note("WORDS IN INTEGER MICROMETRES");
  var words = [];
  if (opt("unitWord", true) !== false) words.push(inch ? "G20" : "G21");
  words.push("G90");
  block(words);
}

function onParameter(name, value) {
  if (WIRE_NUMBERS.indexOf(name) >= 0 && !has(value)) {
    notFinite = name;
    refuse("nf" + name + opName, who() + "PARAM " + name + " is not a finite number (" + (value === null || value === undefined ? "null" : value === "" ? "an empty text" : clean(value)) + ") - refused, the wire post writes no cut from it");
    return;
  }
  if (name === "WorkOffset" && value) wcsWord = String(value);
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") opKind = clean(value);
  else if (name === "SetupName") setupName = clean(value);
  else if (name === "EdmCondition") {
    condition = String(value === null || value === undefined ? "" : value);
    if (threaded) skimPending = true;
  }
  else if (name === "WireSide") side = String(value).toLowerCase();
  else if (name === "WireThreadOutside") threadOutside = value === true || value === "true";
  else if (name === "AfterOperation") afterOp = String(value);
  else if (name === "WireTaper" && has(value)) taper = Number(value);
  else if (name === "WireFourAxis") fourAxis = String(value);
  else if (name === "WireTaperDialect") dialect = String(value);
  else if (name === "WireAngle" && has(value)) angleNext = Number(value);
  else if (name === "WireU" && has(value)) uv = [Number(value), uv !== null ? uv[1] : null];
  else if (name === "WireV" && has(value) && uv !== null) uv = [uv[0], Number(value)];
  else if (name === "SpindleSpeed" && has(value) && Number(value) > 0) {
    refuse("rpm" + opName, who() + "states " + Math.round(Number(value)) + " rpm - a wire EDM turns no spindle");
  }
}

function onToolChange(number, name) {
  refuse("tool" + opName, who() + "changes to tool " + number + " - a wire EDM mounts no tool (the wire is the condition's)");
}

// ------------------------------------------------------------- section
function conditionOk(id) {
  if (g210) return /^[0-9]{1,3}$/.test(id) && Number(id) > 0;
  return /^[A-Za-z0-9._-]+$/.test(id);
}
function conditionRefusal(id) {
  return who() + "condition id " + JSON.stringify(id) + (g210
    ? " is not a condition number 1 to 999 - the G210 U word holds the number of a stored condition"
    : " is not one word the control can read");
}

function onSection() {
  inSection = true;
  threaded = false;
  skim = 0;
  skimPending = false;
  cutZ = null;
  if (condition === "") {
    refuse("op" + opName, who() + "is not wire EDM work (no EDM condition) - the wire post posts Wire Contour operations only");
    return;
  }
  if (!conditionOk(condition)) refuse("cid" + opName, conditionRefusal(condition));
  // The taper-on code and the angle word of the HS-70A are not known
  // (the HS-50A manual names only G250, the cancel): no taper is written.
  if (taper !== 0 || fourAxis !== "" || dialect === "angle") {
    refuse("taper" + opName, who() + (fourAxis !== "" ? "is a 4-axis cut" : "is tapered") + " - the Brother HS taper code is not confirmed, this post writes a vertical 2-axis cut only");
  }
  note(opName + (opKind ? " - " + opKind : ""));
  if (setupName) note("SETUP " + setupName);
  if (side) note(side === "centre"
    ? "SIDE CENTRE - CENTRE-LINE SLIT, NO KERF IN THE PATH"
    : "SIDE " + side + " - KERF IN THE PATH, NO CONTROL OFFSET");
  if (!g92 && wcsWord) block([wcsWord]);
}

function openRun() { return side === "left" || side === "right" || side === "centre"; }
function conditionBlock() {
  if (g210) block(["G210", "U" + Number(condition)], true);
}
function conditionNote() {
  if (!g210) note("LOAD CONDITION " + condition + " AT THE CONTROL");
}

// The first motion of a section: the start point, the wire threaded,
// the condition, offset cancelled (G40 at the threading point).
function startCut(p) {
  if (threaded) return skimPending ? startSkim() : true;
  if (!machineOkay || condition === "" || !conditionOk(condition)) return false;
  if (taper !== 0 || fourAxis !== "" || dialect === "angle") return false;
  if (!has(p.StartX) || !has(p.StartY)) {
    refuse("start" + opName, who() + "the path states no threading point - regenerate it");
    return false;
  }
  if (g92 && !started) {
    // The operator stands the wire on this point (edge find or hole
    // centring, wire vertical) before cycle start; G92 names it.
    note("BEFORE START PUT THE WIRE ON " + at(p.StartX, p.StartY) + " - WIRE VERTICAL");
    block(["G92", wo("X", p.StartX, orgX), wo("Y", p.StartY, orgY)]);
  } else {
    block(["G0", wo("X", p.StartX, orgX), wo("Y", p.StartY, orgY)]);
  }
  started = true;
  note(openRun() ? "THREAD THE WIRE AT THE RUN-IN POINT" : (threadOutside ? "THREAD THE WIRE OUTSIDE THE STOCK AT " + at(p.StartX, p.StartY) : "THREAD THE WIRE AT THE START HOLE"));
  conditionNote();
  block(["M00"]);
  conditionBlock();
  block(["G40"]);
  threaded = true;
  cutZ = has(p.StartZ) ? p.StartZ : null;
  return true;
}

// A skim pass: the wire stays threaded; the program stops so that the
// operator loads the skim's condition (HS-300 p. 128: an M00 to change
// the condition for the second cut), or calls it by G210.
function startSkim() {
  skimPending = false;
  if (condition === "" || !conditionOk(condition)) {
    refuse("skim" + opName, conditionRefusal(condition));
    return false;
  }
  skim++;
  note("SKIM " + skim);
  if (!g210) {
    conditionNote();
    block(["M00"]);
  }
  conditionBlock();
  block(["G40"]);
  return true;
}

function cutOk(p) {
  if (!inSection || condition === "") {
    refuse("free" + opName, who() + "a move outside a wire section - refused");
    return false;
  }
  if (has(p.A) || has(p.B) || has(p.C)) {
    refuse("tilt" + opName, who() + "a posed move - this post writes a 2-axis (vertical wire) cut only");
    return false;
  }
  if (notFinite !== "") return false;
  if (!startCut(p)) return false;
  if (has(p.Z) && cutZ !== null && Math.abs(p.Z - cutZ) > 0.0005) {
    refuse("z" + opName, who() + "a move changes Z - a 2-axis wire cut rides one programmed plane");
    return false;
  }
  return true;
}

function onRapid() {
  var p = properties;
  if (threaded) {
    if (!openRun()) {
      refuse("rapid" + opName, who() + "a rapid with the wire threaded through the work - refused");
      return;
    }
    if (!has(p.X) || !has(p.Y)) {
      refuse("rapidxy" + opName, who() + "a pass boundary travel move states no X Y - regenerate the path");
      return;
    }
    note("CUT THE WIRE AT THE RUN-OUT POINT");
    block(["M00"]);
    block(["G0", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    note("THREAD THE WIRE AT THE RUN-IN POINT");
    block(["M00"]);
    return;
  }
  if (!inSection || condition === "") refuse("free" + opName, who() + "a move outside a wire section - refused");
}

function onLinear() {
  var p = properties;
  if (!cutOk(p)) return;
  if (uv !== null || angleNext !== null) {
    uv = null;
    angleNext = null;
    refuse("lean" + opName, who() + "a leaning move - the Brother HS taper code is not confirmed, this post writes a vertical 2-axis cut only");
    return;
  }
  // No F word: the condition sets the cutting rate (HS-300 programs).
  block(["G1", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
}

function onCircular() {
  var p = properties;
  if (p.CircularPlane && p.CircularPlane !== "XY") {
    refuse("plane" + opName, who() + "an arc in the " + p.CircularPlane + " plane - a 2-axis wire cut is flat");
    return;
  }
  if (!cutOk(p)) return;
  if (uv !== null) {
    uv = null;
    refuse("uvarc" + opName, who() + "a tapered arc - this post writes a vertical 2-axis cut only");
    return;
  }
  // I J: increments from the written start (Brother reads them so),
  // fitted to a 0.002 mm radius check; a full circle is no arc block.
  var fit = arcCentreFit(arcShapeOf(p), {
    word: arcWord, fmt: fu, rel: function (k, v) { return v - (k === "X" ? orgX : orgY); },
    unit: micron ? 0.001 : (inch ? 25.4 : 1),
    step: micron ? 1 : (inch ? 0.00001 : 0.001),
    tol: micron ? 2 : (inch ? 0.002 / 25.4 : 0.002)
  });
  var fate = arcFate(arcWord, fit ? fit.inc : arcIncOf(fu));
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  if (fit && !fit.ok) {
    refuse("arcfit" + opName, who() + "an arc whose start radius and end radius differ by more than 0.002 mm as written - regenerate the toolpath");
    return;
  }
  var c = p.IJKIncrement || {};
  block([
    p.CircularDirection === "CW" ? "G2" : "G3",
    wo("X", p.X, orgX), wo("Y", p.Y, orgY),
    fit ? "I" + fit.text.X : (has(c.I) && has(p.StartX) ? "I" + fu(c.I - p.StartX) : ""),
    fit ? "J" + fit.text.Y : (has(c.J) && has(p.StartY) ? "J" + fu(c.J - p.StartY) : ""),
  ]);
}

function onCycle() {
  refuse("cycle" + opName, who() + "a canned cycle - a wire EDM has no drilling cycle");
}

// The section's end: stop to cut the wire (and remove the slug), then
// the operator's stop if the operation asks for one. Both stops are M00:
// M01 is not confirmed on the HS control.
function onSectionEnd() {
  if (threaded) {
    note(openRun() ? "CUT THE WIRE AT THE RUN-OUT POINT" : "CUT THE WIRE - REMOVE THE SLUG");
    block(["M00"]);
  }
  if (afterOp === "optional-stop" || afterOp === "stop") {
    note("OPERATOR STOP");
    block(["M00"]);
  } else if (afterOp === "home") {
    refuse("home" + opName, who() + "asks a trip home - the Brother wire post states no home position; set the operation to Continue");
  }
  inSection = false;
  threaded = false;
  skim = 0;
  skimPending = false;
  condition = "";
  side = "";
  threadOutside = false;
  afterOp = "";
  taper = 0;
  fourAxis = "";
  dialect = "";
  uv = null;
  angleNext = null;
  notFinite = "";
}

// ------------------------------------------------------------ footer
function onClose() {
  if (threaded) refuse("open", "the program ends with the wire threaded - refused");
  block(["M02"]);
  writeln("%");
}
