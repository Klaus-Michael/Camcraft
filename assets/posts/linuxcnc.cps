// Generic LinuxCNC 3-axis milling post (#2303). Provenance: the public
// LinuxCNC G-code reference and M-code reference (linuxcnc.org/docs,
// version 2.9: "G Codes", "M Codes", "O Codes", "Comments", "Messages",
// numbered parameters) and RS-274 / ISO 6983 for the words both share -
// behavior only, per this repo's Clean-Room Protocol. The hook contract
// from Autodesk's published post docs. No vendor or CAM post script text
// and no other CAM's output used; original work. Structure follows our
// own tormach.cps (the PathPilot post, which runs the same interpreter),
// with the PathPilot assumptions taken out: no machine Z0-is-the-top
// convention, no G30 before each tool change, no belt-range notes, no
// PathPilot tool-table range. Coolant handling follows our own
// grblhal.cps. The 4th axis (#6743, an A rotary about X stated by the
// machine file) follows our own tormach.cps (#785, #796), from the same
// LinuxCNC reference: A is in degrees ("Machine Configuration" /
// "Coordinate Systems"), G93 inverse time and the G94 feed of a move
// that turns a rotary ("G93, G94, G95: Feed Rate Mode", "Feed Rate"),
// and the INI's [AXIS_A] WRAPPED_ROTARY and MIN_LIMIT / MAX_LIMIT
// ("INI Configuration") - behaviour only. The goldens lock this file's
// decisions.
description = "LinuxCNC (3-axis mill, A indexing and wrapped A about X (G93) when the machine states an A, G20/G21 from the document, G73/G81/G82/G83/G84 floating/G85/G86/G89, G33.1 rigid tap, G2/G3 with G91.1, G99, G38.2 probing)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "ngc";
setCodePage = "utf-8";
capabilities = 1; // reference contract: integer feature mask (bit 1 = milling)
axisInversion = true; // verified on the engine's mirrored stream for a flipped WCS X/Y and an inverted machine X/Y (#2475): trace equivalence test + golden
workOffsetIndex = true; // reads PARAM WorkOffset as the 1-based offset number (#931)
workOffsetMax = 9;      // LinuxCNC G-code reference: G54-G59.3 select coordinate systems 1-9
coolantModes = true;    // reads PARAM Coolant (#112/#150)
afterModes = true;      // reads PARAM AfterOperation (stop / optional stop) and PARAM SetupChange; a trip home is refused by name
palletChange = true;    // reads PARAM Pallet (#5556); M60 only after a retract, and only between the two named pallets of a shuttle
floatingTapping = true; // a floating-holder tap posts as G84 (LinuxCNC: not spindle-synchronized)
uprightReturn = true;   // #6743: on an A machine each section lifts Z and writes its A (A0 upright) before its first X/Y traverse (indexFor); pinned by upright_after_tilt.rs
manualToolChange = ["manual"]; // #4548: on a manual machine it writes its own stop after each T<n> M6 (manualStop)
manualLoadTools = true;   // #7144: a tool loaded by hand gets a load and an unload stop (MSG + M0), never T M6
programUnits = "mm inch"; // #902: writes the document's unit (postOptions.Units), G21 / G20
endUnits = "G20 G21";     // #2189: switches end units before the program end when asked
explains = "paren";       // LinuxCNC parenthesized comments; the shared helper keeps them inert
explainWords = {
  "G33.1": "RIGID TAP, SPINDLE SYNCED", // LinuxCNC G-code reference, G33.1 Rigid Tapping
  "G38.2": "PROBE TOWARD CONTACT",      // LinuxCNC G-code reference, G38.2-G38.5
  "G38.3": "PROBE TOWARD CONTACT, NO ERROR", // LinuxCNC G-code reference, G38.2-G38.5
  "G59.1": "WORK OFFSET 7", // LinuxCNC G-code reference, G54-G59.3: coordinate system 7
  "G59.2": "WORK OFFSET 8", // LinuxCNC G-code reference, G54-G59.3: coordinate system 8
  "G59.3": "WORK OFFSET 9", // LinuxCNC G-code reference, G54-G59.3: coordinate system 9
  "G92.1": "CLEAR G92 OFFSETS" // LinuxCNC G-code reference, G92.1: reset G92 offsets
};

declaredOptions = {
  retractMode: {
    type: "enum",
    title: "Retract before tool change and at the end",
    group: "Machine",
    description: "How Z goes up before each tool change and at the program end. G53 uses the machine file's safe Z (machine coordinates); G28 / G30 move Z only to the control's stored position; None leaves it to the control (the INI tool-change position or the M6 remap)",
    choices: [
      { id: "g53", title: "G53 G0 Z (machine file's safe Z)" },
      { id: "g28", title: "G28 stored position (Z only)" },
      { id: "g30", title: "G30 stored position (Z only)" },
      { id: "none", title: "None (the control moves)" },
    ],
    default: "g53",
  },
  writeToolLength: { type: "boolean", title: "Write G43 H after M6", group: "Machine", description: "Apply the tool length offset with G43 H<n>; turn off when the M6 remap applies the tool length itself", default: true },
  pathControl: {
    type: "enum",
    title: "Path control",
    group: "Machine",
    description: "G64 P blends within the tolerance; G61 stops exactly at each point",
    choices: [
      { id: "blend", title: "G64 P (blend within tolerance)" },
      { id: "exact", title: "G61 (exact path)" },
    ],
    default: "blend",
  },
  blendTolerance: { type: "number", title: "Blend tolerance (mm)", group: "Machine", description: "The G64 P deviation, in mm (written in the program's unit)", min: 0.001, max: 5, default: 0.025 },
  programEnd: {
    type: "enum",
    title: "Program end",
    group: "Format",
    description: "The word that ends the program",
    choices: [
      { id: "M30", title: "M30" },
      { id: "M2", title: "M2" },
    ],
    default: "M30",
  },
  percentDelimiters: { type: "boolean", title: "% on the first and last line", group: "Format", description: "Write the % file delimiters LinuxCNC reads when the first line is %", default: false },
  probeLogFile: { type: "string", title: "Probe results log file", group: "Probing", description: "File name for the probe result summary (LOGOPEN / LOG); empty writes the summary on screen only", default: "" },
  showSequenceNumbers: {
    type: "enum",
    title: "Sequence numbers",
    group: "Format",
    description: "Where to emit N-word block numbers",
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
  writeMachine: { type: "boolean", title: "Write machine header", group: "Header & comments", description: "Emit a comment naming the machine in the header", default: false },
  writeToolList: { type: "boolean", title: "Write tool list", group: "Header & comments", description: "Emit a summary comment per tool at program start", default: false },
  optionalStop: { type: "boolean", title: "Optional stop (M1)", group: "Behavior", description: "Write M1 before tool changes after the first operation", default: false },
  probeCheckStop: { type: "boolean", title: "Stop after a measure-only probe (M0)", group: "Behavior", description: "Stop (M0) after each measure-only probe operation whose result is in tolerance; a result out of tolerance always ends the program (M2)", default: false },
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write R word instead of I/J/K arc centers", default: false },
  clearG92: {
    type: "boolean",
    title: "Clear G92 offsets (G92.1)",
    group: "Machine",
    description: "Write G92.1 in the header to clear any G92 offset left on the control",
    default: true,
  },
  programStartLines: { type: "string", title: "Program start lines", group: "Header & comments", description: "Custom G/M lines written verbatim after the program header (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
  programEndLines: { type: "string", title: "Program end lines", group: "Header & comments", description: "Custom G/M lines written verbatim before program end (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
};

// Determinism law: no timestamps, no randomness - the same stream
// always posts to the same text (golden files depend on it).

// ---------------------------------------------------------------- state
var wcsWord = "G54";       // from the WorkOffset PARAM
var wcsIndex = 1;          // the offset number wcsWord writes (#2683: its rotation register)
var sRpm = 0;              // spindle/T order follows the stream: PARAMs,
var spindleWait = false;   // TOOL, SECTION - the preamble writes them
var toolWait = false;      // when the first motion needs them legal
var tNo = 0;
var toolManual = false;    // #7144: the coming tool is loaded by hand
var manualIn = null;       // #7144: the hand-loaded tool in the spindle, until the unload stop
var manualName = "";
var loadedTool = null;     // only the tool this program emitted M6 for is known
var inCycle = false;       // a cycle group is open; its chain is suppressed
var cycleSig = "";         // g|Z|R|Q of the open group (modal X Y holes)
var cycX = 0, cycY = 0, cycR = 0; // the open group's hole XY and R plane (world, #994)
var seatKnown = false;     // #994: this section moved, so the stream's Start is where the tool is
var hopZ = null;           // #1028: the section's RetractPlane (its hop), null when unstated
var clearZ = null;         // #1614: the section's ClearancePlane, null when unstated
var afterAsk = "";         // the section's PARAM AfterOperation, none when unstated
var setupNext = "";        // the section's PARAM SetupChange: the setup the program changes to after it
var coolant = "";          // the M-code this section started, if any
var coolantAsk = "flood";  // the section's PARAM Coolant (#112), flood when unstated
var sectionOpen = false;   // preamble written (a legacy .cl carries no SECTION)
var wcsFlip = "";          // #1649: the flipped WCS axes ("X", "Y", "XY") - the engine mirrored the section
var smoothTol = 0;         // #616: the section's PARAM Smoothing, mm (0: none asked)
var smoothActive = false;  // #616: this section wrote its smoothing words
var orgX = 0, orgY = 0, orgZ = 0; // the WCS slot origin (OriginX/Y/Z PARAMs)
var inch = false;          // the document's unit is inch (onOpen, #902: postOptions.Units)

// ------------------------------------------------------------ helpers
// The stream speaks mm and mm/min. An inch program gets every length and
// feed divided by 25.4 and written at four decimals; a metric one keeps
// mm at three. Rpm never scales.
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function trim(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
function len(v) { return inch ? v / 25.4 : v; }
function fu(v) {  // a length, in the program's unit
  if (!has(v)) return "0";
  return trim(Number(len(v)).toFixed(inch ? 4 : 3));
}
function ff(v) {  // a feed: whole mm/min, or in/min at two decimals
  if (!has(v) || v <= 0) return "0";
  return inch ? trim((v / 25.4).toFixed(2)) : String(Math.round(v));
}
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; } // integer word
function w(letter, v) { return has(v) ? letter + fu(v) : ""; }
function fw(v) { return has(v) ? "F" + ff(v) : ""; }
// #3699: a tap feed is pitch x rpm, kept at 0.001 mm/min by the stream, and
// the floating G84 cuts the pitch F / S. G84 writes the feed at three mm or
// four inch decimals; a tap whose written F and S do not hold the pitch to
// 0.01 percent is refused by name.
function tapFeed(v) { return fu(v); }
function tapPitchHolds(feed) {
  var speed = Math.round(sRpm);
  var written = Number(fu(feed)) * (inch ? 25.4 : 1);
  var want = sRpm > 0 ? feed / sRpm : 0;
  var got = speed > 0 ? written / speed : 0;
  if (!(want > 0 && Math.abs(got - want) / want <= 1e-4)) {
    msg("canned cycle G84 (tap)" + inOp() + " feed " + feed + " mm/min at " + sRpm +
      " rpm posts as F" + tapFeed(feed) + " S" + speed + " - refused: the written pitch differs by more than 0.01 percent");
    return false;
  }
  return true;
}
var seqNum = 0;
var seqNextForce = false;
var secStarted = 0;
function optBool(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "boolean" ? postOptions[k] : def;
}
function optInt(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "number" && isFinite(postOptions[k]) ? Math.round(postOptions[k]) : def;
}
function optNum(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "number" && isFinite(postOptions[k]) ? postOptions[k] : def;
}
function optStr(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "string" ? postOptions[k] : def;
}
function nextSeq() {
  if (seqNum <= 0) seqNum = optInt("sequenceNumberStart", 10);
  else seqNum += optInt("sequenceNumberIncrement", 10);
  return "N" + seqNum;
}
function isCommentOnly(a) {
  return a.length === 1 && String(a[0]).charAt(0) === "(" && String(a[0]).charAt(String(a[0]).length - 1) === ")";
}
function block(words) {  // join the non-empty words onto one line
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) {
    var commentOnly = isCommentOnly(a);
    var body = a.join(" ");
    var c = explain(a);
    var prefix = "";
    if (!commentOnly) {
      var mode = optStr("showSequenceNumbers", "off");
      if (mode === "every-block" || ((mode === "tool-change" || mode === "op-start") && seqNextForce)) {
        prefix = nextSeq() + " ";
        seqNextForce = false;
      }
    }
    writeln(prefix + body + (c ? " " + c : ""));
  }
}
function writeHeaderExtras() {
  var nm = (typeof machine !== "undefined" && machine.name) || "";
  if (optBool("writeMachine", false) && nm) note("MACHINE: " + clean(nm));
  if (optBool("writeToolList", false) && typeof programTools !== "undefined" && programTools.length) {
    for (var i = 0; i < programTools.length; i++) {
      var pt = programTools[i];
      var desc = [];
      if (pt.kind) desc.push(clean(String(pt.kind).toUpperCase()));
      if (has(pt.diameter) && pt.diameter > 0) desc.push("D" + fu(pt.diameter));
      if (pt.name) desc.push(clean(pt.name));
      note("T" + ni(pt.number) + (desc.length ? " - " + desc.join(" ") : ""));
    }
  }
}
function xyz(p) {
  if (indexed()) {  // #6743: the whole tip, turned into the indexed frame
    var q = tip(p.X, p.Y, p.Z);
    return ["X" + fu(q[0]), "Y" + fu(q[1]), "Z" + fu(q[2])];
  }
  return [wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ)];
}
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }  // axis word, origin-relative
function arcWord(k, v) { return wo(k, v, k === "X" ? orgX : (k === "Y" ? orgY : orgZ)); }  // #3442: a position word as written, for arcFate
function msg(s) {  // counted warning where the host offers message()
  if (typeof message === "function") message(s); else writeln("(" + s + ")");
}
var secOp = "";            // the section's operation name, for refusals
function inOp() { return secOp ? " in operation " + secOp : ""; }

// #1357: a cut needs a turning spindle. spindleOn is true from the
// preamble's S.. M3 to the next M5 (every section end); a touch probe's
// section (0 rpm AND a touch-probe tool kind) feeds its stylus with the
// spindle stopped on purpose. A feed, arc or cycle with the spindle
// stopped anywhere else is refused by name, once per program.
var spindleOn = false;
var probeSection = false;
var kindProbe = false;
var spindleRefused = false;
function spindleStopped(what) {  // true: refused, nothing is posted
  if (spindleOn || probeSection) return false;
  if (!spindleRefused) {
    spindleRefused = true;
    msg(what + inOp() + " with the spindle stopped - no spindle start (S.. M3) precedes it; state the operation's spindle speed");
  }
  return true;
}
var feedRefused = false;  // #1357: the cycle-feed refusal, once per program
var tapRefused = false;   // the rigid-tap refusal, once per program

// ------------------------------------------------------------ coolant
// The .mch tool-station coolant list carries names + M-codes (LinuxCNC's
// M7 mist, M8 flood, M9 off). A flood ask takes the machine's Flood
// entry; failing one, the first coded entry of no other known family; a
// stated codeless Flood is the operator's own valve, silent. A list that
// states only other kinds has no flood code: refused by name (#150). An
// unstated list stays silent (the unstated-limit law).
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "through-spindle", "through-tool"];
function coolantName(c) {
  return String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
}
function coolantCode() {
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  var other = "", floodNamed = false;
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = coolantName(c);
    if (name === "flood") { if (code) return code; floodNamed = true; continue; }
    if (code && !other && COOLANT_KINDS.indexOf(name) < 0) other = code;
  }
  if (other || floodNamed) return other;
  if (cs.length > 0) msg("the machine states no flood coolant code" + inOp() + " - pick another coolant for the operation (Off cuts dry) or add a Flood entry to the machine");
  return "";
}
// The op's coolant ask (#112): flood when unstated, or off / mist /
// through-tool - the machine's own entry of that family, refused by
// name (naming the operation) when the machine states none.
function coolantFor(ask) {
  if (ask === "off") return "";
  if (!ask || ask === "flood") return coolantCode();
  var want = ask === "mist" ? ["mist"] : (ask === "through-tool" ? ["through-spindle", "through-tool"] : []);
  if (want.length === 0) { msg("unknown coolant ask " + ask + inOp()); return ""; }
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    if (code && want.indexOf(coolantName(c)) >= 0) return code;
  }
  msg("the machine states no " + ask + " coolant code" + inOp() + " - pick another coolant for the operation or add it to the machine");
  return "";
}

// ------------------------------------------------------------ the plane
// The arc's plane (G17 XY, G18 XZ, G19 YZ), stated modally: written only
// on change, taken back to G17 before any canned cycle and at section end.
var planeG = 17;
function planeOf(p) {
  return p.CircularPlane === "XZ" ? 18 : (p.CircularPlane === "YZ" ? 19 : 17);
}
function planeWord(g) {  // "" while modal; the word (and the new state) on change
  if (g === planeG) return "";
  planeG = g;
  return "G" + g;
}
function restorePlane() { var pw = planeWord(17); if (pw) block([pw]); }
// The center words of the arc's plane as increments from the start
// point (G91.1, stated in the header - LinuxCNC's default, never
// assumed): a shared translation cancels in an increment, so the origin
// must NOT enter them.
// #4517: the in-plane words are increments from the WRITTEN start, fitted
// so that the written start and end radii agree within the control's
// limit: 0.002 mm (G21), 0.0002 in (G20) (arcCentreFit, PRELUDE). The
// third word is as before.
var arcFitRefused = false;  // the arc radius refusal, once per program
function arcFit(p) {
  return arcCentreFit(arcShapeOf(p), {
    word: arcWord, fmt: fu, rel: function (k, v) { return v - (k === "X" ? orgX : (k === "Y" ? orgY : orgZ)); },
    unit: inch ? 25.4 : 1, step: inch ? 0.0001 : 0.001, tol: inch ? 0.0002 : 0.002
  });
}
function arcFitOk(fit, g) {  // false: refused by name, the arc is not written
  if (!fit || fit.ok) return true;
  if (!arcFitRefused) {
    arcFitRefused = true;
    msg("arc move " + g + inOp() + " - its start radius and end radius differ by more than " + (inch ? "0.0002 in" : "0.002 mm") + " as written; the control stops on it - regenerate the toolpath");
  }
  return false;
}
function centerWords(p, fit) {
  var c = p.IJKIncrement || {};
  function cw(letter, k, cv, sv) {
    if (fit && typeof fit.text[k] === "string") return letter + fit.text[k];
    return w(letter, has(cv) && has(sv) ? cv - sv : null);
  }
  return [cw("I", "X", c.I, p.StartX), cw("J", "Y", c.J, p.StartY), cw("K", "Z", c.K, p.StartZ)];
}

// -------------------------------------------------------------- header
// The document's program identity (#258). No O-word: the LinuxCNC
// interpreter reads an O word as a subroutine or flow-control label
// ("O Codes"), never a program number - a stated number rides the
// header comment instead.
function progNo() {
  var n = typeof program !== "undefined" ? program.number : (typeof programNumber !== "undefined" ? programNumber : 1);
  return Math.round(Number(n) || 1);
}
function progNumbered() { return typeof program !== "undefined" && program.numbered === true; }
function progComment() { return clean(typeof program !== "undefined" ? program.comment : ""); }
function headTitle(nm) {
  var t = progComment() || clean(nm) || "CAMCRAFT";
  return progNumbered() ? "PROGRAM " + progNo() + " - " + t : t;
}

// ------------------------------------------------------------ comments
// Program commentary (#257): the setup, the operation and the tool, for
// the operator reading the program - never a word the control moves on.
// User text is cleaned for this dialect: a parenthesis would end the
// comment early, % is the file delimiter and ; opens a comment, so all
// three become spaces; printable ASCII only, capped at 40 characters.
var setupName = "", setupSaid = "", opName = "", opKind = "";
var toolName = "", toolKind = "", toolDia = 0, toolCr = 0, toolTip = "", toolTipDia = 0, toolForm = "";
function clean(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = t.replace(/[()%;]/g, " ").replace(/[^\x20-\x7E]/g, "?").replace(/\s+/g, " ").trim();
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
function joinDash(parts) {  // the non-empty parts, " - " between
  var a = [];
  for (var i = 0; i < parts.length; i++) if (parts[i]) a.push(parts[i]);
  return a.join(" - ");
}
// LinuxCNC reads some comments as commands - (MSG,..) (DEBUG,..)
// (PRINT,..) (LOG..) (PROBEOPEN ..) (ABORT,..) and AXIS's (AXIS,..), the
// keyword in any case ("Comments", "Messages", "Probe Logging",
// "Logging", "Debug Messages"). A comment whose text would open with one
// is led by "- ", so user text stays inert.
var ACTIVE = ACTIVE_COMMENT; // #8170: the PRELUDE's one rule, RPY and pyreload included
function note(s) { block(["(" + (ACTIVE.test(s) ? "- " + s : s) + ")"]); }
// Program notes use this dialect without truncating the stated bound.
function onComment(s) { note(commentText(s)); }
function commentParam(name, value) {
  if (name === "SetupName") setupName = clean(value);
  else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") opKind = clean(value).toUpperCase();
  else if (name === "ToolKind") { toolKind = clean(value).toUpperCase(); kindProbe = toolKind === "TOUCH PROBE"; }
  else if (name === "ToolDiameter" && has(value)) toolDia = Number(value);
  else if (name === "ToolCornerRadius" && has(value)) toolCr = Number(value);
  else if (name === "ToolTipForm") toolTip = clean(value).toUpperCase();
  else if (name === "ToolTipDiameter" && has(value)) toolTipDia = Number(value);
  else if (name === "ToolFormPreset") toolForm = clean(value).toUpperCase();
}
function opNotes() {  // at the section's preamble: the setup once, the op each time
  secOp = opName;
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + joinDash([opName, opKind, wcsWord]));
  opName = ""; opKind = "";
}
function toolNote() {  // just before the tool change it describes
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0) desc.push("D" + fu(toolDia));
  if (toolTip) desc.push(toolTip + " TIP" + (toolTipDia > 0 ? " D" + fu(toolTipDia) : ""));
  if (toolCr > 0) desc.push("R" + fu(toolCr));
  if (toolForm) desc.push("FORM " + toolForm);
  note(joinDash(["T" + ni(tNo) + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolCr = 0; toolTip = ""; toolTipDia = 0; toolForm = "";
}

// -------------------------------------------------------------- header
// The optional % delimiters ("Comments" / file format: a first line of %
// makes the interpreter read to the next %), one identity comment, and
// the modal state every later line relies on: the unit, plane, absolute
// positions, incremental arc centers (G91.1, stated, never assumed),
// feed per minute, compensation, tool length and cycle cancelled. Path
// control on its own line: G64 with a stated P (a bare G64 is "best
// possible speed, no tolerance"), or G61 exact path.
// #4147: LinuxCNC reads G64 P0 as G64 with no deviation limit.
// Clamp positive tolerances that round to zero under fu() to the smallest
// positive value (0.001 mm, 0.0001 in). Never write P0.
function tolP(tol) {
  var s = fu(tol);
  return (s === "0" || s === "-0") ? (inch ? "P0.0001" : "P0.001") : "P" + s;
}

function pathWords() {
  if (optStr("pathControl", "blend") === "exact") return ["G61"];
  return ["G64", tolP(optNum("blendTolerance", 0.025))];
}
// The machine's inverted linear axes (#375): the engine has mirrored the
// stream into the controller's frame, and the header says so, one note
// for each axis. A standard machine lists none.
function invertedNotes() {
  var a = (typeof machine !== "undefined" && machine && machine.invertedAxes) || [];
  var where = { X: "LEFT", Y: "TOWARD THE FRONT", Z: "DOWN" };
  for (var i = 0; i < a.length; i++) {
    var l = String(a[i]);
    note("MACHINE " + l + "+ MOVES " + (where[l] || "THE OTHER WAY") + " - INVERTED AXIS");
  }
}

function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions.Units === "inch";
  var nm = (typeof machine !== "undefined" && machine.name) || "CAMCRAFT";
  var mode = retractMode();
  if (typeof machine !== "undefined" && machine && machine.toolChangeMode === "manual" && mode === "none") {
    throw new Error("the LinuxCNC post refuses machine " + nm + " with manual tool changes and retractMode none - choose g53 with a stated safe_retract, or g28 or g30 with a stored Z position above the work");
  }
  if (optBool("percentDelimiters", false)) writeln("%");
  note(headTitle(nm));
  invertedNotes();
  writeHeaderExtras();
  probeLogHeader();      // #7108
  var clearG92 = optBool("clearG92", true);
  block([inch ? "G20" : "G21", "G17", "G90", "G91.1", "G94", "G40", "G49", "G80", clearG92 ? "G92.1" : "", "G97"]);
  block(pathWords());
  if (mode === "g53") {
    var z = safeZ();
    if (z !== null) note("SAFE RETRACT G53 Z" + fu(z) + " - STATED BY THE MACHINE");
  } else if (mode === "g28" || mode === "g30") {
    note("RETRACT TO THE STORED " + mode.toUpperCase() + " Z - SET IT ABOVE THE WORK");
  } else if (mode === "none") {
    note("NO RETRACT WRITTEN - THE CONTROL MOVES Z AT M6");
  }
  writeStartProgramLines();
}

// ------------------------------------------------------------- retract
// #435 / #495: machine Z0 is NOT always the top of travel on a LinuxCNC
// machine (the INI's HOME and limits decide), so this post never writes
// G53 G0 Z0 on its own. The retract is the user's choice (option
// retractMode):
// - g53: G53 G0 Z<the machine file's safe_retract> (machine
//   coordinates, `machine.safeRetractZ`). Unstated - also with no
//   machine at all - is refused by name.
// - g28 / g30: G91 G28 Z0 (or G30) then G90 - the intermediate point is
//   the current Z (an increment of 0), then only Z goes to the position
//   stored in parameters 5163 / 5183. The stored position is the
//   operator's statement; an unset one is the machine origin.
// - none: nothing is written; the control's M6 (the INI tool-change
//   position or a remap) moves the tool.
function retractMode() {
  var m = optStr("retractMode", "g53");
  if (m === "g53" || m === "g28" || m === "g30" || m === "none") return m;
  return "g53";
}
var safeZDone = false;
var safeZValue = null;     // null = refused, nothing is written
function safeZ() {
  if (safeZDone) return safeZValue;
  safeZDone = true;
  var m = typeof machine !== "undefined" ? machine : null;
  var stated = m ? m.safeRetractZ : null;
  if (has(stated)) {
    safeZValue = Number(stated);
    return safeZValue;
  }
  var nm = (m && (m.name || m.model)) || "";
  msg((nm ? "machine " + nm + " does not state" : "no machine states") + " its safe Z retract - the LinuxCNC post lifts Z with G53 G0 Z<safe_retract> before each tool change and at the end, and machine Z0 is not always the top of travel; state the Z axis's safe_retract (machine coordinates) in the machine file, or set the post option Retract to G28, G30 or None");
  return safeZValue;
}
// Z straight up, in the chosen form. False when refused (nothing written).
function liftZ() {
  var mode = retractMode();
  if (mode === "none") return true;
  if (mode === "g28" || mode === "g30") {
    block(["G91", mode === "g28" ? "G28" : "G30", "Z0"]);
    block(["G90"]);
    return true;
  }
  var z = safeZ();
  if (z === null) return false;
  block(["G53", "G0", "Z" + fu(z)]);
  return true;
}

// Cutter compensation in the control: not stated by this post -
// refused by name, never a centre path under a Control op.
function onRadiusCompensation() {
  msg("control cutter compensation (G41/G42) is not supported by the LinuxCNC post - choose In computer");
}

// #931: PARAM WorkOffset arrives as the 1-based offset number (the engine
// refuses one above workOffsetMax by setup name); the word is ours to write.
function workOffsetName(n) {  // offset n -> this control's word; "" when it has none
  if (!(n >= 1 && n <= 9 && n === Math.floor(n))) return "";
  return n <= 6 ? "G" + (53 + n) : "G59." + (n - 6);  // LinuxCNC: G59.1..G59.3 are systems 7-9
}
function offsetWord(value) {
  var n = Number(value), wd = workOffsetName(n);
  if (!wd) { msg("work offset " + value + " - this post expresses work offsets 1-" + workOffsetMax + " only"); return wcsWord; }
  wcsIndex = n;
  return wd;
}

function onParameter(name, value) {
  if (name === "SectionMode") {
    // #6743: only one declaration, before SECTION, can establish an upright entry.
    sectionMode = !sectionOpen && sectionMode === null && typeof value === "string" ? value : "";
    return;
  }
  if (name === "RetractPlane") hopZ = has(value) ? Number(value) : null;  // #1028
  if (name === "ClearancePlane") clearZ = has(value) ? Number(value) : null;  // #1614
  if (name === "Smoothing") { smoothTol = Number(value) || 0; return; }
  if (name === "SmoothingMode") return;
  commentParam(name, value);
  if (name === "Coolant") { coolantAsk = String(value || "flood"); return; }
  if (name === "AfterOperation") { afterAsk = String(value || ""); return; }
  if (name === "SetupChange") { setupNext = clean(value); return; }
  if (name === "WorkOffset" && value) wcsWord = offsetWord(value);
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OriginZ" && has(value)) orgZ = Number(value);
  else if (name === "WcsFlip") wcsFlip = String(value || "");
  else if (name === "Pallet") {
    // Stated includes 0 and "0". has() would drop a name: isFinite("P1") is false.
    // String(value || "") would drop 0.
    if (value !== null && value !== undefined && String(value) !== "") {
      curPallet = String(value);
      curPalletSet = true;
      // #8617: the last name stated before a section is the pallet that
      // section runs on. The start note is written at that section
      // (onSection), not here: a program may state two names before one
      // section, and the note must name the pallet the section runs on.
    }
  }
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  if (typeof machine !== "undefined" && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    msg("spindle rpm over machine maximum");
  }
}

// LinuxCNC's T word selects a tool-table entry; H on G43 must be a valid
// tool number (the control errors on one it does not hold). A number
// that is not a positive integer has no entry: refused by name.
function onToolChange(number, name, manual) {
  toolName = clean(name);
  tNo = number;
  toolWait = true;
  toolManual = manual === true;
  if (!has(number) || number < 1 || number !== Math.floor(number)) {
    msg("tool number " + ni(number) + " is not a positive whole number - LinuxCNC has no tool-table entry for it");
  }
}

// #616: per-operation smoothing, only when the document turned it on
// (PARAM Smoothing): G64 P is the deviation the trajectory planner may
// take. Written after the preamble, undone at the section's end so no
// tolerance leaks into the next operation.
function smoothOn() {
  if (!(smoothTol > 0)) return;
  block(["G64", tolP(smoothTol)]);
  smoothActive = true;
}
function smoothOff() {
  if (smoothActive) block(pathWords());  // back to the header's path control
  smoothActive = false;
  smoothTol = 0;
}

// #4548: the stop of a manual tool change, on a machine whose file states
// tooling.tool_change "manual". M6 stops only where the HAL connects a
// manual tool change component; where tool-change is looped back to
// tool-changed it does not. So the post writes a stop of its own after
// M6 (after the post's retract): the spindle stated off, a
// (MSG, ..) that names the tool, and M0. G43 follows the stop.
function manualStop() {
  if (typeof machine === "undefined" || !machine || machine.toolChangeMode !== "manual") return;
  block(["M5"]);
  spindleOn = false;
  block(["(MSG, MANUAL TOOL CHANGE - PUT T" + ni(tNo) + (toolName ? " " + toolName : "") + " IN THE SPINDLE, THEN CYCLE START)"]);
  block(["M0"]);
}

// The preamble closes over everything a raw motion line needs to be a
// legal program: plane, offsets, tool, spindle, coolant. Before a tool
// change Z goes up (liftZ, the user's retract choice), then T<n> M6 runs
// the control's tool change (manual, or an INI remap / ATC), then G43
// H<n> applies the length the tool table holds - left out when the M6
// remap applies it (option writeToolLength); that choice also leaves G49
// out of each section's safe block, so a repeated tool keeps the length
// the remap applied.
function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  var secIdx = secStarted;
  secStarted += 1;
  var tlo = optBool("writeToolLength", true);
  if (optStr("showSequenceNumbers", "off") === "op-start") seqNextForce = true;
  // #574: a touch probe (a stated speed of 0) states its spindle
  // stopped before its first move, whatever the tool change did.
  var probeStop = spindleWait && !(sRpm > 0);
  var stopped = false;       // the probe's M5 is written
  opNotes();
  // #1649: the operator reads why every sign on a flipped axis is the other one.
  if (wcsFlip) note("WCS " + wcsFlip.split("").join(" AND ") + " FLIPPED - PROGRAM MIRRORED");
  block(["G17", "G90", wcsWord, "G40", tlo ? "G49" : "", "G80"]);
  planeG = 17;              // the preamble states the plane
  if (toolWait) {
    // #7144: a hand-loaded tool comes out before any other tool goes in.
    if (manualIn !== null && (!toolManual || manualIn !== tNo)) unloadManual(true);
    toolNote();
    if (toolManual) {
      // #7144: a tool loaded by hand never goes through the changer: one
      // stop after retract to insert it, and no later stop for it.
      if (manualIn !== tNo) {
        liftZ();
        if (secIdx > 0 && optBool("optionalStop", false)) block(["M1"]);
        if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
        block(["M5"]);
        spindleOn = false;
        stopped = true;
        block(["(MSG, LOAD T" + ni(tNo) + (toolName ? " " + toolName : "") + " BY HAND - NO TOOL CHANGE)"]);
        block(["M0"]);
        manualIn = tNo;
        manualName = toolName;
      }
      loadedTool = null;     // the changer's tool is out of the spindle: the next one changes again
    } else if (loadedTool !== tNo) {
      liftZ();
      if (secIdx > 0 && optBool("optionalStop", false)) block(["M1"]);
      if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
      block(["T" + ni(tNo), "M6"]);
      manualStop();
      loadedTool = tNo;
    }
    // #6525: the lift below moves Z, so a probe's stop comes first -
    // right after the tool change (or before G43 when the tool stays).
    if (probeStop) { block(["M5"]); spindleOn = false; stopped = true; }
    xyUnknown = true;        // restate clearance after the change, even without one
    // #7144: a hand-loaded tool gets no M6, so no remap applies its length:
    // its G43 H is written whatever writeToolLength says.
    if (tlo || toolManual) block(["G43", "H" + ni(tNo)]);
    // #1596: Z up again before the section's first X/Y move - M6 (a
    // manual change, an ATC remap) may leave Z anywhere.
    liftZ();
    toolWait = false;
  }
  var touchProbe = spindleWait && !(sRpm > 0);
  if (spindleWait && sRpm > 0) {
    block(["S" + ni(sRpm), "M3"]);
    spindleOn = true;
  }
  if (probeStop && !stopped) { block(["M5"]); spindleOn = false; }
  probeSection = touchProbe && kindProbe;
  spindleWait = false;
  coolant = touchProbe ? "" : coolantFor(coolantAsk);
  if (coolant) block([coolant]);
  smoothOn();
}

function endPreamble() {
  if (!sectionOpen) return;
  restorePlane();            // the plane never leaks past its section
  g94();                     // #6743: no section leaves G93 behind
  sectionOpen = false;
  if (aSection !== null) previousA = aSection;
  sectionMode = null;
  missingEntryA = false;
  aSection = null;           // #6743: the next section indexes afresh
  aNow = null;               // ... and restates A: an operator may stop and jog between sections
  smoothOff();
  if (inCycle) block(["G80"]);
  inCycle = false;
  if (coolant) block(["M9"]);
  coolant = "";
  coolantAsk = "flood";      // the next section states its own ask
  block(["M5"]);
  spindleOn = false;
  probeSection = false;
  kindProbe = false;         // the next section states its own tool kind
  afterOp();
}

// The op's after-action, written once its spindle has stopped: M1 / M0
// from PARAM AfterOperation. At a setup change (PARAM SetupChange) Z goes
// up first and a (MSG, ..) names the next setup (LinuxCNC "Messages"). A
// trip home is refused by name: G28 / G30 go to stored positions this
// post cannot see.
function afterOp() {
  var ask = afterAsk;
  var next = setupNext;
  afterAsk = "";
  setupNext = "";
  if (!ask) return;
  if (ask !== "optional-stop" && ask !== "stop") {
    msg(ask === "home"
      ? "a trip home is asked after the operation" + inOp() + " - the LinuxCNC post does not write one (the G28/G30 positions are the control's settings); set it to Pause (M0) or Continue"
      : "unknown after-operation ask " + ask);
    return;
  }
  if (next) {
    liftZ();
    block(["(MSG, SETUP CHANGE - NEXT: " + next + ")"]);
  }
  block([ask === "stop" ? "M0" : "M1"]);
  loadedTool = null;         // the operator may remove the tool at either stop
}

// #7144: the stop to take a hand-loaded tool out, after its last operation:
// before the next tool goes in, or before M30.
function unloadManual(lift) {
  if (manualIn === null) return;
  if (lift) liftZ();
  if (spindleOn) { block(["M5"]); spindleOn = false; }
  block(["(MSG, REMOVE T" + ni(manualIn) + (manualName ? " " + manualName : "") + " BY HAND)"]);
  block(["M0"]);
  manualIn = null;
  manualName = "";
  loadedTool = null;
}

var curPallet = "", lastPallet = "";
var curPalletSet = false, lastPalletSet = false, hadPalletSection = false;
var shuttleA = "", shuttleB = ""; // the two names a two-pallet shuttle may hold
var startPallet = "", startPalletNote = false; // #8617: the pallet the first section runs on (full name), and the note that says it
function onSection() {
  // M60 has no pallet number. Write it only after the retract, and only for a
  // change between the two named pallets. Each other case is refused by name.
  if (hadPalletSection && curPalletSet !== lastPalletSet) {
    var from = lastPalletSet ? lastPallet : "(none)";
    var to = curPalletSet ? curPallet : "(none)";
    throw new Error("pallet change requested between setups (" + from + " -> " + to + "), but only some sections name a pallet");
  }
  if (curPalletSet && lastPalletSet && curPallet !== lastPallet) {
    if (shuttleA === "") shuttleA = lastPallet;
    if (curPallet !== shuttleA && curPallet !== shuttleB) {
      if (shuttleB === "") shuttleB = curPallet;
      else throw new Error("pallet change requested between setups (" + lastPallet + " -> " + curPallet + "), but a two-pallet shuttle already names " + shuttleA + " and " + shuttleB);
    }
    if (typeof machine === "undefined" || !machine.palletChanger) {
      throw new Error("pallet change requested between setups (" + lastPallet + " -> " + curPallet + "), but the machine has no pallet changer");
    } else if (retractMode() === "none") {
      throw new Error("pallet change requested between setups (" + lastPallet + " -> " + curPallet + "), but Retract is set to None");
    } else if (!liftZ()) {
      throw new Error("pallet change requested between setups (" + lastPallet + " -> " + curPallet + "), but no safe Z retract is stated");
    } else {
      block(["M60"]);
      loadedTool = null;
    }
  }
  // #8617: the start note names the pallet to load at cycle start, once, on
  // a pallet-changer machine, at the first section that states one. It names
  // the pallet THIS section runs on - the last PARAM Pallet stated before it -
  // so two stated names before one section do not mislead. Only the note is
  // cleaned (a parenthesis would end the comment early and its other text
  // becomes program words); startPallet keeps the full name for the end
  // comparison in onClose.
  if (!startPalletNote && curPalletSet && !hadPalletSection
      && typeof machine !== "undefined" && machine.palletChanger) {
    startPallet = curPallet;
    startPalletNote = true;
    note("LOAD PALLET " + clean(startPallet) + " AT CYCLE START");
  }
  hadPalletSection = true;
  lastPalletSet = curPalletSet;
  if (curPalletSet) lastPallet = curPallet;
  curPallet = "";
  curPalletSet = false;
  seatKnown = false;
  startPreamble();
}
function onSectionEnd() { endPreamble(); wcsFlip = ""; hopZ = null; clearZ = null; }  // #1028: the next section states its own hop

// ------------------------------------------------------- the 4th axis
// #6743. A rotary table about X, stated by the machine file: exactly one
// rotary, named A, whose `axis` lies along X. Its sign is the direction
// sense ([1,0,0]: a + A turns the TOOL right-handed about +X relative to
// the part, RS-274 / ISO 841; [-1,0,0] posts the angle negated). Any
// other machine (none, or one stating B, C or a second rotary) is the
// 3-axis post: a tilted record is refused by name, as before.
// - Indexed: at a section's first motion Z goes up in the chosen retract
//   form (liftZ), then G0 A.. alone; the section's tilted path is then
//   written in the indexed frame (the tip relative to the work offset
//   turned by -A about X), so WCS Y0 Z0 must lie on the A centerline.
//   A machine with an A states it at every section's first motion (G0 A0
//   for an upright section): no section assumes where the last one, an
//   operator's jog or the last program left the table.
// - Simultaneous (an A that changes inside a section): see below.
// - Refused by name: a tilt an A about X cannot reach (any B or C), an A
//   past the stated travel, an arc, cycle or probe move on an indexed A
//   (a tilted path is lines), a turn with no stated A rate, retract mode
//   None (no stated height to turn A at), an A the machine states as
//   rolling over (WRAPPED_ROTARY), an inverted axis or a flipped WCS on
//   an A machine (the mirror changes A's sense: not verified), and a
//   move with no A word inside a section indexed away from A0.
// - No clamp code: LinuxCNC names none; a manual clamp is the operator's.
var A_EPS = 1e-6;
var aAxis;               // undefined: not judged; null: no A about X stated
var aNow = null;         // the A word the control holds (null: unknown)
var aSection = null;     // the tool angle this section is indexed to
var previousA = 0;       // the last section's angle
var sectionMode = null;  // PARAM SectionMode before this SECTION
var missingEntryA = false; // the starting frame was refused; later moves cannot repair it
var aRefused = false;    // one named 4th-axis refusal per program
var aNoted = false;      // the operator note, at the first index
function fa(v) { return trim(Number(v).toFixed(3)); }  // degrees, never scaled
function mName() { return (typeof machine !== "undefined" && machine && machine.name) || "this machine"; }
function aRotary() {
  if (aAxis !== undefined) return aAxis;
  aAxis = null;
  var rs = (typeof machine !== "undefined" && machine && machine.rotaries) || [];
  if (rs.length !== 1) return aAxis;
  var r = rs[0], d = r.direction;
  if (String(r.name || "").toUpperCase() !== "A" || !d || d.length !== 3) return aAxis;
  if (!has(d[0]) || !has(d[1]) || !has(d[2])) return aAxis;
  var n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
  if (!(n2 > 0) || d[0] * d[0] < 0.998 * n2) return aAxis;  // not along X
  var t = r.travel;
  var travel = (t && t.length === 2 && has(t[0]) && has(t[1]) && t[1] > t[0]) ? [Number(t[0]), Number(t[1])] : null;
  aAxis = { sign: d[0] > 0 ? 1 : -1, travel: travel, wrapped: r.rollover === true };
  return aAxis;
}
function aRefuse(s) {
  if (!aRefused) { aRefused = true; msg(s); }
  return false;
}
// A tilted record (an A, B or C word) on a machine with no A about X has
// no axis to go to: refused by name, once per program, never reinterpreted.
var tiltRefused = false;
function upright(p) {
  if (!has(p.A) && !has(p.B) && !has(p.C)) return true;
  if (!tiltRefused) {
    tiltRefused = true;
    msg("tilted move" + inOp() + " - the LinuxCNC post is 3-axis and writes no rotary words");
  }
  return false;
}
// The tool angle about X a tilted record stands for, or null when no A
// about X reaches it. The pose law (`cl::pose`): the tool axis is
// Rz(C)·Ry(B)·Rx(A)·Z; an A about X reaches exactly the axes with no X
// component, (0, -sin a, cos a). C spins the part about Z: unreachable.
function toolAngle(a0, b0, c0) {
  if (Math.abs(c0) > A_EPS) return null;
  var r = Math.PI / 180;
  var sa = Math.sin(a0 * r), ca = Math.cos(a0 * r), sb = Math.sin(b0 * r), cb = Math.cos(b0 * r);
  var ax = ca * sb, ay = -sa, az = ca * cb;
  if (Math.abs(ax) > 1e-9) return null;
  var a = Math.atan2(-ay, az) / r;
  if (a <= -180 + A_EPS) a = 180;     // one name for the face underneath
  return Math.abs(a) < 1e-9 ? 0 : a;
}
// Called before every motion: true when the record may post. Indexes the
// table at the section's first motion; a later record whose angle
// differs sets aNext ({a, word}, the unwrapped target) for onRapid /
// onLinear to post (turnMove); any other motion (`what` names it) that
// would turn A is refused by name.
var aNext = null;
function indexFor(p, what) {
  aNext = null;
  if (missingEntryA) return false;
  var ax = aRotary();
  var tilted = has(p.A) || has(p.B) || has(p.C);
  if (ax.wrapped) {
    return aRefuse(mName() + " states its A axis rolls over (WRAPPED_ROTARY) - the LinuxCNC post writes A as a degree count that does not roll over, which a wrapped axis reads as a different move; state rollover false and configure [AXIS_A] without WRAPPED_ROTARY");
  }
  var inv = (typeof machine !== "undefined" && machine && machine.invertedAxes) || [];
  if (inv.length > 0 || wcsFlip) {
    return aRefuse((what || "move") + inOp() + " on " + mName() + " with an inverted axis or a flipped WCS - the LinuxCNC post's A output is not verified on a mirrored program");
  }
  var a = 0;
  if (tilted) {
    var a0 = has(p.A) ? Number(p.A) : 0, b0 = has(p.B) ? Number(p.B) : 0, c0 = has(p.C) ? Number(p.C) : 0;
    var t = toolAngle(a0, b0, c0);
    if (t === null) {
      return aRefuse("tilt A" + fa(a0) + " B" + fa(b0) + " C" + fa(c0) + inOp() + " - the A axis about X cannot reach it; the LinuxCNC post writes A only, never a B or C word");
    }
    if (!(has(p.X) && has(p.Y) && has(p.Z))) {
      return aRefuse("indexed move" + inOp() + " without X Y Z - the indexed frame needs the whole tip");
    }
    a = t;
  } else if (aSection === null && Math.abs(previousA) > A_EPS && sectionMode !== "3-axis") {
    missingEntryA = true;
    return aRefuse((what || "move") + inOp() + " states no A angle after A" + fa(ax.sign * previousA)
      + " - state the section's first angle or declare a fixed vertical section with SectionMode 3-axis");
  }
  if (aSection !== null) {
    // aSection is the unwrapped tool angle the control holds; the turn to
    // `a` is taken the short way (-180..180), so A counts on through 360.
    var d = a - aSection;
    d = d - 360 * Math.round(d / 360);
    if (Math.abs(d) <= A_EPS) return true;
    if (!tilted) {
      return aRefuse((what || "move") + inOp() + " states no A angle while the operation holds A" + fa(ax.sign * aSection) + " - the post turns A inside an operation only on a move that states its A angle");
    }
    if (what) return aRefuse(what + inOp() + " turns A - the post writes a turning A on straight G0 / G1 moves only");
    if (!(rotaryRate("A") > 0)) {
      return aRefuse("simultaneous 4-axis motion" + inOp() + " (A changes inside the operation) - " + mName() + " states no A feed rate (the A axis's max_normal_speed), so the post cannot time it");
    }
    var to = aSection + d, tw = ax.sign * to;
    if (ax.travel && (tw < ax.travel[0] - A_EPS || tw > ax.travel[1] + A_EPS)) {
      return aRefuse("A" + fa(tw) + inOp() + " is beyond the A axis travel " + fa(ax.travel[0]) + ".." + fa(ax.travel[1]) + " degrees - A counts on through 360 (no WRAPPED_ROTARY), so the operation turns too far in one direction; state the [AXIS_A] MIN_LIMIT / MAX_LIMIT the machine really has");
    }
    aNext = { a: to, word: tw };
    return true;
  }
  var word = ax.sign * a;
  if (ax.travel && (word < ax.travel[0] - A_EPS || word > ax.travel[1] + A_EPS)) {
    return aRefuse("A" + fa(word) + inOp() + " is beyond the A axis travel " + fa(ax.travel[0]) + ".." + fa(ax.travel[1]) + " degrees");
  }
  if (aNow === null || Math.abs(word - aNow) > A_EPS) {
    if (retractMode() === "none") {
      return aRefuse("A" + fa(word) + inOp() + " - the post turns A only after Z goes up, and the Retract option None states no height; choose G53, G28 or G30");
    }
    if (!aNoted) {
      aNoted = true;
      note("4TH AXIS A ABOUT X - " + wcsWord + " Y0 Z0 ON THE A CENTERLINE");
      note("NO A CLAMP CODE - RELEASE ANY MANUAL ROTARY CLAMP");
    }
    if (!liftZ()) return false;          // refused by name already (safeZ)
    block(["G0", "A" + fa(word)]);
    aNow = word;
    xyUnknown = true;                    // the next move restates X Y first
  }
  aSection = a;
  return true;
}
// The tip relative to the work offset, in the section's indexed frame:
// turned by -A about X. An upright section is the plain offset.
function tip(x, y, z) { return tipAt(x, y, z, aSection || 0); }
function indexed() { return !!aSection; }
// An arc, cycle or probe move: upright only on an A machine.
function uprightFor(p, what) {
  if (!motionFor(p, what)) return false;
  if (indexed()) return aRefuse(what + inOp() + " on an indexed A - the indexed frame posts lines only");
  return true;
}

// ---------------------------------------------- simultaneous A (#6743)
// An A that turns inside an operation (Rotary Parallel, a wrapped
// contour). From the LinuxCNC reference:
// 1. Without WRAPPED_ROTARY an angular axis is a linear count of degrees:
//    G90 A10 from A350 turns back 340 degrees. So A is written
//    cumulative - each target is the equivalent of the stream's angle
//    nearest the held one (359 -> 361, never back through 0) - and the
//    stated travel bounds the count (refused by name past it).
// 2. G94 on a move with X Y Z and A: F is the X Y Z distance per minute
//    and A follows in the same time; on an A-only move F is degrees per
//    minute.
// 3. G93 inverse time: the move completes in 1/F minutes, and every G1
//    in G93 states its own F.
// So a move that turns A and moves X Y Z is written in G93, F = 1 / its
// time in minutes; the time is the longer of the tool tip's path
// relative to the part at the programmed feed and the A turn at the
// machine's stated A rate (`rotaryRate`) - neither is passed. F is
// floored, never rounded: rounding only slows a move. A move that turns
// A alone stays in G94 with F in degrees per minute under the same time
// law. G94 is restated before any motion that is not a G93 feed, and at
// the section's end. Rapids turn A with G0 (no F).
// The machine moves X Y Z in a straight line while A turns, so the tip
// relative to the part bows off the stream's straight segment: each
// turning move is split into 2^k equal pieces until that bow is within
// TURN_TOL (at most TURN_MAX pieces, else refused by name).
// Between operations A is reset, never carried: each section restates
// its first angle as -180..180 after Z goes up (the index above), so a
// wrapped operation that ended at A370 unwinds at the top of Z.
var TURN_TOL = 0.005;    // mm (0.0002 in)
var TURN_MAX = 256;
var g93 = false;         // the control is in G93 (inverse time)
function g94() { if (g93) { block(["G94"]); g93 = false; } }
// The motion gate every motion hook calls.
function motionFor(p, what) {
  if (!aRotary()) return upright(p);
  if (!indexFor(p, what)) return false;
  if (!aNext) g94();
  return true;
}
function tipAt(x, y, z, ang) {
  var rx = x - orgX, ry = y - orgY, rz = z - orgZ;
  if (!ang) return [rx, ry, rz];
  var t = ang * Math.PI / 180, c = Math.cos(t), s = Math.sin(t);
  return [rx, ry * c + rz * s, -ry * s + rz * c];
}
function partAt(m, ang) {
  var t = ang * Math.PI / 180, c = Math.cos(t), s = Math.sin(t);
  return [m[0] + orgX, m[1] * c - m[2] * s + orgY, m[1] * s + m[2] * c + orgZ];
}
function lerp3(a, b, u) { return [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]; }
function dist3(a, b) {
  var dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2];
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}
// The largest bow (mm) of the move s -> e turning a0 -> a1, split in n,
// sampled at a quarter, half and three quarters of every piece.
function turnBow(s, e, a0, a1, n) {
  var worst = 0;
  for (var i = 0; i < n; i++) {
    var u0 = i / n, u1 = (i + 1) / n;
    var p0 = lerp3(s, e, u0), p1 = lerp3(s, e, u1);
    var b0 = a0 + (a1 - a0) * u0, b1 = a0 + (a1 - a0) * u1;
    var m0 = tipAt(p0[0], p0[1], p0[2], b0), m1 = tipAt(p1[0], p1[1], p1[2], b1);
    for (var k = 1; k <= 3; k++) {
      var tau = k / 4;
      var q = partAt(lerp3(m0, m1, tau), b0 + (b1 - b0) * tau);
      var d = dist3(q, lerp3(p0, p1, tau));
      if (!(d <= worst)) worst = d;   // a NaN reads as the worst
    }
  }
  return worst;
}
function floorWord(letter, v) {  // v floored to 0.001; "" when under 0.001
  var t = Math.floor(Number(v) * 1000 + 1e-9) / 1000;
  return (t >= 0.001 && isFinite(t)) ? letter + trim(t.toFixed(3)) : "";
}
// A bound on the length of the posted move in the part frame, from the
// rounded words: q(u) = R(b0 + w*u) * (m0 + v*u); |q''| <= M, so the
// length is at most |q'(1/2)| + M/4.
function turnLength(x0, y0, z0, x1, y1, z1, b0, b1) {
  var unit = inch ? 25.4 : 1;
  var m0 = [Number(x0.slice(1)) * unit, Number(y0.slice(1)) * unit, Number(z0.slice(1)) * unit];
  var m1 = [Number(x1.slice(1)) * unit, Number(y1.slice(1)) * unit, Number(z1.slice(1)) * unit];
  var vx = m1[0] - m0[0], vy = m1[1] - m0[1], vz = m1[2] - m0[2];
  var w = (b1 - b0) * Math.PI / 180;
  var dy = vy - w * (m0[2] + m1[2]) / 2;
  var dz = vz + w * (m0[1] + m1[1]) / 2;
  var r0 = Math.sqrt(m0[1] * m0[1] + m0[2] * m0[2]);
  var r1 = Math.sqrt(m1[1] * m1[1] + m1[2] * m1[2]);
  var bound = 2 * Math.abs(w) * Math.sqrt(vy * vy + vz * vz) + w * w * Math.max(r0, r1);
  return Math.sqrt(vx * vx + dy * dy + dz * dz) + bound / 4;
}
// Posts a G0 / G1 that turns A to aNext. False when refused by name.
function turnMove(p, rapid) {
  var ax = aRotary();
  if (xyUnknown || !(has(p.StartX) && has(p.StartY) && has(p.StartZ) && has(p.X) && has(p.Y) && has(p.Z))) {
    return aRefuse("a move that turns A" + inOp() + " from a start point the post does not know - its path and time cannot be judged");
  }
  var f = Number(p.FeedRate);
  if (!rapid && !(f > 0)) return aRefuse("a feed that turns A" + inOp() + " has no feed rate");
  var s = [Number(p.StartX), Number(p.StartY), Number(p.StartZ)], e = [Number(p.X), Number(p.Y), Number(p.Z)];
  var a0 = aSection, a1 = aNext.a;
  var n = 1;
  while (n < TURN_MAX && !(turnBow(s, e, a0, a1, n) <= TURN_TOL)) n *= 2;
  var bow = turnBow(s, e, a0, a1, n);
  if (!(bow <= TURN_TOL)) {
    return aRefuse("a move that turns A" + inOp() + " still bows " + fu(bow) + " off its path split " + TURN_MAX + " times - shorten the toolpath's segments");
  }
  var rate = rotaryRate("A");
  var slack = (inch ? 0.00254 : 0.001) * Math.sqrt(3);
  var bPrev = a0;
  var m0 = tipAt(s[0], s[1], s[2], a0);
  var xw0 = "X" + fu(m0[0]), yw0 = "Y" + fu(m0[1]), zw0 = "Z" + fu(m0[2]);
  for (var i = 1; i <= n; i++) {
    var u = i / n;
    var p1 = i === n ? e : lerp3(s, e, u);
    var b1 = i === n ? a1 : a0 + (a1 - a0) * u;
    var m = tipAt(p1[0], p1[1], p1[2], b1);
    var xw = "X" + fu(m[0]), yw = "Y" + fu(m[1]), zw = "Z" + fu(m[2]);
    var aw = "A" + fa(ax.sign * b1);
    var dA = Math.abs(Number(fa(ax.sign * b1)) - Number(fa(ax.sign * bPrev)));
    if (rapid) {
      g94();
      block(["G0", xw, yw, zw, aw]);
    } else if (!(dA > 0)) {                   // the turn rounds away: plain G94
      g94();
      block(["G1", xw, yw, zw, fw(f)]);
    } else {
      var length = turnLength(xw0, yw0, zw0, xw, yw, zw,
        Number(fa(ax.sign * bPrev)) / ax.sign, Number(fa(ax.sign * b1)) / ax.sign);
      var t = Math.max((length + slack) / f, dA / rate);  // minutes
      var pure = xw === xw0 && yw === yw0 && zw === zw0;
      var word = floorWord("F", pure ? dA / t : 1 / t);
      if (!word) return aRefuse("a feed that turns A" + inOp() + " would take over 1000 minutes - its F word cannot be written");
      if (pure) {
        g94();
        block(["G1", aw, word]);              // F in degrees per minute
      } else {
        block([g93 ? "" : "G93", "G1", xw, yw, zw, aw, word]);
        g93 = true;
      }
    }
    bPrev = b1; xw0 = xw; yw0 = yw; zw0 = zw;
  }
  aSection = a1;
  aNow = ax.sign * a1;
  return true;
}

// ------------------------------------------------------------- motions
// X and Y are unknown at the program's start and after every tool
// change: the first move from there is preceded by a G0 to its clearance
// height (#1614: the stream's ClearancePlane, else its RetractPlane,
// never below the move's own Z), then a G0 to its X Y alone, and only
// then does Z come down. A stream that states neither plane has no
// verified height to traverse at: refused by name, and the move (with
// every later one while X/Y stay unknown) is not written.
var xyUnknown = true;
function traverseZ(z) {
  var c = has(clearZ) ? clearZ : (has(hopZ) ? hopZ : null);
  if (c === null) return null;
  return has(z) ? Math.max(c, Number(z)) : c;
}
var traverseRefused = false;
var traversedAt = null;
function xyFirst(x, y, z) {
  if (!xyUnknown || !has(x) || !has(y)) return true;
  traversedAt = null;
  if (indexed()) {  // #6743: Z is up from the index; X Y of the turned tip, which Z enters
    if (!has(z)) return true;
    var q = tip(x, y, z);
    block(["G0", "X" + fu(q[0]), "Y" + fu(q[1])]);
    xyUnknown = false;
    return true;
  }
  var tz = traverseZ(z);
  if (tz === null) {
    if (!traverseRefused) {
      traverseRefused = true;
      msg("first X/Y traverse" + inOp() + " with no clearance height stated (no ClearancePlane or RetractPlane) - the post will not rapid X/Y at an unknown height");
    }
    return false;
  }
  block(["G0", wo("Z", tz, orgZ)]);
  traversedAt = tz;
  block(["G0", wo("X", x, orgX), wo("Y", y, orgY)]);
  xyUnknown = false;
  return true;
}
// A feed or arc as the first move after a tool change starts from the
// generator's own start point: once X Y are positioned, a rapid takes Z
// down to that start height, so the feed runs only the stretch planned.
function startXY(p) {  // false: refused (#1614), the caller writes nothing
  if (!xyUnknown) return true;
  var ok = (has(p.StartX) && has(p.StartY)) ? xyFirst(p.StartX, p.StartY, p.StartZ) : xyFirst(p.X, p.Y, p.Z);
  if (!ok) return false;
  if (indexed()) {  // #6743: "above" is the indexed frame's Z, the tool axis
    if (!xyUnknown && has(p.StartX) && has(p.StartY) && has(p.StartZ) && has(p.Z)) {
      var s0 = tip(p.StartX, p.StartY, p.StartZ), e0 = tip(p.X, p.Y, p.Z);
      if (s0[2] > e0[2]) block(["G0", "Z" + fu(s0[2])]);
    }
    return true;
  }
  if (!xyUnknown && has(p.StartZ) && has(p.Z) && p.StartZ > p.Z
      && !(has(traversedAt) && Math.abs(traversedAt - p.StartZ) < 1e-9)) {
    block(["G0", wo("Z", p.StartZ, orgZ)]);
  }
  return true;
}

// While a canned-cycle group is open its expanded hole chain is the
// cycle block's business only: the hole's XY, at or below its R plane.
// #994: a rapid that leaves it ends the group (G80, then the rapid as the
// stream says), so the program moves between holes at the verified hop.
// A cut leaving the hole is no chain a cycle replaces: refused by name.
function onHole(p) {
  return Math.abs(p.X - cycX) < 1e-6 && Math.abs(p.Y - cycY) < 1e-6 && p.Z <= cycR + 1e-6;
}
function chainRapid() {  // true: the open group's own retract, swallowed
  seatKnown = true;
  if (!inCycle) return false;
  if (onHole(properties)) return true;
  block(["G80"]);
  inCycle = false;
  return false;
}
function chainCut() {  // true: the cut is the cycle's (or refused)
  seatKnown = true;
  if (!inCycle) return false;
  if (!onHole(properties)) msg("a cutting move leaves its hole inside a canned-cycle group");
  return true;
}
// #1028: a probing move ends an open cycle group and seats the next.
function probeSeat() {
  seatKnown = true;
  if (!inCycle) return;
  block(["G80"]);
  inCycle = false;
}
function onRapid() {
  startPreamble();
  if (chainRapid() || !motionFor(properties, "")) return;
  if (aNext) { turnMove(properties, true); return; }
  if (!xyFirst(properties.X, properties.Y, properties.Z)) return;
  block(["G0"].concat(xyz(properties)));
}
function onLinear() {
  startPreamble();
  if (chainCut() || !motionFor(properties, "")) return;
  if (spindleStopped("feed move G1")) return;
  if (aNext) { turnMove(properties, false); return; }
  if (!startXY(properties)) return;
  block(["G1"].concat(xyz(properties), [fw(properties.FeedRate)]));
}
function onCircular() {
  startPreamble();
  // #3442: an arc whose written ends coincide is no arc block (arcFate, PRELUDE).
  var fit = arcFit(properties);  // #4517: the centre words as written
  var fate = arcFate(arcWord, fit ? fit.inc : arcIncOf(fu));  // #3474: I J K are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  if (chainCut() || !uprightFor(properties, "arc move")) return;
  var p = properties;
  var g = p.CircularDirection === "CW" ? "G2" : "G3";
  if (spindleStopped("arc move " + g)) return;
  if (!startXY(p)) return;
  if (optBool("useRadiusArcs", false) && emitArcWithRadius(p, g, fw(p.FeedRate))) return;
  if (!arcFitOk(fit, g)) return;
  // A helix is the same block with the plane's third axis moving.
  block([
    planeWord(planeOf(p)),
    g,
    wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ),
  ].concat(centerWords(p, fit)).concat([fw(p.FeedRate)]));
}
// R-word arcs (option useRadiusArcs): near-180 and near-360 degree arcs
// are split into segments that each take one R, and every posted segment
// is verified against the rounded end points (#2191).
function emitArcWithRadius(p, g, fwd) {
  var c = p.IJKIncrement || {};
  var axes = p.CircularPlane === "XZ" ? [2, 0, 1] : (p.CircularPlane === "YZ" ? [1, 2, 0] : [0, 1, 2]);
  var u = axes[0], v = axes[1], h = axes[2];
  var from = [p.StartX, p.StartY, p.StartZ], to = [p.X, p.Y, p.Z], center = [c.I, c.J, c.K];
  var org = [orgX, orgY, orgZ];
  if (!has(from[u]) || !has(from[v]) || !has(to[u]) || !has(to[v]) || !has(center[u]) || !has(center[v])) return false;
  var du = from[u] - center[u], dv = from[v] - center[v];
  var r0 = Math.sqrt(du * du + dv * dv);
  var eu = to[u] - center[u], ev = to[v] - center[v];
  var r1 = Math.sqrt(eu * eu + ev * ev);
  if (!(r0 > 0) || !isFinite(r0) || !(r1 > 0) || !isFinite(r1)) return false;
  var r = (r0 + r1) * 0.5;
  if (Math.abs(r0 - r1) > Math.min(0.02, Math.max(0.002, r * 0.005))) return false;
  var a0 = Math.atan2(dv, du), ccw = p.CircularDirection !== "CW";
  var full = Math.abs(to[u] - from[u]) < 1e-5 && Math.abs(to[v] - from[v]) < 1e-5;
  var sweep = 2 * Math.PI;
  if (!full) {
    var a1 = Math.atan2(ev, eu);
    sweep = ccw ? a1 - a0 : a0 - a1;
    if (sweep <= 0) sweep += 2 * Math.PI;
  }
  var nearPi = Math.PI / 9;
  var n = 1;
  if (full || sweep >= 2 * Math.PI - nearPi) n = 4;
  else if (Math.abs(sweep - Math.PI) <= nearPi) n = 2;
  function buildSegs(count) {
    var segs = [], dir = ccw ? 1 : -1, prev = [from[0], from[1], from[2]];
    var rSigned = sweep / count > Math.PI + 1e-6 ? -r : r;
    var rp = Number(fu(r));
    if (!(rp > 0) || !isFinite(rp)) return null;
    for (var k = 1; k <= count; k++) {
      var next;
      if (k === count) {
        next = [to[0], to[1], to[2]];
      } else {
        var ak = a0 + dir * sweep * (k / count);
        next = [from[0], from[1], from[2]];
        next[u] = center[u] + r * Math.cos(ak);
        next[v] = center[v] + r * Math.sin(ak);
        if (has(from[h]) && has(to[h])) next[h] = from[h] + (to[h] - from[h]) * (k / count);
        else if (has(to[h])) next[h] = to[h];
      }
      var su = Number(fu(prev[u] - org[u])), sv = Number(fu(prev[v] - org[v]));
      var pu = Number(fu(next[u] - org[u])), pv = Number(fu(next[v] - org[v]));
      var qdu = pu - su, qdv = pv - sv;
      var chord = Math.sqrt(qdu * qdu + qdv * qdv);
      if (!(chord > 0) || chord > 2 * rp - 1e-7) return null;
      if (count === 1 && chord > 2 * rp * 0.99) return null;
      segs.push({ pt: next, rSigned: rSigned });
      prev = next;
    }
    return segs;
  }
  var segs = buildSegs(n);
  if (!segs && n === 1) {
    segs = buildSegs(Math.max(2, Math.ceil(sweep / (Math.PI / 2))));
  }
  if (!segs) return false;
  for (var i = 0; i < segs.length; i++) {
    var pt = segs[i].pt;
    var words = i === 0 ? [planeWord(planeOf(p)), g] : [g];
    words.push(wo("X", pt[0], orgX), wo("Y", pt[1], orgY), wo("Z", pt[2], orgZ), w("R", segs[i].rSigned), fwd);
    block(words);
  }
  return true;
}

// ------------------------------------------- protected probe moves
// The positioning feeds of a probe cycle are protected moves: G38.3
// ("G38.n Straight Probe": stop on contact, no error without one), then
// #5070 (1 when the probe tripped) is tested in an `o<n> if` block, and a
// trip shows a (MSG,...) and ends the program with M2.
var guardO = 5000;
function onProbeGuard() {
  startPreamble();
  probeSeat();
  var p = properties;
  if (!uprightFor(p, "probe move")) return;
  if (!startXY(p)) return;
  block(["G38.3", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  guardO += 1;
  block(["o" + guardO, "if", "[#5070 EQ 1]"]);
  block(["(MSG, PROBE HIT ON POSITIONING)"]);
  block(["M2"]);
  block(["o" + guardO, "endif"]);
}

// ------------------------------------------------------- canned cycles
// One block per hole, holes of an unchanged cycle continuing modally
// with bare X Y lines; G99 as each group opens (#994: each hole returns
// to R). LinuxCNC's dwell P is in SECONDS. G73 / G83 need Q > 0 (the
// reference makes Q <= 0 an error).
// Tapping: a rigid tap is G33.1 ("Rigid Tapping"), spindle-synchronized
// - it needs the spindle encoder wired to spindle.N.index-enable, so it
// is written only on a machine that states rigid_tapping true; on any
// other it is refused by name. A floating-holder tap (TappingMode
// floating) is G84, which LinuxCNC documents as NOT synchronized, F =
// rpm x pitch.
function secs(s) { return trim(Number(s).toFixed(3)); }
function cycleSeat(p) {  // false: refused (#1028), nothing is written
  if (!seatKnown) return true;
  var lo = has(p.StartZ) && p.StartZ < p.R - 1e-6;
  var away = !(has(p.StartX) && has(p.StartY)) || Math.abs(p.StartX - p.X) >= 1e-6 || Math.abs(p.StartY - p.Y) >= 1e-6;
  var hi = !has(p.StartZ) || p.StartZ > p.R + 1e-6;
  if (!lo && !away && !hi) return true;
  if (inCycle) block(["G80"]);
  inCycle = false;
  if (away) {
    if (!has(hopZ)) {
      msg("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at");
      return false;
    }
    var top = Math.max(hopZ, p.R);
    var at = has(p.StartZ) ? p.StartZ : -Infinity;
    if (at < top - 1e-6) { block(["G0", wo("Z", top, orgZ)]); at = top; }
    block(["G0", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    if (at > p.R + 1e-6) block(["G0", wo("Z", p.R, orgZ)]);
    return true;
  }
  if (lo || hi) block(["G0", wo("Z", p.R, orgZ)]);
  return true;
}
function rigidTapOk() {
  if (typeof machine !== "undefined" && machine.rigidTappingStated === true) return true;
  if (!tapRefused) {
    tapRefused = true;
    msg("rigid tapping (G33.1)" + inOp() + " needs a spindle encoder, and " + ((typeof machine !== "undefined" && machine.name) || "this machine") + " does not state one - state rigid_tapping true on the machine's spindle if it has one, or tap with a floating holder (G84) or thread milling");
  }
  return false;
}
function onCycle() {
  startPreamble();
  restorePlane();            // a cycle drills along G17's Z
  var p = properties;
  if (!uprightFor(p, "canned cycle")) return;
  var dwell = has(p.P) && p.P > 0 ? p.P : 0; // P is seconds
  var g;
  var rigid = false;
  if (p.CycleType === "SPOT" || p.CycleType === "DRILL") g = dwell > 0 ? "G82" : "G81";
  else if (p.CycleType === "PECK") g = "G73";
  else if (p.CycleType === "DEEP") g = "G83";
  else if (p.CycleType === "BORE") g = "G86";
  // #2360: a back-bore with no dwell is G85 (feed in, feed out): a G89
  // with no P word would leave the dwell to the control's modal P.
  else if (p.CycleType === "BACKBORE") g = dwell > 0 ? "G89" : "G85";
  else if (p.CycleType === "REAM") g = "G85";
  else if (p.CycleType === "TAP") {
    if (p.TappingMode === "floating") g = "G84";
    else {
      if (!rigidTapOk()) return;
      g = "G33.1";
      rigid = true;
    }
  }
  else {
    msg("canned cycle " + p.CycleType + " is not known to the LinuxCNC post - refused, not posted as another cycle");
    return;
  }
  // #1357: a canned cycle feeds at its own F word (G33.1 derives its
  // pitch from it), so a cycle with no positive feed is refused by name.
  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    if (!feedRefused) {
      feedRefused = true;
      msg("canned cycle " + g + inOp() + " has no feed rate - refused: without F the control drills at whatever feed was last modal");
    }
    return;
  }
  if ((g === "G73" || g === "G83") && !(has(p.Q) && p.Q > 0)) {
    msg("canned cycle " + g + inOp() + " has no positive peck depth Q - LinuxCNC refuses Q of zero or less");
    return;
  }
  // #2609: LinuxCNC's G73 and G85 formats have no P word.
  if ((g === "G73" || g === "G85") && dwell > 0) {
    var cycleName = g === "G73" ? "peck" : "ream";
    msg("canned cycle " + g + " (" + cycleName + ") dwell is not supported by this post - a " + dwell + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  // #2348: LinuxCNC's G83 format has no P word.
  if (g === "G83" && dwell > 0) {
    msg("canned cycle G83 (deep peck) dwell is not supported by this post - a " + dwell + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  if (spindleStopped("canned cycle " + g)) return;
  if (g === "G84" && !tapPitchHolds(Number(p.FeedRate))) return;
  var traversed = xyUnknown;
  if (!xyFirst(p.X, p.Y)) return;  // a cycle as the first move: its first hole
  if (rigid) { rigidTap(p, traversed); return; }
  if (!cycleSeat(p)) return;
  var sig = g + "|" + p.Z + "|" + p.R + "|" + p.Q + "|" + p.P + "|" + p.FeedRate;
  if (inCycle && sig === cycleSig) {
    block([wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
  } else {
    if (inCycle) block(["G80"]);
    block(["G99"]);            // #994: each hole returns to R
    // Q is an increment (peck depth), not a position: no origin shift.
    var words = [g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if (g === "G73" || g === "G83") words.push(w("Q", p.Q));
    // #2362: LinuxCNC requires a non-negative P on the first G86 block of
    // a cycle, even when the dwell is 0 (P0).
    if (g === "G86" || (dwell > 0 && (g === "G82" || g === "G84" || g === "G89"))) words.push("P" + secs(dwell));
    words.push(g === "G84" ? "F" + tapFeed(p.FeedRate) : fw(p.FeedRate));
    block(words);
    cycleSig = sig;
  }
  cycX = p.X; cycY = p.Y; cycR = p.R;
  seatKnown = true;
  inCycle = true;
}
// G33.1 is one synchronized move, not a modal cycle: from where the tool
// stands to Z at K per revolution, spindle reversed, back to the start
// Z. So the tool is first seated over the hole on its R plane - by the
// stream (cycleSeat), or, as the section's first motion, straight down
// from the traverse height xyFirst stated - and the block names only Z:
// the move stays on the hole axis. K = feed / rpm (the stream's tap feed
// is rpm x pitch), in the program's unit at the control's precision.
function rigidTap(p, traversed) {
  if (!(sRpm > 0)) { msg("rigid tapping (G33.1)" + inOp() + " needs a spindle speed to state its pitch"); return; }
  if (seatKnown) {
    if (!cycleSeat(p)) return;           // on R over the hole, or refused
  } else if (traversed) {
    block(["G0", wo("Z", p.R, orgZ)]);   // xyFirst stood it over the hole at clearance
  } else {
    // The section's first motion with X Y known from the last section:
    // up to the traverse height, over the hole, down to R - the order a
    // canned cycle positions in, with the height stated (#1614).
    var tz = traverseZ(p.R);
    if (tz === null) {
      msg("rigid tapping (G33.1)" + inOp() + " as the section's first move with no clearance height stated (no ClearancePlane or RetractPlane)");
      return;
    }
    block(["G0", wo("Z", tz, orgZ)]);
    block(["G0", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    block(["G0", wo("Z", p.R, orgZ)]);
  }
  var pitch = len(Number(p.FeedRate) / sRpm);
  block(["G33.1", wo("Z", p.Z, orgZ), "K" + trim(pitch.toFixed(inch ? 6 : 4))]);
  cycX = p.X; cycY = p.Y; cycR = p.R;
  cycleSig = "";             // never a modal continuation: each hole seats again
  seatKnown = true;
  inCycle = true;            // the hole's expanded chain is the G33.1's
}

// ------------------------------------------------------------ probing
// LinuxCNC probing ("G38.n Straight Probe", numbered parameters, O-code
// conditionals, comment messages):
// - the touch is G38.2: the CONTROL raises an error and halts when no
//   contact comes, so a probe that never touched never measures air.
// - the trip lands in #5061-#5063 in the coordinate system of the G38
//   (the section's own WCS and unit); a measured trip k is kept in
//   #(100+3k)..#(102+3k).
// - the back-off is incremental (G91 ... G90).
// - a deviation past the tolerance shows a (MSG,...) and ends the program
//   (M2) inside an `o<n> if [...]` / `o<n> endif` block.
// - each axis's deviation is reported as a (DEBUG, ...) comment in the
//   program's unit, then the work offset is written with G10 L20 from
//   the current position #5420-#5422 minus the deviation.
// - measure only (no offset to set, #6172): each axis's (DEBUG, ...)
//   comes before its tolerance test, inside an `o<n> if [#<_task> EQ 1]`
//   block. A result in tolerance runs on (#7106); only the option
//   probeCheckStop writes a closing MSG and M0, and that MSG names no `#`
//   parameter (a MSG comment shows its text as written; only DEBUG puts
//   in values).
var probeBase = 100;
var probeIf = 900;
function probeAxis(a) { return a === "X" ? 0 : (a === "Y" ? 1 : 2); }
function onProbeMove() {
  startPreamble();
  probeSeat();
  var p = properties;
  if (!uprightFor(p, "probe move")) return;
  if (!xyFirst(p.X, p.Y)) return;
  block(["G38.2", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  if (has(p.Measure) && p.Measure >= 0) {
    var b = probeBase + 3 * p.Measure;
    block(["#" + b + "=#5061"]);
    block(["#" + (b + 1) + "=#5062"]);
    block(["#" + (b + 2) + "=#5063"]);
  }
}
function onProbeRetreat() {
  probeSeat();
  var p = properties;
  if (aRotary() && (missingEntryA || indexed() || (aSection === null && Math.abs(previousA) > A_EPS))) {
    // #6743: a back-off cannot supply a section's first position after a tilt.
    missingEntryA = true;
    aRefuse("probe retreat" + inOp() + " on an A machine with no upright move before it in the section");
    return;
  }
  block(["G91", "G1", w("X", p.DeltaX), w("Y", p.DeltaY), w("Z", p.DeltaZ), fw(p.Feed)]);
  block(["G90"]);
}
function nextO() { probeIf += 1; return "o" + probeIf; }
function onProbeResult() {
  if (missingEntryA) return; // #6743: the refused section measured nothing
  var p = properties;
  var org = [orgX, orgY, orgZ];
  var axes = p.Axes || [];
  var dev = 190;  // #190.. hold each axis's deviation, found - expected
  var setOffset = has(p.SetWorkOffset) && p.SetWorkOffset >= 0;
  for (var i = 0; i < axes.length; i++) {
    var a = axes[i];
    var ai = probeAxis(a.Axis);
    var sum = [];
    for (var k = 0; k < a.Measures.length; k++) sum.push("#" + (probeBase + 3 * a.Measures[k] + ai));
    var mean = a.Measures.length > 1 ? "[[" + sum.join("+") + "]/" + a.Measures.length + "]" : sum[0];
    // LinuxCNC evaluates arithmetic only inside brackets; the sign is
    // folded so no `--` is written.
    var ex = a.Expected - org[ai];
    var op = ex < 0 ? "+" : "-";
    block(["#" + (dev + i) + "=[" + mean + op + fu(Math.abs(ex)) + "]"]);
    var kept = -1;
    if (!setOffset) {
      kept = probeKeep(a.Axis, mean, dev + i, ex, p.Tolerance);  // #7108
      // #6172: measure only, the deviation is shown before its tolerance
      // test, so the operator reads it when the part is out and the M2
      // below ends the program; the #<_task> test keeps the UI preview
      // (#<_task> = 0) from printing a value that was not probed.
      var r = nextO();
      block([r, "if", "[#<_task> EQ 1]"]);
      block(["(DEBUG, PROBE " + a.Axis + " ERROR #" + (dev + i) + (inch ? " IN" : " MM") + ")"]);
      block([r, "endif"]);
    }
    var o = nextO();
    block([o, "if", "[[#<_task> EQ 1] AND [ABS[#" + (dev + i) + "] GT " + fu(p.Tolerance) + "]]"]);
    probeSummary(kept, true);  // #7108: the results so far, before the stop
    block(["(MSG, PROBE " + a.Axis + " OUT OF TOLERANCE)"]);
    block(["M2"]);
    block([o, "endif"]);
  }
  // #6669 (as #6143 in tormach.cps): a bore or a boss also reports its
  // diameter error on each axis that two opposite touches measure, in the
  // next #19n after the deviations: the trip span (High - Low) minus the
  // nominal span, in the program's unit. Reported only: no tolerance
  // test, no offset write.
  var sizes = p.Sizes || [];
  var sizeVar = [];
  for (var s = 0; s < sizes.length; s++) {
    var z = sizes[s];
    var zi = probeAxis(z.Axis);
    sizeVar.push(dev + axes.length + s);
    block(["#" + sizeVar[s] + "=[[#" + (probeBase + 3 * z.High + zi) + "-#" + (probeBase + 3 * z.Low + zi) + "]-" + fu(z.Span) + "]"]);
  }
  function sizeReport(n) {
    block(["(DEBUG, PROBE " + sizes[n].Axis + " DIA ERROR #" + sizeVar[n] + (inch ? " IN" : " MM") + ")"]);
  }
  if (setOffset) {
    // #2683: the write is exact (target = active offset + deviation) only
    // in unrotated systems. With an XY rotation (R of G10 L2, parameter
    // 5210 + 20 x the system number) the deviation lies along rotated
    // axes, and a target with another rotation gets an origin that is
    // right at this position only. The control holds R, so the program
    // tests it and ends by name. A Z-only result needs no test.
    var xy = false;
    for (var q = 0; q < axes.length; q++) if (axes[q].Axis !== "Z") xy = true;
    if (xy) {
      var tgt = Number(p.SetWorkOffset) + 1;
      var rotA = "[#" + (5210 + 20 * wcsIndex) + " NE 0]";
      var g = nextO();
      block([g, "if", tgt === wcsIndex ? rotA : "[" + rotA + " OR [#" + (5210 + 20 * tgt) + " NE 0]]"]);
      probeSummaryTask(true);  // #7108: this test is not a #<_task> test
      block(["(MSG, PROBE: " + wcsWord + (tgt === wcsIndex ? "" : " OR " + workOffsetName(tgt)) + " XY ROTATION NOT ZERO - NO OFFSET WRITTEN)"]);
      block(["M2"]);
      block([g, "endif"]);
    }
    // #4521: guard the deviation DEBUG lines and G10 L20 offset write with
    // #<_task> EQ 1 so the UI preview interpreter does not emit unprobed
    // deviations or write a work offset.
    var t = nextO();
    block([t, "if", "[#<_task> EQ 1]"]);
    for (var d = 0; d < axes.length; d++) {
      block(["(DEBUG, PROBE " + axes[d].Axis + " ERROR #" + (dev + d) + (inch ? " IN" : " MM") + ")"]);
    }
    for (var n = 0; n < sizes.length; n++) sizeReport(n);
    var words = ["G10", "L20", "P" + (Number(p.SetWorkOffset) + 1)];
    for (var j = 0; j < axes.length; j++) {
      words.push(axes[j].Axis + "[#" + (5420 + probeAxis(axes[j].Axis)) + "-#" + (dev + j) + "]");
    }
    block(words);
    block([t, "endif"]);
  } else {
    for (var c = 0; c < sizes.length; c++) {
      // #6172: each measure-only DEBUG line has its own task test, as the
      // deviation lines above, so the preview prints no unprobed value.
      var sm = nextO();
      block([sm, "if", "[#<_task> EQ 1]"]);
      sizeReport(c);
      block([sm, "endif"]);
    }
    // #7106: a result in tolerance runs on - the DEBUG lines show the values
    // without a stop, and a result out of tolerance has ended the program
    // (M2) above. The probe stays loaded, so the next operation with the
    // same probe writes no tool change. Option probeCheckStop gives the
    // operator's stop back.
    if (optBool("probeCheckStop", false)) {
      // #6172: a MSG comment puts in no parameter value (only DEBUG does),
      // so the stop names the DEBUG lines instead of "#190..".
      block(["(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)"]);
      block(["M0"]);
      loadedTool = null;
    }
  }
}

// ------------------------------------------------------ probe summary
// #7108: a measure-only program also ends with a summary of its results,
// so the operator does not copy each value off the screen while it runs.
// From the LinuxCNC G-code reference ("Messages", "Logging", numbered
// parameters):
// - each measure-only axis result r keeps its measured trip (the mean of
//   its touches, in the section's WCS and the program's unit) in #(500+2r)
//   and its deviation in #(501+2r): #190.. are reused by the next
//   operation. 250 results fit in #500-#999; a later one is reported on
//   its own DEBUG line only, and the summary says how many were not kept.
// - one line per result: the operation, the axis, the nominal trip, the
//   measured trip, the deviation, the tolerance and PASS or FAIL, as a
//   (DEBUG, ...) comment (DEBUG puts in each #n's value; MSG does not).
//   PASS / FAIL is known when the line is written: every out-of-tolerance
//   test ends the program with M2, so a line at the end is a pass, and the
//   summary before an M2 marks the failing result FAIL.
// - the summary is written before each probing M2 and before M30, always
//   inside a #<_task> EQ 1 test, so the preview shows no unprobed value.
// - option probeLogFile: the same lines also go to a file with
//   (LOGOPEN,name) (LOG,...) (LOGCLOSE). LOGOPEN starts the file afresh,
//   so the file holds the summary of the last run. The name is letters,
//   digits, '.', '_' and '-' only (no path, no comment delimiter), else
//   refused by name. Where the control puts the file is the control's
//   own setting.
var probeResults = [];     // the kept measure-only results, in order
var probeDropped = 0;      // results past PROBE_KEEP_MAX
var PROBE_KEEP_BASE = 500;
var PROBE_KEEP_MAX = 250;
var PROBE_LOG_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
function probeLogName() {
  var f = optStr("probeLogFile", "").trim();
  return PROBE_LOG_NAME.test(f) ? f : "";
}
function probeLogHeader() {
  var f = optStr("probeLogFile", "").trim();
  if (f === "") return;
  if (!PROBE_LOG_NAME.test(f)) {
    msg("probe log file name '" + clean(f) + "' refused: use 1 to 64 letters, digits, '.', '_' or '-', starting with a letter or digit");
    return;
  }
  note("PROBE RESULTS ARE ALSO LOGGED TO FILE " + f);
}
// Keeps one measure-only result: the measured trip and the deviation
// (#devVar) in the next pair of parameters. Returns its index, or -1.
function probeKeep(axis, mean, devVar, nominal, tol) {
  if (probeResults.length >= PROBE_KEEP_MAX) { probeDropped += 1; return -1; }
  var m = PROBE_KEEP_BASE + 2 * probeResults.length;
  block(["#" + m + "=" + mean]);
  block(["#" + (m + 1) + "=#" + devVar]);
  probeResults.push({ op: (secOp || "PROBE").replace(/#/g, "").replace(/\s+/g, " ").trim() || "PROBE", axis: axis, nom: fu(nominal), tol: fu(tol), m: m });
  return probeResults.length - 1;
}
// The summary lines; `fail` is the index of the failing result (its line
// ends the list), or -1. `stopped`: the program ends here on M2.
function probeSummaryLines(fail, stopped) {
  var n = fail >= 0 ? fail + 1 : probeResults.length;
  var u = inch ? " IN" : " MM";
  var out = ["SUMMARY OF " + n + " PROBE RESULT" + (n === 1 ? "" : "S") + " -" + u + (stopped ? " - PROGRAM STOPPED" : "")];
  for (var r = 0; r < n; r++) {
    var k = probeResults[r];
    out.push("R" + (r + 1) + " " + k.op + " " + k.axis + " NOM " + k.nom + " MEAS #" + k.m + " DEV #" + (k.m + 1) +
      " TOL " + k.tol + (r === fail ? " FAIL" : " PASS"));
  }
  if (probeDropped > 0) out.push("SUMMARY HOLDS " + PROBE_KEEP_MAX + " RESULTS - SEE THE DEBUG LINES OF THE OTHERS");
  return out;
}
// Writes the summary where the caller is already inside a #<_task> test.
function probeSummary(fail, stopped) {
  if (probeResults.length === 0) return;
  var lines = probeSummaryLines(fail, stopped);
  for (var i = 0; i < lines.length; i++) block(["(DEBUG, " + lines[i] + ")"]);
  var f = probeLogName();
  if (f === "") return;
  block(["(LOGOPEN," + f + ")"]);
  for (var j = 0; j < lines.length; j++) block(["(LOG," + lines[j] + ")"]);
  block(["(LOGCLOSE)"]);
}
// Writes the summary inside its own #<_task> test.
function probeSummaryTask(stopped) {
  if (probeResults.length === 0) return;
  var o = nextO();
  block([o, "if", "[#<_task> EQ 1]"]);
  probeSummary(-1, stopped);
  block([o, "endif"]);
}

// ------------------------------------------------------------ footer
// The spindle and coolant stopped at the last section's end (M5, M9);
// Z goes up in the chosen form, the end-unit word (#2189: M2 / M30 reset
// much modal state but not the length unit) and the program end (M30 or
// M2, option programEnd), then the closing % when the file opened with one.
function endUnitsWord() {
  var want = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : undefined;
  if (want === "inch" && !inch) return "G20";
  if (want === "mm" && inch) return "G21";
  return "";
}
function onClose() {
  endPreamble();
  liftZ();
  unloadManual(false);  // #7144: the hand-loaded tool comes out before the end
  probeSummaryTask(false); // #7108: the measure-only results, all passed
  var u = endUnitsWord();
  if (u) block([u]);
  writeEndProgramLines();
  // #8617: M30 shuttles the pallet once, M2 does not. The program must end on
  // the pallet it started on: under M2 the machine holds the last stated
  // pallet, under M30 the other pallet of the two-pallet shuttle. A program
  // that ends anywhere else is refused by name, never posted silently.
  var endWord = optStr("programEnd", "M30") === "M2" ? "M2" : "M30";
  if (startPalletNote && hadPalletSection) {
    var endName = lastPallet;
    if (endWord === "M30") endName = shuttleB === "" ? "" : (lastPallet === shuttleA ? shuttleB : shuttleA);
    if (endName !== startPallet) {
      throw new Error("the program does not end on its first pallet: after the " + endWord + " end the machine holds " + (endName === "" ? "another pallet" : endName) + ", but its first pallet is " + startPallet + " - M30 shuttles the pallet, M2 does not");
    }
  }
  block([endWord]);
  if (optBool("percentDelimiters", false)) writeln("%");
}
