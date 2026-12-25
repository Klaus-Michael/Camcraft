// Grbl 1.1 laser-mode post (#4081). Provenance: the public Grbl wiki
// only ("Grbl v1.1 Laser Mode", "Grbl v1.1 Configuration", "Grbl v1.1
// Commands": behaviour only; no Grbl source read, it is GPL) and RS-274 /
// ISO 6983 for the shared words. The facts used, as the issue's research
// comment of 2026-11-27 records them: $32=1 turns laser mode on; G0 never
// turns the laser on and always turns it off; M3 is constant power; M4 is
// dynamic power, with the laser off while the machine does not move; M5
// turns the laser off; the S word is the power against $30 (the S value of
// full power). One fact is from the same wiki page and is not in that
// comment: the laser is on only in the G1, G2 and G3 motion modes. No
// vendor or CAM post script text and no other CAM's output used; original
// work. The structure follows our own waterjet-iso.cps. It was not run on
// a control; docs/decisions/4081-grbl-laser-post.md lists what is
// inferred.
//
// The beam follows the motion kind, as the control itself does: each run
// of cutting moves between two rapids is one cut. Per cut: the rapid to
// the pierce point, then (when the operation states a pierce time) G1 with
// the feed, M3 with the power, and the G4 dwell - a pierce at constant
// power, because M4 gives no power to a machine that stands still - then
// M4 with the power for the cut moves, and M5 before the next rapid.
description = "Grbl 1.1 laser mode (X Y only, G20/G21 from the document, G2/G3, S as the beam power against $30, M3 pierce with a G4 dwell, M4 dynamic power for the cut, M5 before each rapid)";
vendor = "Camcraft";
legal = "Original clean-room work; public documentation only";
certificationLevel = 1;
minimumRevision = 1;
extension = "nc";
setCodePage = "utf-8";
capabilities = 1;          // reference contract: integer feature mask
serves = ["laser"];        // #1266: this script serves a laser cutter only
coolantModes = true;       // reads PARAM Coolant - to refuse every ask but Off
workOffsetIndex = true;    // reads PARAM WorkOffset as the 1-based offset number (#931)
workOffsetMax = 6;         // G54..G59, per the Grbl 1.1 command list
programUnits = "mm inch";  // #902: writes the document's unit (postOptions.Units), G21 / G20
declaredOptions = {
  maxPower: { type: "integer", title: "S value of full power ($30)", group: "Laser", description: "The S word that gives 100 % power: the value of the control's $30 setting. The program is wrong when the two differ", min: 1, max: 100000, default: 1000 },
};

// Determinism law: no timestamps, no randomness - the same stream always
// posts to the same text (golden files depend on it).

// ---------------------------------------------------------------- state
var inch = false;          // the document's unit is inch (postOptions.Units)
var wcsWord = "G54";       // from the WorkOffset PARAM
var orgX = 0, orgY = 0;    // the WCS slot origin (OriginX/Y PARAMs)
var sectionOpen = false;   // the section's preamble is written
var lit = false;           // the beam is on (M4 written, no M5 since)
var power = null;          // the section's PARAM LaserPower, percent
var pierce = 0;            // the section's PARAM LaserPierce, seconds
var maxS = 1000;           // the maxPower option, read once in onOpen
var cutNo = 0;             // the cuts of the program, counted from 1
var lastXY = "";           // the X Y words of the last G0, to skip a Z-only rapid
var lastF = "";            // the F word in force
var opName = "", opKind = "", setupName = "", setupSaid = "", toolName = "";
var refused = {};          // one named refusal per key, not one per line

// ------------------------------------------------------------ helpers
function has(v) { return v !== null && v !== undefined && isFinite(v); }
function trim(s) {
  if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}
function fu(v) { return trim(Number(inch ? v / 25.4 : v).toFixed(inch ? 4 : 3)); }
// A feed keeps three decimals in mm/min (a whole feed stays whole) and two
// in in/min; a positive feed that rounds to zero is refused in feedOk.
function ff(v) { return trim(Number(inch ? v / 25.4 : v).toFixed(inch ? 2 : 3)); }
function wo(letter, v, o) { return has(v) ? letter + fu(v - o) : ""; }
function arcWord(k, v) { return k === "Z" ? "" : wo(k, v, k === "X" ? orgX : orgY); }  // #3442: a position word as written (no Z), for arcFate
function block(words) {
  var a = [];
  for (var i = 0; i < words.length; i++) {
    if (words[i] !== "" && words[i] !== null && words[i] !== undefined) a.push(words[i]);
  }
  if (a.length > 0) writeln(a.join(" "));
}
function msg(s) { if (typeof message === "function") message(s); else note(commentText(s)); }
function refuse(key, s) {
  if (refused[key]) return;
  refused[key] = true;
  msg(s);
}
function who() { return opName ? "operation " + opName + ": " : ""; }
// Comment text: ( ) delimit a comment, % and ; can end a program on
// some controls - all four become spaces. Grbl 1.1 reads ! (feed hold)
// and ~ (cycle start) as real-time commands at any place in the stream,
// comments included, so a ~ in a name could resume a held beam: both
// become spaces too. Printable ASCII, 40 chars (Grbl 1.1 keeps 80
// characters of a line).
// Grbl takes `?` (status report), `!` (feed hold), `~` (cycle start) and
// each byte from 0x80 up (the extended real-time commands) out of the
// serial stream at any position, also inside a comment (Grbl v1.1 wiki,
// "Grbl v1.1 Commands", section "Real-time commands",
// https://github.com/gnea/grbl/wiki/Grbl-v1.1-Commands). So text that a
// comment writes loses `?`, `!` and `~` (each becomes a space), and each
// character outside printable ASCII becomes `_`, never `?` (#5444).
function rtFree(s) {
  return String(s === null || s === undefined ? "" : s)
    .replace(/[?!~\s]/g, " ").replace(/[^\x20-\x7E]/g, "_");
}
function clean(s) {
  var t = String(s === null || s === undefined ? "" : s);
  t = rtFree(t).replace(/[()%;]/g, " ").replace(/\s+/g, " ").trim();
  return t.length > 40 ? t.substring(0, 40).trim() : t;
}
// Grbl 1.1 shows a (MSG,..) comment as a message, and grbl-family
// senders read more comment words as commands. A comment whose text
// would open with one is led by "- ", so user text stays inert.
var ACTIVE = ACTIVE_COMMENT; // #8170: the PRELUDE's one rule, RPY and pyreload included
function note(s) { s = rtFree(s); block(["(" + (ACTIVE.test(s) ? "- " + s : s) + ")"]); }
// #2996 header notes and WARN records: one comment, delimiters removed.
function onComment(s) { note(commentText(rtFree(s))); }
function opt(key, dflt) {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions[key] : undefined;
  return o === undefined || o === null ? dflt : o;
}

// ------------------------------------------------------------- machine
// The S word here is beam power, and M3 / M4 switch a beam on: a machine
// that does not declare laser is refused by name (a spindle would turn at
// S rpm). A laser cutter cuts flat sheet in X and Y - a stated rotary has
// no word here.
function machineOk() {
  var m = typeof machine !== "undefined" ? machine : null;
  var nm = (m && (m.name || m.model)) || "";
  if (!m || m.kind !== "laser") {
    var why = nm
      ? nm + " is not declared a laser machine"
      : "no machine is stated, so none is declared a laser machine";
    refuse("kind", "the Grbl laser post writes beam words (S as power, M3 / M4 as beam on) only a laser cutter reads - " + why);
    return false;
  }
  if (m.rotaries && m.rotaries.length > 0) {
    refuse("rotary", (nm || "the machine") + " states a rotary axis - a laser cutter cuts flat sheet in X and Y, and this post writes no rotary word");
    return false;
  }
  return true;
}

// The cut must stay inside the stroke the machine file states
// (programBounds against machine.travel). An unstated stroke is not judged.
function travelOk() {
  var b = typeof programBounds !== "undefined" ? programBounds : null;
  var t = typeof machine !== "undefined" && machine ? machine.travel : null;
  if (!b || !t) return;
  var axes = [["X", b.minX, b.maxX], ["Y", b.minY, b.maxY]];
  for (var i = 0; i < axes.length; i++) {
    var r = t[axes[i][0]];
    if (!r || r.length !== 2) continue;
    if (axes[i][1] < r[0] || axes[i][2] > r[1]) {
      refuse("travel" + axes[i][0], "the cut runs " + axes[i][0] + " " + fu(axes[i][1]) + " to " + fu(axes[i][2]) +
        " - outside the machine's stated " + axes[i][0] + " travel " + fu(r[0]) + " to " + fu(r[1]));
    }
  }
}

// -------------------------------------------------------------- header
// The preamble states the modal state once, never assumed: the unit,
// absolute distance, feed per minute, the XY plane, no cutter
// compensation (the kerf is in the moves), and the beam off.
function onOpen() {
  inch = opt("Units", "mm") === "inch";
  var n = Number(opt("maxPower", 1000));
  if (n >= 1 && n <= 100000 && Math.floor(n) === n) maxS = n;
  else refuse("maxPower", "the maxPower option is " + opt("maxPower", 1000) + " - the S value of full power is a whole number 1-100000");
  var nm = (typeof machine !== "undefined" && machine && (machine.name || machine.model)) || "";
  var title = typeof program !== "undefined" && program.comment ? program.comment : nm;
  note(clean(title || "CAMCRAFT LASER"));
  note("GRBL LASER MODE - SET $32=1 BEFORE THE RUN");
  note("FULL POWER IS S" + maxS + " - $30 MUST BE " + maxS);
  var b = typeof programBounds !== "undefined" ? programBounds : null;
  if (b) note("EXTENT X" + fu(b.minX) + " TO " + fu(b.maxX) + " Y" + fu(b.minY) + " TO " + fu(b.maxY));
  travelOk();
  block([inch ? "G20" : "G21"]);
  block(["G90", "G94", "G17", "G40"]);
  block(["M5"]);
}

function workOffsetName(n) {  // offset n -> this control's word; "" when it has none
  return n >= 1 && n <= 6 && n === Math.floor(n) ? "G" + (53 + n) : "";
}

// No spindle turns on a laser cutter, and the S word is the beam power:
// an rpm or a surface speed is refused by name, never written as S.
function onParameter(name, value) {
  if (name === "WorkOffset" && value) {
    var w = workOffsetName(Number(value));
    if (w) { if (w !== wcsWord) lastXY = ""; wcsWord = w; }
    else msg("work offset " + value + " - this post expresses work offsets 1-" + workOffsetMax + " only");
  } else if (name === "OriginX" && has(value)) {
    if (orgX !== Number(value)) lastXY = "";
    orgX = Number(value);
  } else if (name === "OriginY" && has(value)) {
    if (orgY !== Number(value)) lastXY = "";
    orgY = Number(value);
  } else if (name === "OperationName") opName = clean(value);
  else if (name === "OperationKind") opKind = clean(value);
  else if (name === "SetupName") setupName = clean(value);
  else if (name === "LaserPower") power = Number(value);
  else if (name === "LaserPierce") pierce = Number(value);
  else if (name === "SpindleSpeed" && has(value) && Number(value) > 0) {
    refuse("rpm" + opName, who() + "states " + Math.round(Number(value)) + " rpm - a laser cutter turns no spindle, and its S word is the beam power");
  } else if (name === "SurfaceSpeed" && has(value) && Number(value) > 0) {
    refuse("css" + opName, who() + "states a constant surface speed - a laser cutter turns no spindle (no G96)");
  } else if (name === "Coolant" && String(value) !== "off") {
    refuse("coolant" + opName, who() + "asks " + value + " coolant - this post writes no coolant word");
  }
}

function onToolChange(number, name) { toolName = clean(name); }

// The S word of the section's power: a whole number against maxPower.
function sWord() { return "S" + Math.round(power / 100 * maxS); }

// The section's preamble: refused unless the machine is a laser cutter
// and the section states its laser power (a mill, lathe, plasma or
// waterjet path is not a laser cut), each number by name.
function headerOk() {
  if (power === null) {
    refuse("op" + opName, who() + (opKind ? "a " + opKind + " operation" : "a path with no laser power") +
      " states no laser power - this post writes only laser paths");
    return false;
  }
  if (!(has(power) && power > 0 && power <= 100)) {
    refuse("power" + opName, who() + "the laser power is " + power + " - it must be more than 0 and at most 100 % of the source's maximum");
    return false;
  }
  if (sWord() === "S0") {
    refuse("s0" + opName, who() + "a laser power of " + power + " % rounds to S0 against full power S" + maxS + " - the beam would stay off");
    return false;
  }
  if (!(has(pierce) && pierce >= 0)) {
    refuse("pierce" + opName, who() + "the pierce time is " + pierce + " - it must be 0 or more seconds");
    return false;
  }
  return true;
}

function startPreamble() {
  if (sectionOpen) return;
  sectionOpen = true;
  if (!machineOk()) return;
  if (!headerOk()) return;
  if (setupName && setupName !== setupSaid) { note("SETUP: " + setupName); setupSaid = setupName; }
  if (opName) note("OPERATION: " + opName);
  note(toolName || "LASER HEAD");
  note("POWER " + trim(Number(power).toFixed(1)) + " PCT " + sWord() + " - PIERCE " + trim(Number(pierce).toFixed(3)) + " S");
  block([wcsWord]);
}

// A cut with no power in force, or on a machine that is no laser, is
// refused by name, never dropped without a warning.
function beamOk() {
  return sectionOpen && !refused.kind && !refused.rotary && !refused.maxPower && headerOk();
}

// The beam goes off: M5, before every rapid and at every section end.
function douse() {
  if (!lit) return;
  block(["M5"]);
  lit = false;
}

function onSection() { startPreamble(); }
function onSectionEnd() {
  douse();
  sectionOpen = false;
  opName = ""; opKind = "";
  power = null; pierce = 0;
}

// G41 / G42 are not Grbl words (it reads G40 only): a compensated span is
// refused by name. The engine refuses a script without this hook.
function onRadiusCompensation(side) {
  if (side === "off") return;
  refuse("comp" + opName, who() + "asks G41/G42 in the control - Grbl has no cutter compensation; cut it with the computer's offset");
}

// ------------------------------------------------------------- motions
// A laser cutter states X and Y only: a rapid writes X Y (a Z-only rapid
// writes nothing), and a cutting move that changes Z is refused. Every
// rapid puts the beam out first.
function onRapid() {
  var p = properties;
  startPreamble();
  if (!beamOk()) { lit = false; return; }
  douse();
  if (has(p.A)) { refuse("tilt" + opName, who() + "a tilted move - a laser cutter states no rotary axis"); return; }
  var xy = [wo("X", p.X, orgX), wo("Y", p.Y, orgY)].join(" ");
  if (xy === lastXY) return;
  block(["G0", wo("X", p.X, orgX), wo("Y", p.Y, orgY)]);
  lastXY = xy;
}

// The feed of a cutting move, by name when it cannot be written.
function feedOk(p) {
  if (!has(p.FeedRate) || p.FeedRate <= 0) {
    refuse("nofeed" + opName, who() + "a cutting move states no feed - refused");
    return false;
  }
  if ("F" + ff(p.FeedRate) === "F0") {
    refuse("tinyfeed" + opName, who() + "a cutting move states a feed of " + p.FeedRate + " mm/min - below the program's feed resolution (F0) - refused");
    return false;
  }
  return true;
}
function feedWord(p) {
  var f = "F" + ff(p.FeedRate);
  if (f === lastF) return "";
  lastF = f;
  return f;
}

function cutOk(p) {
  startPreamble();
  if (!beamOk()) return false;
  if (has(p.A)) { refuse("tilt" + opName, who() + "a tilted move - a laser cutter states no rotary axis"); return false; }
  var dz = has(p.OriginalZChange) ? p.OriginalZChange : 0;
  if (Math.abs(dz) > 0.0005 || has(p.StartZ) && has(p.Z) && Math.abs(p.Z - p.StartZ) > 0.0005) {
    refuse("z" + opName, who() + "a cutting move changes Z - a laser program cuts in X and Y only");
    return false;
  }
  return feedOk(p);
}

// The first cutting move after a rapid starts a cut: the pierce at
// constant power (the laser is on only in a feed motion mode, so G1 with
// the feed comes first), then dynamic power for the moves.
function fire(p) {
  if (lit) return;
  cutNo += 1;
  note("CUT " + cutNo);
  if (pierce > 0) {
    lastF = "";
    block(["G1", feedWord(p)]);
    block(["M3", sWord()]);
    block(["G4", "P" + trim(Number(pierce).toFixed(3))]);
  }
  block(["M4", sWord()]);
  lit = true;
}

function onLinear() {
  var p = properties;
  if (!cutOk(p)) return;
  fire(p);
  block(["G1", wo("X", p.X, orgX), wo("Y", p.Y, orgY), feedWord(p)]);
  lastXY = "";
}

function onCircular() {
  var p = properties;
  if (!cutOk(p)) return;
  if (p.CircularPlane && p.CircularPlane !== "XY") {
    refuse("plane" + opName, who() + "an arc in the " + p.CircularPlane + " plane - a laser cut is flat");
    return;
  }
  // #3442: an arc whose written ends coincide is no arc block (arcFate,
  // PRELUDE) - a control reads it as a full circle, cut with the beam on.
  var fate = arcFate(arcWord, arcIncOf(fu));  // #3474: I J are increments from the start
  if (fate !== "arc") { if (fate === "linear") onLinear(); return; }
  fire(p);
  var c = p.IJKIncrement || {};
  block([
    p.CircularDirection === "CW" ? "G2" : "G3",
    wo("X", p.X, orgX), wo("Y", p.Y, orgY),
    has(c.I) && has(p.StartX) ? "I" + fu(c.I - p.StartX) : "",
    has(c.J) && has(p.StartY) ? "J" + fu(c.J - p.StartY) : "",
    feedWord(p),
  ]);
  lastXY = "";
}

function onCycle() {
  refuse("cycle" + opName, who() + "a canned cycle - a laser cutter has no drilling cycle (G81-G89 are mill words)");
}

// ------------------------------------------------------------ footer
// M5 is written again at the end, whatever the state: the beam is off
// before M30.
function onClose() {
  douse();
  block(["M5"]);
  block(["M30"]);
}
