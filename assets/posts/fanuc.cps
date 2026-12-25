// Fanuc 3X milling post - the first .cps we ship. Provenance: the
// G-dialect from public RS-274/ISO 6983 documentation; the hook
// contract from Autodesk's published post docs (behavior only) per
// this repo's Clean-Room Protocol. No vendor script text; original
// work. A .cps is plain JS: the manifest is assignments and the
// helpers below are local - the script needs only writeln/write and
// the properties object from any host (our engine publishes more,
// the reference base less; this text runs on either unchanged).
description = "Fanuc (3-axis mill, G73/G76/G81/G82/G83/G84/G86/G89, G2/G3, G99)";
vendor = "CamCraft (independent, unaffiliated)";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1; // reference contract: integer feature mask (bit 1 = milling)
coolantModes = true; // reads PARAM Coolant (#112/#150): the engine refuses non-Flood ops for a post without it
afterModes = true; // reads PARAM AfterOperation (#110): the engine refuses a stop or home ask for a post without it
axisInversion = true; // verified on the engine's mirrored stream for an inverted X/Y (#374): goldens + equivalence test
probeAxisInversion = true; // probing blocks verified on the mirrored stream (#392): macro interpreter on a simulated inverted machine
workOffsetIndex = true; // reads PARAM WorkOffset as the 1-based offset number (#931)
workOffsetMax = 6;      // G54..G59; G54.1 P extended offsets are an option not verified here (#931)
tapChipBreak = true; // #3482: writes a tap's peck as Q on G84 after M29 S (peck rigid tapping, B-64604EN-2); without the rigidTapM29 option the peck is refused by name
millSpindleReverse = true; // reads PARAM MillSpindle (#988): M4 for a left-hand-cut mill; the engine refuses a reverse mill spindle for a post without it
fineBoring = true;         // #2886: writes G76 with Q only along the machine's stated spindle.fine_bore_shift (the direction parameter No. 5101 sets); any other shift is refused
wcsRotation = true;        // #760: writes G68 X0. Y0. R / G69 in Control mode from PARAM WcsYaw & WcsRotationMode
uprightReturn = true;      // #3477: uprightAfterTilt() retracts (G28 Z or G53 Z) and writes the rotaries to zero at each section after a tilted section (#3466); pinned by upright_after_tilt.rs
programUnits = "mm inch"; // #902: writes the document's unit (postOptions.Units), G21 / G20
endUnits = "G20 G21";     // #2189: switches end units before M30 when asked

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
  // #2769: off by default - a control without Manual Guide i can alarm on G1902.
  manualGuideBlank: { type: "boolean", title: "Manual Guide i blank (G1902 / G1900)", group: "Header & comments", description: "Write the setup's stock as a Manual Guide i blank block before the first operation - only for a control with Manual Guide i. Series 30i background simulation ignores G20/G21; confirm the control unit setting", default: false },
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
  useRadiusArcs: { type: "boolean", title: "Use radius (R) arcs", group: "Cycles & arcs", description: "Write R word instead of I/J/K arc centers", default: false },
  // #2603: off by default - a control with parameter 5200 bit 0 set taps rigid on G84 alone.
  rigidTapM29: { type: "boolean", title: "Rigid tap M29 before G84", group: "Cycles & arcs", description: "Write M29 S<rpm> before each G84 cycle group - for a control that taps rigid only after M29", default: false },
  // #2603: per-operation AI contour control, as a 31i-A5 owner writes it.
  aiContourControl: { type: "boolean", title: "AI contour control (G05.1)", group: "Smoothing", description: "Write G05.1 Q1 R<level> at each operation start and G05.1 Q0 at its end - needs the control's AI contour control option", default: false },
  aiContourLevel: { type: "integer", title: "AI contour control level", group: "Smoothing", description: "The R word of G05.1 Q1 (machining condition level 1-10)", min: 1, max: 10, default: 5 },
  // #7522: a control that takes the length and radius of the mounted tool
  // (the examples of the Milling Machine Simulator 2 five-axis mill show
  // G43, G43.4 and G41/G42 with no H or D word).
  toolOffsetWords: {
    type: "enum",
    title: "Tool offset words",
    group: "Behavior",
    description: "Register: G43/G43.4 H and G41/G42 D name the tool's offset register. Mounted tool: no H or D word - the control uses the length and radius of the mounted tool, and wear compensation is refused",
    choices: [
      { id: "register", title: "H and D registers (tool number)" },
      { id: "mounted", title: "Mounted tool (no H or D word)" },
    ],
    default: "register",
  },
  programStartLines: { type: "string", title: "Program start lines", group: "Header & comments", description: "Custom G/M lines written verbatim after the program header (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
  programEndLines: { type: "string", title: "Program end lines", group: "Header & comments", description: "Custom G/M lines written verbatim before program end (only M codes, G4 dwell, N, P/Q/L arguments and comments pass; a comment that starts with py, rpy, logopen, logappend, probeopen or 'abort,' and each other word are refused)", default: "" },
  // #8272 (BLOCKER 1): the kept results live in variables the user names.
  // The fixed #500 base of the first version wrote over the probe
  // calibration variables of the usual Renishaw package with no ask and
  // no warning (#500-#503 hold the stylus ball radius and the X, Y
  // offsets, Renishaw data sheet 7849 and TE415).
  probeKeepVars: { type: "string", title: "Kept result variables", group: "Probing", description: "The first variable and the count of the kept measure-only results, as 'first,count' (for example '600,20'): each result holds its measured trip and its deviation in one pair, and the summary names the pairs. Empty: the program keeps no result values and the summary names no variable", default: "" },
};

// #1388: optional explanations; conservative house budgets, not control maxima.
explains = "paren";
commentMax = 60;
explainBlockMax = 80;

// Determinism law: no timestamps, no randomness - the same stream
// always posts to the same text (golden files depend on it).

// ---------------------------------------------------------------- state
var wcsWord = "G54";       // from the WorkOffset PARAM
var wcsIndex = 1;          // the offset number wcsWord writes (#931)
var sRpm = 0;              // S/M3 waits for the section: the stream
var spindleWait = false;   // order is PARAMs, TOOL, SECTION
var spinRev = false;       // PARAM MillSpindle reverse (#988): this section's spindle runs M4
var toolWait = false;      // T../M6 and G43 wait the same way
var tNo = 0;
var inCycle = false;       // a cycle group is open; its chain is suppressed
var cycleSig = "";         // g|Z|R|Q of the open group (modal X Y holes)
var cycX = 0, cycY = 0, cycR = 0; // the open group's hole XY and R plane (world, #994)
var seatKnown = false;     // #994: this section moved, so the stream's Start is where the tool is
var hopZ = null;           // #1028: the section's RetractPlane (its hop), null when unstated
var coolant = "";          // the M-code this program started, if any
var coolantAsk = "flood";  // the section's PARAM Coolant (#112), flood when unstated
var afterAsk = "";         // the section's PARAM AfterOperation (#110), none when unstated
var setupNext = "";        // the section's PARAM SetupChange (#1532): the setup the program changes to after it
var homedAt = -1;          // linesWritten() just after a trip home (#504): onClose skips its own home when nothing followed
var coolantOp = "";        // the section's OperationName, for refusals (#150)
var sectionOpen = false;   // preamble written (a legacy .cl carries no SECTION)
var smoothTol = 0;          // #616: the section's PARAM Smoothing, mm (0: none asked)
var smoothMode = "";        // #616: "finish" or "rough"
var smoothActive = false;   // #616: this section wrote its smoothing words
var tcpmOn = false;        // G43.4 armed (stage D RTCP): re-armed at tool change
var tcpmLeft = false;      // #4348: the last section ended with G43.4 still active (no G49 written since)
var lastA = 0, lastB = 0, lastC = 0; // angle words the last block commanded (deg)
var tiltRefused = false;   // a refusal the gate counts once, not per line
var rotAt = { A: null, B: null, C: null }; // #885: the angles the control holds (null: not known) - never reset, a G49 turns nothing
var compG = "";            // G41/G42/G40 pending for the next straight block (M13.11)
var compD = "";            // the D word riding the engage block
var compOn = false;        // compensation is engaged (G41/G42 written, no G40 yet)
var wearNoted = false;     // the wear-register comment was written this section (#38)
var orgX = 0, orgY = 0, orgZ = 0; // the WCS slot origin (OriginX/Y/Z PARAMs):
// the stream speaks world coordinates; the machine measures its program
// from the work offset. A legacy .cl carries no PARAMs, so these stay 0.
var wcsYaw = 0;            // #760: Z rotation (deg) for Control mode (G68)
var wcsRotMode = "";       // #760: "control" | "bake" | ""
var wcsFlip = "";          // #1649: the flipped WCS axes ("X", "Y", "XY") - the engine mirrored the section
var wcsRotActive = false;  // #760: G68 is currently engaged in this section

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function pad2(n) { n = Math.round(Number(n) || 0); return n < 10 ? "0" + n : String(n); }
// #902: the program's unit is the document's (postOptions.Units, "mm"
// or "inch"; absent = mm), never the machine file's. The stream speaks
// mm and mm/min: an inch program writes every length / 25.4 at four
// decimals and every feed in in/min at two; angles, seconds and rpm
// carry no length and are written as they come.
var inch = false;
function trimNum(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
// #1836: a length or angle word always carries its decimal point (`Z14.`,
// never `Z14`). Fanuc parameter 3401 bit 0 (DPI, Series 0i parameter
// manual) decides how the control reads a word with no point: DPI=0 reads
// it in least increments (Z14 is 0.014 mm under IS-B), DPI=1 in mm or
// inch. With the point, both settings read the same value.
function pt(s) { return s.indexOf(".") >= 0 ? s : s + "."; }
function fn(v) {  // a length as text (comments): mm at three decimals, or inch at four
  if (!has(v)) return "0";
  return trimNum(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3));
}
function fu(v) { return pt(fn(v)); }  // a length word, with its point
function fa(v) {  // an angle (degrees) at three decimals, with its point
  return pt(has(v) ? trimNum(Number(v).toFixed(3)) : "0");
}
// #377: `expr - v` as a macro-B expression with v's sign folded into the
// operator, so a negative v never writes a doubled sign (`#100--15`).
// Macro B's arithmetic form is `#i=#j-#k` / `#i=#j+#k` (Fanuc custom
// macro B, published operator documentation); a value that formats to 0
// (including -0 and anything under half a micron) adds no term.
function minusU(expr, v) {
  var s = fn(v);  // macro-B text: a constant is not scaled by DPI (#1836)
  if (s === "0") return expr;
  return s.charAt(0) === "-" ? expr + "+" + s.substring(1) : expr + "-" + s;
}
function ff(v) {  // a feed: whole mm/min, or in/min at two decimals
  if (!(has(v) && v > 0)) return "0";
  // #3690: a whole inch F without a point can use 0.01 in/min units.
  // FANUC B-64604EN-2/01, section 5.2.1, Unit of F command.
  return pt(inch ? trimNum((v / 25.4).toFixed(2)) : String(Math.round(v)));
}
function ni(v) { return has(v) ? String(Math.round(v)) : "0"; } // integer word (rpm)
function eps() { return inch ? "0.0001" : "0.001"; } // one output step, the probe checks' band
function w(letter, v) { return has(v) ? letter + fu(v) : ""; }
function fw(v) { return has(v) ? "F" + ff(v) : ""; }
// #3699: a tap feed is pitch x rpm, kept at 0.001 mm/min by the stream, and
// the control cuts the pitch F / S. G84 writes the feed at three mm or four
// inch decimals, with its point; a tap whose written F and S do not hold
// the pitch to 0.01 percent is refused by name.
function tapFeed(v) { return pt(fn(v)); }
function tapPitchHolds(feed) {
  var speed = Math.round(sRpm);
  var written = Number(fn(feed)) * (inch ? 25.4 : 1);
  var want = sRpm > 0 ? feed / sRpm : 0;
  var got = speed > 0 ? written / speed : 0;
  if (!(want > 0 && Math.abs(got - want) / want <= 1e-4)) {
    msg("canned cycle G84 (tap)" + (coolantOp ? " in operation " + coolantOp : "") + " feed " + feed + " mm/min at " + sRpm +
      " rpm posts as F" + tapFeed(feed) + " S" + speed + " - refused: the written pitch differs by more than 0.01 percent");
    return false;
  }
  return true;
}
function wa(letter, v) { return has(v) ? letter + fa(v) : ""; } // an angle word
var seqNum = 0;
var seqNextForce = false;
var secStarted = 0;
var safeRetractRefused = false;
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
    var sep = !commentOnly && !optBool("separateWordsWithSpace", true) ? "" : " ";
    var body = a.join(sep);
    var c = explain(a);
    var prefix = "";
    if (!commentOnly) {
      var mode = optStr("showSequenceNumbers", "off");
      if (mode === "every-block" || ((mode === "tool-change" || mode === "op-start") && seqNextForce)) {
        prefix = nextSeq() + " ";
        seqNextForce = false;
      }
    }
    if (!commentOnly) spendG43(a);  // #6320
    var line = prefix + body;
    // Omit an explanation that does not fit; never cut executable words.
    if (c && line.length + 1 + c.length <= explainBlockMax) line += " " + c;
    writeln(line);
  }
}
function writeHeaderExtras() {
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
  if (optStr("safeRetract", "G28") === "G53") {
    if (typeof machine === "undefined" || !has(machine.safeRetractZ)) {
      if (!safeRetractRefused) {
        safeRetractRefused = true;
        msg("safeRetract G53 requires machine.safeRetractZ in the machine definition - refusing to guess Z0");
      }
      return;
    }
    block(["G53", "G00", w("Z", machine.safeRetractZ)]);
    zUp = true;
    return;
  }
  block(["G91", "G28", "Z0"]);
  if (xyToo) block(["G28", "X0", "Y0"]);
  zUp = true;
}
// #4341: Z stands at its safe retract height (a Go home or a setup-change
// lift); the next preamble opens the section and clears it. tcpmLeft
// (declared with the TCPM state, #4348) also tells the next preamble
// that the section that ended left G43.4 armed (its G49 cancels it).
var zUp = false;
// #4341: a later section's preamble cancels the length offset (G49) and
// changes the tool. A FANUC G49 block with no axis word can move Z by the
// offset, so Z goes up by the safeRetract method first, unless a Go home
// or a setup change already lifted it. A reference return under TCPM is
// one many controls alarm on, so a G43.4 left armed is cancelled first,
// as Go home does.
function retractBeforeChange() {
  if (secStarted > 0 && !zUp) {
    if (tcpmLeft) block(["G49"]);
    retractHome(false);
  }
  tcpmLeft = false;
}
function xyz(p) { return [wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ)]; }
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
function spindleStopped(what) {  // true: refused, nothing is posted
  if (spindleOn || probeSection) return false;
  if (!spindleRefused) {
    spindleRefused = true;
    msg(what + " with the spindle stopped - no spindle start (S.. M3) precedes it; state the operation's spindle speed");
  }
  return true;
}

// RTCP output (stage D). A tilted record locates the TOOL TIP in the
// work offset while the machine turns - G43.4 delegates the kinematics
// to the controller, so the post never does pivot math; it arms the
// mode, voices the commanded angles modally, and refuses by name
// (counted warning, gate-blocked) wherever it cannot honor one. Law:
// a tilted record states all three angles (the stream's parser zeros
// unstated letters), so the presence of A decides; angle memory
// resets with the arm, so re-arming always commands every stated
// rotary's word (#997: a letter with no rotary takes none).
// A prismatic record never touches the mode - the tilt stays modal.
function statesRotary(letter) {  // does the machine state a rotary of this name?
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [];
  for (var j = 0; j < rs.length; j++) {
    if (String(rs[j].name || "").toUpperCase() === letter) return true;
  }
  return false;
}
function missingLetter(p) {  // the first turning letter no rotary is named for, else ""
  var ls = ["A", "B", "C"];
  for (var i = 0; i < ls.length; i++) {
    var v = p[ls[i]];
    if (!has(v) || Math.abs(v) <= 1e-9) continue;
    if (!statesRotary(ls[i])) return ls[i];
  }
  return "";
}
// #997: the angle words name only the rotaries the machine states. The
// stream zeros an unstated letter, and missingLetter has refused one
// that turns, so a letter with no rotary here is a stated zero - a word
// for it (C0 on an A/B head) is an address the control has no axis for.
function angleWord(letter, v) {  // degrees: never the document unit
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [];
  for (var j = 0; j < rs.length; j++) {
    if (String(rs[j].name || "").toUpperCase() === letter) {
      // #4436: the table turns opposite to the tool-relative angle.
      return wa(letter, rs[j].signConvention === "table_rh" ? -v : v);
    }
  }
  return "";
}
// #797 review: the machine check judges a lone rotary about X by the
// angle the table must hold, signed by its stated direction - a [-1,0,0]
// table holds the negated angle (`judge.rs` `x_rotary_problem`). This
// dialect applies the sign convention but not a reversed axis direction,
// so on such a table the check's number and the posted one would differ: the
// pose it passed against the travel is not the word this post writes.
// Refused by name rather than posted outside the judged travel. A0 is
// the same word on either sign, so an upright A0 still posts.
function reversedLoneXRotary() {  // the rotary's name, else ""
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [];
  if (rs.length !== 1) return "";
  var d = rs[0].direction;
  if (!d || d.length !== 3 || !has(d[0]) || !has(d[1]) || !has(d[2])) return "";
  var n2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
  if (!(n2 > 0) || d[0] * d[0] < 0.998 * n2 || d[0] > 0) return "";
  return String(rs[0].name || "A").toUpperCase();
}
// #7522: toolOffsetWords "mounted" - the control takes the length and the
// radius of the tool in the spindle, so G43 / G43.4 carry no H and G41 /
// G42 no D. "register" (the default) keeps H and D = the tool number.
function mountedOffsets() { return optStr("toolOffsetWords", "register") === "mounted"; }
function hWord() { return mountedOffsets() ? "" : "H" + pad2(tNo); }
function tilt(p, cutting) {  // words to append, [] if none, null if refused
  if (!has(p.A)) return [];
  if (typeof machine === "undefined" || machine.rtcp !== true) {
    if (!tiltRefused) { tiltRefused = true; msg("tilted move on a machine without a tilting rotary"); }
    return null;
  }
  if (inCycle) { msg("tilted move inside a canned-cycle group"); return null; }
  // #797: the words go out as the stream's letters, so a letter that
  // turns needs a rotary of that name. The machine check reads a 4th-axis
  // table's pose through the tool axis (A0 B180 is its A180), which this
  // dialect does not re-express - so the refusal by letter lives here too.
  var lost = missingLetter(p);
  if (lost) {
    if (!tiltRefused) { tiltRefused = true; msg("tilted move commands " + lost + " - the machine states no " + lost + " rotary"); }
    return null;
  }
  var rev = reversedLoneXRotary();
  if (rev && Math.abs(p.A) > 1e-9) {
    if (!tiltRefused) { tiltRefused = true; msg("tilted move on rotary " + rev + ", stated along -X - this dialect does not reverse its angle for the stated axis direction, so it would leave the travel the machine check judged"); }
    return null;
  }
  // #4417: the words are the joint angles of the machine's own nest
  // (prelude chainAngles), which the machine check judges - on a chain
  // whose outer rotary is A they differ from the pose letters. The
  // record takes them, so the feed cap and the held angles read them too.
  // The joints follow the held ones; a word outside the travel and a cut
  // with no continuous branch throw, by name (the prelude).
  if (!p.jointAngles) {
    var j = chainAngles(p, cutting === true);
    if (j === null) {
      if (!tiltRefused) { tiltRefused = true; msg(tiltChainWhy); }
      return null;
    }
    p.A = j.A; p.B = j.B; p.C = j.C; p.jointAngles = true;
  }
  if (!tcpmOn) {
    // #3321: the TCPM arm is not commanded under AI contour control -
    // G05.1 Q0 first, then Q1 again so the leaned cut keeps AICC.
    var aicc = smoothActive;   // only aiccOn() sets it
    if (aicc) aiccOff();
    block(["G43.4", hWord()]);
    if (aicc) aiccOn();
    tcpmOn = true;
    g43Z = null;               // #6320: a new frame - the traverse states its height in it
    lastA = p.A; lastB = p.B; lastC = p.C;
    return [angleWord("A", p.A), angleWord("B", p.B), angleWord("C", p.C)];
  }
  var words = [];
  if (p.A !== lastA) { words.push(angleWord("A", p.A)); lastA = p.A; }
  if (p.B !== lastB) { words.push(angleWord("B", p.B)); lastB = p.B; }
  if (p.C !== lastC) { words.push(angleWord("C", p.C)); lastC = p.C; }
  return words;
}

// Cutter radius compensation in the control (M13.11, RS-274 / ISO
// 6983 G41 left / G42 right / G40 cancel). The stream's COMP record
// says which side and the radius the register holds; the NEXT motion
// record is the engage (or cancel) block - the generator's law makes
// it a straight lead at least a radius long, so the control builds
// (or withdraws) the offset over it. The D word is the tool's offset
// register: the tool library states none, so it is the tool number,
// the same slot the H word reads. A comp word that would land on a
// rapid or an arc is refused by name (counted, gate-blocked) - never
// written where the control would misread it. Wear compensation (#38,
// properties.CompensationType "wear") writes the same words over the
// cutter-centre path: the register must hold only the wear delta, so
// the section says so once, in a comment the operator reads.
function onRadiusCompensation(side) {
  var s = String(side || properties.Compensation || "off");
  if (s === "off") {
    compG = compOn ? "G40" : "";
    compD = "";
    compOn = false;
    return;
  }
  if (inCycle) { msg("cutter compensation inside a canned-cycle group"); return; }
  // #7522: the mounted tool's radius is the whole radius, so a register
  // that must hold only the wear delta has no place to go.
  if (mountedOffsets() && properties.CompensationType === "wear") {
    msg("wear compensation with toolOffsetWords 'mounted' - the control applies the mounted tool's full radius to the cutter-centre path; use control compensation or none");
    return;
  }
  compG = (s === "left") ? "G41" : "G42";
  compD = mountedOffsets() ? "" : "D" + pad2(tNo);
  compOn = true;
  if (properties.CompensationType === "wear" && !wearNoted) {
    block(["(WEAR COMP - " + compD + " HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS)"]);
    wearNoted = true;
  }
}
function compRefuse(what) {
  if (compG) {
    msg("cutter compensation must engage or cancel on a straight G01 move, not " + what);
    compG = ""; compD = ""; compOn = false;
  }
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
  return Math.round(Number(n) || 1);
}
function progNumbered() { return typeof program !== "undefined" && program.numbered === true; }
function progComment() { return clean(typeof program !== "undefined" ? program.comment : ""); }
// The program's O-word (#111, #258). FANUC's published
// operator's manuals (Series 0i-F, "program number") give a program
// number of O0001-O9999, four digits (the 8-digit program number is
// an option this post does not assume).
// A number outside the range is refused by name, never clamped onto
// another program's number.
function oWord() {
  var n = progNo();
  if (n < 1 || n > 9999) throw new Error("program number " + n + " is outside O0001-O9999, the control's program numbers");
  var t = String(n);
  while (t.length < 4) t = "0" + t;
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
  note(joinDash(["T" + pad2(tNo) + (toolName ? " " + toolName : ""), desc.join(" ")]));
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
// G21 mm; the family's published manual puts G20 / G21 in a block of
// its own at the program's start). #902: the unit is the document's.
function unitBlock() {
  block([inch ? "G20" : "G21"]);
}

// #2769: the setup's stock as a Manual Guide i blank block, on the user's
// ask (manualGuideBlank). Fanuc's public MANUAL GUIDE i operator's manual
// (B-63874EN), behaviour only: G1902 B D H is the block's X / Y / Z size
// and I J K the work origin's X / Y / Z distance from the block's minimum
// corner; G1900 D L K is a round bar along Z (diameter, length, the work
// positive-Z end face's distance from the work origin) with its axis on the work
// origin. Written once, after G20 / G21 and before the first operation's
// G90 / G54 and tool change. A stock no block describes (PARAM StockShape)
// gets a comment that says why, never a block that draws another blank.
// #3364: so does a first operation that turns a rotary - the block states
// no work plane (programFirstSectionTilted, set by the engine).
// An inverted Z never reaches here: the engine refuses it.
var mgiDone = false;
function mgiNum(v) { return has(v) ? Number(v) : NaN; }
function manualGuideBlank() {
  if (mgiDone || !optBool("manualGuideBlank", false)) return;
  mgiDone = true;
  var p = typeof properties !== "undefined" ? properties : {};
  var shape = String(p.StockShape || "");
  var lo = [mgiNum(p.StockXYLeft), mgiNum(p.StockXYFront), mgiNum(p.StockShapeBottom)];
  var hi = [mgiNum(p.StockXYRight), mgiNum(p.StockXYBack), mgiNum(p.StockZTop)];
  var dia = mgiNum(p.StockShapeDiameter);
  var why = { "": "NO STOCK SHAPE STATED", "from-model": "STOCK FROM A MODEL",
    "from-previous": "STOCK FROM THE SETUP BEFORE", rotated: "STOCK OFF THE MACHINE AXES",
    "cylinder-x": "BAR ALONG X - NOT SUPPORTED YET", "cylinder-y": "BAR ALONG Y" }[shape] || "";
  if (!why && shape !== "box" && shape !== "cylinder-z") why = "UNKNOWN STOCK SHAPE " + clean(shape).toUpperCase();
  for (var i = 0; i < 3 && !why; i++) {
    if (!(isFinite(lo[i]) && isFinite(hi[i]))) why = "STOCK BOUNDS NOT STATED";
    else if (!(hi[i] - lo[i] > 0)) why = "STOCK HAS NO SIZE";
  }
  if (!why && has(wcsYaw) && Math.abs(wcsYaw) > 1e-6) why = "WCS ROTATED ABOUT Z";
  if (!why && typeof programFirstSectionTilted !== "undefined" && programFirstSectionTilted) {
    why = "FIRST OPERATION TURNS A ROTARY AXIS";
  }
  if (!why && shape === "cylinder-z") {
    if (!(dia > 0)) why = "BAR DIAMETER NOT STATED";
    else if (!(hi[2] - orgZ >= 0)) why = "BAR END FACE BELOW THE WORK ORIGIN";
    else if (Math.abs((lo[0] + hi[0]) / 2 - orgX) > 0.001 || Math.abs((lo[1] + hi[1]) / 2 - orgY) > 0.001) {
      why = "BAR AXIS NOT ON THE WORK ORIGIN";
    }
  }
  if (why) { note("NO BLANK BLOCK - " + why); return; }
  if (shape === "box") {
    block(["G1902", "B" + fu(hi[0] - lo[0]), "D" + fu(hi[1] - lo[1]), "H" + fu(hi[2] - lo[2]),
      "I" + fu(orgX - lo[0]), "J" + fu(orgY - lo[1]), "K" + fu(orgZ - lo[2])]);
  } else {
    block(["G1900", "D" + fu(dia), "L" + fu(hi[2] - lo[2]), "K" + fu(hi[2] - orgZ)]);
  }
}

function onOpen() {
  inch = typeof postOptions !== "undefined" && postOptions.Units === "inch";
  var nm = (typeof machine !== "undefined" && machine.name) || "CAMCRAFT";
  writeln("%");
  // #594: the machine name is user text - cleaned like every other
  // comment text, so `Tormach 770MX (ML)` never nests.
  rawBlock([oWord(), "(" + (progComment() || clean(nm) || "CAMCRAFT") + ")"]);
  writeHeaderExtras();
  invertedNotes();
  unitBlock();
  writeStartProgramLines();
}

// #931: PARAM WorkOffset arrives as the 1-based offset number (the engine
// refuses one above workOffsetMax by setup name); the word is ours to write.
function workOffsetName(n) {  // offset n -> this control's word; "" when it has none
  return n >= 1 && n <= 6 && n === Math.floor(n) ? "G" + (53 + n) : "";
}
function offsetWord(value) {
  var n = Number(value), w = workOffsetName(n);
  if (!w) { msg("work offset " + value + " - this post expresses work offsets 1-" + workOffsetMax + " only"); return wcsWord; }
  wcsIndex = n;
  return w;
}

function onParameter(name, value) {
  if (name === "RetractPlane") hopZ = has(value) ? Number(value) : null;  // #1028
  if (name === "ClearancePlane") clearZ = has(value) ? Number(value) : null;  // #1633
  if (name === "Smoothing") { smoothTol = Number(value) || 0; return; }
  if (name === "SmoothingMode") { smoothMode = String(value || ""); return; }
  commentParam(name, value);
  if (name === "OperationName") { coolantOp = String(value || ""); spinRev = false; }
  if (name === "MillSpindle") { spinRev = String(value || "") === "reverse"; return; }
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
}

function wcsRotControl() {
  var m = wcsRotMode || ((typeof postOptions !== "undefined" && postOptions.WcsRotation) ? String(postOptions.WcsRotation) : "");
  return m === "control" && has(wcsYaw) && Math.abs(wcsYaw) > 1e-6;
}

function onSpindleSpeed() {
  sRpm = Number(properties.SpindleSpeed) || 0;
  spindleWait = true;
  if (typeof machine !== "undefined" && machine.spindleMax > 0 && sRpm > machine.spindleMax) {
    msg("spindle rpm over machine maximum");
  }
}

function onToolChange(number, name) {
  toolName = clean(name);
  tNo = number;
  toolWait = true;
  tcpmOn = false;              // a new tool re-arms TCPM (stage D)
  lastA = 0; lastB = 0; lastC = 0;
}

// The preamble closes over everything a raw motion line needs to be a
// legal program: offsets, tool, spindle, coolant. v1 streams deliver
// it at onSection; a legacy .cl (no records at all) gets it at its
// first motion - a posted program without an offset or a spindle is
// not a posted program.
// #616: per-operation smoothing. Fanuc's G5.1 Q1 (AI contour control)
// states no tolerance - the deviation is the control's own parameter, so
// a word written here could not be held to the op's ask (review of
// #635). The ask is named once and nothing is written until a bounded
// form is stated per control (#614's Doosan DNM).
var smoothNamed = false;
function smoothOn() {
  if (optBool("aiContourControl", false)) return;  // #2603: aiccOn() writes the words
  if (!(smoothTol > 0) || smoothNamed) return;
  note("SMOOTHING NOT WRITTEN - G5.1 STATES NO TOLERANCE");
  smoothNamed = true;
}
function smoothOff() {
  aiccOff();
  smoothTol = 0;
  smoothMode = "";
}
// #2603: AI contour control on the user's ask (aiContourControl), per
// operation: G05.1 Q1 R<level> after the preamble (the R level is the
// control's machining condition, 1-10, not a tolerance), G05.1 Q0 at the
// operation's end or before a canned cycle (the Doosan DNM manual cited
// in doosan-dnm.cps requires Q0 before G73-G89). A section with the
// spindle stopped (a touch probe, G31 skip) never arms it.
var aiccRefused = false;
function aiccOn() {
  if (!optBool("aiContourControl", false) || !spindleOn || probeSection || smoothActive) return;
  var lvl = optInt("aiContourLevel", 5);
  if (!(lvl >= 1 && lvl <= 10)) {
    if (!aiccRefused) msg("AI contour control level " + lvl + " - G05.1 Q1 takes R1 to R10; not written");
    aiccRefused = true;
    return;
  }
  block(["G05.1", "Q1", "R" + lvl]);
  smoothActive = true;
}
function aiccOff() {
  if (smoothActive) block(["G05.1", "Q0"]);
  smoothActive = false;
}

// #3466: a section that follows a tilted one starts upright. The angle
// words are modal and a tilted section's exit keeps its lean, so a
// section whose moves state no angle would cut under the old one. Each
// rotary the control holds (rotAt) away from zero is commanded back to
// zero - after G49 (the preamble's line), at the reference height, before
// the tool change and the first X/Y traverse, which states its height again.
function uprightAfterTilt() {
  if (!heldRotaries().length) return;
  if (!zUp) {                // #4341: the preamble's retract already lifted Z
    retractHome(false);
    if (optStr("safeRetract", "G28") !== "G53") block(["G90"]);
  }
  rotariesToZero();
  xyUnknown = true;
}
// The rotaries the control holds away from zero (rotAt).
function heldRotaries() {
  var held = [], ls = ["A", "B", "C"];
  for (var i = 0; i < ls.length; i++) {
    var v = rotAt[ls[i]];
    if (has(v) && Math.abs(v) > 1e-9 && statesRotary(ls[i])) held.push(ls[i]);
  }
  return held;
}
// #6732: the return is one rapid from the held word to 0, so its whole
// sweep must lie inside the rotary's stated travel. A sweep that leaves it
// is refused by name and not written. A rotary that states no travel turns
// continuously: the return goes back to 0 through each turn it holds.
var zeroRefused = false;
function zeroSweepFault(letter) {  // "" when the return to 0 stays inside the stated travel
  var rs = (typeof machine !== "undefined" && machine.rotaries) || [];
  for (var j = 0; j < rs.length; j++) {
    var r = rs[j], t = r.travel;
    if (String(r.name || "").toUpperCase() !== letter) continue;
    if (!t || t.length !== 2 || !has(t[0]) || !has(t[1]) || !(Number(t[1]) > Number(t[0]))) return "";
    var held = (r.signConvention === "table_rh" ? -1 : 1) * Number(rotAt[letter]);
    if (Math.min(held, 0) >= Number(t[0]) - 1e-6 && Math.max(held, 0) <= Number(t[1]) + 1e-6) return "";
    return letter + fa(held) + " to " + letter + "0. leaves the " + letter + " axis travel " + fa(Number(t[0])) + " to " + fa(Number(t[1])) + " degrees";
  }
  return "";
}
// One block that turns each held rotary to zero; no X/Y/Z word.
function rotariesToZero() {
  var held = heldRotaries(), words = [];
  for (var k = 0; k < held.length; k++) {
    var fault = zeroSweepFault(held[k]);
    if (!fault) continue;
    if (!zeroRefused) {
      zeroRefused = true;
      msg("rotary return to zero (" + fault + ") - the post turns the rotaries back to 0 after the last tilt and at the program end; state a travel that holds 0 in the machine file, or end the program upright");
    }
    return;
  }
  for (var i = 0; i < held.length; i++) { words.push(angleWord(held[i], 0)); rotAt[held[i]] = 0; }
  if (words.length) block(["G00"].concat(words));
}

// #3540: the program ends upright too, so the operator unloads at zero
// and the next program does not start under the old lean. Same order as
// the return above: G49 (TCPM and the length offset off), Z to the
// reference height, the angles to zero, then X/Y home - incremental
// (G91 G28), so the via point is the current position, never work X0 Y0.
// A trailing Go home already lifted Z (homedAt): only the angles follow.
function uprightAtEnd() {
  if (!heldRotaries().length) return false;
  var homed = linesWritten() === homedAt;
  var g28 = optStr("safeRetract", "G28") !== "G53";
  if (!homed) { block(["G49"]); retractHome(false); }
  if (g28 && !homed) block(["G90"]);  // a Go home wrote its own G90
  rotariesToZero();
  if (!homed && g28) block(["G91", "G28", "X0", "Y0"]);
  return true;
}

function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (optStr("showSequenceNumbers", "off") === "op-start") seqNextForce = true;
  // #574: a touch probe (a stated speed of 0) states its spindle
  // stopped before its first move, whatever the tool change did.
  var probeStop = spindleWait && !(sRpm > 0);
  var stopped = false;       // the probe's M5 is written
  opNotes();
  // #1649: the operator reads why every sign on a flipped axis is the other one.
  if (wcsFlip) note("WCS " + wcsFlip.split("").join(" AND ") + " FLIPPED - PROGRAM MIRRORED");
  retractBeforeChange();     // #4341: the G90 below ends a G28 retract's G91
  // #4346: the control can keep G18 / G19 or G95 from an earlier program
  // or MDI (B-64604EN-2, the power-on plane and feed mode) - state both.
  block(["G90", "G17", "G94", wcsWord, "G40", "G49", "G80"]);
  planeG = 17;
  uprightAfterTilt();
  zUp = false;
  if (toolWait) {
    if (secStarted > 0 && optBool("optionalStop", false)) block(["M1"]);
    toolNote();
    if (optStr("showSequenceNumbers", "off") === "tool-change") seqNextForce = true;
    block(["T" + pad2(tNo), "M6"]);
    // #6510 review: the G43 block rapids Z (#6320), so a probe's stop
    // comes first - right after the tool change, before any axis moves.
    if (probeStop) { block(["M5"]); spindleOn = false; stopped = true; }
    lengthOffsetOn();          // #6320: G43 H with its Z word
    xyUnknown = true;          // #1633: the first traverse states its height again
    toolWait = false;
  }
  secStarted += 1;
  if (spindleWait && sRpm > 0) {   // a touch probe (#108) states no spindle
    block(["S" + ni(sRpm), spinRev ? "M4" : "M3"]);
    spindleOn = true;
    spindleWait = false;
  }
  if (probeStop && !stopped) { block(["M5"]); spindleOn = false; }  // same tool: no G43 block
  probeSection = probeStop && kindProbe;
  // #995: a touch probe section starts no coolant, whatever its ask -
  // fluid on the stylus and the measured faces spoils the reading.
  coolant = probeStop ? "" : coolantFor(coolantAsk);
  if (coolant) block([coolant]);
  smoothOn();
  if (wcsRotControl()) {
    block(["G17"]);
    block(["G68", "X0.", "Y0.", "R" + fa(wcsYaw)]);
    wcsRotActive = true;
  }
  aiccOn();                  // #2603: after G68, so G68 / G69 stay outside AICC
}

// #4511 review: a bare G49 can move the tool by its offset when TCPM is
// cancelled. Public manuals settle that it CAN move; the direction and
// distance are installation parameters a post cannot read. The post
// therefore cancels at a setup-change stop only when the section ends at
// a verified clearance pose AND the machine declares the cancellation
// verified for its installation. Every other case is refused by name.
var TCP_CANCEL_VERIFIED = "tcp-cancellation-verified";
var exitClear = false;  // the section's last move is a verified clearance exit

// The declaration rides the existing machine installation fact
// controller.identity.installed_options; no new machine field is needed.
function cancellationVerified() {
  var id = (typeof machine !== "undefined" && machine) ? machine.controllerIdentity : undefined;
  if (!id || !id.installed_options) return false;
  for (var i = 0; i < id.installed_options.length; i++) {
    if (String(id.installed_options[i]) === TCP_CANCEL_VERIFIED) return true;
  }
  return false;
}
// A verified exit: a rapid ending at or above the section's stated
// clearance height, with the tool still tilted. Tip height alone is not
// the safe envelope - the declaration above establishes that too.
function verifiedClearExit() {
  if (!has(properties.Z)) return false;
  var c = has(clearZ) ? clearZ : (has(hopZ) ? hopZ : null);
  if (!has(c) || Number(properties.Z) < Number(c) - 1e-6) return false;
  var ls = ["A", "B", "C"];
  for (var i = 0; i < ls.length; i++) {
    if (has(properties[ls[i]]) && Math.abs(Number(properties[ls[i]])) > 1e-6) return true;
  }
  return false;
}
function onCommand(name) { exitClear = false; }  // before every motion; onRapid may re-arm it

// The op's after-action (#110), written once its spindle has stopped:
// the stream says nothing to carry on, or PARAM AfterOperation
// optional-stop / stop / home. The ask resets here, so the next
// section states its own.
function afterOp() {
  var ask = afterAsk;
  var next = setupNext;
  afterAsk = "";
  setupNext = "";
  if (!ask) return;
  if (next && (ask === "optional-stop" || ask === "stop")) {
    // #1532: a setup change - Z up to its reference point, clear of
    // the part, then say what comes next before the stop.
    // #4511: a reference return under G43.4 is not safe. Cancel TCPM
    // first, in the same order as the Go home branch below - but only
    // where the exit pose and the installation make that cancellation
    // safe. Otherwise refuse by name; never write G28 under G43.4.
    if (tcpmOn) {
      if (!exitClear || !cancellationVerified()) {
        var why = !cancellationVerified()
          ? "the machine does not declare '" + TCP_CANCEL_VERIFIED + "' in controller.identity.installed_options, so the cancellation motion is not verified for this installation"
          : "the section's last move is not a rapid to its stated clearance plane";
        throw new Error("Fanuc: " + coolantWho() + "the setup change to '" + next + "' after a G43.4 section cannot cancel compensation safely: " + why +
          " - refusing the program; post a verified clearance exit and declare the verified installation before a setup-change stop");
      }
      block(["G49"]); tcpmOn = false;
    }
    retractHome(false);
    if (optStr("safeRetract", "G28") !== "G53") block(["G90"]);
    note("SETUP CHANGE - NEXT: " + next);
  }
  if (ask === "optional-stop") { block(["M1"]); return; }
  if (ask === "stop") { block(["M0"]); return; }
  if (ask === "home") {
    // A reference return under TCPM is one many controls alarm on:
    // G49 drops it (and the length offset) first; the next preamble
    // states G49 and its own H again, so nothing carries over.
    if (tcpmOn) { block(["G49"]); tcpmOn = false; }
    retractHome(true);
    if (optStr("safeRetract", "G28") !== "G53") block(["G90"]); // absolute again before the next section
    homedAt = linesWritten();
    return;
  }
  msg(coolantWho() + "unknown after-operation ask " + ask);
}

function endPreamble() {
  if (!sectionOpen) return;
  restorePlane();            // M11.2 A: the plane never leaks past its section
  sectionOpen = false;
  if (inCycle) block(["G80"]);
  inCycle = false;
  smoothOff();               // #2603: G05.1 Q0 after G80, before G69 and M9/M5
  if (wcsRotActive) { block(["G69"]); wcsRotActive = false; }
  wcsYaw = 0;
  wcsRotMode = "";
  wcsFlip = "";
  if (compOn || compG) {
    msg("cutter compensation still engaged at section end - no cancel block");
    compG = ""; compD = ""; compOn = false;
  }
  wearNoted = false;
  if (coolant) block(["M9"]);
  coolant = "";
  coolantAsk = "flood";      // the next section states its own ask
  block(["M5"]);
  spindleOn = false;
  probeSection = false;
  kindProbe = false;         // the next section states its own tool kind
  afterOp();
  // The next preamble carries G49, which cancels TCPM too - so the
  // arm and the angle memory reset here, and a later tilt re-arms by
  // commanding all three words (stage D). At the program end there is
  // no next preamble: onClose reads tcpmLeft (#4348).
  tcpmLeft = tcpmOn;         // #4341: still armed on the control until that G49
  tcpmOn = false;
  lastA = 0; lastB = 0; lastC = 0;
}

function onSection() { seatKnown = false; manualGuideBlank(); startPreamble(); }
function onSectionEnd() { endPreamble(); hopZ = null; clearZ = null; }  // #1028, #1633: the next section states its own planes

// ------------------------------------------------------------- motions
// While a canned-cycle group is open its expanded hole chain (rapid,
// plunge, feed, retract) is the cycle block's business only - the
// chain is the generator's truth, not a second copy of output. The
// chain stays on its hole: the hole's XY, at or below its R plane.
// #994: a rapid that leaves it (the hop up, the traverse, the exit)
// ends the group - G80, then the rapid posted as the stream says - so
// the program moves between holes at the hop the path was verified at,
// never at R. A cut leaving the hole is no chain a cycle replaces:
// refused by name.
// #2886: a fine bore (G76) shifts off the wall at the bottom, rapids out
// at the shifted XY and shifts back at R. The control makes those three
// rapids itself, so the chain's copies are the cycle's own: at the hole's
// XY or at the shifted XY, at or below R.
var fineOpen = false, fineX = 0, fineY = 0;  // the open G76 group's shifted XY (world)
var fineQLeft = false;  // a G76 Q is the modal Q (no G73/G83 Q written since)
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
// combined rapid (`G00 X20 Y10 Z-3`) is a straight line from that point,
// across the part. So the first X/Y traverse is made at a STATED
// height: a Z-only rapid to the section's clearance - its
// ClearancePlane, else its RetractPlane, never below the move's own Z -
// then X/Y alone at it, then the move as the stream states it. A setup
// that cannot reach that height is stopped by the control's Z limit
// instead of rapiding through the part. A stream that states neither
// plane has no verified height to traverse at: refused by name.
// The frame: written after the record's own tilt(), so under G43.4 when
// that record arms it - Z is then the tip's Z in the work offset, the
// frame the stream states its planes and its words in - and under G43
// otherwise, the frame of the record's own words. The rotaries turn
// only on the record itself, at its target, as before.
var clearZ = null;            // #1633: the section's ClearancePlane, null when unstated
var xyUnknown = true;         // #1633: at the program's start and after each tool change
var traverseRefused = false;  // #1633: once per program
// #6320: G43 adds the H value to the end point of its own block. With no
// axis word in that block, a control with parameter 5006 bit 6 (TOS) = 0
// moves Z by the offset itself (B-64604EN-2, 6.1 and 6.2), a move the
// program never states; with TOS = 1 it shifts the frame and moves
// nothing. So the offset comes on in a rapid to the section's clearance
// height (else its retract plane) in the same block: on both settings Z
// goes straight to the compensated height. g43Z is that height, which
// the first traverse then does not state a second time. The first motion
// of each kind (rapid, feed, arc, cycle, probe move) passes xyFirst, which
// spends it; any later motion block (spendG43: a retract between sections
// too) and a G43.4 arm drop it. A tool change with neither plane is refused by name: no
// program carries a G43 block without its Z word.
var g43Z = null;
function lengthOffsetOn() {
  var c = traverseZ(null);
  if (c === null) {
    // No height to put in the block: a bare G43 H moves Z by the offset
    // itself on TOS = 0. Refused by name; the write is blocked.
    msg(coolantWho() + "tool change with no clearance height stated (no ClearancePlane or RetractPlane) - the post will not turn the length offset on (G43 H" + pad2(tNo) + ") without a Z word");
    return;
  }
  block(["G00", "G43", hWord(), wo("Z", c, orgZ)]);
  g43Z = c;                  // after the block: spendG43 must not see its own Z
}
// Any later block that moves (a motion code, an incremental or machine
// frame, or a Z word) leaves the G43 height: the first traverse states
// its own again. One rule for every writer - xyFirst, a probe retreat,
// a cycle, a reference return - not a clear in each of them.
var MOVE_CODES = { G00: 1, G01: 1, G02: 1, G03: 1, G0: 1, G1: 1, G2: 1, G3: 1, G28: 1, G30: 1, G31: 1, G53: 1, G91: 1,
  G73: 1, G74: 1, G76: 1, G81: 1, G82: 1, G83: 1, G84: 1, G85: 1, G86: 1, G87: 1, G88: 1, G89: 1 };
function spendG43(words) {
  if (g43Z === null) return;
  for (var i = 0; i < words.length; i++) {
    var w = String(words[i]);
    if (MOVE_CODES[w] || /^Z/.test(w)) { g43Z = null; return; }
  }
}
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
  var stated = g43Z;          // #6320: good for the first motion only
  g43Z = null;
  if (!xyUnknown || !has(x) || !has(y)) return true;
  var tz = traverseZ(z);
  if (tz === null) {
    if (!traverseRefused) {
      traverseRefused = true;
      msg(coolantWho() + "first X/Y traverse with no clearance height stated (no ClearancePlane or RetractPlane) - the post will not rapid X/Y at an unknown height");
    }
    return false;
  }
  // #6320: the G43 block already went to this height, in this frame.
  if (stated === null || Math.abs(tz - stated) > 1e-9) block(["G00", wo("Z", tz, orgZ)]);
  // A rapid already at the clearance is the traverse itself.
  if (descend || !has(z) || Math.abs(Number(z) - tz) > 1e-9) block(["G00", wo("X", x, orgX), wo("Y", y, orgY)]);
  if (descend && has(z) && Number(z) < tz - 1e-9) block(["G00", wo("Z", z, orgZ)]);
  xyUnknown = false;
  return true;
}
function onRapid() {
  startPreamble();
  compRefuse("a rapid");
  var tw = tilt(properties);
  if (tw === null || chainRapid()) return;
  if (!xyFirst(properties.X, properties.Y, properties.Z, false)) return;  // #1633: refused - the move is not written
  block(["G00"].concat(xyz(properties), tw));
  heldAngles(properties, tw);
  exitClear = verifiedClearExit();  // #4511 review: last move wins
}
// #885: a feed that turns a rotary under G43.4. Tool centre point
// control reads F as the tip's speed relative to the work, the rotaries
// carried along over the same time (FANUC 30i-B operator's manual, tool
// center point control), so a short tip move with a large turn would
// drive the rotary at F * |d| / tip length. The prelude's rotaryFeed
// caps F at every rotary's stated rate (and the tip at the fastest
// stated feed); unstated rates cap nothing. The F word, or null when
// refused by name.
function feedWord(p, arc) {
  // Any rotary letter on the record, not A alone: a record that turns only
  // B or C is capped the same way (#951 review).
  if (!has(p.A) && !has(p.B) && !has(p.C)) return fw(p.FeedRate);
  if (typeof rotaryFeed !== "function") return fw(p.FeedRate);
  var r = rotaryFeed(p, rotAt, ["A", "B", "C"], "path", arc, inch ? 0.00254 : 0.001, [orgX, orgY, orgZ], inch);
  if (r.refuse) { rotRefuse(r.refuse); return null; }
  if (!r.capped) return fw(p.FeedRate);
  var word = rotaryFeedWord(r.feed, inch);  // the post's own unit, as ff() writes F
  if (!word) { rotRefuse("a feed that turns a rotary over too short a move - the stated rotary rate leaves under 0.1 mm/min"); return null; }
  return pt(word);  // #3690: capped feeds need the same explicit unit point
}
var rotRefused = {};  // #885: each rate refusal counted once per program, not per line
function rotRefuse(s) { if (!rotRefused[s]) { rotRefused[s] = true; msg(s); } }
// The angles the control holds after a block: only the letters the block
// actually wrote (`tw`, the tilt words) - a word held back as modal
// leaves the control where the last written one put it.
function heldAngles(p, tw) {
  for (var i = 0; i < tw.length; i++) {
    var L = String(tw[i]).charAt(0);
    if ((L === "A" || L === "B" || L === "C") && has(p[L])) rotAt[L] = Number(p[L]);
  }
}
function onLinear() {
  startPreamble();
  var tw = tilt(properties, true);
  if (tw === null || chainCut()) return;
  if (spindleStopped("feed move G01")) return;
  var fwd = feedWord(properties, false);
  if (fwd === null) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  // The pending comp word rides this straight block (M13.11).
  var cg = compG, cd = compD;
  compG = ""; compD = "";
  block([compPlaneWord(cg), "G01", cg].concat(xyz(properties), [cd], tw, [fwd]));
  heldAngles(properties, tw);
}
function emitArcWithRadius(p, g, tw, fwd) {
  // Keep the original I/J/K arc when it writes rotary angles. Splitting
  // would put the complete turn on the first segment and invalidate its feed cap.
  if (tw && tw.length) return false;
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
    words.push(wo("X", pt[0], orgX), wo("Y", pt[1], orgY), wo("Z", pt[2], orgZ), w("R", segs[i].rSigned));
    if (i === 0 && tw && tw.length) words = words.concat(tw);
    words.push(fwd);
    block(words);
  }
  return true;
}
function onCircular() {
  startPreamble();
  compRefuse("an arc");
  // #3442: an arc whose written ends coincide is no arc block (arcFate, PRELUDE).
  var fate = arcFate(arcWord, arcIncOf(fu));  // #3474: I J K are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  var tw = tilt(properties, true);
  if (tw === null || chainCut()) return;
  if (spindleStopped("arc move " + (properties.CircularDirection === "CW" ? "G02" : "G03"))) return;
  var p = properties;
  if (compPlaneRefuse(planeOf(p))) return;
  var fwd = feedWord(p, true);
  if (fwd === null) return;
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  var g = p.CircularDirection === "CW" ? "G02" : "G03";
  if (optBool("useRadiusArcs", false) && emitArcWithRadius(p, g, tw, fwd)) {
    heldAngles(properties, tw);
    return;
  }
  block([
    planeWord(planeOf(p)),
    g,
    wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ),
  ].concat(centerWords(p)).concat(tw, [fwd]));
  heldAngles(properties, tw);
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
    if (at < top - 1e-6) { block(["G00", wo("Z", top, orgZ)]); at = top; }
    block(["G00", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
    if (at > p.R + 1e-6) block(["G00", wo("Z", p.R, orgZ)]);
    return;
  }
  if (lo || hi) block(["G00", wo("Z", p.R, orgZ)]);
}
// #2886: the Q of a Fanuc G76 fine bore, or null after a refusal by
// name. At the bottom the control stops the spindle at its orientation
// position and moves the tip by Q in the direction its parameter No. 5101
// (#4 RD1, #5 RD2; FANUC B-64604EN-2/01 5.1 and parameter manual B-64610EN)
// sets; the bar must be clamped with its tip pointing away from that
// direction at the orientation position. A program cannot state that
// direction, so the machine file states it (spindle.fine_bore_shift, as
// machine.fineBoreShift: "+X", "-X", "+Y" or "-Y") and the operation's
// shift must lie along it: any other shift would move the tip toward
// the wall, or into it. Under G68 the post has no verified reading of the
// direction, so a rotated fine bore is refused too.
function fineBoreQ(p) {
  if (!(has(p.ShiftX) && has(p.ShiftY) && (Math.abs(p.ShiftX) > 1e-9 || Math.abs(p.ShiftY) > 1e-9))) {
    msg("canned cycle G76 (fine bore) has no shift - refused: the stopped tip would drag up the finished wall; state the shift X and Y");
    return null;
  }
  if (wcsRotControl()) {
    msg("canned cycle G76 (fine bore) under G68 control rotation - refused: the direction of the control's shift under G68 is not verified for this post; choose Bake into XY");
    return null;
  }
  // G76 stops the spindle at its orientation position (B-64604EN-2/01,
  // 5.1, fine boring cycle G76): only a machine file that states the
  // oriented stop is believed, as on Centroid.
  if (!(typeof machine !== "undefined" && machine && machine.spindleOrientation === true)) {
    msg("canned cycle G76 (fine bore): the machine file does not state spindle.orientation: true - refused: G76 stops the spindle at its orientation position before the shift");
    return null;
  }
  var dir = (typeof machine !== "undefined" && machine) ? machine.fineBoreShift : null;
  if (dir !== "+X" && dir !== "-X" && dir !== "+Y" && dir !== "-Y") {
    msg("canned cycle G76 (fine bore): the machine file does not state spindle.fine_bore_shift (+X, -X, +Y or -Y, the direction the control's parameter No. 5101 shifts G76) - refused: a program cannot state the direction of Q");
    return null;
  }
  var sign = dir.charAt(0) === "-" ? -1 : 1;
  var along = dir.charAt(1) === "X" ? p.ShiftX : p.ShiftY;
  var across = dir.charAt(1) === "X" ? p.ShiftY : p.ShiftX;
  if (Math.abs(across) > 1e-6 || !(sign * along > 1e-6)) {
    msg("canned cycle G76 (fine bore) shifts X" + fn(p.ShiftX) + " Y" + fn(p.ShiftY) + " but this control shifts G76 along " + dir +
      " (spindle.fine_bore_shift) - refused: a Q in another direction moves the tip toward the wall; set the operation's shift along " + dir);
    return null;
  }
  var q = Math.abs(along);
  if (Number(fn(q)) === 0) {
    msg("canned cycle G76 (fine bore) shift rounds to zero in the output unit - refused: the stopped tip would drag up the finished wall");
    return null;
  }
  return q;
}
function onCycle() {
  startPreamble();
  restorePlane();            // M11.2 A: a cycle drills along G17's Z
  var p = properties;
  var ms = has(p.P) ? Math.round(p.P * 1000) : 0; // P is seconds
  var g = "G81";
  if (p.CycleType === "SPOT" || p.CycleType === "DRILL") g = ms > 0 ? "G82" : "G81";
  else if (p.CycleType === "PECK") g = "G73";
  else if (p.CycleType === "DEEP") g = "G83";
  else if (p.CycleType === "TAP") g = "G84";
  else if (p.CycleType === "BORE") g = "G86";
  // #2360: a back-bore with no dwell is G85 (feed in, feed out): a G89
  // with no P word would leave the dwell to the control's modal P.
  else if (p.CycleType === "BACKBORE") g = ms > 0 ? "G89" : "G85";
  else if (p.CycleType === "REAM") g = "G85";   // #1445: feed in, feed out at F, no dwell
  else if (p.CycleType === "FINEBORE") g = "G76"; // #2886: feed in, dwell, oriented stop, shift Q, rapid out
  else {
    // #1445: a cycle kind this post does not know is refused by name,
    // never posted as the G81 default (a rapid out it never asked for).
    msg("canned cycle " + p.CycleType + " is not known to this post - refused, not posted as another cycle");
    return;
  }
  var fine = g === "G76";
  var fineQ = fine ? fineBoreQ(p) : null;
  if (fine && fineQ === null) return;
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
  // #1820: B-64604EN-2/01 section 5.1.6 has no P in standard G83.
  // The optional small-hole mode (5.1.7) is not selected by this post.
  if (g === "G83" && p.P > 0) {
    msg("canned cycle G83 (deep peck) dwell is not supported by this post - a " + p.P + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  // #2356: this post does not map G73/G84 dwell across control modes.
  // Use the raw positive ask so rounding and the open-cycle shortcut cannot drop it.
  if ((g === "G73" || g === "G84") && p.P > 0) {
    msg("canned cycle " + g + " dwell is not supported by this post - a " + p.P + " s dwell is refused, not dropped; set the dwell to 0");
    return;
  }
  // #2886: Q is one modal word for G73, G76 and G83 (B-64604EN-2/01, 5.1:
  // Q is retained as modal data of the canned cycles). After a
  // G76 the shift length stays in force, so a peck with no Q of its own
  // would peck at it: refused by name, never posted.
  if ((g === "G73" || g === "G83") && fineQLeft && !(has(p.Q) && p.Q > 0)) {
    msg("canned cycle " + g + " has no peck depth Q after a G76 fine bore - refused: the control would peck at the fine bore's shift Q");
    return;
  }
  if (spindleStopped("canned cycle " + g)) return;
  if (g === "G84" && optBool("rigidTapM29", false) && !(sRpm > 0)) {
    msg("rigid tap M29 needs the section's spindle speed - G84 is refused, not posted without M29 S");
    return;
  }
  if (g === "G84" && !tapPitchHolds(Number(p.FeedRate))) return;
  // #3482: Q on G84 is a peck only in rigid mode (B-64604EN-2, rigid
  // tapping, peck rigid tapping cycle: the tap backs out between cuts in
  // step with the spindle). This post states rigid mode only with M29 S,
  // so without that option the peck is refused by name, never dropped
  // and never written for a control mode that the program does not state.
  var tapPeck = g === "G84" && has(p.Q) && p.Q > 0;
  if (tapPeck && !optBool("rigidTapM29", false)) {
    msg("canned cycle G84 (tap) with a chip-break peck" + (coolantOp ? " in operation " + coolantOp : "") +
      " - refused: Q on G84 is a peck only in rigid mode, and this post states rigid mode only with its option rigidTapM29 (M29 S before G84); turn the option on, or choose the plain tap cycle");
    return;
  }
  // Q0 means "no peck" to the control: a peck that rounds to zero at the
  // output step would tap plain, so it is refused by name.
  if (tapPeck && !(Number(fn(p.Q)) > 0)) {
    msg("canned cycle G84 (tap) chip-break peck " + p.Q + " mm" + (coolantOp ? " in operation " + coolantOp : "") +
      " posts as Q0. - refused: the control reads Q0 as no peck and would tap the hole in one cut");
    return;
  }
  if (!xyFirst(p.X, p.Y, p.R, false)) return;  // #1633: refused - the move is not written
  cycleSeat(p);
  aiccOff();                 // #2603: no canned cycle under AI contour control
  var sig = g + "|" + p.Z + "|" + p.R + "|" + p.Q;
  // #2360 (as #2350 for Haas): P is modal in the dwell cycles, so a
  // changed dwell reopens the cycle and each hole posts its own P.
  if (g === "G82" || g === "G89" || fine) sig += "|" + ms;
  if (fine) sig += "|" + fineQ;  // #2886: a changed shift reopens the group
  if (inCycle && sig === cycleSig) {
    block([wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
  } else {
    if (inCycle) block(["G80"]);
    block(["G99"]);            // #994: each hole returns to R
    // #2603: rigid mode (M29 S, B-64604EN-2 rigid tapping) ends at G80, so
    // each G84 group states it again, with no axis move before the G84.
    if (g === "G84" && optBool("rigidTapM29", false)) block(["M29", "S" + ni(sRpm)]);
    // Q is an increment (peck depth), not a position: no origin shift.
    var words = [g, wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), wo("R", p.R, orgZ)];
    if ((p.CycleType === "PECK" || p.CycleType === "DEEP" || tapPeck) && has(p.Q) && p.Q > 0) {
      words.push(w("Q", p.Q));
    }
    // #2886: Q is the length of the shift (an increment, positive); the
    // control takes its direction from its parameter, never from here.
    if (fine) words.push(w("Q", fineQ));
    if (fine) fineQLeft = true;
    else if (g === "G73" || g === "G83") fineQLeft = false;
    // #2886: P is modal in the canned cycles, so G76 always states its
    // dwell; P0 clears one an earlier G82 or G89 left.
    if (fine) words.push("P" + ms);
    else if (ms > 0 && g !== "G73" && g !== "G84") words.push("P" + ms);
    words.push(g === "G84" ? "F" + tapFeed(p.FeedRate) : fw(p.FeedRate));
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
// #108. A probing move is the G31 skip function (Fanuc's published
// operator documentation, custom macro B): a straight feed toward the
// target that stops when the probe's skip signal fires. The skip
// position lands in system variables #5061-#5063 (X, Y, Z, workpiece
// coordinates); when no signal fires the block simply ends at its
// target, so that is checked at once and alarms (#3000) - a probe that
// never touched must not back off and measure air. A measured trip k is
// kept in #(100+3k)..#(102+3k). The back-off after a trip is
// incremental (G91), so a part nearer than the model is never driven
// into. The offset arithmetic reads the workpiece offsets #5221 + 20 x
// slot + axis and writes them with G10 L2.
var probeBase = 100;
function onProbeMove() {
  startPreamble();
  probeSeat();               // #1028
  compRefuse("a probing move");
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  var p = properties;
  aiccOff();                 // #3321: no G31 skip under AI contour control
  block(["G31", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  // The travel axis: where the target and the nominal trip differ most.
  var d = [Math.abs(p.X - p.ExpectX), Math.abs(p.Y - p.ExpectY), Math.abs(p.Z - p.ExpectZ)];
  var ai = d[0] >= d[1] && d[0] >= d[2] ? 0 : (d[1] >= d[2] ? 1 : 2);
  var tgt = [p.X - orgX, p.Y - orgY, p.Z - orgZ][ai];
  block(["IF[ABS[" + minusU("#" + (5061 + ai), tgt) + "]LT" + eps() + "]THEN#3000=2(PROBE NO CONTACT)"]);
  if (has(p.Measure) && p.Measure >= 0) {
    var b = probeBase + 3 * p.Measure;
    block(["#" + b + "=#5061"]);
    block(["#" + (b + 1) + "=#5062"]);
    block(["#" + (b + 2) + "=#5063"]);
  }
}
function onProbeRetreat() {
  probeSeat();               // #1028
  var p = properties;
  block(["G91", "G01", w("X", p.DeltaX), w("Y", p.DeltaY), w("Z", p.DeltaZ), fw(p.Feed)]);
  block(["G90"]);
}
// #174. A protected positioning move (the descent to a touch's start,
// the travel between touches, the rise) is the same G31 skip, read the
// other way round: with no skip signal the block ends at its target and
// #5061-#5063 hold that end point; a trip on the way stops it short, so
// any moving axis whose skip position is not the target alarms (#3000)
// - an obstacle where the model has none stops the program instead of
// the stylus being driven into it. Same public sources as above.
function onProbeGuard() {
  startPreamble();
  probeSeat();               // #1028
  compRefuse("a protected probe move");
  if (!xyFirst(properties.StartX, properties.StartY, properties.StartZ, true)) return;  // #1633: refused - the move is not written
  var p = properties;
  var to = [p.X, p.Y, p.Z], from = [p.StartX, p.StartY, p.StartZ], org = [orgX, orgY, orgZ];
  var moving = [];
  for (var ai = 0; ai < 3; ai++) {
    if (has(from[ai]) && Math.abs(to[ai] - from[ai]) < 1e-6) continue;  // an axis that holds still
    moving.push(ai);
  }
  // #6755 (as #6704 for Mazak): no axis moves - the tool already stands
  // at the target, so there is nothing to protect. A skip block here
  // would have no check after it; neither is written.
  if (moving.length == 0) {
    note("PROTECTED PROBE MOVE OF NO LENGTH - NOT WRITTEN");
    return;
  }
  aiccOff();                 // #3321: no G31 skip under AI contour control
  block(["G31", wo("X", p.X, orgX), wo("Y", p.Y, orgY), wo("Z", p.Z, orgZ), fw(p.Feed)]);
  for (var m = 0; m < moving.length; m++) {
    var mi = moving[m];
    block(["IF[ABS[" + minusU("#" + (5061 + mi), to[mi] - org[mi]) + "]GT" + eps() + "]THEN#3000=3(PROBE HIT ON POSITIONING)"]);
  }
}
// #575: no deviation report is written before the offset write. Fanuc's
// published custom macro B documentation (also the Haas and Mazak EIA
// macro conventions this post family follows) gives an operator message
// only as #3000 (an alarm, which stops) or #3006 (stop with a message);
// DPRNT/POPEN go to an external I/O device, not the control's screen. No
// documented message shows a value without stopping, so nothing is
// emitted - a stop on every good probe is not a report. The measure-only
// #3006 below stops by intent: there the operator must act on #190.. .
function onProbeResult() {
  var p = properties;
  var org = [orgX, orgY, orgZ];
  var axes = p.Axes || [];
  var dev = 190;  // #190.. hold each axis's deviation, found - expected
  var setOffset = has(p.SetWorkOffset) && p.SetWorkOffset >= 0;  // #7135: a measure-only result is kept
  for (var i = 0; i < axes.length; i++) {
    var a = axes[i];
    var ai = a.Axis === "X" ? 0 : (a.Axis === "Y" ? 1 : 2);
    var sum = [];
    for (var k = 0; k < a.Measures.length; k++) sum.push("#" + (probeBase + 3 * a.Measures[k] + ai));
    var mean = a.Measures.length > 1 ? "[[" + sum.join("+") + "]/" + a.Measures.length + "]" : sum[0];
    block(["#" + (dev + i) + "=" + minusU(mean, a.Expected - org[ai])]);
    if (!setOffset) probeKeep(a.Axis, mean, dev + i, a.Expected - org[ai], p.Tolerance);  // #7135
    block(["IF[ABS[#" + (dev + i) + "]GT" + fn(p.Tolerance) + "]THEN#3000=1(PROBE " + a.Axis + " OUT OF TOLERANCE)"]);
  }
  // #6669 (as #6143 in tormach.cps): a bore or a boss also keeps its
  // diameter error on each axis that two opposite touches measure, in the
  // next #19n after the deviations: the trip span (High - Low) minus the
  // nominal span, in the program's unit. Kept only: no tolerance test, no
  // offset write, and no report (#575 above).
  var sizes = p.Sizes || [];
  var sizeVar = [];
  for (var s = 0; s < sizes.length; s++) {
    var z = sizes[s];
    var zi = z.Axis === "X" ? 0 : (z.Axis === "Y" ? 1 : 2);
    sizeVar.push("#" + (dev + axes.length + s));
    block([sizeVar[s] + "=" + minusU("[#" + (probeBase + 3 * z.High + zi) + "-#" + (probeBase + 3 * z.Low + zi) + "]", z.Span)]);
  }
  if (setOffset) {
    var act = 5221 + 20 * (wcsIndex - 1);
    var words = ["G10", "L2", "P" + (Number(p.SetWorkOffset) + 1)];
    for (var j = 0; j < axes.length; j++) {
      var aj = axes[j].Axis === "X" ? 0 : (axes[j].Axis === "Y" ? 1 : 2);
      words.push(axes[j].Axis + "[#" + (act + aj) + "+#" + (dev + j) + "]");
    }
    block(words);
  } else if (sizes.length > 0) {
    // #6669: the stop names the diameter errors too, within the 26
    // characters a #3006 message holds.
    block(["#3006=1(CHECK #" + dev + ".. DIA " + sizeVar.join(" ") + ")"]);
  } else {
    block(["#3006=1(CHECK PROBE RESULT #" + dev + "..)"]);
  }
}

// ------------------------------------------------------ probe summary
// #7135: the #7108 summary of a measure-only program, ported to this
// family. This control has no non-stopping display channel (#575 above),
// so the summary is program text: comment lines before the end word, in
// the #7108 line format. A comment shows its text as written - the
// control substitutes no #n value into one - so MEAS and DEV name the
// variables that hold the values, and the operator reads them on the
// macro variable screen.
// #8272 (BLOCKER 2): the post writes no PASS word. The program text
// cannot see the measured values, and after a restart the operator can
// reset an alarm and start at the next operation: the program then
// reaches the end word with kept values this run did not write. The
// line states the nominal and the limit; the operator compares them
// with the kept value. The summary says when a kept value can be old.
// #8272 (BLOCKER 1): the kept range is the user's own choice. The
// fixed #500 base of the first version wrote over the probe
// calibration variables of the usual Renishaw package (#500-#503 hold
// the stylus ball radius and the X, Y offsets, Renishaw data sheet
// 7849 and TE415) with no ask and no warning. probeKeepVars
// ("first,count") names the range; empty (the default) keeps no
// values and the summary names no variable. The header names the
// range, and a range that does not fit is refused by name.
var probeResults = [];     // the kept measure-only results, in order
var probeDropped = 0;      // results past the kept count
var probeKeepRangeCache;   // undefined: not parsed yet; null: the option is empty; else {base, count}
// Parses the probeKeepVars option once. Refuses by name a range this
// post must not keep results in: not two whole numbers, a count below
// 1, a base below #200 (#100-#199 hold the trips and the deviations of
// the probe code), or a range past #999.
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
// #2189: modal Group 06 unit word (G20 / G21) after the final retract,
// right before M30, when postOptions.EndUnits asks for the other unit.
function endUnitsWord() {
  var want = typeof postOptions !== "undefined" && postOptions ? postOptions.EndUnits : undefined;
  if (want === "inch" && !inch) return "G20";
  if (want === "mm" && inch) return "G21";
  return "";
}
function onClose() {
  endPreamble();
  // #504: a trip home with nothing written after it (a trailing Go
  // home) already is the program-end home - written once, not twice.
  if (!uprightAtEnd() && linesWritten() !== homedAt) {
    // #4348: a reference return is not permitted in G43.4 mode (FANUC
    // 30i B-63944EN/02): a section that tilted back to zero left TCPM on.
    if (tcpmLeft) block(["G49"]);
    retractHome(true);
  }
  var u = endUnitsWord();
  if (u) block([u]);
  writeEndProgramLines();
  probeSummary();  // #7135: the kept measure-only results, before the end word
  block(["M30"]);
  writeln("%");
}
