// Haas 3X milling post. Provenance: the G-dialect from public
// RS-274/ISO 6983 documentation and the control family's published
// operator conventions (behavior only, per this repo's Clean-Room
// Protocol); the hook contract from Autodesk's published post docs. No
// vendor script text; original work. Where a public convention leaves
// a hole, the house style (see fanuc.cps) decides, and the conformance
// goldens lock that decision, not any vendor's.
description = "Haas (3-axis mill, A indexing and wrapped A about X (G93), G73/G74/G81/G82/G83/G84/G86/G89, G2/G3, G99)";
vendor = "CamCraft (independent, unaffiliated)";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1; // reference contract: integer feature mask (bit 1 = milling)
coolantModes = true; // reads PARAM Coolant (#112/#150): the engine refuses non-Flood ops for a post without it
afterModes = true; // reads PARAM AfterOperation (#110): the engine refuses a stop or home ask for a post without it
millSpindleReverse = true; // #1977: reads PARAM MillSpindle (#988): M4 for a left-hand-cut mill (Haas Mill NGC Operator's Manual 2025, M03/M04/M05, p. 436)
leftHandTapping = true; // #5137: reads PARAM TapHand left and writes G74, the left-hand tapping cycle, under S.. M4 (Haas Mill NGC Operator's Manual 2025, G74 p. 371)
fineBoring = true; // #1445: writes G76 with the I and J shift words (Haas Mill Operator's Manual, G76 Fine Boring Canned Cycle)
axisInversion = true; // verified on the engine's mirrored stream for an inverted X/Y (#374): goldens + equivalence test
probeAxisInversion = true; // probing blocks verified on the mirrored stream (#392): macro interpreter on a simulated inverted machine
workOffsetIndex = true; // reads PARAM WorkOffset as the 1-based offset number (#931)
workOffsetMax = 105;    // G54..G59, then G154 P1-P99 (Haas 96-8000 rev V, G154: "99 additional work offsets";
                        // G110-G129 are P1-P20, and the Second Home button rapids to P20) (#931, #1979)
wcsRotation = true;        // #760: writes G68 X0. Y0. R / G69 in Control mode from PARAM WcsYaw & WcsRotationMode
rotariesBeforeTraverse = true; // #1984: each section turns A at the safe Z (G53 G0 Z, then G0 A) before its first X/Y traverse (indexFor, xyFirst)
uprightReturn = true; // #1984: the same G53 G0 Z, then G0 A turn writes A0 at a section after a tilted section
programUnits = "mm inch"; // #902: writes the document's unit (postOptions.Units), G21 / G20
endUnits = "note";        // #2189: G20/G21 alarms against Setting 9; notes once when asked to switch

declaredOptions = {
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
  separateWordsWithSpace: { type: "boolean", title: "Separate words with space", group: "Format", description: "Insert a space between G-code words on a block", default: true },
  writeMachine: { type: "boolean", title: "Write machine header", group: "Header & comments", description: "Emit a comment naming the machine in the header", default: false },
  writeToolList: { type: "boolean", title: "Write tool list", group: "Header & comments", description: "Emit a summary comment per tool at program start", default: false },
  writeVersion: { type: "boolean", title: "Write post version", group: "Header & comments", description: "Emit post version metadata comment in the header", default: false },
  sourceProject: { type: "string", title: "Source project", group: "Header & comments", description: "The project this program was posted from, as the poster names it (a path): written in the header as SOURCE PROJECT lines, so a check can post that project again and require the same bytes. Empty: not written", default: "" },
  sourceSha256: { type: "string", title: "Source project sha256", group: "Header & comments", description: "The source project file's sha256 when it was posted (64 hex digits): written as two SOURCE SHA256 lines. Required with a source project", default: "" },
  sourcePost: { type: "string", title: "Source post", group: "Header & comments", description: "The post this program was posted with, as the poster names it (the --cps word): written as SOURCE POST lines. Needs a source project", default: "" },
  optionalStop: { type: "boolean", title: "Optional stop (M1)", group: "Behavior", description: "Write M1 before tool changes after the first operation", default: false },
  safeRetract: {
    type: "enum",
    title: "Safe retract method",
    group: "Behavior",
    description: "Z retract command before tool changes and at program end",
    choices: [
      { id: "G28", title: "G28 reference return" },
      { id: "G53", title: "G53 machine Z" },
    ],
    default: "G28",
  },
  // #5083: use the machine's stated generation unless explicitly overridden.
  control: {
    type: "enum",
    title: "Control generation",
    group: "Behavior",
    description: "The Haas control that runs the program",
    choices: [
      { id: "machine", title: "From machine" },
      { id: "ngc", title: "NGC (Next Generation Control)" },
      { id: "classic", title: "Classic (pre-NGC)" },
    ],
    default: "machine",
  },
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write R word instead of I/J/K arc centers", default: false },
  // #5320: an air test - the program run once with nothing in the spindle, to watch the axes first.
  airTest: { type: "boolean", title: "Air test, spindle empty", group: "Behavior", description: "Move the machine with nothing in the spindle and nothing cut: no tool change and no G43 (Z is the spindle's gauge line), no coolant, the spindle stated stopped (M5). A stream that changes tools, starts the spindle or holds a canned cycle is refused, not posted", default: false },
  // The A B trunnion (a machine whose A carries a B): what a setup's part turn means.
  trunnionSetups: {
    type: "enum",
    title: "Turned setups on an A B trunnion",
    group: "Rotary & 4th axis",
    description: "On a machine whose A tilt carries a B platter: index - the trunnion turns each setup's part to its part turn; clamp - the part is clamped that way, A0 B0 throughout; refuse - a turned setup is refused by name",
    choices: [
      { id: "refuse", title: "Refuse turned setups" },
      { id: "index", title: "The trunnion turns them" },
      { id: "clamp", title: "Clamped that way (A0 B0)" },
    ],
    default: "refuse",
  },
  // A machinist's rules for a trunnion mill: a tool change is made cold, with Z at the top, the table parked and A and B
  // left where they are; every operation can be started on its own, from its N.
  coldStart: { type: "boolean", title: "Every operation a cold start", group: "Behavior", description: "Each operation starts at its own N block and states all it needs, so the program can be started at any operation: the safe start, M5 and M9, its tool called again (T.. M6; a Haas skips a change to the tool already in the spindle when Setting 49 is on), G43 H, on an A B trunnion the table turned at the top of Z (brakes released and clamped with rotaryBrake), then the spindle and the coolant, then the approach", default: false },
  toolChangeXY: { type: "string", title: "Tool change X Y (machine)", group: "Behavior", description: "The machine X and Y (G53, program units) the table goes to for a tool change, after Z goes to the top: written before every T.. M6, and A and B do not move. Empty: X and Y stay where the last operation left them", default: "" },
  // A touch probe's control: the skip Z it reports, the codes that arm it and
  // the macro variables free for its trips. Each is the machine's own; the
  // defaults are the behaviour this post always had.
  probeSkipZ: { type: "enum", title: "Probe skip Z (#5063)", group: "Probing", description: "work - the stylus tip in work coordinates, as the operator's manual states; length - the control reports it with the active tool length added (the spindle gauge line), so the post takes off that tool's length and wear (#2000+H, #2200+H)", choices: [{ id: "work", title: "The tip, in work coordinates" }, { id: "length", title: "Tool length added" }], default: "work" },
  probeOn: { type: "string", title: "Probe on block", group: "Probing", description: "Written before a section's first probe move: the probe's own on code or macro call (empty: the operator arms the probe)", default: "" },
  probeOff: { type: "string", title: "Probe off block", group: "Probing", description: "Written at the end of a section that switched the probe on; required with a probe on block", default: "" },
  probeTouchVar: { type: "integer", title: "First probe touch variable", group: "Probing", description: "Touch k keeps its trip X Y Z in #(n+3k) to #(n+3k+2)", min: 100, max: 997, default: 100 },
  probeSkipAlarm: { type: "enum", title: "Probe trip checks", group: "Probing", description: "position - after each G31 the program compares #5061-#5063 with the move's end (a protected move that stopped short hit something, a touch that reached its end touched nothing); mcode - the control alarms by itself: M78 on a protected move (a trip), M79 on a touch (no trip). The classic control's manual (96-8000 rev V) states #5061-#5069 hold the last skip signal's position, not a move's end", choices: [{ id: "position", title: "Compare the skip position" }, { id: "mcode", title: "M78 / M79" }], default: "position" },
  toolInSpindle: { type: "integer", title: "Tool loaded by hand", group: "Probing", description: "The tool number the operator has put in the spindle by hand (a probe kept out of the magazine): no T.. M6, the program alarms unless the spindle holds it (#3026); 0 changes tools as usual", min: 0, max: 200, default: 0 },
  probeResultVar: { type: "integer", title: "First probe result variable", group: "Probing", description: "A result's deviations, found less expected, go to #n, #n+1, #n+2", min: 100, max: 997, default: 190 },
  // #8272 (BLOCKER 1): the kept results live in variables the user names.
  // The fixed #500 base of the first version wrote over the probe
  // calibration variables with no ask and no warning: the Renishaw
  // Inspection Plus package keeps its stylus ball radius and X, Y
  // offsets in #500-#503 (data sheet 7849, TE415), and the Haas manual
  // (H-2000-6222) reserves #500-#519, lists #540-#555 as purchased
  // device variables and gives #556-#599 to probe use, so probeKeepVars
  // refuses a range that touches #500-#599.
  probeKeepVars: { type: "string", title: "Kept result variables", group: "Probing", description: "The first variable and the count of the kept measure-only results, as 'first,count' (for example '600,20'): each result holds its measured trip and its deviation in one pair, and the summary names the pairs. Empty: the program keeps no result values and the summary names no variable. A range that touches #500-#599 is refused", default: "" },
  rotaryBrake: { type: "boolean", title: "Use rotary brake codes", group: "Rotary & 4th axis", description: "Write M11 (release the 4th-axis brake) before and M10 (engage it) after each A index (on an A B trunnion also M13 and M12 for B)", default: false },
  // A touch probe kept on through every move of its operations, so the control alarms on any touch (M78).
  probeArmedMoves: { type: "enum", title: "Probe armed through moves", group: "Probing", description: "g93 - in touch-probe operations the probe is switched on (probeOn) at the first move and stays on into each touch-probe operation that follows with no tool change; every move is G31 ... M78, so the control alarms if anything touches the probe: a positioning move at probeArmedFeed, a simultaneous A B move G93 G31 at its inverse-time F. G53 lifts and table indexes stay G0, and a back-off after a touch stays G1, as it starts on the face it touched. No G94 form: a classic control times a G94 move that turns a rotary from Settings 34 and 79, which the post cannot read, by a rule its manual does not give", choices: [{ id: "off", title: "Off" }, { id: "g93", title: "G31 M78, simultaneous moves in G93" }], default: "off" },
  probeArmedFeed: { type: "integer", title: "Armed probe positioning feed", group: "Probing", description: "mm/min: the feed of a positioning move written as G31 under probeArmedMoves (0: not stated, and an armed post is refused)", min: 0, max: 100000, default: 0 },
  probeLinkSections: { type: "boolean", title: "Link probe operations", group: "Probing", description: "On an A B trunnion: a touch-probe operation with the same tool and work offset as the one before, starting where that one was planned to end (its last move's planned end, within 0.005 mm; a back-off's is the expected trip plus the back-off) with the table at the A B words it left, runs on from it: no G53 lift, no index and no move to its first point, and the probe stays on from the first touch of the run to its end. An index picks the B word 360s from its own nearest the table's B (a B that does not roll over turns a whole revolution from B360 to B0)", default: false },
  programStartLines: { type: "string", title: "Program start lines", group: "Header & comments", description: "Custom G/M lines written verbatim after the program header (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
  programEndLines: { type: "string", title: "Program end lines", group: "Header & comments", description: "Custom G/M lines written verbatim before program end (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
};

// #1388: optional explanations; conservative house budgets, not control maxima.
explains = "paren";
commentMax = 60;
explainBlockMax = 80;
// #1977: the Haas meanings of the words this post writes where the mill
// table says another thing or nothing (Haas Mill NGC Operator's Manual
// 2025: G76 p. 371, M07 p. 438, M73/M74 p. 447, M83/M84 and M88/M89 p. 449).
explainWords = {
  G76: "FINE BORE CYCLE", M7: "SHOWER COOLANT ON",
  M73: "TOOL AIR BLAST ON", M74: "TOOL AIR BLAST OFF",
  M83: "AUTO AIR GUN ON", M84: "AUTO AIR GUN OFF",
  M88: "THROUGH-SPINDLE COOLANT ON", M89: "THROUGH-SPINDLE COOLANT OFF"
};

// Determinism law: no timestamps, no randomness - the same stream
// always posts to the same text (golden files depend on it).

// ---------------------------------------------------------------- state
var wcsWord = "G54";       // from the WorkOffset PARAM
var wcsIndex = 1;          // the offset number wcsWord writes (#931)
var sRpm = 0;              // spindle/T order follows the stream: PARAMs,
var spindleWait = false;   // TOOL, SECTION - the preamble writes them
var toolWait = false;      // when the first motion needs them legal
var tNo = 0;
var inCycle = false;       // a cycle group is open; its chain is suppressed
var cycleSig = "";         // g|Z|R|Q of the open group (modal X Y holes)
var cycX = 0, cycY = 0, cycR = 0; // the open group's hole XY and R plane (world, #994)
var seatKnown = false;     // #994: this section moved, so the stream's Start is where the tool is
var hopZ = null;           // #1028: the section's RetractPlane (its hop), null when unstated
var coolant = "";          // the M-code this program started, if any
var spinRev = false;       // #1977: PARAM MillSpindle reverse (#988): this section's spindle runs M4
var tapLeft = false;       // #5137: PARAM TapHand left: this section taps a left-hand thread (G74, spindle M4)
var spinCcw = false;       // #5137: the last spindle start this program wrote was M4
var coolantAsk = "flood";  // the section's PARAM Coolant (#112), flood when unstated
var afterAsk = "";         // the section's PARAM AfterOperation (#110), none when unstated
var setupNext = null;      // #1647: null means no marker; a cleaned name may be empty
var homedAt = -1;          // linesWritten() just after a trip home (#504): onClose skips its own home when nothing followed
var coolantOp = "";        // the section's OperationName, for refusals (#150)
var sectionOpen = false;   // preamble written (a legacy .cl carries no SECTION)
var smoothTol = 0;          // #616: the section's PARAM Smoothing, mm (0: none asked)
var smoothMode = "";        // #616: "finish" or "rough"
var smoothActive = false;   // #616: this section wrote its smoothing words
var compG = "";            // G41/G42/G40 pending for the next straight block (#39)
var compD = "";            // the D word riding the engage block ("" when the tool call selects it)
var compOn = false;        // compensation is engaged (G41/G42 written, no G40 yet)
var compNoted = false;     // the section's operator note was written
var orgX = 0, orgY = 0, orgZ = 0; // the WCS slot origin (OriginX/Y/Z PARAMs)
var wcsYaw = 0;            // #760: Z rotation (deg) for Control mode (G68)
var wcsRotMode = "";       // #760: "control" | "bake" | ""
var wcsFlip = "";          // #1649: the flipped WCS axes ("X", "Y", "XY") - the engine mirrored the section
var wcsRotActive = false;  // #760: G68 is currently engaged in this section

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
// #902: the program's unit is the document's (postOptions.Units, "mm"
// or "inch"; absent = mm), never the machine file's. The stream speaks
// mm and mm/min: an inch program writes every length / 25.4 at four
// decimals and every feed in in/min at four (#3694); angles, seconds and rpm
// carry no length and are written as they come.
var inch = false;
function trimNum(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// #1836: a length word always carries its decimal point (`Z14.`, never
// `Z14`). A Fanuc-family control can read a word with no point in its
// least increment (Fanuc parameter 3401#0 DPI=0: Z14 is 0.014 mm). With
// the point, the control reads the same value whatever that setting is.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) {  // a length as text (comments): mm at three decimals, or inch at four
  if (!has(v)) return "0";
  return trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3));
}
function fu(v) { return pt(fn(v)); }  // a length word, with its point
function fa(v) { return pt(has(v) ? trimNum(Number(v).toFixed(3)) : "0"); }  // angle (deg) at 3 decimals with point
// #3681: a feed word always carries its decimal point too (`F600.`, never
// `F600`). Haas Setting 77 (Scale Integer F; Haas Mill Operator's Manual
// 96-8000, Settings, "77 - Scale Integer F") scales an F word with no
// point: at its default an mm control reads F600 as 0.6 mm/min. With the
// point, every value of Setting 77 reads the same feed.
// #3694: a feed keeps its fraction - mm/min at three decimals, in/min at
// four, trailing zeros trimmed (`F600.`, `F34.5`, `F1.3583`). A G84 tap
// feeds at pitch x rpm, and the control cuts the pitch F / S: a feed
// rounded to a whole mm/min (34.5 to F35.) cuts a wrong pitch. The stream
// carries 0.001 mm/min, so an mm feed posts as the stream states it.
function ff(v) {
  if (!(has(v) && v > 0)) {
    if (v !== null && v !== undefined) {
      msg("feed rate " + v + " mm/min is not positive");
      feedRefused = true;
    }
    return "";
  }
  var s = trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3));
  // #3695: a feed below one output step is refused, never written as F0.
  if (Number(s) === 0) {
    msg("feed rate " + v + " mm/min is below the smallest feed this post writes");
    feedRefused = true;
    return "";
  }
  return pt(s);
}
// #3694: the pitch a G84 (or G74, #5137) block cuts is F / S as written. A feed or a speed
// that the words cannot hold exactly moves that pitch; more than 0.01
// percent off the stream's pitch (feed / rpm) is refused by name. Returns
// false when refused.
function tapPitchHolds(v, g) {
  // A tap with no stated speed has no pitch to hold. spindleStopped() refuses
  // a stopped spindle first; a section it lets by (a touch probe's) reaches
  // here, and a tapping cycle starts the spindle itself: refused by name.
  if (!(sRpm > 0)) {
    msg("canned cycle " + (g || "G84") + " (tap) with no spindle speed - refused: the cycle starts the spindle itself and its pitch is F / S; state the operation's spindle speed");
    return false;
  }
  var sOut = Math.round(sRpm);
  var f = ff(v);
  var fOut = (f ? Number(f) : 0) * (inch ? 25.4 : 1);
  var want = v / sRpm;
  var got = sOut > 0 ? fOut / sOut : 0;
  var err = Math.abs(got - want) / want;
  if (err > 1e-4) {
    msg("canned cycle " + (g || "G84") + " (tap) feed " + v + " mm/min at " + sRpm + " rpm posts as F" + (f || "0.") + " S" + sOut +
      " - refused: the written pitch is " + (err * 100).toFixed(3) + " percent off the tap pitch (limit 0.01 percent)");
    return false;
  }
  return true;
}
function eps() { return inch ? "0.0001" : "0.001"; } // one output step, the probe checks' band
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; } // integer word
function w(letter, v) { return has(v) ? letter + fu(v) : ""; }
// Returns "" when feed is omitted (modal feed stands), "F<num>" when valid,
// or null when a stated feed is refused (caller must not emit the move).
function fw(v) {
  if (v === null || v === undefined) return "";
  var f = ff(v);
  return f ? "F" + f : null;
}
var seqNum = 0;
var seqNextForce = false;
var secStarted = 0;
var safeRetractRefused = false;
var feedRefused = false;
function optBool(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "boolean" ? postOptions[k] : def;
}
function optInt(k, def) {
  return typeof postOptions !== "undefined" && postOptions && typeof postOptions[k] === "number" && isFinite(postOptions[k]) ? Math.round(postOptions[k]) : def;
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
function rawBlock(words) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) {
    var line = a.join(" "), c = explain(a);
    if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
    writeln(line);
  }
}
function block(words) {  // join the non-empty words onto one line
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) {
    var commentOnly = isCommentOnly(a);
    if (!commentOnly && planEnd !== null && movesIn(a)) planEnd = null;  // probeLinkSections: the tool left it
    var sep = !commentOnly && !optBool("separateWordsWithSpace", true) ? "" : " ";
    var body = a.join(sep);
    var c = explain(a);
    var prefix = "";
    if (!commentOnly) {
      var mode = optStr("showSequenceNumbers", "off");
      if (mode === "every-block" || ((mode === "tool-change" || mode === "op-start" || optBool("coldStart", false)) && seqNextForce)) {
        prefix = nextSeq() + " ";
        seqNextForce = false;
      }
    }
    var line = prefix + body;
    // Omit an explanation that does not fit; never cut executable words.
    if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
    writeln(line);
  }
}
// The program's source, for a check that posts it again and compares every byte: the project (as the poster names it),
// its sha256 and the post. Written whole, in comments of at most 52 characters (clean() would cut them at 40), never
// changed: a name with a parenthesis or a sha that is not 64 hex digits is refused rather than written altered.
function writeSource() {
  var p = optStr("sourceProject", ""), h = optStr("sourceSha256", "").toLowerCase(), c = optStr("sourcePost", "");
  if (p && !p.trim()) {
    throw new Error("post option sourceProject is blank: give the project's name, or leave it empty");
  }
  if (!p) {
    if (h || c) {
      throw new Error("post options sourceSha256 and sourcePost need sourceProject: the header names the source only with its project");
    }
    return;
  }
  if (/[()%;]/.test(p) || /[^\x20-\x7E]/.test(p) || /[()%;]/.test(c) || /[^\x20-\x7E]/.test(c)) {
    throw new Error("post options sourceProject and sourcePost must be plain text with no ( ) % ; - the header writes them as they are");
  }
  if (!/^[0-9a-f]{64}$/.test(h)) {
    throw new Error("post option sourceSha256 must be the source project's sha256, 64 hex digits");
  }
  for (var i = 0; i < p.length; i += 35) note("SOURCE PROJECT " + p.substring(i, i + 35));
  note("SOURCE SHA256 " + h.substring(0, 32));
  note("SOURCE SHA256 " + h.substring(32));
  // 12 + 38 + the two parentheses = 52, the bound of the project lines.
  for (var j = 0; j < c.length; j += 38) note("SOURCE POST " + c.substring(j, j + 38));
}
function writeHeaderExtras() {
  writeSource();
  var nm = (typeof machine !== "undefined" && machine.name) || "";
  if (optBool("writeMachine", false) && nm) note("MACHINE: " + clean(nm));
  if (optBool("writeVersion", false)) note("POST: " + clean(description));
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
  // #8272 (BLOCKER 1): the kept range is the user's own choice
  // (probeKeepVars) and is named here in the header. The parse refuses
  // a malformed or unsafe range at the first lines of the program,
  // before any cut runs (validate early, Prime Directive).
  var kr = probeKeepRange();
  if (kr) note("KEPT PROBE RESULTS IN #" + kr.base + "-#" + (kr.base + 2 * kr.count - 1));
}
function retractHome(xyToo) {
  if (feedRefused) return;
  if (optStr("safeRetract", "G28") === "G53") {
    if (typeof machine === "undefined" || !has(machine.safeRetractZ)) {
      if (!safeRetractRefused) {
        safeRetractRefused = true;
        msg("safeRetract G53 requires machine.safeRetractZ in the machine definition - refusing to guess Z0");
      }
      return;
    }
    // #1977: G49 cancels the tool length offset on the machine-Z block,
    // and Y0 brings the table to the operator (Haas Mill NGC Operator's
    // Manual 2025, "Completion" blocks, pp. 202 and 204: G53 G49 Z0, then
    // G53 Y0). The next section's tool call writes G43 again.
    block(["G53", "G49", "G0", w("Z", machine.safeRetractZ)]);
    zUp = true;
    if (xyToo) { aHome(); block(["G53", "G0", "Y0."]); }
    return;
  }
  // #1977: G91 is modal. G90 follows at once, so no later block and no
  // M30 reads incremental (Haas Mill NGC Operator's Manual 2025, M88/M89
  // sample program, p. 449: G91 G28 Z0, then G90, then M30).
  block(["G91", "G28", "Z0"]);
  zUp = true;
  if (xyToo) block(["G28", "X0", "Y0"]);
  block(["G90"]);
  if (xyToo) aHome();  // #1984: after G90, so the A word is absolute
}
// #4372: Z stands at its safe retract height (a Go home or a setup-change
// lift); the next preamble opens the section and clears it.
var zUp = false;
function xyz(p) {
  if (indexed()) {  // #1984: the whole tip, turned into the indexed frame
    var q = tip(p.X, p.Y, p.Z);
    return ["X" + fu(q[0]), "Y" + fu(q[1]), "Z" + fu(q[2])];
  }
  return [wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ)];
}
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }  // axis word, origin-relative
function arcWord(k, v) { return wo(k, v, k === "X" ? orgX : (k === "Y" ? orgY : orgZ)); }  // #3442: a position word as written, for arcFate
function msg(s) {  // counted warning where the host offers message()
  if (typeof message === "function") message(s); else writeln("; " + s);
}

// #1359 (from #1357): a cut needs a turning spindle. spindleOn is true
// from the preamble's spindle start (S.. M3) to the next M5 (every
// section end, and a touch probe's stop). A touch probe's section feeds
// its stylus with the spindle stopped on purpose: a section is a
// probe's only when it states 0 rpm (#574) AND its tool is a touch
// probe (PARAM ToolKind) - a cutter whose speed reads 0 is a stopped
// spindle, not a probe. A feed, arc or cycle with the spindle stopped
// anywhere else is refused by name and not posted: a stream that states
// no spindle speed would otherwise drag a stopped cutter through the
// part. Once per program.
var spindleOn = false;
var probeSection = false;
var kindProbe = false;    // this section's PARAM ToolKind names a touch probe
var spindleRefused = false;
var airSection = false;   // the airTest option: an empty spindle moves, stopped on purpose
// The airTest option's one rule (#5320): nothing is in the spindle and
// nothing turns, so every record that changes the tool or can start the
// spindle refuses the whole program, wherever it stands in the stream
// (before a SECTION, inside one, after one, or in a stream with none):
// - a TOOL record (onToolChange);
// - a spindle speed above 0 (onSpindleSpeed);
// - every canned cycle (onCycle). A tapping cycle (G84 / G74) starts and
//   reverses the spindle itself, so the M5 this post writes does not hold
//   through it; the boring cycles stop, orient or restart it (G86, G76).
//   This post has verified no canned cycle with an empty, stopped spindle,
//   so it posts none in an air test.
// The refusal is thrown: no program is written, never one without them.
function airOn() { return optBool("airTest", false); }
function airRefuse(what) {
  throw new Error("air test: the stream " + what + "; post the stream made for the empty spindle, or turn airTest off");
}
function spindleStopped(what) {  // true: refused, nothing is posted
  if (spindleOn || probeSection || airSection) return false;
  if (!spindleRefused) {
    spindleRefused = true;
    msg(what + " with the spindle stopped - no spindle start (S.. M3) precedes it; state the operation's spindle speed");
  }
  return true;
}

// ------------------------------------------------------- the 4th axis
// #1984, after the PathPilot post's #785. A rotary table about X (a Haas
// HRT on the table of a VMC) indexes the part between operations (3+1).
// Nothing here is TCPC (G234) or a dynamic work offset (G254).
// - The machine file states it: a rotary named A whose `axis` lies along
//   X. The word is the tool angle signed the way the machine check signs
//   it (`judge.rs` `x_rotary_problem`): negated for an axis along -X, and
//   negated again for `table_rh`. Unstated, the convention is ISO 841's
//   `tool_rh`: a + A turns the TOOL right-handed about the axis relative
//   to the part, so the table turns the part the other way.
// - On a table with no stated travel, a tilted face's word is the one
//   nearest the last A written (360 apart is the same face), so the
//   table turns the short way between faces; upright is always A0.
// - Indexing only. At a section's first motion: G53 G0 Z to the
//   machine's safe Z, then G0 A alone, with M11 before it and M10 after
//   it when the rotaryBrake option is on. Haas Mill Operator's Manual
//   96-8000 rev V (January 2009), M10/M11: "The brake is normally
//   engaged, so the M10 command is only required when an M11 has been
//   used to release the brake." The lift is G53, never G28: the same
//   manual's G28 "cancels tool length offsets for the following lines of
//   code", and the section's G43 must hold through the turn.
// - The section's tilted path is then written in the indexed frame: the
//   tip relative to the work offset turned by -A about X, so WCS Y0 Z0
//   must lie on the A centerline (the note at the first index).
// - Refused by name: a tilt the A axis cannot reach (any B or C), an A
//   past the stated travel, an arc, a canned cycle or a probe move on an
//   indexed A (a tilted path is chords; drilling and probing are
//   upright), a tilted move on a machine with no A about X, a move with
//   no A word inside an operation indexed away from A0 (#2473), and an A
//   that changes on an arc, a canned cycle or a probe move. A tilted move
//   in a rotated work offset never gets here: the engine refuses it
//   (`wcs_rotate`), so no G68 turns an indexed frame.
// A machine with an A states it at every section's first motion (G0 A0
// for an upright section): a program never assumes where the last run -
// or the last section - left the table. The rotary words are modal, so a
// program that leaves A turned turns it back to 0 at its end (and at a
// "home" after an operation), after the Z lift (aHome).
// #5191, simultaneous A: an A that turns inside an operation (Rotary Parallel, a
// wrapped contour), after the PathPilot post's #796, with Haas's rules:
// - G93 inverse time. Haas Mill Operator's Manual 96-8000 rev V, G93:
//   "all F (feedrate) values are interpreted as strokes per minute. In
//   other words the F code value, when divided into 60, is the number of
//   seconds that the motion takes to complete", and "each non-rapid motion
//   block must have its own feedrate specification". The Haas Mill NGC
//   Operator's Manual (2024) says the same, and: "Settings 34 and 79 (4th
//   & 5th axis diameter) are not necessary when using G93"; "Limit the
//   post processor (CAD/CAM software) to a maximum G93 F value of 45000."
//   So every move that turns A, a turn of A alone too, is G93 G1 with
//   F = 1 / its time in minutes, floored and capped at 45000 (both only
//   slow a move). No G94 rotary feed (Setting 34) is relied on.
// - The time is the longest of the tool tip's path RELATIVE TO THE PART at
//   the programmed feed, the A turn at the machine's stated A rate
//   (`rotaryRate`, the A axis's max_normal_speed), and the X Y Z the block
//   prints at the machine's fastest stated linear feed (feedRateMax). Far
//   off the axis the words sweep a chord round it while the tip barely
//   moves on the part, and a control may stop on a block over its feed
//   limit rather than slow it. feedRateMax holds each axis to its own
//   limit when X Y Z state the same one, and their combined feed too.
//   A machine that states no A rate is refused by name.
// - A rapid that turns A is a G93 G1 timed the same way at the machine's
//   fastest stated linear feed (feedRateMax), never a G0. 96-8000 rev V:
//   "When in the rapid mode, the axes will arrive at the programmed
//   position at different times ... A high feed rate will force the axes
//   to arrive at the commanded position at the same time avoiding the
//   possibility of a crash."
// - The machine moves X Y Z in a straight line while A turns, so the tip
//   relative to the part bows off the stream's straight segment: each
//   turning move is split into 2^k equal pieces until the path its printed
//   words run (X Y Z and A as rounded, joined straight) is within TURN_TOL
//   of that segment at TURN_SAMPLES + 1 points a piece, both ends included
//   (at most TURN_MAX pieces, else refused by name).
// - Inside an operation A counts on through 360 (cumulative words, as
//   the index's short way), bounded by the stated travel.
// - With the rotaryBrake option, M11 comes before the first G93 block and
//   M10 after the G94 that ends it. The NGC manual: "the machine pauses
//   between blocks. This pause is due to the Rotary Axes brakes
//   releasing. To avoid this dwell and allow for smoother program
//   execution, program an M11 and/or M13 before the G93."
// - G94 is restated before any motion that does not turn A, and at the
//   section's end, so no section leaves G93 behind. Cutter compensation
//   on a move that turns A is refused by name.
var A_EPS = 1e-6;
var aAxis;               // undefined: not judged; null: no A about X stated
var aNow = null;         // the A word the control holds (null: unknown)
var aSection = null;     // the tool angle this section is indexed to
var aRefused = false;    // one named 4th-axis refusal per program
var aNoted = false;      // the operator note, at the first index
var aLast = null;        // the last A word written, kept across sections for the end
var aLifted = false;     // the index left Z at the safe Z, and X Y are not stated yet
var aNext = null;        // the tool angle a move that turns A ends at (null: no turn)
var g93 = false;         // the control is in G93 (inverse time)
var aFree = false;       // M11 released the brake for G93 moves (rotaryBrake)
var TURN_TOL = 0.005;    // mm: the most a turning move's tip may bow off its path
var TURN_MAX = 256;      // pieces at most per turning move
var TURN_SAMPLES = 16;   // steps a piece's bow is measured in
var G93_F_MAX = 45000;   // the NGC manual's largest G93 F
function mName() { return (typeof machine !== "undefined" && machine.name) || "this machine"; }
function inOp() { return coolantOp ? " in operation " + coolantOp : ""; }
function aRotary() {
  if (aAxis !== undefined) return aAxis;
  aAxis = null;
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [];
  for (var i = 0; i < rs.length; i++) {
    var r = rs[i], d = r.direction;
    if (String(r.name || "").toUpperCase() !== "A" || !d || d.length !== 3) continue;
    if (!has(d[0]) || !has(d[1]) || !has(d[2])) continue;
    var n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if (!(n2 > 0) || d[0] * d[0] < 0.998 * n2) continue;  // not along X
    var t = r.travel;
    var travel = (t && t.length === 2 && has(t[0]) && has(t[1]) && t[1] > t[0]) ? [Number(t[0]), Number(t[1])] : null;
    var sign = (d[0] > 0 ? 1 : -1) * (r.signConvention === "table_rh" ? -1 : 1);
    aAxis = { sign: sign, travel: travel };
    break;
  }
  return aAxis;
}
function aRefuse(s) {
  if (!aRefused) { aRefused = true; msg(s); }
  return false;
}
// The tool angle about X a tilted record stands for, or null when no A
// about X reaches it. The pose law (`cl::pose`): the tool axis is
// Rz(C)·Ry(B)·Rx(A)·Z. An A about X reaches exactly the axes with no X
// component, (0, -sin a, cos a), so the letters are read through the
// axis: the pose's canonical A 0 B 180 (the face underneath) is a = 180.
function toolAngle(a0, b0, c0) {
  if (Math.abs(c0) > A_EPS) return null;
  var a;
  if (Math.abs(b0) <= 1e-9) {
    a = a0 - 360 * Math.round(a0 / 360);
  } else if (Math.abs(Math.abs(b0) - 180) <= 1e-9) {
    a = 180 - a0;
    a = a - 360 * Math.round(a / 360);
  } else {
    var r = Math.PI / 180;
    var sa = Math.sin(a0 * r), ca = Math.cos(a0 * r), sb = Math.sin(b0 * r), cb = Math.cos(b0 * r);
    var ax = ca * sb, ay = -sa, az = ca * cb;
    if (Math.abs(ax) > 1e-9) return null;
    a = Math.atan2(-ay, az) / r;
  }
  if (a <= -180 + A_EPS) a = 180;     // one name for the face underneath
  return Math.abs(a) < 1e-9 ? 0 : a;
}
// Called before every motion: true when the record may post. Indexes the
// table at the section's first motion, when its word is not the held one.
function indexFor(p, what) {
  aNext = null;
  if (trunnion()) return trunFor(p, what);  // an A carrying a B: the setup's part turn indexes it
  var tilted = has(p.A);
  var ax = aRotary();
  if (!ax) {
    if (!tilted) return true;
    return aRefuse("tilted move" + inOp() + " - " + mName() + " states no A rotary about X; the Haas post indexes only an A about X and has no RTCP output");
  }
  var a = 0;
  if (tilted) {
    var a0 = Number(p.A), b0 = has(p.B) ? Number(p.B) : 0, c0 = has(p.C) ? Number(p.C) : 0;
    var t = toolAngle(a0, b0, c0);
    if (t === null) {
      return aRefuse("tilt A" + fa(a0) + " B" + fa(b0) + " C" + fa(c0) + inOp() + " - the A axis about X cannot reach it; " + mName() + " indexes A only");
    }
    if (!(has(p.X) && has(p.Y) && has(p.Z))) {
      return aRefuse("indexed move" + inOp() + " without X Y Z - the indexed frame needs the whole tip");
    }
    a = t;
  }
  if (aSection !== null) {
    var d = a - aSection;
    d = d - 360 * Math.round(d / 360);
    if (Math.abs(d) <= A_EPS) return true;
    // #2473: a record with no A word does not state a turn. The stream
    // reads a move without an axis as "keep the pose" (post::dump), so a
    // turn to A0 here would swing the part under the tool.
    if (!tilted) {
      return aRefuse((what || "move") + inOp() + " states no A angle while the operation holds A" + fa(ax.sign * aSection) + " - the post turns A inside an operation only on a move that states its A angle");
    }
    if (what) {
      return aRefuse(what + inOp() + " turns A - the post turns A inside an operation on straight G0 / G1 moves only");
    }
    if (!(rotaryRate("A") > 0)) {
      return aRefuse("simultaneous 4-axis motion" + inOp() + " (A changes inside the operation) - " + mName() + " states no A feed rate (the A axis's max_normal_speed), so the post cannot time the G93 move");
    }
    var to = a + 360 * Math.round((aSection + d - a) / 360), tw = ax.sign * to;
    if (ax.travel && (tw < ax.travel[0] - A_EPS || tw > ax.travel[1] + A_EPS)) {
      return aRefuse("A" + fa(tw) + inOp() + " is beyond the A axis travel " + trimNum(ax.travel[0].toFixed(3)) + " to " + trimNum(ax.travel[1].toFixed(3)) + " degrees - inside an operation A counts on through 360");
    }
    aNext = to;
    return true;
  }
  var word = ax.sign * a;
  if (Math.abs(word) < 1e-9) word = 0;
  // A table with no stated travel turns continuously, and a word 360 apart
  // is the same face: a tilted face takes the word nearest the last one
  // written, so the table turns the short way. Upright stays exactly A0.
  if (word !== 0 && !ax.travel && aLast !== null) word += 360 * Math.round((aLast - word) / 360);
  if (ax.travel && (word < ax.travel[0] - A_EPS || word > ax.travel[1] + A_EPS)) {
    return aRefuse("A" + fa(word) + inOp() + " is beyond the A axis travel " + trimNum(ax.travel[0].toFixed(3)) + " to " + trimNum(ax.travel[1].toFixed(3)) + " degrees");
  }
  if (aNow === null || Math.abs(word - aNow) > A_EPS) {
    if (typeof machine === "undefined" || !has(machine.safeRetractZ)) {
      return aRefuse("A index" + inOp() + " - " + mName() + " states no safe Z retract; the post lifts Z with G53 G0 to it before the table turns (G28 would cancel the tool length offset); state the Z axis's safe_retract in the machine file");
    }
    if (!aNoted) {
      aNoted = true;
      note("4TH AXIS A ABOUT X - " + wcsWord + " Y0 Z0 ON THE A CENTERLINE");
    }
    block(["G53", "G0", w("Z", machine.safeRetractZ)]);  // straight up before the table turns
    aTurn(word);
    aNow = word;
    xyUnknown = true;                    // the next move restates X Y first
    aLifted = true;                      // ... at the safe Z, upright sections too
  }
  aSection = ax.sign * word;  // the tool angle the word stands for, 360s and all
  return true;
}
// The turn alone on its line, the brake released around it when asked.
function aTurn(word) {
  var brake = optBool("rotaryBrake", false);
  if (brake) block(["M11"]);
  block(["G0", "A" + fa(word)]);
  if (brake) block(["M10"]);
  aLast = word;
}
// A back to 0 when the program left it turned; Z is already lifted.
function aHome() {
  var t = trunnion();
  if (t) {
    if (tLast && (Math.abs(tLast[0] - t.a.zero) > A_EPS || Math.abs(tLast[1] - t.b.zero) > A_EPS)) trunTurn([t.a.zero, t.b.zero]);
    return;
  }
  if (aLast === null || Math.abs(aLast) <= A_EPS) return;
  // #6732: the return is one G0 from the last word to 0, so its whole sweep
  // must lie inside the stated travel; a sweep that leaves it is refused by
  // name and not written. A table with no stated travel turns continuously:
  // the return goes back to 0 through each turn the program counted on.
  var ax = aRotary();
  if (ax && ax.travel && (Math.min(aLast, 0) < ax.travel[0] - A_EPS || Math.max(aLast, 0) > ax.travel[1] + A_EPS)) {
    aRefuse("A return to 0 (A" + fa(aLast) + " to A0.) leaves the A axis travel " + trimNum(ax.travel[0].toFixed(3)) + " to " + trimNum(ax.travel[1].toFixed(3)) + " degrees - the post turns A back to 0 at the program end and at a home; state a travel that holds 0 in the machine file, or end the program upright");
    return;
  }
  aTurn(0);
}
// The gate of a move that this post writes upright only (an arc, a
// canned cycle, a probe move): indexed to A0 like any first motion, and
// refused by name on an indexed A.
function uprightFor(p, what) {
  if (!indexFor(p, what)) return false;
  g94();
  if (indexed()) return aRefuse(what + " on an indexed A" + inOp() + " - the post writes it upright (A0) only; on an indexed A it writes straight moves");
  return true;
}
// The tip relative to the work offset, in the section's indexed frame:
// turned by -A about X (the part's turn that stands the tool axis
// (0, -sin A, cos A) up along Z). An upright section is the plain offset.
function tip(x, y, z) { return tipAt(x, y, z, aSection || 0); }
function indexed() { return !!aSection; }

// ---------------------------------------------- simultaneous A
// tipAt, partAt, lerp3, dist3 and turnLength as in tormach.cps (#796):
// the same pose law and the same bounds. turnBow here measures the words.
// tip() at an explicit tool angle, and its inverse (machine words back
// to the part frame, world coordinates).
function tipAt(x, y, z, ang) {
  var rx = x - orgX, ry = y - orgY, rz = z - orgZ;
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
// The printed words of the move s -> e turning a0 -> a1 split in n, at
// its n + 1 points: x, y, z the words; a the A word; m the words back in
// mm; b the tool angle the A word stands for; p the stream's point.
function turnPoints(s, e, a0, a1, n, sign) {
  var unit = inch ? 25.4 : 1, out = [];
  for (var i = 0; i <= n; i++) {
    var u = i / n;
    var p = i === 0 ? s : i === n ? e : lerp3(s, e, u);
    var b = i === 0 ? a0 : i === n ? a1 : a0 + (a1 - a0) * u;
    var m = tipAt(p[0], p[1], p[2], b);
    var q = { x: "X" + fu(m[0]), y: "Y" + fu(m[1]), z: "Z" + fu(m[2]), a: fa(sign * b), p: p };
    q.m = [Number(q.x.slice(1)) * unit, Number(q.y.slice(1)) * unit, Number(q.z.slice(1)) * unit];
    q.b = Number(q.a) / sign;
    out.push(q);
  }
  return out;
}
// The farthest (mm) the control's path strays from the stream's segment:
// the printed words joined straight in X Y Z and A, carried back to the
// part, against the same fraction of the segment.
function turnBow(pts) {
  var worst = 0;
  for (var i = 1; i < pts.length; i++) {
    var q0 = pts[i - 1], q1 = pts[i];
    for (var k = 0; k <= TURN_SAMPLES; k++) {
      var tau = k / TURN_SAMPLES;
      var d = dist3(partAt(lerp3(q0.m, q1.m, tau), q0.b + (q1.b - q0.b) * tau), lerp3(q0.p, q1.p, tau));
      if (!(d <= worst)) worst = d;   // a NaN reads as the worst
    }
  }
  return worst;
}
// Bound the length of q(u) = R(b0 + w*u) * (m0 + v*u), 0 <= u <= 1,
// in the part frame. Rotation preserves norms. Its second derivative is
// R(2*w*J*v + w*w*J*J*m), so |q''| <= M below (the radius of a straight
// segment is at most its largest endpoint radius). Hence
// |q'(u)| <= |q'(1/2)| + M*|u-1/2|, whose integral is |q'(1/2)| + M/4.
// Use the actual rounded words, including the machine's A sign and inch
// conversion: neither a stream chord nor a rounding allowance bounds
// the curved trajectory when the stream endpoints nearly coincide.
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
// A G93 F word: floored to 0.001 and capped at G93_F_MAX; "" when under
// 0.001 (a move of over 1000 minutes). It carries its point (Setting 77).
function g93F(v) {
  var t = Math.floor(Math.min(Number(v), G93_F_MAX) * 1000 + 1e-9) / 1000;
  return (t >= 0.001 && isFinite(t)) ? "F" + pt(trimNum(t.toFixed(3))) : "";
}
// Back to G94 (and the brake on again) before a move that does not turn A.
function g94() {
  if (!g93) return;
  block(["G94"]);
  g93 = false;
  if (aFree) { block(["M10"]); if (trunnion()) block(["M12"]); aFree = false; }
}
// The gate of a straight move: indexFor, then G94 for one that will not turn A.
function motionFor(p, what) {
  if (!indexFor(p, what)) return false;
  if (aNext === null) g94();
  else if (inCycle) { block(["G80"]); inCycle = false; }  // a move that turns A is no hole's chain
  return true;
}
// Posts a move that turns A to aNext as G93 G1 pieces. False when refused by name.
function turnMove(p, rapid) {
  if (armed()) throw new Error("probeArmedMoves: a move that turns A" + inOp() + " - the post writes armed simultaneous moves for an A B trunnion's solved sections only");
  var ax = aRotary();
  if (xyUnknown || !ax || !(has(p.StartX) && has(p.StartY) && has(p.StartZ) && has(p.X) && has(p.Y) && has(p.Z))) {
    return aRefuse("a move that turns A" + inOp() + " from a start point the post does not know - its path and time cannot be judged");
  }
  if (compG || compOn) {
    return aRefuse("cutter compensation on a move that turns A" + inOp() + " - the post writes G41 / G42 on moves that hold A only");
  }
  var f = rapid ? Number(machine.feedRateMax) : Number(p.FeedRate);
  if (!(f > 0)) {
    return aRefuse(rapid ? "a rapid that turns A" + inOp() + " - " + mName() + " states no linear feed rate (max_normal_speed) to time its G93 move with" : "a feed that turns A" + inOp() + " has no feed rate");
  }
  var s = [Number(p.StartX), Number(p.StartY), Number(p.StartZ)], e = [Number(p.X), Number(p.Y), Number(p.Z)];
  var a0 = aSection, a1 = aNext;
  var n = 1, pts = turnPoints(s, e, a0, a1, 1, ax.sign);
  while (n < TURN_MAX && !(turnBow(pts) <= TURN_TOL)) { n *= 2; pts = turnPoints(s, e, a0, a1, n, ax.sign); }
  var bow = turnBow(pts);
  if (!(bow <= TURN_TOL)) {
    return aRefuse("a move that turns A" + inOp() + " still bows " + fu(bow) + " off its path split " + TURN_MAX + " times - shorten the toolpath's segments");
  }
  var rate = rotaryRate("A");
  var lin = Number(machine.feedRateMax);  // mm/min; 0 when unstated
  var slack = (inch ? 0.00254 : 0.001) * Math.sqrt(3);
  var brake = optBool("rotaryBrake", false);
  for (var i = 1; i <= n; i++) {
    var q0 = pts[i - 1], q = pts[i];
    var xw = q.x, yw = q.y, zw = q.z, aw = "A" + q.a;
    var dA = Math.abs(Number(q.a) - Number(q0.a));
    if (!(dA > 0)) {                          // the turn rounds away: a plain move
      g94();
      block(rapid ? ["G0", xw, yw, zw] : ["G1", xw, yw, zw, fw(f)]);
    } else {
      var length = turnLength(q0.x, q0.y, q0.z, xw, yw, zw, q0.b, q.b);
      var t = Math.max((length + slack) / f, dA / rate, lin > 0 ? dist3(q0.m, q.m) / lin : 0);  // minutes
      var word = g93F(1 / t);
      if (!word) {
        return aRefuse("a move that turns A" + inOp() + " would take over 1000 minutes - its F word cannot be written");
      }
      if (!g93) {
        if (brake && !aFree) { block(["M11"]); aFree = true; }
        block(["G93", "G1", xw, yw, zw, aw, word]);
        g93 = true;
      } else {
        block(["G1", xw, yw, zw, aw, word]);
      }
    }
  }
  aSection = a1;
  aNow = ax.sign * a1;
  aLast = aNow;
  return true;
}

// ------------------------------------------------ the A B trunnion
// A table trunnion (a Haas TR on a VF-TR): A tilts the cradle about X and
// carries B, the platter, turning about the cradle's own Z. The machine
// file states it: a rotary A along X whose child rotary B lies along Z.
// 3+2 only, by the setup's part turn (#326 alignment): each setup turns
// the part to where the trunnion will hold it, the toolpaths are made on
// the turned part, and the stream states that turn (PartTurn, the
// rotation row by row; PartShift, its translation). The post finds the
// one A and B whose table turn R_A(a) * R_B(b) IS that rotation, so the
// words come from the turn the toolpaths were made on, and X Y Z post
// unchanged (the work offset is a plain translation in the setup frame).
// - The post option trunnionSetups says what a turned setup is: index
//   (the trunnion turns it) or clamp (the operator clamps it that way,
//   A0 B0 throughout). refuse, the default, refuses a turned setup by
//   name: the two readings cut different metal.
// - With index, one work offset serves every setup: it sits on the A B
//   pivot, set at A0 B0. Each operation's offset must be the image of
//   the same document point, R^T (O - t), else refused by name.
// - Each section indexes at its first motion, as the 4th axis does: G53
//   G0 Z to the safe Z, then G0 A B in one block (rotaryBrake: M11 and
//   M13 before, M10 and M12 after - Haas Mill Operator's Manual 96-8000
//   rev V: "M12/M13 engages/disengages the B-axis brake"). An upright
//   section states A0 B0: no section trusts where the last left the table.
// - Refused by name: a tilted move (the stream's per-operation tilts are
//   not posted on a trunnion; thrown, so no program is written without
//   them), a turn the A tilt and the B platter cannot
//   make, a word past the stated travel, no safe Z.
// The words are the machine file's: a turn of phi about the axis vector
// is the word zero_offset + phi for table_rh, zero_offset - phi for
// tool_rh (ISO 841).
var TRUN_DEG = 0.001;    // degrees: the most the table's turn may miss the part turn
var PIVOT_TOL = 0.01;    // mm: the work offsets stand on one point
var trun;                // undefined: not judged; null: no A carrying B
var tTurn = null;        // this operation's PartTurn (9 numbers); "bad": unreadable
var tShift = null;       // this operation's PartShift (3 numbers)
var tSection = false;    // this section's index is written
var tNow = null;         // the [A, B] words the control holds (null: unknown)
var tLast = null;        // the last [A, B] written, kept for the end
var tPivots = {};        // work offset word -> [the document point it stands on, its operation]
var tNoted = false;
function tNums(v, n) {   // n finite numbers from a PARAM's text, or null
  var a = String(v === null || v === undefined ? "" : v).trim().split(/\s+/), o = [];
  if (a.length !== n) return null;
  for (var i = 0; i < n; i++) {
    var x = Number(a[i]);
    if (a[i] === "" || !isFinite(x)) return null;
    o.push(x);
  }
  return o;
}
function tUnit(d) {
  if (!d || d.length !== 3 || !has(d[0]) || !has(d[1]) || !has(d[2])) return null;
  var n = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
  return n > 0 ? [d[0] / n, d[1] / n, d[2] / n] : null;
}
function tDot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
function tCross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
function tRot(k, phi) {  // the turn right-handed about unit k by phi radians, row by row
  var c = Math.cos(phi), s = Math.sin(phi), v = 1 - c, x = k[0], y = k[1], z = k[2];
  return [x * x * v + c, x * y * v - z * s, x * z * v + y * s,
    y * x * v + z * s, y * y * v + c, y * z * v - x * s,
    z * x * v - y * s, z * y * v + x * s, z * z * v + c];
}
function tMul(m, n) {
  var o = [];
  for (var i = 0; i < 3; i++) {
    for (var j = 0; j < 3; j++) o.push(m[3 * i] * n[j] + m[3 * i + 1] * n[3 + j] + m[3 * i + 2] * n[6 + j]);
  }
  return o;
}
function tVec(m, p) { return [m[0] * p[0] + m[1] * p[1] + m[2] * p[2], m[3] * p[0] + m[4] * p[1] + m[5] * p[2], m[6] * p[0] + m[7] * p[1] + m[8] * p[2]]; }
function tTvec(m, p) { return [m[0] * p[0] + m[3] * p[1] + m[6] * p[2], m[1] * p[0] + m[4] * p[1] + m[7] * p[2], m[2] * p[0] + m[5] * p[1] + m[8] * p[2]]; }
// The machine's trunnion, or null: a table rotary A along X carrying a
// table rotary B along Z.
function trunnion() {
  if (trun !== undefined) return trun;
  trun = null;
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [], a = null, b = null;
  for (var i = 0; i < rs.length; i++) {
    var n = String(rs[i].name || "").toUpperCase();
    if (n === "A") a = rs[i];
    else if (n === "B") b = rs[i];
  }
  if (!a || !b || String(b.parent || "").toUpperCase() !== "A" || a.turnsPart === false || b.turnsPart === false) return null;
  var kA = tUnit(a.direction), kB = tUnit(b.direction);
  if (!kA || !kB || Math.abs(kA[0]) < 0.999 || Math.abs(kB[2]) < 0.999) return null;
  function axis(r, k) {
    var t = r.travel;
    return {
      k: k,
      sign: r.signConvention === "table_rh" ? 1 : -1,
      zero: has(r.zeroOffset) ? Number(r.zeroOffset) : 0,
      travel: (t && t.length === 2 && has(t[0]) && has(t[1]) && t[1] > t[0]) ? [Number(t[0]), Number(t[1])] : null
    };
  }
  trun = { a: axis(a, kA), b: axis(b, kB) };
  return trun;
}
// A word for a turn of deg about one axis: inside its travel, 360s apart
// the same, the one nearest `near`; upright is exactly the zero word.
function tWord(deg, ax, near) {
  var base = Math.abs(deg) < 1e-9 ? ax.zero : ax.zero + ax.sign * deg, best = null;
  if (base === ax.zero && (!ax.travel || (base >= ax.travel[0] - A_EPS && base <= ax.travel[1] + A_EPS))) return base;
  for (var k = -2; k <= 2; k++) {
    var c = base + 360 * k;
    if (ax.travel && (c < ax.travel[0] - A_EPS || c > ax.travel[1] + A_EPS)) continue;
    if (best === null || Math.abs(c - near) < Math.abs(best - near) - A_EPS) best = c;
  }
  return best;
}
// The word 360s from w nearest `near`, inside ax's travel, else w.
function tNear(w, ax, near) {
  var c = w + 360 * Math.round((near - w) / 360);
  return !ax.travel || (c >= ax.travel[0] - A_EPS && c <= ax.travel[1] + A_EPS) ? c : w;
}
// The [A, B] words whose table turn is R (row by row), or a reason.
function trunWords(R) {
  var t = trunnion(), kA = t.a.k, kB = t.b.k, r2d = 180 / Math.PI;
  var v = tVec(R, kB);                                  // where R takes the platter's axis
  var phiA = Math.atan2(tDot(tCross(kB, v), kA), tDot(kB, v));
  var u = tVec(tMul(tRot(kA, -phiA), R), kA);           // what is left turns about kB
  var phiB = Math.atan2(tDot(tCross(kA, u), kB), tDot(kA, u));
  var back = tMul(tRot(kA, phiA), tRot(kB, phiB));
  var d2 = 0;                                           // the angle between back and R: |back - R|^2 = 8 sin^2(miss/2),
  for (var i = 0; i < 9; i++) d2 += (back[i] - R[i]) * (back[i] - R[i]);   // as acos of the trace R's 9-decimal words read up to 0.002
  var miss = 2 * Math.asin(Math.min(1, Math.sqrt(d2 / 8))) * r2d;
  if (!(miss <= TRUN_DEG)) {
    return "the A tilt and the B platter cannot make this turn - the nearest they come misses it by " + trimNum(miss.toFixed(3)) + " degrees";
  }
  var aw = tWord(phiA * r2d, t.a, t.a.zero);
  if (aw === null) return "it needs A" + fa(t.a.zero + t.a.sign * phiA * r2d) + ", past the A travel " + trimNum(t.a.travel[0].toFixed(3)) + " to " + trimNum(t.a.travel[1].toFixed(3)) + " degrees";
  var bw = tWord(phiB * r2d, t.b, tLast ? tLast[1] : t.b.zero);
  if (bw === null) return "it needs B" + fa(t.b.zero + t.b.sign * phiB * r2d) + ", past the B travel " + trimNum(t.b.travel[0].toFixed(3)) + " to " + trimNum(t.b.travel[1].toFixed(3)) + " degrees";
  return [aw, bw];
}
// indexFor on a trunnion: true when the record may post.
function trunFor(p, what) {
  if (has(p.A) || has(p.B) || has(p.C)) {
    // Thrown, never dropped: a section whose every move is tilted would
    // post as a program with no motion and no error.
    throw new Error((what || "tilted move") + inOp() + " - " + mName() + " turns the part by its setup's part turn on the A B trunnion; the post writes no per-operation tilt there (a simultaneous 5-axis section posts when the machine file states controller.rtcp false and the trunnion's A pivot and B offset)");
  }
  if (tSection) return true;
  if (tTurn === "bad") return aRefuse("the part turn" + inOp() + " is unreadable (PartTurn / PartShift) - refused rather than posted unturned");
  var I = [1, 0, 0, 0, 1, 0, 0, 0, 1], R = tTurn || I, turned = false;
  for (var i = 0; i < 9; i++) if (Math.abs(R[i] - I[i]) > 1e-9) turned = true;
  var mode = optStr("trunnionSetups", "refuse"), t = trunnion(), words = [t.a.zero, t.b.zero];
  if (turned && mode !== "index" && mode !== "clamp") {
    return aRefuse("the setup" + inOp() + " turns the part on " + mName() + " - set the post option trunnionSetups to index (the A B trunnion turns it) or clamp (it is clamped that way, A0 B0)");
  }
  if (mode === "index") {
    if (turned) {
      var sol = trunWords(R);
      if (typeof sol === "string") return aRefuse("part turn" + inOp() + " - " + sol);
      words = sol;
    }
    var why = trunPivot(R);
    if (why) return aRefuse(why);
  }
  if (linkOn() && tLast) words = [words[0], tNear(words[1], t.b, tLast[1])];
  if (linkJudge(p.command === "Rapid" ? planAt(p.X, p.Y, p.Z) : null, words)) {
    tNow = words;                        // probeLinkSections: the table is there, and so is the tool
    xyUnknown = false;
    linkSkip = true;
  }
  if (tNow === null || Math.abs(words[0] - tNow[0]) > A_EPS || Math.abs(words[1] - tNow[1]) > A_EPS) {
    if (typeof machine === "undefined" || !has(machine.safeRetractZ)) {
      return aRefuse("A B index" + inOp() + " - " + mName() + " states no safe Z retract; the post lifts Z with G53 G0 to it before the table turns; state the Z axis's safe_retract in the machine file");
    }
    if (!tNoted) {
      tNoted = true;
      note(mode === "index" ? "A B TRUNNION - " + wcsWord + " ON THE A B PIVOT, SET AT A0 B0" : "A B TRUNNION HELD AT A0 B0");
    }
    block(["G53", "G0", w("Z", machine.safeRetractZ)]);  // straight up before the table turns
    trunTurn(words);
    xyUnknown = true;                    // the next move states X Y first
    aLifted = true;                      // ... at the safe Z
  }
  tSection = true;
  return true;
}
// The document point this section's work offset stands on (its origin
// turned back by the part turn R): every section on that offset shares
// it, one offset on the A B pivot. null when it does, else why not.
function trunPivot(R) {
  var sh = tShift || [0, 0, 0];
  var P = tTvec(R, [orgX - sh[0], orgY - sh[1], orgZ - sh[2]]);
  var held = tPivots[wcsWord];
  if (!held) { tPivots[wcsWord] = [P, coolantOp]; return null; }
  if (dist3(P, held[0]) <= PIVOT_TOL) return null;
  return "work offset " + wcsWord + inOp() + " stands " + fu(dist3(P, held[0])) + " from where it stood in operation " + held[1] + " - one " + wcsWord + " sits on the A B pivot, so each setup's offset must be the pivot's image";
}
// Both words on one line, the brakes released around it when asked.
function trunTurn(words) {
  var brake = optBool("rotaryBrake", false);
  if (brake) { block(["M11"]); block(["M13"]); }
  block(["G0", "A" + fa(words[0]), "B" + fa(words[1])]);
  if (brake) { block(["M10"]); block(["M12"]); }
  tNow = words;
  tLast = words;
}

// ------------------------------------------- simultaneous A B (the trunnion pass)
// A section that states SectionMode "simultaneous 5-axis", on a machine
// whose controller states rtcp false, reaches the post SOLVED by the
// shared trunnion pass (post::trunnion_ik), which the flag below opts
// into: X Y Z are the machine's, pre-compensated for the table (the
// classic Haas has no tool-tip control) and standing on the pass's work
// datum (the platter centre at A0 B0 unless the stream states
// TrunnionWorkDatum); A and B are the machine words, by the law trunWords
// writes; InverseTimeFeed is the block's G93 F (min^-1), from the slower
// of the tip's feed and the axes' stated rates, null on a rapid and on
// the section's first positioning block. So:
// - the section's first move indexes as a 3+2 section does: G53 G0 Z to
//   the safe Z, A and B in one block, X Y, then Z;
// - a feed is G93 G1 X Y Z A B F, its F floored (g93F: it only slows),
//   and G94 ends the section (rotaryBrake: M11 M13 before, M10 M12 after);
// - a rapid that holds A and B goes Z first when it rises and X Y first
//   when it falls (#1633's order; the spindle stays vertical), never one
//   G0 X Y Z: the classic moves each axis at the same speed and they
//   finish apart, off the solved line (Haas 96-8000 rev V, G00).
// Refused, the whole post (thrown, never a program with the motion left
// out): a machine with no A along X carrying B along Z; a rapid that
// turns A or B mid-section on a machine that states no A or B rate (a G0
// lets each axis arrive in its own time, off the solved line); a mirrored or G68-turned work offset
// (WcsFlip, WcsRotation control), which the pass's machine X Y Z do not
// take; a setup that turns the part unless trunnionSetups is index (the
// pass solves in the part's own frame, the trunnion's A0 B0 only when the
// trunnion turns the part); and a work offset whose pivot image is not
// another section's on the same offset. The pass solves a turned or
// shifted setup's section about its work offset origin (#5223), so that
// origin is the A B pivot's image, as a 3+2 index has it.
var trunnionInverseKinematics = true;
// ... so the pass starts each section at its first move, linked from nowhere: a solved section may follow a
// turned setup's section (trunnionSetups index), whose moves end in that setup's own turned frame.
var trunnionIndexAtSectionStart = true;
// ... and has the pass time a rapid that turns A or B by the machine's
// stated axis rates (#5313): it comes back with its InverseTimeFeed and is
// written as G93 G1 blocks on the solved line, as a feed is.
var trunnionTimedTurns = true;
var solvedAt = null;  // the last solved block's X, Y and Z words and its Z: a rapid's order reads it
var bShift = 0;       // probeLinkSections: 360s added to this section's B words, to start at the table's B
function solvedMove(p) {
  var who = "simultaneous A B move" + inOp() + ": ";
  if (!trunnion()) throw new Error(who + mName() + " has no A along X carrying B along Z, the only trunnion the Haas post writes solved moves for");
  if (wcsFlip || wcsRotControl()) throw new Error(who + "the work offset is " + (wcsFlip ? "mirrored" : "turned by G68") + " - the trunnion pass's X Y Z are the machine's");
  if (has(p.C) && Math.abs(Number(p.C)) > A_EPS) throw new Error(who + "it states C" + fa(p.C) + ", which " + mName() + " has not");
  // probeLinkSections: the section starts at the B 360s from its own nearest the table's - on a platter with no
  // stated travel only, where every word of the section stays a word it can take.
  if (!tSection) bShift = linkOn() && tLast && !trunnion().b.travel ? 360 * Math.round((tLast[1] - Number(p.B)) / 360) : 0;
  var words = [Number(p.A), Number(p.B) + bShift], f = p.InverseTimeFeed;
  var xw = "X" + fu(p.X), yw = "Y" + fu(p.Y), zw = "Z" + fu(p.Z), at = [Number(p.X), Number(p.Y), Number(p.Z)];
  seatKnown = true;
  // The section's own frame is judged before it may run on from the last (review of #5629): a link skips the
  // lift, the turn and the approach, never a check of the setup the section is solved in.
  if (!tSection) {
    if (tTurn === "bad") throw new Error(who + "the part turn is unreadable (PartTurn / PartShift) - refused rather than solved unturned");
    var I = [1, 0, 0, 0, 1, 0, 0, 0, 1], R = tTurn || I, turned = false;
    for (var i = 0; i < 9; i++) if (Math.abs(R[i] - I[i]) > 1e-9) turned = true;
    if (turned && optStr("trunnionSetups", "refuse") !== "index") {
      throw new Error(who + "the setup turns the part - the pass solves the section in the part's own frame, the trunnion's A0 B0 only when the trunnion turns the part: set the post option trunnionSetups to index");
    }
    var why = trunPivot(R);
    if (why) throw new Error(who + why);
  }
  if (!tSection && linkJudge(at, words)) {  // probeLinkSections: it runs on from the last section
    tNow = words;
    xyUnknown = false;
    aLifted = false;
    tSection = true;
    solvedAt = [xw, yw, zw, Number(p.Z)];
    planEnd = at;
    return;
  }
  if (!tSection) {
    if (typeof machine === "undefined" || !has(machine.safeRetractZ)) throw new Error(who + mName() + " states no safe Z retract; the post lifts Z with G53 G0 to it before the table turns");
    g94();
    block(["G53", "G0", w("Z", machine.safeRetractZ)]);  // straight up before the table turns
    trunTurn(words);
    moveBlock(["G0", xw, yw]);
    moveBlock(["G0", zw]);
    xyUnknown = false;
    aLifted = false;
    tSection = true;
    solvedAt = [xw, yw, zw, Number(p.Z)];
    planEnd = at;
    return;
  }
  var turns = !tNow || fa(words[0]) !== fa(tNow[0]) || fa(words[1]) !== fa(tNow[1]);
  if (!has(f)) {
    if (turns) throw new Error(who + "a rapid turns A or B - a G0 lets each axis arrive in its own time, off the solved line; state it as a feed, or state the machine's A and B rates so the pass times it");
    g94();
    var zMoves = zw !== solvedAt[2], up = zMoves && Number(p.Z) > solvedAt[3];
    if (up) moveBlock(["G0", zw]);
    if (xw !== solvedAt[0] || yw !== solvedAt[1]) moveBlock(["G0", xw, yw]);
    if (zMoves && !up) moveBlock(["G0", zw]);
    solvedAt = [xw, yw, zw, Number(p.Z)];
    planEnd = at;
    return;
  }
  var word = g93F(f);
  if (!word) throw new Error(who + "it would take over 1000 minutes - its G93 F word cannot be written");
  var aw = "A" + fa(words[0]), bw = "B" + fa(words[1]);
  if (!g93) {
    if (optBool("rotaryBrake", false) && !aFree) { block(["M11"]); block(["M13"]); aFree = true; }
    moveBlock(["G93", "G1", xw, yw, zw, aw, bw, word]);
    g93 = true;
  } else {
    moveBlock(["G1", xw, yw, zw, aw, bw, word]);
  }
  tNow = words;
  tLast = words;
  solvedAt = [xw, yw, zw, Number(p.Z)];
  planEnd = at;
}

// The .mch tool-station coolant list carries names + M-codes. A
// flood ask takes the machine's Flood entry; failing one, the first
// coded entry of no other known family (a shop's own "Brine" is its
// flood); a stated codeless Flood is the operator's own valve, silent.
// A list that states only other kinds (Mist, Through-spindle) has no
// flood code: refused by name (#150), never posted as mist or dry. An
// unstated list stays silent (the unstated-limit law). M9 (stop) is
// the RS-274 fixed pair.
var COOLANT_KINDS = ["flood", "mist", "air", "air-blast", "through-spindle", "through-tool"];
function coolantWho() { return coolantOp ? "operation " + coolantOp + ": " : ""; }
function coolantCode() {
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  var other = "", floodNamed = false;
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (name === "flood") { if (code) return code; floodNamed = true; continue; }
    if (code && !other && COOLANT_KINDS.indexOf(name) < 0) other = code;
  }
  if (other || floodNamed) return other;
  if (cs.length > 0) msg(coolantWho() + "the machine states no flood coolant code - pick another coolant for the operation (Off cuts dry) or add a Flood entry to the machine");
  return "";
}

// #1977: each Haas coolant option has its own off code (Haas Mill NGC
// Operator's Manual 2025: M88/M89 Through-Spindle Coolant p. 449, M83/M84
// Auto Air Gun p. 449, M73/M74 Tool Air Blast p. 447). M9 stops flood (M8)
// and shower (M7, p. 438) and stays the code for any other start code.
function coolantOff(on) {
  var n = /^M0*(\d+)$/i.exec(String(on).trim());
  var k = n ? Number(n[1]) : -1;
  if (k === 88) return "M89";
  if (k === 83) return "M84";
  if (k === 73) return "M74";
  return "M9";
}

// The op's coolant ask (#112): the stream says nothing for flood (every
// older stream), or carries PARAM Coolant off / mist / air (#869) / through-tool. The
// code is the machine's own entry of that family - the machine is truth;
// an ask the machine states no code for is refused by name, naming the
// operation (#150), never silently posted dry.
function coolantFor(ask) {
  if (ask === "off") return "";
  if (!ask || ask === "flood") return coolantCode();
  var want = ask === "mist" ? ["mist"] : (ask === "air" ? ["air", "air-blast"] : (ask === "through-tool" ? ["through-spindle", "through-tool"] : []));
  if (want.length === 0) { msg(coolantWho() + "unknown coolant ask " + ask); return ""; }
  var cs = (typeof machine !== "undefined" && machine.coolants) || [];
  for (var i = 0; i < cs.length; i++) {
    var c = cs[i];
    var code = (typeof c === "string") ? "" : (c.mCode || "");
    var name = String((typeof c === "string") ? c : (c.name || "")).trim().toLowerCase().replace(/[\s_]+/g, "-");
    if (code && want.indexOf(name) >= 0) return code;
  }
  msg(coolantWho() + "the machine states no " + ask + " coolant code - pick another coolant for the operation or add it to the machine");
  return "";
}

// ------------------------------------------------- the classic control
// #5083: the `control` option. "classic" is the pre-NGC Haas control
// (Haas Mill Operator's Manual 96-8000, the classic control's manual).
// A requested tolerance must be enforced or refused with a counted warning.
//  - The O word is always written (oWord): the classic control stores
//    a program under its Onnnnn number.
//  - A positive smoothing tolerance is refused (smoothOn). The post
//    cannot confirm the G187 form for the selected classic software.
//  - A coolant code that this post has from the NGC manual only is
//    refused by name (classicCoolant): M7 shower coolant and M73 tool air
//    blast are not in the classic M-code list. M8/M9, M88/M89 and M83/M84
//    are in it.
// Sources and what stays unconfirmed: docs/decisions/5083-haas-classic-control.md.
function classic() {
  var c = optStr("control", "machine");
  if (c === "machine") return typeof machine !== "undefined" && machine.haasControl === "classic";
  return c === "classic";
}
// The host checks the option at its own door. A value that comes past it
// (a raw options object) is refused by name here: a script error stops
// the post, and nothing is written.
function controlCheck() {
  var c = (typeof postOptions !== "undefined" && postOptions) ? postOptions.control : undefined;
  if (c === undefined || c === null || c === "machine") return;
  if (c !== "ngc" && c !== "classic") throw new Error("post option control '" + c + "' is not a Haas control generation; expected machine, ngc or classic");
}
var NGC_ONLY_COOLANT = { 7: "shower coolant", 73: "tool air blast" };
function classicCoolant(code) {  // the code, or "" when classic refuses it
  if (!code || !classic()) return code;
  var n = /^M0*(\d+)$/i.exec(String(code).trim());
  var what = n ? NGC_ONLY_COOLANT[Number(n[1])] : undefined;
  if (!what) return code;
  msg(coolantWho() + "coolant code " + code + " (" + what + ") is not a code of the classic Haas control - " +
    "change the machine's coolant code, pick another coolant for the operation, or set the post option Control generation to NGC");
  return "";
}

// -------------------------------------------------------------- header
// The NGC family needs no program number to start: the % fence and one
// identity comment are the whole header. Plane select joins the
// preamble, and the modal motions post one-digit (G0/G1/G2/G3).
// ------------------------------------------------------------ the plane
// M11.2 A: the arc's plane (RS-274 / ISO 6983 G17 XY, G18 XZ, G19 YZ),
// stated modally. G17 is the state every program starts in (the
// control's power-on plane; a preamble that writes G17 restates it),
// so a program whose arcs are all XY writes no new word. A G18/G19 is
// taken back to G17 before the next XY arc, before any canned cycle
// (a drilling cycle runs along the plane's normal axis) and at section
// end (the next tool's length offset must not meet a stale plane).
// Direction needs no translation: the stream's CW/CCW is G2/G3 by the
// same view-from-the-positive-normal rule the control applies.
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
// #391: a control offsets the cutter in the ACTIVE plane, and every mill
// generator compensates in XY - so the block that writes G41/G42/G40
// states G17 when an XZ/YZ arc left G18/G19 modal, and no arc leaves
// G17 while compensation is engaged (refused by name, see onCircular).
function compPlaneWord(cg) { return cg ? planeWord(17) : ""; }
function compPlaneRefuse(g) {
  if (!compOn || g === 17) return false;
  msg("an " + (g === 18 ? "XZ (G18)" : "YZ (G19)") + " arc while cutter compensation is engaged - the control would compensate in that plane; cancel compensation (G40) first");
  return true;
}
// The center words of the arc's plane - I J (XY), I K (XZ), J K (YZ) -
// as increments from the start point: a shared translation cancels in
// an increment, so the origin must NOT enter them.
function centerWords(p) {
  var c = p.IJKIncrement || {};
  return [
    w("I", has(c.I) && has(p.StartX) ? c.I - p.StartX : null),
    w("J", has(c.J) && has(p.StartY) ? c.J - p.StartY : null),
    w("K", has(c.K) && has(p.StartZ) ? c.K - p.StartZ : null),
  ];
}

// -------------------------------------------------------------- header
// The document's program identity (#258), from the engine's `program`
// global: its number (1 when the document states none; one file per
// operation counts up from it, #111), whether the document stated it,
// and its program comment ("" for none - the header then names the
// machine, as before #258). A host that publishes none posts O0001.
function progNo() {
  var n = typeof program !== "undefined" ? program.number : (typeof programNumber !== "undefined" ? programNumber : 1);
  // Only a host that publishes no number reads as 1. A stated 0 (or a value
  // that is no number) stays what it is, and oWord() refuses it by name:
  // it is never written as O00001, a program the document did not ask for.
  if (n === undefined || n === null) return 1;
  return Math.round(Number(n));
}
function progNumbered() { return typeof program !== "undefined" && program.numbered === true; }
function progComment() { return clean(typeof program !== "undefined" ? program.comment : ""); }
// The O-word (#258), written only when the document states a number:
// a program with none keeps the header it always had. Haas's published
// mill operator's manual names a program O followed by five digits,
// O00000-O99999; O00000 is not a program this post writes (from O00001).
// #5083: the classic control stores a program under its O number, so
// "classic" always writes it (the engine's number is 1 when the document
// states none: O00001).
function oWord() {
  if (!progNumbered() && !classic()) return "";
  var n = progNo();
  if (!(n >= 1 && n <= 99999)) throw new Error("program number " + n + " is outside O00001-O99999, the control's program numbers");
  var t = String(n);
  while (t.length < 5) t = "0" + t;
  return "O" + t;
}

// ------------------------------------------------------------ comments
// Program commentary (#257): the setup, the operation and the tool, for
// the operator reading the program - never a word the control moves on.
// The stream's PARAMs OperationName / OperationKind / SetupName /
// ToolDiameter / ToolKind / ToolCornerRadius and the TOOL record's name
// feed it; a stream without them (a legacy .cl) writes none. User text
// is cleaned for this dialect: a parenthesis would end the comment
// early, % is the tape's end mark and ; opens a comment on some
// controls, so all three become spaces; printable ASCII only, capped at
// 40 characters.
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
function note(s) { block(["(" + s + ")"]); }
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
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + joinDash([opName, opKind, wcsWord]));
  opName = ""; opKind = "";
}
function toolNote() {  // just before the tool change it describes
  var desc = [];
  if (toolKind) desc.push(toolKind);
  if (toolDia > 0) desc.push("D" + fn(toolDia));
  if (toolTip) desc.push(toolTip + " TIP" + (toolTipDia > 0 ? " D" + fn(toolTipDia) : ""));
  if (toolCr > 0) desc.push("R" + fn(toolCr));
  if (toolForm) desc.push("FORM " + toolForm);
  note(joinDash(["T" + ni(tNo) + (toolName ? " " + toolName : ""), desc.join(" ")]));
  toolKind = ""; toolCr = 0; toolTip = ""; toolTipDia = 0; toolForm = "";
}

// The machine's inverted linear axes (#375): the engine has mirrored the
// stream into the controller's frame, and the header says so in the
// operator's words, one comment per axis. A standard machine lists none.
function invertedNotes() {
  var a = (typeof machine !== "undefined" && machine.invertedAxes) || [];
  var where = { X: "LEFT", Y: "TOWARD THE FRONT", Z: "DOWN" };
  for (var i = 0; i < a.length; i++) {
    var l = String(a[i]);
    block(["(MACHINE " + l + "+ MOVES " + (where[l] || "THE OTHER WAY") + " - INVERTED AXIS)"]);
  }
}

// #901: the unit this post writes stated in a block of its own before
// any motion, so a control left in the other unit by power-on or the
// last program never misreads the numbers (RS-274 / ISO 6983: G20 inch,
// G21 mm; the family's published operator manual: G20 / G21 also check
// the control's unit setting and alarm on a mismatch). #902: the unit
// is the document's.
function unitBlock() {
  block([inch ? "G20" : "G21"]);
}

function onOpen() {
  feedRefused = false;
  controlCheck();  // #5083
  inch = typeof postOptions !== "undefined" && postOptions.Units === "inch";
  var nm = (typeof machine !== "undefined" && machine.name) || "CAMCRAFT";
  writeln("%");
  // #594: the machine name is user text - cleaned like every other
  // comment text, so `Tormach 770MX (ML)` never nests.
  rawBlock([oWord(), "(" + (progComment() || clean(nm) || "CAMCRAFT") + ")"]);
  writeHeaderExtras();
  if (optBool("airTest", false)) note("AIR TEST - SPINDLE EMPTY AND STOPPED - NOTHING CUTS");
  invertedNotes();
  unitBlock();
  writeStartProgramLines();
}

// Cutter radius compensation in the control (#39; RS-274 / ISO 6983
// G41 left / G42 right / G40 cancel, and the family's published
// operator manual: the D word names the tool-offset row whose radius
// (geometry plus wear) the control offsets by). The stream's COMP
// record says which side; the NEXT motion record is the engage (or
// cancel) block - the generator's law makes it a straight lead at least
// a radius long, so the control builds (or withdraws) the offset over
// it. D = the tool number, the row the H word reads. A comp word that
// would land on a rapid or an arc is refused by name (counted,
// gate-blocked) - never written where the control would misread it.
// The control's cutter-comp style setting (Fanuc or Yasnac) changes
// only how outside corners are joined, on the air side; engage and
// cancel read the same. Under wear (CompensationType "wear", the
// centre path) the row must hold only the wear delta: the section says
// so once, in a comment the operator reads.
function onRadiusCompensation(side) {
  var s = String(side || properties.Compensation || "off");
  if (s === "off") {
    compG = compOn ? "G40" : "";
    compD = "";
    compOn = false;
    return;
  }
  if (inCycle) { msg("cutter compensation inside a canned-cycle group"); return; }
  compG = (s === "left") ? "G41" : "G42";
  compD = "D" + ni(tNo);
  compOn = true;
  if (properties.CompensationType === "wear" && !compNoted) {
    block(["(WEAR COMP - " + compD + " HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS)"]);
    compNoted = true;
  }
}
function compRefuse(what) {
  if (compG) {
    msg("cutter compensation must engage or cancel on a straight G1 move, not " + what);
    compG = ""; compD = ""; compOn = false;
  }
}

// #931: PARAM WorkOffset arrives as the 1-based offset number (the engine
// refuses one above workOffsetMax by setup name); the word is ours to write.
function workOffsetName(n) {  // offset n -> this control's word; "" when it has none
  if (n !== Math.floor(n) || n < 1 || n > workOffsetMax) return "";
  return n <= 6 ? "G" + (53 + n) : "G154 P" + (n - 6);
}
function offsetWord(value) {
  var n = Number(value), w = workOffsetName(n);
  if (!w) { msg("work offset " + value + " - this post expresses work offsets 1-" + workOffsetMax + " only"); return wcsWord; }
  wcsIndex = n;
  return w;
}

function onParameter(name, value) {
  if (name === "RetractPlane") hopZ = has(value) ? Number(value) : null;  // #1028
  if (name === "SectionMode") secMode = String(value || "");
  if (name === "ClearancePlane") clearZ = has(value) ? Number(value) : null;  // #1633
  if (name === "Smoothing") { smoothTol = Number(value) || 0; return; }
  if (name === "SmoothingMode") { smoothMode = String(value || ""); return; }
  commentParam(name, value);
  if (name === "OperationName") { coolantOp = String(value || ""); spinRev = false; tapLeft = false; }
  if (name === "MillSpindle") { spinRev = String(value || "") === "reverse"; return; }
  // #5137: any value but "right" is a left-hand ask, never read as right-hand.
  if (name === "TapHand") { tapLeft = String(value || "") !== "right"; return; }
  if (name === "Coolant") { coolantAsk = String(value || "flood"); return; }
  if (name === "AfterOperation") { afterAsk = String(value || ""); return; }
  if (name === "SetupChange") { setupNext = clean(value); return; }
  if (name === "WorkOffset" && value) wcsWord = offsetWord(value);
  else if (name === "OriginX" && has(value)) orgX = Number(value);
  else if (name === "OriginY" && has(value)) orgY = Number(value);
  else if (name === "OriginZ" && has(value)) orgZ = Number(value);
  else if (name === "WcsYaw" && has(value)) wcsYaw = Number(value);
  else if (name === "WcsRotationMode") wcsRotMode = String(value || "");
  else if (name === "WcsFlip") wcsFlip = String(value || "");
  else if (name === "PartTurn") tTurn = tNums(value, 9) || "bad";
  else if (name === "PartShift") { tShift = tNums(value, 3); if (!tShift) tTurn = "bad"; }
}

function wcsRotControl() {
  var m = wcsRotMode || ((typeof postOptions !== "undefined" && postOptions.WcsRotation) ? String(postOptions.WcsRotation) : "");
  return m === "control" && has(wcsYaw) && Math.abs(wcsYaw) > 1e-6;
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  if (airOn() && sRpm > 0) airRefuse("starts the spindle at " + sRpm + " rpm - nothing turns in an air test");
  spindleWait = true;
  if (typeof machine !== "undefined" && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    msg("spindle rpm over machine maximum");
  }
}

function onToolChange(number, name) {
  if (airOn()) airRefuse("changes to tool T" + ni(number) + " - nothing is in the spindle in an air test (no T.. M6, no G43)");
  toolName = clean(name);
  tNo = number;
  toolWait = true;
}

// The preamble closes over everything a raw motion line needs to be a
// legal program: plane, offsets, tool, spindle, coolant.
// #616: per-operation smoothing, only when the document turned it on
// (the stream then carries PARAM Smoothing / SmoothingMode). Haas G187: P1 rough / P3 finish, E the corner deviation in program units.
// Written after the preamble, undone at the section's end so no
// tolerance leaks into the next operation.
function smoothOn() {
  if (!(smoothTol > 0)) return;
  if (classic()) {  // #5083: never drop a requested corner tolerance silently
    msg(coolantWho() + "smoothing tolerance " + fu(smoothTol) +
      " cannot be enforced by this post for the classic Haas control - " +
      "use a verified post for the control before posting this operation");
    return;
  }
  block(["G187", smoothMode === "finish" ? "P3" : "P1", "E" + fu(smoothTol)]);
  smoothActive = true;
}
function smoothOff() {
  if (smoothActive) block(["G187"]);  // the control's default smoothing again
  smoothActive = false;
  smoothTol = 0;
  smoothMode = "";
}

// The toolChangeXY option: before a T.. M6, Z to the machine's safe Z, then the table to the stated machine X Y (G53).
// A and B stay where they are; the next section turns the table after the change, at the top.
// toolChangeAt: the stated X Y, in program units as the option's description says, or null when the option is empty.
function toolChangeAt() {
  var at = optStr("toolChangeXY", "").trim();
  if (at === "") return null;
  var xy = tNums(at, 2);
  if (!xy) throw new Error("toolChangeXY \"" + at + "\" must be the machine X and Y of a tool change: two numbers");
  if (typeof machine === "undefined" || !has(machine.safeRetractZ)) throw new Error("toolChangeXY - " + mName() + " states no safe Z retract; the tool goes to the top of Z before the table moves for a tool change; state the Z axis's safe_retract in the machine file");
  return xy;
}
// A length word for a number stated in program units: written as stated, never through fu(), which reads millimetres.
function fpu(v) { return pt(trimNum(Number(v).toFixed(inch ? 4 : 3))); }
function toolChangePlace() {
  var xy = toolChangeAt();
  if (!xy) return;
  block(["G53", "G0", w("Z", machine.safeRetractZ)]);
  block(["G53", "G0", "X" + fpu(xy[0]), "Y" + fpu(xy[1])]);
}
// #4372 (the #4341 law): the safe-start block cancels the length offset (G49) and T M6 follows. A Fanuc-family control
// can move Z on a G49 block with no axis word, so a later section first lifts Z by the safeRetract method, unless a Go
// home or a setup change already did. That lift serves a tool change that parks the table (toolChangeXY) too.
// coldStart lifts at every operation, the first too, to the machine's safe Z, and also when Z is already up: a run
// started at this operation's N has not made the lift of the Go home or the setup change before it. The lift takes the N.
// G90 is on the block: G53 is a word of absolute mode, and a run started at this N has not read the safe start yet.
function liftBeforeG49(cold) {
  if (!cold && secStarted > 0 && !zUp) retractHome(false);
  zUp = false;
  if (!cold) return;
  if (typeof machine === "undefined" || !has(machine.safeRetractZ)) throw new Error("coldStart - " + mName() + " states no safe Z retract; every operation lifts Z to it before its safe start cancels the tool length offset; state the Z axis's safe_retract in the machine file");
  block(["G90", "G53", "G0", w("Z", machine.safeRetractZ)]);
}
// coldStart on an A B trunnion: the index the section's first motion would write (G53 Z to the safe Z, the brakes, A B),
// written before the spindle and the coolant start; that motion then finds it done. A solved simultaneous section turns at
// its own first block, and a 4th axis at its first motion, which states its A.
var secMode = "";         // the section's PARAM SectionMode
function coldTurn() {
  if (!trunnion() || secMode === "simultaneous 5-axis") return;
  trunFor({}, "the operation's start");
}

function startPreamble() {
  if (sectionOpen || feedRefused) return;
  sectionOpen = true;
  var cold = optBool("coldStart", false);
  if (!cold && optStr("showSequenceNumbers", "off") === "op-start") seqNextForce = true;  // cold: after the probe off, below
  // #574: a touch probe (a stated speed of 0) states its spindle
  // stopped before its first move, whatever the tool change did.
  var probeStop = spindleWait && !(sRpm > 0);
  // The airTest option: nothing is in the spindle, so no T.. M6 and no G43
  // (the safe-start G49 leaves Z the spindle's gauge line), M5 before the
  // first move, no coolant, and feeds with the spindle stopped as a touch
  // probe's (#574). A stream that changes tools or starts the spindle was
  // made for a tool: the whole program is refused, never posted without them.
  // onToolChange and onSpindleSpeed refuse each record where it stands; the
  // two checks here hold the same rule if a record ever reaches the preamble.
  var air = airOn();
  if (air && toolWait) airRefuse("changes to tool T" + ni(tNo) + " - nothing is in the spindle in an air test (no T.. M6, no G43)");
  if (air && spindleWait && sRpm > 0) airRefuse("starts the spindle at " + sRpm + " rpm - nothing turns in an air test");
  // A probe left on at the last section's end (probeArmedMoves, probeLinkSections) stays on into a touch-probe
  // operation that changes no tool - under probeLinkSections alone only while the run goes on (linkJudge) - and
  // goes off before anything else, a tool change above all.
  // coldStart: a run may start at this operation's N after a reset, with the probe off, so no probe stays on into it.
  var cont = !cold && probeStop && kindProbe && (!toolWait || optInt("toolInSpindle", 0) > 0);
  var op = probeStop && kindProbe ? tNo + " " + wcsWord + " " + wcsFlip + " " + (wcsRotControl() ? wcsYaw : "") : "";
  linkFrom = planEnd;
  linkWait = cont && linkOn() && planEnd !== null && op === planOp;
  linkSkip = false;
  planOp = op;
  if (!cont || (armedForm() === "off" && !linkWait)) probeDisarm();
  // coldStart: the operation's N goes on its first block after the last operation's tail (the probe off above).
  if (cold) seqNextForce = true;
  opNotes();
  // #1649: the operator reads why every sign on a flipped axis is the other one.
  if (wcsFlip) note("WCS " + wcsFlip.split("").join(" AND ") + " FLIPPED - PROGRAM MIRRORED");
  liftBeforeG49(cold);       // #4372, coldStart: Z is up before the safe start's G49
  // #1977: G94 (feed per minute) joins the safe-start block: a G93 or
  // G95 that an earlier program left modal never reads this program's F
  // words (Haas Mill NGC Operator's Manual 2025, G94 p. 386).
  // #1979: a G154 offset is written on a line of its own, after the safe-start block.
  block(["G17", "G90", "G94"].concat(wcsIndex > 6 ? [] : [wcsWord], ["G40", "G49", "G80"]));
  if (wcsIndex > 6) block([wcsWord]);
  planeG = 17;              // the preamble states the plane
  if (cold) {
    // coldStart: the run may start here, after a reset, with anything in the spindle and the table anywhere.
    if (air) throw new Error("coldStart calls every operation's tool, and an air test runs with nothing in the spindle - use one or the other");
    if (optInt("toolInSpindle", 0) > 0) throw new Error("coldStart calls every operation's tool, and toolInSpindle runs the one tool put in by hand - use one or the other");
    if (linkOn()) throw new Error("coldStart starts every operation from the top of Z, and probeLinkSections runs probe operations on with no lift - use one or the other");
    block(["M5"]);
    block(["M9"]);
    if (tNo > 0) toolWait = true;          // called again: Setting 49 skips the change when that tool is in the spindle
    if (sRpm > 0) spindleWait = true;      // and its speed stated again
  }
  if (toolWait) {
    if (secStarted > 0 && optBool("optionalStop", false)) block(["M1"]);
    toolNote();
    if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
    var loaded = optInt("toolInSpindle", 0);
    if (loaded > 0) {
      // The toolInSpindle option: the tool was put in by hand, so the
      // program checks it is there instead of calling it.
      if (tNo !== loaded) throw new Error("toolInSpindle: T" + loaded + " is in the spindle by hand, the stream calls T" + tNo + " - a program run that way uses that one tool");
      block(["IF[#3026NE" + ni(tNo) + "]THEN#3000=101(T" + ni(tNo) + " NOT IN THE SPINDLE)"]);
    } else {
      toolChangePlace();
      block(["T" + ni(tNo), "M6"]);
    }
    block(["G43", "H" + ni(tNo)]);
    xyUnknown = true;          // #1633: the first traverse states its height again
    toolWait = false;
  }
  if (cold) coldTurn();      // the table turns before the spindle and the coolant start
  secStarted += 1;
  // #995: a touch probe section starts no coolant, whatever its ask -
  // fluid on the stylus and the measured faces spoils the reading.
  coolant = (probeStop || air) ? "" : classicCoolant(coolantFor(coolantAsk));  // #5083
  // #5367: through-spindle coolant (M88, stopped by M89) is commanded
  // before the spindle speed (Haas Mill NGC Operator's Manual 2025,
  // M88/M89 Through-Spindle Coolant p. 449); flood and the other codes
  // stay after the spindle start.
  var coolantFirst = coolant !== "" && coolantOff(coolant) === "M89";
  if (coolantFirst) block([coolant]);
  if (spindleWait && sRpm > 0) {   // a touch probe (#173) states no spindle
    spinCcw = spinRev || tapLeft;  // #5137: a left-hand tap feeds in turning M4
    block(["S" + ni(sRpm), spinCcw ? "M4" : "M3"]);
    spindleOn = true;
    spindleWait = false;
  }
  if (probeStop || air) { block(["M5"]); spindleOn = false; }
  probeSection = probeStop && kindProbe;
  airSection = air;
  if (coolant && !coolantFirst) block([coolant]);
  smoothOn();
  if (wcsRotControl()) {
    block(["G68", "X0.", "Y0.", "R" + fa(wcsYaw)]);
    wcsRotActive = true;
  }
}

// The op's after-action (#110), written once its spindle has stopped:
// the stream says nothing to carry on, or PARAM AfterOperation
// optional-stop / stop / home. The ask resets here, so the next
// section states its own.
function afterOp() {
  var ask = afterAsk;
  var next = setupNext;
  afterAsk = "";
  setupNext = null;
  if (!ask) return;
  if (next !== null && (ask === "optional-stop" || ask === "stop")) {
    // #1647: lift Z before inviting the operator to re-clamp the part.
    retractHome(false);
    note("SETUP CHANGE - NEXT: " + (next || "UNNAMED SETUP"));
  }
  if (ask === "optional-stop") { block(["M1"]); return; }
  if (ask === "stop") { block(["M0"]); return; }
  if (ask === "home") {
    retractHome(true);
    homedAt = linesWritten();
    return;
  }
  msg(coolantWho() + "unknown after-operation ask " + ask);
}

function endPreamble() {
  if (!sectionOpen) return;
  g94();                     // #5191: no section leaves G93 behind
  restorePlane();            // M11.2 A: the plane never leaks past its section
  sectionOpen = false;
  aSection = null;           // #1984: the next section indexes afresh
  aNow = null;               // ... and restates A: a section boundary is
                             // where an operator may stop and jog (M0/M1,
                             // a probe check), so no section inherits A
  aLifted = false;
  tSection = false;          // the trunnion indexes afresh too
  tNow = null;
  smoothOff();
  if (inCycle) block(["G80"]);
  inCycle = false;
  if (wcsRotActive) { block(["G69"]); wcsRotActive = false; }
  wcsYaw = 0;
  wcsRotMode = "";
  wcsFlip = "";
  if (compOn || compG) {
    msg("cutter compensation still engaged at section end - no cancel block");
    compG = ""; compD = ""; compOn = false;
  }
  compNoted = false;
  if (coolant) block([coolantOff(coolant)]);
  coolant = "";
  coolantAsk = "flood";      // the next section states its own ask
  block(["M5"]);
  spindleOn = false;
  probeSection = false;
  airSection = false;
  kindProbe = false;         // the next section states its own tool kind
  afterOp();
}

function onSection() { seatKnown = false; startPreamble(); }
function onSectionEnd() { if (armedForm() === "off" && !linkOn()) probeDisarm(); endPreamble(); hopZ = null; clearZ = null; tTurn = null; tShift = null; secMode = ""; }  // #1028, #1633: the next section states its own planes

// ------------------------------------------------------------- motions
// While a canned-cycle group is open its expanded hole chain is the
// cycle block's business only - the chain is the generator's truth,
// not a second copy of output.
// The chain stays on its hole: the hole's XY, at or below its R plane.
// #994: a rapid that leaves it (the hop up, the traverse, the exit)
// ends the group - G80, then the rapid posted as the stream says - so
// the program moves between holes at the hop the path was verified at,
// never at R. A cut leaving the hole is no chain a cycle replaces:
// refused by name.
// #1445: a fine bore (G76) shifts off the wall at the bottom, rapids out
// at the shifted XY and shifts back at R. The control makes those three
// rapids itself, so the chain's copies are the cycle's own: at the hole's
// XY or at the shifted XY, at or below R.
var fineOpen = false, fineX = 0, fineY = 0;  // the open G76 group's shifted XY (world)
function onHole(p) {
  if (!(p.Z <= cycR + 1e-6)) return false;
  if (Math.abs(p.X - cycX) < 1e-6 && Math.abs(p.Y - cycY) < 1e-6) return true;
  return fineOpen && Math.abs(p.X - fineX) < 1e-6 && Math.abs(p.Y - fineY) < 1e-6;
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
// #1028: a probing move (a touch, its back-off, a protected positioning
// move) moves the tool like any other motion: it ends an open cycle
// group (G80 - no probe move is a hole's chain) and the tool stands
// where the stream says, so a cycle read after it is seated.
function probeSeat() {
  seatKnown = true;
  if (!inCycle) return;
  block(["G80"]);
  inCycle = false;
}
// ------------------------------------------------- the first traverse
// #1633 (#1616's second half; the #1614 hazard): X and Y are unknown at
// the program's start and after every tool change, and so is the height
// the change left the tip at - a long tool on a high work offset can
// stand below the part top there, and a first move written as one
// combined rapid (`G0 X20 Y10 Z-3`) is a straight line from that point,
// across the part. So the first X/Y traverse is made at a STATED
// height: a Z-only rapid to the section's clearance - its
// ClearancePlane, else its RetractPlane, never below the move's own Z -
// then X/Y alone at it, then the move as the stream states it. A setup
// that cannot reach that height is stopped by the control's Z limit
// instead of rapiding through the part. A stream that states neither
// plane has no verified height to traverse at: refused by name.
// #1984: an indexed section (A turned at its first motion, which leaves
// Z at the machine's safe Z) makes its first traverse there instead: X Y
// of the turned tip, then the move's Z along the tool axis (xyFirst).
var clearZ = null;            // #1633: the section's ClearancePlane, null when unstated
var xyUnknown = true;         // #1633: at the program's start and after each tool change
var traverseRefused = false;  // #1633: once per program
function traverseZ(z) {
  var c = has(clearZ) ? clearZ : (has(hopZ) ? hopZ : null);
  if (c === null) return null;
  return has(z) ? Math.max(c, Number(z)) : c;
}
// (x, y, z): a rapid's target (a cycle's hole at its R plane), which the
// record itself then goes to; or, with `descend`, where the stream says a
// feed, an arc or a probing move starts - rapided down to when it lies
// below the clearance, so the move runs only the stretch planned.
// False when refused: the caller then writes nothing for its move - nor
// for any later one while X/Y stay unknown (the rest of the section) -
// so no combined X/Y/Z rapid from an unknown height reaches the text.
function xyFirst(x, y, z, descend) {
  if (!xyUnknown || !has(x) || !has(y)) return true;
  // #1984: after an index Z is at the safe Z, so X Y go first at that
  // height (the turned tip; tip() is the plain offset upright), then Z.
  // A clearance Z first would drop the tool at an unknown X Y, which on
  // a 4th-axis machine can be over the rotary's body or the tailstock.
  if (indexed() || aLifted) {
    xyUnknown = false;
    aLifted = false;
    if (!has(z)) return true;  // the move itself states X Y at the safe Z
    var q = tip(x, y, z);
    moveBlock(["G0", "X" + fu(q[0]), "Y" + fu(q[1])]);
    if (descend) moveBlock(["G0", "Z" + fu(q[2])]);
    return true;
  }
  var tz = traverseZ(z);
  if (tz === null) {
    if (!traverseRefused) {
      traverseRefused = true;
      msg(coolantWho() + "first X/Y traverse with no clearance height stated (no ClearancePlane or RetractPlane) - the post will not rapid X/Y at an unknown height");
    }
    return false;
  }
  // #5201: the same order after a tool change and at program start, on a
  // machine that states its safe Z: lift there, X Y, then Z. A clearance
  // Z first comes down at an X Y nobody chose, over a vice, a clamp or a
  // riser the job may not model. Haas 96-8000 rev V: the control's own
  // Second Home move returns "the Z axis ... to machine zero, then the X
  // and Y axes are moved, then the Z axis"; Setting 49 skips an M06 for
  // the tool already in the spindle, so the post states the lift itself.
  if (typeof machine !== "undefined" && has(machine.safeRetractZ)) {
    block(["G53", "G0", w("Z", machine.safeRetractZ)]);
    moveBlock(["G0", wo("X", x, orgX), wo("Y", y, orgY)]);
    // A rapid (or a cycle's R) at the clearance is the Z move itself.
    if (descend || !has(z) || Math.abs(Number(z) - tz) > 1e-9) moveBlock(["G0", wo("Z", tz, orgZ)]);
  } else {
    moveBlock(["G0", wo("Z", tz, orgZ)]);
    // A rapid already at the clearance is the traverse itself.
    if (descend || !has(z) || Math.abs(Number(z) - tz) > 1e-9) moveBlock(["G0", wo("X", x, orgX), wo("Y", y, orgY)]);
  }
  if (descend && has(z) && Number(z) < tz - 1e-9) moveBlock(["G0", wo("Z", z, orgZ)]);
  xyUnknown = false;
  return true;
}
function onRapid() {
  if (feedRefused) return;
  startPreamble();
  compRefuse("a rapid");
  if (properties.InverseTimeFeed !== undefined) { solvedMove(properties); return; }  // the trunnion pass solved it
  if (!motionFor(properties, "") || chainRapid()) return;
  if (linkSkip) { linkSkip = false; planEnd = planAt(properties.X, properties.Y, properties.Z); return; }  // probeLinkSections
  if (aNext !== null) { turnMove(properties, true); return; }  // #5191: a rapid that turns A
  if (!xyFirst(properties.X, properties.Y, properties.Z, false)) return;  // #1633: refused - the move is not written
  moveBlock(["G0"].concat(xyz(properties)));
  planEnd = planAt(properties.X, properties.Y, properties.Z);
}
function onLinear() {
  if (feedRefused) return;
  startPreamble();
  if (properties.InverseTimeFeed !== undefined) {  // the trunnion pass solved it
    if (!spindleStopped("feed move G1")) solvedMove(properties);
    return;
  }
  if (!motionFor(properties, "") || chainCut()) return;
  if (spindleStopped("feed move G1")) return;
  var f = fw(properties.FeedRate);
  if (f === null) return;
  if (aNext !== null) { turnMove(properties, false); return; }  // #5191: a feed that turns A
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  if (armed()) compRefuse("a protected probe move");  // 96-8000 rev V, G31: "Do not use Cutter Compensation with a G31"
  // The pending comp word rides this straight block (#39).
  var cg = compG, cd = compD;
  compG = ""; compD = "";
  moveBlock([compPlaneWord(cg), "G1", cg].concat(xyz(properties), [cd, f]));
  planEnd = planAt(properties.X, properties.Y, properties.Z);
}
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
  // #2191: near-180 deg arcs lose center accuracy and can put chord > 2R
  // after rounding; near-360 deg arcs collapse or cannot take one R.
  // Split into quadrant-sized segments and verify every posted segment.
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
function onCircular() {
  if (feedRefused) return;
  startPreamble();
  compRefuse("an arc");
  // #3442: an arc whose written ends coincide is no arc block (arcFate, PRELUDE).
  var fate = arcFate(arcWord, arcIncOf(fu));  // #3474: I J K are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  if (!uprightFor(properties, "arc move") || chainCut()) return;
  if (spindleStopped("arc move " + (properties.CircularDirection === "CW" ? "G2" : "G3"))) return;
  if (armed()) throw new Error("probeArmedMoves: an arc" + inOp() + " - G31 moves in a straight line, so the probe cannot guard it");
  var p = properties;
  if (compPlaneRefuse(planeOf(p))) return;
  var f = fw(p.FeedRate);
  if (f === null) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  var g = p.CircularDirection === "CW" ? "G2" : "G3";
  if (optBool("useRadiusArcs", false) && emitArcWithRadius(p, g, f)) return;
  block([
    planeWord(planeOf(p)),
    g,
    wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ),
  ].concat(centerWords(p)).concat([f]));
}

// ------------------------------------------------------- canned cycles
// The cycle record replaces its whole move group: one block per hole,
// holes of an unchanged cycle continuing modally with bare X Y lines.
// #994: G99, stated as each group opens - each hole returns to its R
// plane, where the stream's chain ends (RS-274 / ISO 6983: G98 returns
// to the level the tool stood at when the cycle was read, G99 to R).
// The hop and traverse to the next hole are the stream's own rapids,
// posted after G80 (above), so no hole's retract level is left to where
// the tool happened to be.
// Feed word comes from the cycle (the generator synthesizes it from
// the group's chain, so a tap's F is rpm x pitch by the agreement
// law); a legacy marker carries none, and the modal feed stands.
// #994: the cycle is read with the tool on its R plane over the hole,
// where the stream's chain starts, so the level a hole returns to is R
// and never the height the tool happened to stand at. A stream whose
// tool stands elsewhere (its anchor on the rapid down to R) is seated
// here: up to R first when below it, then over the hole, then down -
// never under the straight rapid the stream itself states. A cycle
// that is its section's first motion has no stream position to seat
// from: the cycle positions over the hole from the height it is at.
function cycleSeat(p) {
  if (!seatKnown) return;
  var lo = has(p.StartZ) && p.StartZ < p.R - 1e-6;
  var away = !(has(p.StartX) && has(p.StartY)) || Math.abs(p.StartX - p.X) >= 1e-6 || Math.abs(p.StartY - p.Y) >= 1e-6;
  var hi = !has(p.StartZ) || p.StartZ > p.R + 1e-6;
  if (!lo && !away && !hi) return;
  if (inCycle) block(["G80"]);
  inCycle = false;
  if (away) {
    // #1028: no stream rapid took the tool to this hole (two cycle
    // records back to back, or a cycle straight after a probe), so
    // the traverse runs at the section's hop: up to its RetractPlane
    // when below it, over the hole, then down to R - never lower than
    // the hop the path was verified at. A section that states no
    // RetractPlane has no hop to seat at: refused by name.
    if (!has(hopZ)) {
      msg("a canned cycle is read away from its hole with no rapid to it, and the section states no RetractPlane to traverse at");
      return;
    }
    var top = Math.max(hopZ, p.R);
    var at = has(p.StartZ) ? p.StartZ : -Infinity;
    if (at < top - 1e-6) { block(["G0", wo("Z", top, orgZ)]); at = top; }
    block(["G0", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    if (at > p.R + 1e-6) block(["G0", wo("Z", p.R, orgZ)]);
    return;
  }
  if (lo || hi) block(["G0", wo("Z", p.R, orgZ)]);
}
function onCycle() {
  if (feedRefused) return;
  if (airOn()) airRefuse("holds a canned cycle (" + properties.CycleType + ") - a canned cycle can start, stop or orient the spindle itself (a tapping cycle starts it), and this post has verified none with the spindle empty and stopped");
  startPreamble();
  if (armed()) throw new Error("probeArmedMoves: a canned cycle" + inOp() + " - its moves are the control's, so the probe cannot guard them");
  restorePlane();            // M11.2 A: a cycle drills along G17's Z
  var p = properties;
  if (!uprightFor(p, "canned cycle")) return;  // #1984: a cycle drills upright (A0 on a 4th axis)
  var ms = has(p.P) ? Math.round(p.P * 1000) : 0; // P is seconds
  var g = "G81";
  if (p.CycleType === "SPOT" || p.CycleType === "DRILL") g = ms > 0 ? "G82" : "G81";
  else if (p.CycleType === "PECK") g = "G73";
  else if (p.CycleType === "DEEP") g = "G83";
  else if (p.CycleType === "TAP") g = "G84";
  else if (p.CycleType === "BORE") g = "G86";
  else if (p.CycleType === "BACKBORE") g = "G89";
  else if (p.CycleType === "REAM") g = "G85";   // #1445: feed in, feed out at F, no dwell
  else if (p.CycleType === "FINEBORE") g = "G76"; // #1445: feed in, dwell, oriented stop, shift I J, rapid out
  else {
    // #1445: a cycle kind this post does not know is refused by name,
    // never posted as the G81 default (a rapid out it never asked for).
    msg("canned cycle " + p.CycleType + " is not known to this post - refused, not posted as another cycle");
    return;
  }
  // #5137: a left-hand tap section posts its tap as G74 (Haas G74: the
  // spindle turns counter-clockwise into the hole and reverses at Z). Any
  // other cycle in that section is refused by name: its tool is a tap.
  if (tapLeft && g !== "G84") {
    msg("canned cycle " + g + " in a left-hand tap section - refused: a left-hand tap posts only as a tapping cycle (G74)");
    return;
  }
  if (tapLeft) g = "G74";
  // #1357: a canned cycle feeds at its own F word. Without one the
  // control drills at whatever feed was last modal (or alarms on a zero
  // feed), so a cycle the stream gives no positive feed is refused by name.
  if (!(has(p.FeedRate) && p.FeedRate > 0)) {
    msg("canned cycle " + g + " has no feed rate - refused: without F the control drills at whatever feed was last modal");
    return;
  }
  // #1445: G86 (feed in, spindle stop, rapid out) has no dwell word on
  // this control (Fanuc's and Haas's published G86 formats are X Y Z R F,
  // with P only on G82/G88/G89). A P written on G86 is not read, so a
  // bore dwell is refused by name, never dropped. Sinumerik's ISO mode is
  // not verified for a G86 P either, so it refuses the same.
  if (g === "G86" && ms > 0) {
    msg("canned cycle G86 (bore) has no dwell word on this control - a " + (ms / 1000) + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  // #2356: this post does not map G73/G84 dwell across control modes.
  // Use the raw positive ask so rounding and the open-cycle shortcut cannot drop it.
  if ((g === "G73" || g === "G84" || g === "G74") && p.P > 0) {
    msg("canned cycle " + g + " dwell is not supported by this post - a " + p.P + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  // #1445: G76 shifts the stopped tool by I (along X) and J (along Y)
  // before the rapid out (Haas G76: I and J, used when Q is not; Q takes
  // its direction from Setting 27, which a program cannot state, so this
  // post never writes Q). The shift is the chain's own move. With no
  // shift the tip drags up the finished wall: refused by name.
  var fine = g === "G76";
  if (fine && !(has(p.ShiftX) && has(p.ShiftY) && (Math.abs(p.ShiftX) > 1e-9 || Math.abs(p.ShiftY) > 1e-9))) {
    msg("canned cycle G76 (fine bore) has no shift - refused: the stopped tip would drag up the finished wall; state the shift X and Y");
    return;
  }
  // Read the same unit conversion and rounding that w uses for I and J.
  // A nonzero millimetre shift can become zero in an inch program.
  if (fine && Number(fn(p.ShiftX)) === 0 && Number(fn(p.ShiftY)) === 0) {
    msg("canned cycle G76 (fine bore) shift rounds to zero in the output unit - refused: the stopped tip would drag up the finished wall");
    return;
  }
  if (spindleStopped("canned cycle " + g)) return;
  // #1977: Haas G84 is the right-hand tap (Haas Mill NGC Operator's Manual
  // 2025, Tapping Cycles p. 224; G74 is the left-hand one, p. 371). A section
  // whose spindle runs M4 does not tap right-hand: refused by name.
  // #5137: spinCcw also holds an M4 that an earlier operation of a stream
  // without SECTION records left running (no M5 falls between the two).
  if (g === "G84" && (spinRev || spinCcw)) {
    msg("canned cycle G84 (right-hand tap) in a section whose spindle runs reverse (M4) - refused, not posted");
    return;
  }
  // #5137: G74 feeds in under the M4 that this section started; a spindle
  // left running M3 by an earlier section is refused by name.
  if (g === "G74" && !spinCcw) {
    msg("canned cycle G74 (left-hand tap) with the spindle running forward (M3) - refused, not posted");
    return;
  }
  if ((g === "G84" || g === "G74") && !tapPitchHolds(p.FeedRate, g)) return;
  var f = fw(p.FeedRate);
  if (f === null) return;
  if (!xyFirst(p.X, p.Y, p.R, false)) return;  // #1633: refused - the move is not written
  cycleSeat(p);
  var sig = g + "|" + p.Z + "|" + p.R + "|" + p.Q;
  // #1445: every G76 hole posts its whole block - the I and J words are
  // never left to the control's modal memory.
  if (fine) sig += "|" + p.X + "|" + p.Y + "|" + p.ShiftX + "|" + p.ShiftY;
  // #1820, #2350: Haas keeps P modal on its dwell cycles (G82, G83, G89 -
  // Haas G82/G89 formats read P as the bottom dwell). A changed dwell must
  // reopen the cycle so every hole posts its own P, never the last one's.
  var dwellCycle = g === "G82" || g === "G83" || g === "G89" || fine;  // #1445: G76 reads P as its bottom dwell
  if (dwellCycle) sig += "|" + ms;
  if (inCycle && sig === cycleSig) {
    block([wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
  } else {
    if (inCycle) block(["G80"]);
    block(["G99"]);            // #994: each hole returns to R
    // Q is an increment (peck depth), not a position: no origin shift.
    var words = [g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if ((p.CycleType === "PECK" || p.CycleType === "DEEP") && has(p.Q) && p.Q > 0) {
      words.push(w("Q", p.Q));
    }
    // I and J are increments (the shift), not positions: no origin shift.
    if (fine) words.push(w("I", p.ShiftX), w("J", p.ShiftY));
    // Haas G83/G04 documentation: integer P is milliseconds. P0 clears
    // a previous dwell; omitting P would reuse it even after a new G82,
    // G83 or G89 (#2350).
    if (dwellCycle || (ms > 0 && g !== "G73" && g !== "G84" && g !== "G74")) words.push("P" + ms);
    words.push(f);
    block(words);
    cycleSig = sig;
  }
  cycX = p.X; cycY = p.Y; cycR = p.R;
  fineOpen = fine;
  if (fine) { fineX = p.X + p.ShiftX; fineY = p.Y + p.ShiftY; }
  seatKnown = true;
  inCycle = true;
}

// ------------------------------------------------------------ probing
// #173. Words from the Haas Mill Operator's Manual (public, haascnc.com):
// G31 Feed Until Skip, the macro system variables #5061-#5063 (skip
// signal position X Y Z, work coordinates), #3000 (programmable alarm
// with message), #3006 (programmable stop with message), #5221 + 20 x
// slot + axis (the G54..G59 work offsets) and G10 L2 P1..P6 (set a work
// offset). A G31 that never trips ends at its target, so that is checked
// at once and alarms - a probe that never touched must not back off and
// measure air. A measured trip k is kept in #(100+3k)..#(102+3k) (the
// probeTouchVar option moves the 100); the
// back-off after a trip is incremental (G91), so a part nearer than the
// model is never driven into. Arming the probe (its M-code output) is
// the machine's own, stated by no stream record: the operator arms it,
// or the probeOn / probeOff options write it.
// On an inverted X / Y (#392) the engine hands these hooks the stream
// already mirrored (target, trip, back-off delta and expected values
// negated on that axis): every word below then reads in the controller's
// own frame, where the offset register holds the datum negated too, so
// the written correction is the physical one. Nothing here is
// inversion-aware; inverted_probe runs it on a simulated inverted machine.
// #(n+3k).. keep touch k's trip; n is the probeTouchVar option.
function probeBase() { return optInt("probeTouchVar", 100); }
// The skip position on axis ai (0 X, 1 Y, 2 Z) as the stylus tip in work
// coordinates. With probeSkipZ "length" the control's Z carries the active
// tool's length and wear, which are taken off (G43 states H = the tool).
function skipVar(ai) {
  var v = "#" + (5061 + ai);
  if (ai !== 2 || optStr("probeSkipZ", "work") !== "length") return v;
  if (!(tNo >= 1 && tNo <= 200)) throw new Error("probe: probeSkipZ length reads H" + tNo + "'s length from #2001-#2200 and its wear from #2201-#2400, tools 1 to 200 only");
  return "[" + v + "-#" + (2000 + tNo) + "-#" + (2200 + tNo) + "]";
}
// The probeOn / probeOff options: the probe is switched on before a
// section's first probe move and off at that section's end.
var probeArmed = false;
// The probeLinkSections option (an A B trunnion): a touch-probe operation with the tool and work offset of the last
// one, starting where that one was planned to end with the table at the words it left, runs on from it - no G53
// lift, no index, no move to its first point - and the probe stays on through the run. The planned end is known
// only after an absolute move that ends at its target (a rapid, a feed, a protected move that alarms on a trip):
// a touch ends wherever the stylus tripped and its back-off is incremental from there, so after them the end is
// unknown and the next operation lifts, indexes and moves to its first point (#5629). Nothing checks for a jog
// at a stop between two linked operations: the next one starts from wherever the tool was left.
var LINK_TOL = 0.005;  // mm: a first point this near the last planned end is at it (the stream's words are 0.001)
var planEnd = null;    // the planned end of the last move, posted X Y Z (null: unknown, or the tool moved since)
var planOp = "";       // the touch-probe operation it was in: tool, work offset ("": none)
var linkFrom = null;   // the planned end this section may run on from
var linkWait = false;  // ... until its first motion judges it (linkJudge)
var linkSkip = false;  // a first rapid to where the tool already is: not written
function linkOn() { return optBool("probeLinkSections", false) && !!trunnion(); }
function movesIn(words) {  // the block moves the tool or the table
  for (var i = 0; i < words.length; i++) if (words[i] === "M6" || /^[XYZABC][-+.0-9\[#]/.test(words[i])) return true;
  return false;
}
function planAt(x, y, z) { return [Number(x) - orgX, Number(y) - orgY, Number(z) - orgZ]; }
// At a section's first motion: true when it runs on from the last (`at` its first point, posted; `words` its A B).
// Call it only after the section's frame checks (part turn, trunnionSetups, the pivot): a link skips the lift, the
// turn and the approach, never a check (review of #5629). trunFor and solvedMove both judge first.
function linkJudge(at, words) {
  if (!linkWait) return false;
  linkWait = false;
  if (at !== null && dist3(at, linkFrom) <= LINK_TOL && tLast !== null && fa(words[0]) === fa(tLast[0]) && fa(words[1]) === fa(tLast[1])) return true;
  if (armedForm() === "off") probeDisarm();  // the run ends: the probe goes off before the lift
  return false;
}
function probeWords(k) {
  var t = optStr(k, "").trim();
  if (!/^[A-Za-z0-9 .\-]+$/.test(t)) throw new Error("probe: the " + k + " block \"" + t + "\" must be plain words (letters, numbers, points, spaces)");
  return t.split(/\s+/);
}
function probeArm() {
  if (probeArmed || optStr("probeOn", "").trim() === "") return;
  if (optStr("probeOff", "").trim() === "") throw new Error("probe: a probe on block (probeOn) needs its probe off block (probeOff), or the probe stays on after the section");
  block(probeWords("probeOn"));
  probeArmed = true;
}
function probeDisarm() {
  if (!probeArmed) return;
  block(probeWords("probeOff"));
  probeArmed = false;
}
// The probeArmedMoves option: inside a touch-probe operation the probe is switched on at the first move and every
// move is G31 ... M78 (Haas Mill Operator's Manual 96-8000 rev V: G31 feeds X Y Z A B until the skip signal;
// M78 alarms if a skip function receives the signal), so the control alarms if anything touches the probe. The
// probe stays on into each touch-probe operation that follows with no tool change (startPreamble) and goes off
// before anything else or at the program's end. G53 lifts and table indexes stay G0: M78 alarms on a skip
// function only, so a G0 cannot alarm falsely. The form: g93 - a simultaneous A B move keeps its G93 inverse-time F (G93: "the F
// code value, when divided into 60, is the number of seconds that the motion takes"). There is no G94 form: a G94
// move that turns a rotary is timed by the control from Settings 34 and 79 (the 4th and 5th axis diameter,
// "which the control will use to determine the angular feedrate"), which the post cannot read, by a rule for
// mixing them with X Y Z that the manual does not give.
function armedForm() {
  var f = optStr("probeArmedMoves", "off");
  if (f !== "off" && f !== "g93") throw new Error("post option probeArmedMoves '" + f + "' is not a form this post writes; expected off or g93 (a G94 F on a move that turns a rotary is timed by the control from Settings 34 and 79, which the post cannot read)");
  return f;
}
function armed() { return probeSection && armedForm() !== "off"; }
// A motion block, written G31 ... M78 when armed: G31 in place of its G0 or G1, a positioning move at probeArmedFeed.
function moveBlock(words) {
  if (!armed()) { block(words); return; }
  var g0 = words.indexOf("G0"), at = g0 >= 0 ? g0 : words.indexOf("G1"), f = [];
  if (g0 >= 0) {
    var v = optInt("probeArmedFeed", 0);
    if (!(v > 0)) throw new Error("probeArmedMoves: a positioning move" + inOp() + " is written G31 at probeArmedFeed (mm/min), which is not stated");
    f = [fw(v)];
  }
  probeArm();
  block(words.slice(0, at).concat(["G31"], words.slice(at + 1), f, ["M78"]));
}
function axisIx(a) { return a === "X" ? 0 : (a === "Y" ? 1 : 2); }
function travelAxis(p) {  // where the target and the nominal trip differ most
  var d = [Math.abs(p.X - p.ExpectX), Math.abs(p.Y - p.ExpectY), Math.abs(p.Z - p.ExpectZ)];
  return d[0] >= d[1] && d[0] >= d[2] ? 0 : (d[1] >= d[2] ? 1 : 2);
}
function minusU(expr, v) {  // expr - v, the sign folded into the operator
  var s = fn(v);  // macro-B text: a constant is not scaled by DPI (#1836)
  if (s === "0") return expr;
  return s.charAt(0) === "-" ? expr + "+" + s.substring(1) : expr + "-" + s;
}
function onProbeMove() {
  if (feedRefused) return;
  startPreamble();
  if (!uprightFor(properties, "probe move")) return;  // #1984: probing is upright (A0 on a 4th axis)
  compRefuse("a probing move");
  var p = properties;
  var f = fw(p.Feed);
  if (f === null) return;
  probeSeat();               // #1028
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  probeArm();
  var mcode = optStr("probeSkipAlarm", "position") === "mcode";
  block(["G31", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), f, mcode ? "M79" : ""]);
  // #5629: the touch ends where the stylus tripped, which only the control knows (anywhere the trip
  // check accepts), so the end stays unknown (block() cleared it): no section links from here, nor from
  // the incremental back-off after it, until an absolute move states a position again.
  planEnd = null;
  if (!mcode) {
    var ai = travelAxis(p);
    var tgt = [p.X - orgX, p.Y - orgY, p.Z - orgZ][ai];
    block(["IF[ABS[" + minusU(skipVar(ai), tgt) + "]LT" + eps() + "]THEN#3000=2(PROBE NO CONTACT)"]);
  }
  if (has(p.Measure) && p.Measure >= 0) {
    var b = probeBase() + 3 * p.Measure, r = optInt("probeResultVar", 190);
    if (b + 2 > 999 || (b <= r + 2 && b + 2 >= r)) throw new Error("probe: touch " + p.Measure + " would keep its trip in #" + b + "-#" + (b + 2) + ", past #999 or over the result variables from #" + r);
    // #8272 (BLOCKER 1): a trip written after a measure-only result was
    // kept must not overwrite a kept pair; the summary would then name a
    // variable another operation wrote over. The kept range is the
    // user's own (probeKeepVars); an empty option keeps nothing, so
    // nothing can be over it.
    var kr = probeKeepRange();
    if (kr && probeResults.length > 0) {
      var keptHi = kr.base + 2 * probeResults.length - 1;
      if (b <= keptHi && b + 2 >= kr.base) throw new Error("probe: touch " + p.Measure + " would keep its trip in #" + b + "-#" + (b + 2) + ", over the kept results in #" + kr.base + "-#" + keptHi);
    }
    block(["#" + b + "=" + skipVar(0)]);
    block(["#" + (b + 1) + "=" + skipVar(1)]);
    block(["#" + (b + 2) + "=" + skipVar(2)]);
  }
}
// A back-off is a plain G1 under probeArmedMoves too: it starts with the stylus still on the face it touched,
// where a G31 ... M78 could meet the skip signal at once.
function onProbeRetreat() {
  if (feedRefused) return;
  var p = properties;
  var f = fw(p.Feed);
  if (f === null) return;
  probeSeat();               // #1028
  var from = planEnd;        // null after a touch (#5629): a back-off from an unknown point ends unknown
  block(["G91", "G1", w("X", p.DeltaX), w("Y", p.DeltaY), w("Z", p.DeltaZ), f]);
  block(["G90"]);
  planEnd = from && [from[0] + (Number(p.DeltaX) || 0), from[1] + (Number(p.DeltaY) || 0), from[2] + (Number(p.DeltaZ) || 0)];
}
// #174. A protected positioning move (the descent to a touch's start,
// the travel between touches, the rise) is the same G31 Feed Until
// Skip, read the other way round (Haas Mill Operator's Manual, as
// above): with no skip signal the block ends at its target and
// #5061-#5063 hold that end point; a trip on the way stops it short, so
// any moving axis whose skip position is not the target alarms (#3000=3,
// distinct from no-contact's 2) - an obstacle where the model has none
// stops the program instead of the stylus being driven into it.
function onProbeGuard() {
  if (feedRefused) return;
  startPreamble();
  if (!uprightFor(properties, "probe move")) return;  // #1984: probing is upright (A0 on a 4th axis)
  compRefuse("a protected probe move");
  var p = properties;
  var f = fw(p.Feed);
  if (f === null) return;
  probeSeat();               // #1028
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  // The probeSkipAlarm option mcode: M78, the control alarms on a trip.
  var mcode = optStr("probeSkipAlarm", "position") === "mcode";
  var to = [p.X, p.Y, p.Z], from = [p.StartX, p.StartY, p.StartZ], org = [orgX, orgY, orgZ];
  var moving = [];
  for (var ai = 0; ai < 3; ai++) {
    if (has(from[ai]) && Math.abs(to[ai] - from[ai]) < 1e-6) continue;  // an axis that holds still
    moving.push(ai);
  }
  // #7041 (as #6755): no axis moves - the tool already stands at the
  // target, so there is nothing to protect. A skip block here would
  // have no check after it; neither is written.
  if (moving.length === 0) {
    note("PROTECTED PROBE MOVE OF NO LENGTH - NOT WRITTEN");
    return;
  }
  probeArm();
  block(["G31", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), f, mcode ? "M78" : ""]);
  planEnd = planAt(p.X, p.Y, p.Z);  // a trip alarms (M78, or the check below), so a run on ends at the target
  if (mcode) return;
  for (var m = 0; m < moving.length; m++) {
    var mi = moving[m];
    block(["IF[ABS[" + minusU(skipVar(mi), to[mi] - org[mi]) + "]GT" + eps() + "]THEN#3000=3(PROBE HIT ON POSITIONING)"]);
  }
}
function onProbeResult() {
  if (feedRefused) return;
  var p = properties;
  var org = [orgX, orgY, orgZ];
  var axes = p.Axes || [];
  var dev = optInt("probeResultVar", 190);  // #190.. (the option) hold each axis's deviation, found - expected
  var setOffset = has(p.SetWorkOffset) && p.SetWorkOffset >= 0;  // #7135: a measure-only result is kept
  var sizes = p.Sizes || [];
  // #8272 (BLOCKER 1): a measure-only result keeps its trip and deviation
  // in the kept range of probeKeepVars (probeKeep). A deviation, a size
  // or a trip variable of this operation that falls in that range is
  // written over before the tolerance test or the summary reads it - a
  // silent wrong answer. Refuse by name, as the touch guard of
  // onProbeMove and the size check below do. An empty probeKeepVars
  // keeps nothing, so nothing can be over it.
  var keeps = probeResults.length + (setOffset ? 0 : axes.length);
  var kr = probeKeepRange();
  if (kr && keeps > 0) {
    var keepHi = kr.base + 2 * Math.min(kr.count, keeps) - 1;
    var resHi = dev + axes.length + sizes.length - 1;
    var maxMeasure = 0;
    for (var mq = 0; mq < axes.length; mq++) {
      var mw = axes[mq].Measures || [];
      for (var mwj = 0; mwj < mw.length; mwj++) if (mw[mwj] > maxMeasure) maxMeasure = mw[mwj];
    }
    for (var msz = 0; msz < sizes.length; msz++) {
      if (sizes[msz].High > maxMeasure) maxMeasure = sizes[msz].High;
      if (sizes[msz].Low > maxMeasure) maxMeasure = sizes[msz].Low;
    }
    if (dev <= keepHi && resHi >= kr.base) throw new Error("probe: the kept results would live in #" + kr.base + "-#" + keepHi + ", over the result variables #" + dev + "-#" + resHi + " of this operation");
    if (probeBase() <= keepHi && probeBase() + 3 * maxMeasure + 2 >= kr.base) throw new Error("probe: the kept results would live in #" + kr.base + "-#" + keepHi + ", over the trip variables #" + probeBase() + "-#" + (probeBase() + 3 * maxMeasure + 2) + " of this operation");
  }
  for (var i = 0; i < axes.length; i++) {
    var a = axes[i];
    var ai = axisIx(a.Axis);
    var sum = [];
    for (var k = 0; k < a.Measures.length; k++) sum.push("#" + (probeBase() + 3 * a.Measures[k] + ai));
    var mean = a.Measures.length > 1 ? "[[" + sum.join("+") + "]/" + a.Measures.length + "]" : sum[0];
    // The sign is folded into the operator so a negative expected value
    // (edge, outside corner) never writes a doubled sign like `--`.
    var ex = a.Expected - org[ai];
    var op = ex < 0 ? "+" : "-";
    block(["#" + (dev + i) + "=" + mean + op + fn(Math.abs(ex))]);
    if (!setOffset) probeKeep(a.Axis, mean, dev + i, ex, p.Tolerance);  // #7135
    block(["IF[ABS[#" + (dev + i) + "]GT" + fn(p.Tolerance) + "]THEN#3000=1(PROBE " + a.Axis + " OUT OF TOLERANCE)"]);
  }
  // #6669 (as #6143 in tormach.cps): a bore or a boss also keeps its
  // diameter error on each axis that two opposite touches measure, in the
  // next variables after the deviations (#192, #193 at the default): the
  // trip span (High - Low) minus the nominal span, in the program's unit.
  // Kept only: no tolerance test, no offset write, and no report (#3000 and
  // #3006 stop). The touch guard of onProbeMove covers three result
  // variables only, so a size variable is checked here: a common variable
  // (#100-#199, #500-#999) that is not one of the trips it reads.
  var sizeVar = [];
  for (var s = 0; s < sizes.length; s++) {
    var sv = dev + axes.length + s;
    var bad = sv > 999 || (sv > 199 && sv < 500);
    for (var q = 0; q < sizes.length; q++) {
      var tb = [probeBase() + 3 * sizes[q].High, probeBase() + 3 * sizes[q].Low];
      for (var e = 0; e < 2; e++) if (sv >= tb[e] && sv <= tb[e] + 2) bad = true;
    }
    if (bad) {
      throw new Error("probe: the " + sizes[s].Axis + " diameter error would be kept in #" + sv + ", outside #100-#199 / #500-#999 or over a trip variable it reads");
    }
    sizeVar.push("#" + sv);
  }
  for (var s2 = 0; s2 < sizes.length; s2++) {
    var z = sizes[s2];
    var zi = axisIx(z.Axis);
    var hi = probeBase() + 3 * z.High + zi, lo = probeBase() + 3 * z.Low + zi;
    block([sizeVar[s2] + "=" + minusU("[#" + hi + "-#" + lo + "]", z.Span)]);
  }
  if (setOffset) {
    // #1979: a Set writes G54..G59 only (G10 L2 P1..P6). Measured in a G154
    // offset it would overwrite a G54..G59 offset - perhaps another fixture's
    // zero - while the program goes on cutting in the uncorrected G154 offset,
    // so it is refused by name. Report and stop (no G10) posts in G154.
    if (wcsIndex > 6) {
      throw new Error("probe" + (coolantOp ? " operation " + clean(coolantOp) : "") + ": this setup measures in G154 P" + (wcsIndex - 6) + ", but a probe Set writes only G54-G59 (G10 L2), " +
        "which would move G" + (54 + Number(p.SetWorkOffset)) + " and leave G154 P" + (wcsIndex - 6) + " uncorrected; " +
        "writing a G154 offset (G10 L20) is not built - set the probe to report and stop (measure only), or use a setup in G54-G59");
    }
    var act = 5221 + 20 * (wcsIndex - 1);  // the measured offset's own register (G54..G59)
    var words = ["G10", "L2", "P" + (Number(p.SetWorkOffset) + 1)];
    for (var j = 0; j < axes.length; j++) {
      var aj = axisIx(axes[j].Axis);
      words.push(axes[j].Axis + "[#" + (act + aj) + "+#" + (dev + j) + "]");
    }
    block(words);
  } else if (sizes.length > 0) {
    // #6669: the stop names the diameter errors too, in 26 characters.
    block(["#3006=1(CHECK #" + dev + ".. DIA " + sizeVar.join(" ") + ")"]);
  } else {
    block(["#3006=1(CHECK PROBE RESULT #" + dev + "..)"]);
  }
}

// ------------------------------------------------------ probe summary
// #7135: the #7108 summary of a measure-only program, ported to this
// family. This control has no non-stopping display channel: the summary
// is program text, comment lines before the end word, in the #7108 line
// format. A comment shows its text as written - the control substitutes
// no #n value into one - so MEAS and DEV name the variables that hold the
// values, and the operator reads them on the macro variable screen.
// #8272 (BLOCKER 2): the post writes no PASS word. The program text
// cannot see the measured values, and after a restart the operator can
// reset an alarm and start at the next operation: the program then
// reaches the end word with kept values this run did not write. The
// line states the nominal and the limit; the operator compares them
// with the kept value. The summary says when a kept value can be old.
// #8272 (BLOCKER 1): the kept range is the user's own choice. The
// fixed #500 base of the first version wrote over the probe
// calibration variables with no ask and no warning: the Renishaw
// Inspection Plus package keeps its stylus ball radius and X, Y
// offsets in #500-#503 (data sheet 7849, TE415), and the Haas manual
// (H-2000-6222) reserves #500-#519, lists #540-#555 as purchased
// device variables and gives #556-#599 to probe use, so probeKeepVars
// refuses a range that touches #500-#599. probeKeepVars
// ("first,count") names the range; empty (the default) keeps no
// values and the summary names no variable. The header names the
// range, and a range that does not fit is refused by name.
var probeResults = [];     // the kept measure-only results, in order
var probeDropped = 0;      // results past the kept count
var probeKeepRangeCache;   // undefined: not parsed yet; null: the option is empty; else {base, count}
// Parses the probeKeepVars option once. Refuses by name a range this
// post must not keep results in: not two whole numbers, a count below
// 1, a base below #200 (#100-#199 hold the trips and the deviations of
// the probe code), a range past #999, or a range that touches the
// #500-#599 the Haas manual gives to reserved, purchased-device and
// probe variables.
function probeKeepRange() {
  if (probeKeepRangeCache !== undefined) return probeKeepRangeCache;
  var s = optStr("probeKeepVars", "").trim();
  if (s === "") { probeKeepRangeCache = null; return null; }
  var parts = s.split(",");
  var base = parts.length === 2 ? Number(parts[0]) : NaN;
  var count = parts.length === 2 ? Number(parts[1]) : NaN;
  if (parts.length !== 2 || !isFinite(base) || base !== Math.floor(base) || !isFinite(count) || count !== Math.floor(count)) {
    throw new Error("probe: probeKeepVars '" + s + "' is not 'first,count' - two whole numbers, for example '600,20'");
  }
  if (count < 1) throw new Error("probe: probeKeepVars '" + s + "' asks for " + count + " kept results - the count is 1 or more");
  if (base < 200) throw new Error("probe: probeKeepVars '" + s + "' would keep results from #" + base + " - #100-#199 hold the trips and the deviations of the probe code; the kept range starts at #200 or above");
  if (base + 2 * count - 1 > 999) throw new Error("probe: probeKeepVars '" + s + "' would keep results past #999");
  // The Haas manual (H-2000-6222) reserves #500-#519, lists #540-#555
  // as purchased device variables and gives #556-#599 to probe use:
  // the kept range stays clear of #500-#599.
  if (base <= 599 && base + 2 * count - 1 >= 500) throw new Error("probe: probeKeepVars '" + s + "' would keep results in #500-#599 - the Haas manual (H-2000-6222) reserves #500-#519, lists #540-#555 as purchased device variables and gives #556-#599 to probe use; the kept range stays clear of #500-#599");
  probeKeepRangeCache = { base: base, count: count };
  return probeKeepRangeCache;
}
// Keeps one measure-only result. With a kept range it holds its
// measured trip (the mean of its touches, section WCS, program unit)
// and its deviation (#devVar) in the next pair; a result past the
// count is dropped, and the summary says how many. With an empty
// option the program writes no value and the summary names no
// variable. The operation name goes through clean() first, so no name
// can end the summary comment early and post stray G-code (#8272).
function probeKeep(axis, mean, devVar, nominal, tol) {
  var kr = probeKeepRange();
  if (kr && probeResults.length >= kr.count) { probeDropped += 1; return; }
  var m = kr ? kr.base + 2 * probeResults.length : -1;
  if (kr) {
    block(["#" + m + "=" + mean]);
    block(["#" + (m + 1) + "=#" + devVar]);
  }
  probeResults.push({ op: clean(coolantOp).replace(/#/g, "").replace(/\s+/g, " ").trim() || "PROBE", axis: axis, nom: fu(nominal), tol: fu(tol), m: m });
}
// Writes the summary before the end word, when the program kept any
// result: the #7108 lines with the limit in place of a verdict, then
// the kept-count statement, then the statement that this family writes
// no results to a file (no documented external-output word form, #7135).
function probeSummary() {
  if (probeResults.length === 0) return;
  var kr = probeKeepRange();
  note("SUMMARY OF " + probeResults.length + " PROBE RESULT" + (probeResults.length === 1 ? "" : "S") + " - " + (inch ? "IN" : "MM"));
  for (var r = 0; r < probeResults.length; r++) {
    var k = probeResults[r];
    note("R" + (r + 1) + " " + k.op + " " + k.axis + " NOM " + k.nom + (kr ? " MEAS #" + k.m + " DEV #" + (k.m + 1) : "") + " LIMIT " + k.tol);
  }
  if (kr && probeDropped > 0) note("SUMMARY HOLDS " + kr.count + " RESULTS - " + probeDropped + " WERE NOT KEPT");
  if (kr) note("A KEPT VALUE CAN BE OLD AFTER A RESTART");
  note("RESULTS ARE NOT WRITTEN TO A FILE ON THIS CONTROL");
}

// ------------------------------------------------------------ footer
// #2189: on Haas, G20 / G21 verifies Setting 9 and alarms on mismatch,
// so switching units at program end is unsafe; note the ask once.
function noteEndUnits() {
  var want = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : undefined;
  if ((want === "inch" && !inch) || (want === "mm" && inch)) {
    note("END UNITS NOT WRITTEN - HAAS G20/G21 ALARMS AGAINST SETTING 9");
  }
}
function onClose() {
  probeDisarm();             // #5592: a stream that ends with no ENDSECTION still gets its probe off block
  endPreamble();
  // #504: a trip home with nothing written after it (a trailing Go
  // home) already is the program-end home - written once, not twice.
  var homed = linesWritten() === homedAt;
  probeDisarm();             // probeArmedMoves keeps the probe on to here
  if (!homed) {
    retractHome(true);
  }
  noteEndUnits();
  writeEndProgramLines();
  probeSummary();  // #7135: the kept measure-only results, before the end word
  block(["M30"]);
  writeln("%");
}
