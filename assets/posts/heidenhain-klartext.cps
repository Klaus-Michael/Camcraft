// Original CamCraft Klartext post. HEIDENHAIN iTNC 530 Conversational Format,
// 533 190-22 (9/2006), NC 340 490-03: §§4.4, 5.2, 6.4, 7.2, 7.4, 8.9, 8.10, 14.4.
// https://content.heidenhain.de/doku/tnc_guide/pdf_files/iTNC530/34049x-neu/en/bhb.pdf
// Machine installation selects the qualified language profile and change procedure.
description = "Heidenhain Klartext (metric 3-axis milling)";
vendor = "CamCraft";
legal = "Original clean-room work";
certificationLevel = 1;
minimumRevision = 1;
extension = "H";
setCodePage = "utf-8";
capabilities = 1;
serves = ["mill"];
programUnits = "mm";
coolantModes = true; failOnWarning = true;
workOffsetIndex = true; floatingTapping = true; // #4227: cycle 206 needs the explicit floating-holder choice
workOffsetMax = 6; manualToolChange = ["manual-retract-top"]; traverseAtAxisTop = true; // #4085: it writes the stop and checks for this change; #5769: onSection traverses X/Y at the M140 MB MAX top after the operator's check, then descends

var blockNumber = 0;
var programName = "";
var section = Object.create(null);
var inSection = false;
var moved = false;
var installedTool = null;
var setupSignature = null;
var ONE_SETUP = "one program requires one setup, blank and preset", SPLIT = "choose One file per setup under Between setups, so that each setup posts as its own program"; // #7048
var lastPoint = null;

function refuse(reason) {
  // A script error also prevents the standalone post from saving a partial file.
  throw new Error("Heidenhain Klartext: " + reason);
}
function block(text) {
  writeln(String(blockNumber++) + " " + text);
}
function cleanText(value) {
  // User text appears only in single-line comments.
  return String(value || "").replace(/[^A-Za-z0-9 _.-]/g, " ").trim().slice(0, 48);
}
function required(value, field) {
  if (typeof value !== "number" || !isFinite(value)) refuse("missing or invalid " + field);
  return value;
}
function decimal(value, places, limit, field) {
  required(value, field);
  if (Math.abs(value) > limit) refuse(field + " exceeds the control range");
  // Input coordinates are millimetres, including sub-grid origins and stock.
  // Round once on the control grid after translating into the preset frame.
  return Number(value.toFixed(places));
}
function local(value, axis) {
  return decimal(required(value, axis) - section["Origin" + axis], dialect ? dialect.decimals : 4, dialect && dialect.decimals === 3 ? 99999.999 : 99999.9999, axis);
}
function coord(axis, value) {
  var n = local(value, axis);
  return axis + (n < 0 ? "" : "+") + n;
}
function xyz(x, y, z) {
  return coord("X", x) + " " + coord("Y", y) + " " + coord("Z", z);
}
function rate(value, maximum, field) {
  var word = decimal(value, 3, 99999.999, field);
  if (word <= 0 || (maximum > 0 && Math.max(value, word) > maximum)) {
    refuse(field + " must be positive and within the machine maximum");
  }
  return word;
}
function workOffsetName(n) {
  return Number.isInteger(n) && n >= 1 && n <= workOffsetMax ? "preset " + n : "";
}

function onOpen() {
  var controller = machine.controllerIdentity;
  if (!controller) {
    refuse("unsupported or missing controller profile; select iTNC 530 NC 340490-03");
  }
  // #4095 steps 3a and 3b: each iTNC 530 release from 340 422 and each
  // TNC 640 release that the resolver knows posts here; the flags decide
  // the words (cycle names, cycle 200 level, cycle 32, decimals).
  dialectCheck(controller);
  var axes = Array.isArray(machine.linearAxes) ? machine.linearAxes.slice().sort() : [];
  if (machine.kind !== "mill" || axes.length !== 3 ||
      axes[0] !== "X" || axes[1] !== "Y" || axes[2] !== "Z" ||
      machine.rotaries.length || machine.spindles !== 1) {
    refuse("requires a single-spindle XYZ milling machine");
  }
  if (machine.toolChangeMode !== "manual-retract-top") {
    refuse("requires the manual-retract-top tool change configuration");
  }
  // #4114, #5258: the manual quill procedure (M140, M0 stops) is safe only
  // where the installation is verified for it. The machine file states the
  // two facts (tooling.manual_change_verified, the owners' decision on #4095
  // of 2026-12-02); each missing one is refused by name, the same check as
  // the DIN/ISO post. A project saved before #5258 keeps a copy of the
  // machine without the field: it is refused too (no flag is assumed), and
  // the message says how to load the machine again.
  var verified = machine.manualChangeVerified;
  var missing = [];
  ["m92_is_change_position", "halts_on_m0"].forEach(function (flag) {
    if (!verified || verified[flag] !== true) missing.push("tooling.manual_change_verified." + flag);
  });
  if (missing.length) {
    refuse("the manual quill procedure needs the machine file to state " + missing.join(" and ") +
      " as true; the machine " + String(machine.model || machine.name || "") + " does not. If its machine file" +
      " states them, the project holds an older copy of the machine: load the machine again from the machine" +
      " library or its .mch file. Else verify the installation, or choose a post that is verified for it");
  }
  var minimum = required(machine.spindleMin, "minimum spindle speed");
  var maximum = required(machine.spindleMax, "maximum spindle speed");
  if (minimum <= 0 || maximum < minimum) {
    refuse("the installation must state a positive spindle speed range");
  }
  var configuredTolerance = (typeof machine.arcTolerance === "number" && machine.arcTolerance > 0)
    ? machine.arcTolerance
    : (machine.controller && typeof machine.controller.arcTolerance === "number" && machine.controller.arcTolerance > 0)
      ? machine.controller.arcTolerance
      : 0.016;
  if (configuredTolerance > 0.016) {
    refuse("arc tolerance " + configuredTolerance + " mm exceeds the 0.016 mm controller maximum (MP 7431)");
  }
  programName = program.numbered ? String(program.number) : "CAMCRAFT" + (program.number > 1 ? program.number : ""); // #7049
  block("BEGIN PGM " + programName + " MM");
}
// #4095: the dialect of the stated control comes from the shared resolver
// (camcraft_post::post::heidenhain_dialect, machine.heidenhainDialect;
// docs/decisions/4095-heidenhain-dialect-resolver.md). This post writes
// L M140 MB MAX, CYCL DEF 247 with Q339 (a preset-table row) and M137, so
// each of these must exist with that meaning on the control. Coordinates
// use the control's decimals. #4095 step 3b: the name texts of cycles 247,
// 206 and 207 come from the flags cycle247Name and tapNames (they change
// between TNC 640 releases); a name that the flags do not settle is refused.
// TNC 640 sources: Klartext User's Manuals 892903-20..-2C, Cycle Programming
// 892905-20..-28 and Machining Cycles 1303406-20..-23 (NC 34059x-01..-18).
// docs/decisions/4095-tnc640.md records the choices.
var dialect = null;
var SERVED_MODELS = ["iTNC 530", "TNC 640"];
function dialectCheck(controller) {
  var d = machine.heidenhainDialect;
  var who = controller.model + " NC " + controller.nc_software;
  if (!d || typeof d !== "object" || d.error) {
    refuse("unsupported controller profile: " + (d && d.error ? String(d.error) : "no dialect for " + who));
  }
  // The TNC7 changes the language and the editing of programs: it gets its
  // own slice of #4095, so it is refused by name before the flag checks.
  if (controller.model === "TNC7" || controller.model === "TNC7 basic") {
    refuse("controller profile " + d.profile + " (" + who + ") is a TNC7; this post is not specced for the TNC7 " +
      "dialect yet; select an iTNC 530 from NC 340422 or a TNC 640");
  }
  var lacks = [];
  if (d.m140 !== "yes") lacks.push("M140 MB MAX");
  if (d.cycle247 !== "presetTable") lacks.push("cycle 247 as a preset-table row");
  if (d.m136m137 !== "yes") lacks.push("M137");
  if (d.decimals !== 3 && d.decimals !== 4) lacks.push("3 or 4 coordinate decimals");
  // Each program writes cycle 247; cycles 206/207 only a tapping operation,
  // so tapNames is checked there (tapName).
  if (d.cycle247Name !== "datumSetting" && d.cycle247Name !== "presetting") lacks.push("the name text of cycle 247");
  if (lacks.length) {
    refuse("controller profile " + d.profile + " (" + who + ") does not confirm " + lacks.join(", ") +
      ", which this post writes");
  }
  // A dialect limit, not an installation one: a model with all the flags
  // above that this post was not checked against is still refused.
  if (SERVED_MODELS.indexOf(controller.model) === -1) {
    refuse("controller profile " + d.profile + " (" + who + ") is not a model this post is specced for; " +
      "select an iTNC 530 from NC 340422 or a TNC 640");
  }
  dialect = d;
}
// #6544: a turned or flipped setup states its part turn (PartTurn: the nine
// numbers of the rotation row by row; PartShift: its translation, document
// frame to setup frame). The stream's X Y Z are already in that turned frame,
// and the preset (cycle 247) sits at the setup's origin there, so this
// 3-axis post writes the same coordinates as for an upright part. It reads
// the turn only to refuse an unreadable one by name and to tell the operator
// that the part is clamped turned. Public basis: a rotation matrix is
// orthonormal with determinant +1 (linear algebra).
function turnNumbers(name, value, count) {
  var words = String(value === null || value === undefined ? "" : value).trim().split(/\s+/), out = [];
  if (words.length !== count) refuse(name + " must be " + count + " finite numbers (" + value + ")");
  for (var i = 0; i < count; i++) {
    var x = Number(words[i]);
    if (words[i] === "" || !isFinite(x)) refuse(name + " must be " + count + " finite numbers (" + value + ")");
    out.push(x);
  }
  return out;
}
function turnIsRotation(m) {
  var tol = 1e-6;
  for (var i = 0; i < 3; i++) {
    for (var j = 0; j < 3; j++) {
      var dot = m[3 * i] * m[3 * j] + m[3 * i + 1] * m[3 * j + 1] + m[3 * i + 2] * m[3 * j + 2];
      if (Math.abs(dot - (i === j ? 1 : 0)) > tol) return false;
    }
  }
  var det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) +
    m[2] * (m[3] * m[7] - m[4] * m[6]);
  return Math.abs(det - 1) <= tol;
}
// Whether the stated rotation turns the part at all: a setup that only moves
// it states the identity (the stream's nine decimals).
function turnsThePart(m) {
  for (var i = 0; i < 9; i++) {
    if (Math.abs(m[i] - (i % 4 === 0 ? 1 : 0)) > 1e-9) return true;
  }
  return false;
}
function onParameter(name, value) {
  if (inSection) refuse("unexpected parameter inside a section: " + name);
  // A positive list prevents a newly introduced motion or controller request
  // from silently running through the baseline profile as plain milling.
  switch (name) {
    case "StartX": case "StartY": case "StartZ":
    case "OriginX": case "OriginY": case "OriginZ":
    case "StockXYLeft": case "StockXYRight": case "StockXYFront": case "StockXYBack":
    case "StockZBottom": case "StockZTop": case "ClearancePlane":
    case "SpindleSpeed": case "WorkOffset": case "Coolant":
    case "SetupName": case "OperationName":
      section[name] = value;
      return;
    case "SetupChange": refuse(ONE_SETUP + "; setup " + cleanText(value) + " follows, and this program cannot hold its re-clamp stop - " + SPLIT); // #7048: never drop the stop
    case "ToolKind": case "ToolDiameter": case "ToolCornerRadius": case "DeepPeckChain": // #4095: DeepPeckChain marks a section of deep-hole pecking chains
      if (section[name] !== undefined && section[name] !== value) {
        refuse("conflicting " + name + " declarations in one section");
      }
      section[name] = value;
      return;
    case "PartTurn":
      section.PartTurn = turnNumbers(name, value, 9);
      if (!turnIsRotation(section.PartTurn)) {
        refuse("PartTurn must be a rotation (orthonormal rows, determinant +1); a scale, shear or reflection would move every posted point (" + value + ")");
      }
      return;
    case "PartShift":
      section.PartShift = turnNumbers(name, value, 3);
      return;
    // #3372: a flat or ball tipped chamfer mill or a form mill - this
    // post's TOOL DEF states one diameter and corner radius, not a tip.
    case "ToolTipForm": case "ToolTipDiameter": case "ToolFormPreset":
      refuse("a tip-formed tool (" + name + " " + value + ") is not supported: this post's TOOL DEF states only a diameter and a corner radius");
      return;
    case "OperationKind":
    case "RetractPlane": case "TopOfStock":
    // #2769: the stock's shape describes the box already stated; this
    // post's BLK FORM reads StockZBottom, not these.
    case "StockShape": case "StockShapeBottom": case "StockShapeDiameter":
      return;
    case "SectionMode":
      if (value === "3-axis") return;
      break;
    case "Smoothing":
      // #4095: a finite positive deviation in mm (post::dump writes no other).
      if (typeof value !== "number" || !isFinite(value) || !(value > 0)) {
        refuse("smoothing tolerance " + value + " is not a positive number of mm");
      }
      section.Smoothing = value;
      return;
    case "SmoothingMode":
      if (value !== "finish" && value !== "rough") refuse("smoothing mode \"" + value + "\" is not finish or rough");
      section.SmoothingMode = value;
      return;
  }
  refuse("unsupported parameter " + name + " (" + value + ")");
}
function onToolChange(number, name) {
  if (inSection || !Number.isInteger(number) || number < 1 || number > 32767) {
    refuse("missing or invalid tool number");
  }
  // #4087: the machine's tool table (MP 7260 lines on the Picomax).
  if (machine.toolNumberMax > 0 && number > machine.toolNumberMax) {
    refuse("tool number " + number + " is above the machine tool table maximum " + machine.toolNumberMax);
  }
  if (section.tool !== undefined) refuse("multiple TOOL declarations in one section");
  section.tool = number;
  section.toolName = name;
}
var toolDefinitions = Object.create(null);
function checkToolDefinition() {
  var kind = typeof section.ToolKind === "string" ? section.ToolKind.toLowerCase() : "";
  // #4227: a drill or a tap cuts only in a drilling cycle (axialOnly).
  // #6567: a thread mill cuts by its helical moves, which this post writes as CP arcs.
  // A touch probe has no Klartext probing cycle here, so it stays refused by name.
  if (kind === "touch probe") {
    refuse("unsupported tool kind touch probe: this post writes no TCH PROBE cycles (probing is not supported)");
  }
  if (["flat end mill", "ball-nose", "bull-nose", "chamfer mill", "thread mill", "drill", "tap"].indexOf(kind) === -1) {
    refuse("unsupported tool kind " + (kind || "(unstated)"));
  }
  var diameter = required(section.ToolDiameter, "ToolDiameter");
  var cornerRadius = section.ToolCornerRadius === undefined ? 0 : section.ToolCornerRadius;
  if (diameter <= 0) {
    refuse("ToolDiameter must be positive");
  }
  if (required(cornerRadius, "ToolCornerRadius") < 0 || cornerRadius > diameter / 2) {
    refuse("ToolCornerRadius requires a compatible ToolDiameter");
  }
  // Compare the original identity, before shortening it for a program comment.
  // Keep every slot for the entire program, including tools used again later.
  var definition = JSON.stringify([section.toolName, kind, diameter, cornerRadius]);
  if (toolDefinitions[section.tool] !== undefined && toolDefinitions[section.tool] !== definition) {
    refuse("conflicting definitions for tool T" + section.tool + " (name, kind, diameter or corner radius)");
  }
  toolDefinitions[section.tool] = definition;
}
function floodRequested() {
  if (section.Coolant === "off") return false;
  if (section.Coolant !== undefined && section.Coolant !== "flood") {
    refuse("unsupported coolant " + section.Coolant);
  }
  // The installation must actually provide the standard flood circuit.
  if (!machine.coolants.some(function(c) {
    return c && typeof c === "object" && String(c.name).toLowerCase() === "flood" &&
      /^M0?8$/i.test(c.mCode);
  })) refuse("flood requires a machine Flood entry with M8");
  return true;
}
function writeSetup() {
  var lo = [section.StockXYLeft, section.StockXYFront, section.StockZBottom];
  var hi = [section.StockXYRight, section.StockXYBack, section.StockZTop];
  for (var i = 0; i < 3; ++i) {
    var axis = "XYZ"[i];
    required(section["Origin" + axis], "Origin" + axis);
    var size = local(required(hi[i], "stock maximum " + axis), axis) -
      local(required(lo[i], "stock minimum " + axis), axis);
    if (size < 0.05 || size > 99999.999) refuse("BLK FORM stock size outside graphical range on " + axis);
  }
  if (!workOffsetName(section.WorkOffset)) refuse("missing or unsupported preset (WorkOffset)");
  if ((section.PartTurn === undefined) !== (section.PartShift === undefined)) {
    refuse("a turned setup states PartTurn and PartShift together; one is missing");
  }
  var signature = JSON.stringify([section.SetupName, section.WorkOffset, lo, hi,
    section.OriginX, section.OriginY, section.OriginZ, section.PartTurn, section.PartShift]);
  if (setupSignature !== null) {
    if (signature !== setupSignature) refuse(JSON.parse(setupSignature)[0] === JSON.parse(signature)[0] ? ONE_SETUP : ONE_SETUP + "; setup " + cleanText(section.SetupName) + " follows - " + SPLIT);
    return;
  }
  setupSignature = signature;
  block("BLK FORM 0.1 Z " + xyz(lo[0], lo[1], lo[2]));
  block("BLK FORM 0.2 " + xyz(hi[0], hi[1], hi[2]));
  if (program.comment) block("; " + cleanText(program.comment));
  if (section.PartTurn !== undefined && turnsThePart(section.PartTurn)) block("; PART TURNED IN THIS SETUP - CLAMP IT AS THE SETUP STATES");
  block("; CONFIRM XYZ MODE - QUILL COUPLED - W FIXED");
  block("; CONFIRM SPINDLE STOPPED - NO TILT");
  block("; CANCEL ACTIVE COORDINATE TRANSFORMATIONS");
  block("; CONFIRM QUILL AT UPPER CHANGE POSITION");
  block("; VERIFY +Z RETRACT PATH AND CHANGE SPACE");
  block("; CHECK FULL-RETRACT XY PATH FOR ALL TOOLS");
  block("; VERIFY TOOL TABLE AND PRESET " + section.WorkOffset);
  block("; CHECK PRESET X Y Z FILLED AND ROTATION ZERO");
  block("M0");
  block("CYCL DEF 247 " + (dialect.cycle247Name === "presetting" ? "PRESETTING" : "DATUM SETTING") + " ~");
  writeln("  Q339=+" + section.WorkOffset);
  block("M137"); // F is mm/min even if the previous program selected feed per revolution.
}
// Coolant off, then the spindle off (#6547: written when the next operation
// changes tool, speed or coolant, and at the end of the program).
function stopSpindle() {
  if (running === null) return;
  block("M9");
  block("M5");
  running = null;
}
function onSection() {
  if (inSection) refuse("nested operation sections");
  if (section.tool === undefined) refuse("operation has no tool call");
  checkToolDefinition();
  var rpm = rate(section.SpindleSpeed, machine.spindleMax, "SpindleSpeed");
  if (Math.min(section.SpindleSpeed, rpm) < machine.spindleMin) {
    refuse("SpindleSpeed is below the machine minimum");
  }
  var flood = floodRequested();
  writeSetup();
  var clearance = required(section.ClearancePlane, "ClearancePlane");
  var startZ = required(section.StartZ, "StartZ");
  if (clearance <= section.StockZTop || startZ < clearance ||
      local(clearance, "Z") <= local(section.StockZTop, "Z")) {
    refuse("the operation must start at or above ClearancePlane, above the stock");
  }
  var startXY = coord("X", section.StartX) + " " + coord("Y", section.StartY);
  var startHeight = coord("Z", startZ);
  // #6547: the next operation uses the tool, the speed and the coolant that
  // are running: the spindle and the coolant stay on, with no stop.
  var again = running !== null && running.tool === section.tool && running.rpm === rpm && running.flood === flood && !running.rigid;
  if (!again) stopSpindle();
  if (section.OperationName) block("; OPERATION " + cleanText(section.OperationName));
  // At cold start the incoming tool and active axis are unknown. The first
  // stop requires the quill at the change position before the operator loads
  // the tool. Later changes retract under the previous explicit Z tool call.
  var newTool = installedTool !== section.tool;
  if (newTool) {
    if (installedTool !== null) block("L M140 MB MAX");
    // The active traverse range or DCM can stop M140 short of the physical
    // change position. Check the actual quill and drive state at every change.
    block("; CHECK DRIVES OFF BEFORE TOUCHING TOOL");
    block("; CHECK QUILL AT PHYSICAL CHANGE POSITION");
    block("; ABORT IF EITHER CHECK FAILS");
    block("; THEN INSTALL TOOL " + section.tool + " " + cleanText(section.toolName));
    block("M0");
  }
  if (again) {
    block("L M140 MB MAX"); // the tool is set: only a safe XY travel height
  } else {
    block("TOOL CALL " + section.tool + " Z S" + rpm);
    installedTool = section.tool;
    block("L M140 MB MAX"); // Positive Z is now established by TOOL CALL.
    // M140 has no completion signal for the intended tip clearance. The tool
    // may extend farther than its predecessor or stop short of upper travel.
    // A tool that stays in the spindle keeps its tip height (#6547).
    if (newTool && tipHeightStop()) {
      block("; CHECK ACTUAL TIP HEIGHT AND ENTIRE XY PATH");
      block("; ABORT IF TOOL OR HOLDER CANNOT CLEAR");
      block("M0");
    }
    block("M3");
    block(flood ? "M8" : "M9");
  }
  running = { tool: section.tool, rpm: rpm, flood: flood, rigid: false };
  rigidTapped = false;
  smoothOn();
  // Establish the programmed start before the first record, including an arc
  // or a plunge as the first record. Stay at the upper limit during XY travel,
  // then descend only in the column of the verified start point.
  block("L " + startXY + " R0 FMAX");
  block("L " + startHeight + " R0 FMAX");
  lastPoint = [section.StartX, section.StartY, startZ];
  moved = false;
  inSection = true;
}
function motion() {
  if (!inSection) refuse("motion outside an operation section");
  var p = properties;
  if (p.A !== undefined || p.B !== undefined || p.C !== undefined) refuse("rotary or tilted move");
  // Stream starts can be finer than a serialized motion endpoint. A real
  // discontinuity is an error: C arcs start from the last commanded point.
  if (Math.abs(required(p.StartX, "StartX") - lastPoint[0]) > 1e-8 ||
      Math.abs(required(p.StartY, "StartY") - lastPoint[1]) > 1e-8 ||
      Math.abs(required(p.StartZ, "StartZ") - lastPoint[2]) > 1e-8) {
    refuse("motion does not start at the previous programmed position");
  }
  lastPoint = [p.X, p.Y, p.Z];
  moved = true;
  return p;
}
function onRapid() {
  if (!inSection) refuse("motion outside an operation section");
  if (holeMove(true)) return;
  var from = lastPoint;
  var p = motion();
  var text = xyz(p.X, p.Y, p.Z);
  // #6547: a rapid to the point that the tool already stands on moves nothing.
  if (text === xyz(from[0], from[1], from[2])) return;
  block("L " + text + " R0 FMAX");
}
function onLinear() {
  if (!inSection) refuse("motion outside an operation section");
  if (holeMove(false)) return;
  axialOnly("feed");
  var p = motion();
  block("L " + xyz(p.X, p.Y, p.Z) + " R0 F" + rate(p.FeedRate, machine.feedRateMax, "feed"));
  dwellAtDepth();
}
function onCircular() {
  // #3442: an arc whose written ends coincide is no C block (arcFate,
  // PRELUDE): a short one is an L move, or no block (the last programmed
  // point still moves on). A near-full turn keeps the refusal below.
  var fate = arcFate(function (k, v) { return local(v, k); });
  if (fate === "linear") { onLinear(); return; }
  if (fate === "none") { motion(); return; }
  closeHole();
  axialOnly("arc");
  var p = motion();
  if (p.CircularPlane !== "XY") refuse("only XY arcs are supported (the arc is in the " + p.CircularPlane + " plane)");
  var centre = p.IJKIncrement || {};
  var centreWords = coord("X", centre.I) + " " + coord("Y", centre.J);
  var endWords = coord("X", p.X) + " " + coord("Y", p.Y);
  var cx = local(centre.I, "X"), cy = local(centre.J, "Y");
  var startX = local(p.StartX, "X"), startY = local(p.StartY, "Y");
  var endX = local(p.X, "X"), endY = local(p.Y, "Y");
  // #4095: a Z that changes on the written grid makes the arc a helix (CP
  // below). A Z change under the grid writes the C block at the start Z.
  var helix = local(p.Z, "Z") !== local(p.StartZ, "Z");
  if (!helix && startX === endX && startY === endY && (p.StartX !== p.X || p.StartY !== p.Y)) {
    refuse("rounding would turn the XY arc into a full circle");
  }
  var radius = Math.hypot(startX - cx, startY - cy);
  var endRadius = Math.hypot(endX - cx, endY - cy);
  // MP 7431 circle end point tolerance: default 0.016 mm for the Picomax 55 (iTNC 530).
  var arcTolerance = (typeof machine.arcTolerance === "number" && machine.arcTolerance > 0)
    ? machine.arcTolerance
    : (machine.controller && typeof machine.controller.arcTolerance === "number" && machine.controller.arcTolerance > 0)
      ? machine.controller.arcTolerance
      : 0.016;
  if (arcTolerance > 0.016) {
    refuse("arc tolerance " + arcTolerance + " mm exceeds the 0.016 mm controller maximum (MP 7431)");
  }
  if (radius < 0.001) {
    refuse("inconsistent XY arc centre or radius: radius " + radius.toFixed(4) + " mm is below 0.001 mm limit");
  }
  if (Math.abs(radius - endRadius) > arcTolerance + 1e-6) {
    refuse("inconsistent XY arc centre or radius: start radius " + radius.toFixed(4) + " mm, end radius " + endRadius.toFixed(4) + " mm, limit " + arcTolerance + " mm");
  }
  if (p.CircularDirection !== "CW" && p.CircularDirection !== "CCW") refuse("unknown arc direction");
  var direction = p.CircularDirection === "CW" ? "DR-" : "DR+";
  if (helix) {
    helixBlocks(p, centreWords, [cx, cy], [startX, startY], [endX, endY], arcTolerance, direction);
    return;
  }
  block("CC " + centreWords);
  block("C " + endWords + " " + direction + " F" + rate(p.FeedRate, machine.feedRateMax, "arc feed"));
}
// #4095: a helix (an XY arc whose Z changes) in polar coordinates, iTNC 530
// Klartext manual 533 190-22, helical interpolation (p. 3-52 per
// docs/research/heidenhain/picomax-55-review.md): CC sets the pole, then
// CP IPA (the incremental total angle) IZ (the incremental height) DR.
// The research table gives this form for each control (dialects.md, "Helix:
// CC + CP IPA.. IZ.. DR± always"), so no profile flag gates it. IPA and DR
// have the same sign. The control computes the end point from the written
// start, the pole and IPA; the post computes the same point and refuses the
// helix when it differs from the path's end by more than the arc tolerance
// (MP 7431), the limit that the C block above has. One record is at most one
// turn: ends that are equal in the stream are a full turn.
// docs/decisions/4095-klartext-helix.md records the choices.
function helixBlocks(p, centreWords, c, s, e, tolerance, direction) {
  var sweep = _arcSweep(arcShapeOf(p), "X", "Y");
  if (!(sweep > 0)) sweep = 2 * Math.PI;
  var degrees = Number((sweep * 180 / Math.PI).toFixed(4));
  if (!(degrees > 0) || degrees > 360) refuse("helix sweep " + degrees + " degrees is outside IPA 0.0001 to 360");
  var ipa = direction === "DR-" ? -degrees : degrees;
  var ipaWord = "IPA" + (ipa < 0 ? "" : "+") + ipa;
  var places = dialect ? dialect.decimals : 4;
  var iz = Number((local(p.Z, "Z") - local(p.StartZ, "Z")).toFixed(places));
  if (iz === 0) refuse("helix height rounds to IZ0");
  var r = Math.hypot(s[0] - c[0], s[1] - c[1]);
  var a = Math.atan2(s[1] - c[1], s[0] - c[0]) + ipa * Math.PI / 180;
  var ex = c[0] + r * Math.cos(a), ey = c[1] + r * Math.sin(a);
  var off = Math.hypot(ex - e[0], ey - e[1]);
  if (off > tolerance + 1e-6) {
    refuse("helix end point: CP " + ipaWord + " ends " + off.toFixed(6) + " mm from the path end X" + e[0] +
      " Y" + e[1] + ", limit " + tolerance + " mm");
  }
  block("CC " + centreWords);
  block("CP " + ipaWord + " IZ" + (iz < 0 ? "" : "+") + iz + " " + direction +
    " F" + rate(p.FeedRate, machine.feedRateMax, "arc feed"));
}
function onSectionEnd() {
  if (!inSection || !moved) refuse("operation section is empty or has no start");
  closeHole();
  owedDwell();
  cycleSig = "";
  if (lastPoint[2] < section.ClearancePlane ||
      local(lastPoint[2], "Z") < local(section.ClearancePlane, "Z")) {
    refuse("operation ends below ClearancePlane; provide a verified retract before stopping the spindle");
  }
  smoothOff();
  // #6547: M9 and M5 wait for the next operation: it can use the same tool.
  // Cycle 207 reverses and stops the spindle itself: the next operation starts it again.
  if (rigidTapped) running.rigid = true;
  inSection = false;
  section = Object.create(null);
}
function onClose() {
  if (inSection || !setupSignature || Object.keys(section).length) refuse("incomplete program");
  stopSpindle();
  // #6547: the program ends with the quill at the upper limit, as a tool change.
  block("L M140 MB MAX");
  block("M2");
  block("END PGM " + programName + " MM");
}

// ------------------------------------------------------------ cycles
// #4227: iTNC 530 Cycle Programming (NC 340 49x): cycles 9 DWELL TIME,
// 200 DRILLING, 206 TAPPING NEW and 207 RIGID TAPPING NEW, at the
// parameter set of the resolver's drillC200 level: "q211" (no Q395) or
// "q395" (60642x-04, which writes Q395=+0).
// A native cycle replaces only the hole chain that it does itself, and
// each replaced move is compared with the cycle's own motion:
// - DRILL / SPOT, cycle 200 with Q202 = the whole depth: one feed to the
//   depth, the dwell Q211, FMAX back to Q200 (= R), then to Q204. Q204 is
//   the hop plane when the chain lifts there (#6547), else Q200.
// - PECK / DEEP with one plunge (the peck is at least the travel from R to
//   the depth, #6547): the chain of DRILL, so cycle 200 as above. DEEP lifts
//   to the hop plane at once; its rapid to R is optional.
// - TAP, cycle 207 (rigid) or 206 (floating): feed to the depth at the
//   pitch feed, the spindle reverses, feed back to Q200 (= R), then Q204.
// PECK and DEEP with several plunges post the checked chain as L blocks: the
// native peck re-approach is not provably the chain (#4224,
// docs/decisions/4224-heidenhain-peck-chain.md). Their dwell, and only
// theirs, is cycle 9 after the last feed to the depth.
// docs/decisions/4227-klartext-cycles.md records the choices.
var CYCLE_TOL = 1e-6;
var hole = null;          // the open hole: {x, y, r, steps, native, name}
var cycleSig = "";        // the last CYCL DEF written in this section
var pendingDwell = null;  // {z, s}: cycle 9 owed after the feed to the depth
var dwellTaken = 0;       // the dwell the open cycle wrote (Q211 or cycle 9)
function qword(n, v) {
  // Increments and Q values carry four decimals, with an explicit sign.
  var s = Number(v).toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
  if (s === "-0" || !s) s = "0";
  return "Q" + n + "=" + (s.charAt(0) === "-" ? s : "+" + s);
}
function toolKindWord() {
  return typeof section.ToolKind === "string" ? section.ToolKind.toLowerCase() : "";
}
function cycleDef(text, words) {
  block("CYCL DEF " + text + " ~");
  for (var i = 0; i < words.length; ++i) writeln("  " + words[i] + (i + 1 < words.length ? " ~" : ""));
}
function sameHole(p) {
  return hole !== null && Math.abs(p.X - hole.x) < CYCLE_TOL && Math.abs(p.Y - hole.y) < CYCLE_TOL;
}
// A move of the open hole's chain. Native: compare it with the cycle's next
// own move and write nothing (true). Explicit chain: false, the caller posts it.
function holeMove(rapid) {
  var p = properties;
  if (hole === null) return false;
  if (hopStep(p, rapid)) return true;
  if (!sameHole(p) || p.Z > hole.r + CYCLE_TOL) {
    if (hole.steps.length) refuse(hole.name + " ends before the hole chain returns to R");
    owedHop();
    hole = null;
    return false;
  }
  if (!hole.native) return false;
  // The tool stands at R after the cycle: a rapid there (the hop when the
  // hop plane is R) moves nothing.
  if (!hole.steps.length && rapid && Math.abs(p.Z - hole.r) <= CYCLE_TOL) { motion(); return true; }
  var step = hole.steps.shift();
  var feed = rapid ? null : p.FeedRate;
  if (!step || step.rapid !== rapid || Math.abs(p.Z - step.z) > CYCLE_TOL ||
      (!rapid && !(Math.abs(feed - step.f) <= CYCLE_TOL * Math.max(1, step.f)))) {
    refuse("the hole chain is not the motion of " + hole.name);
  }
  motion();
  return true;
}
// #6547: the cycle's second set-up clearance (Q204) is the lift to the hop
// plane that the chain makes after the cycle's own retract: the control does
// it, and the post writes no move for it. A cycle whose chain made no other
// retract (one plunge of a deep drill) may skip the rapid to R: the control
// passes R on its way up.
function hopStep(p, rapid) {
  if (!hole.native || hole.hop === null || hole.hopDone || !rapid || !sameHole(p) ||
      Math.abs(p.Z - hole.hop) > CYCLE_TOL) return false;
  if (hole.steps.length > 1 || (hole.steps.length === 1 && !hole.steps[0].optional)) return false;
  hole.steps.length = 0;
  hole.hopDone = true;
  motion();
  return true;
}
function closeHole() {
  if (hole !== null && hole.steps.length) refuse(hole.name + " ends before the hole chain returns to R");
  if (hole !== null) owedHop();
  hole = null;
}
// #6547: the Q204 retract of CYCL CALL is motion of the control: the chain must
// make it (hopStep consumed it) before the hole closes.
function owedHop() {
  if (hole.native && hole.hop !== null && !hole.hopDone) {
    refuse(hole.name + " retracts to the second set-up clearance Q204 (Z" + hole.hop + "), but the hole chain does not");
  }
}
// A drill or tap cuts only along the axis of a drilling cycle's hole. #4095: inside a section that the dump marks DeepPeckChain (the plain-move chain of a deep-hole pecking hole) a drill also feeds straight down its own axis with no cycle open; nowhere else.
function axialOnly(what) {
  var kind = toolKindWord();
  if (kind !== "drill" && kind !== "tap") return;
  var p = properties;
  if (kind === "tap" || (!(section.DeepPeckChain === true && p.Z <= p.StartZ + CYCLE_TOL) && !sameHole(p)) || Math.abs(p.StartX - p.X) > CYCLE_TOL ||
      Math.abs(p.StartY - p.Y) > CYCLE_TOL || what === "arc") {
    refuse("a " + kind + " tool cuts only inside its drilling cycle (" + what + ")");
  }
}
// #4095 step 3b: the flag cycle9 says that cycle 9 is documented, also on a
// TNC 640 release whose newer dwell form is FUNCTION DWELL; this post
// writes cycle 9 only.
function dwellWords(s) {
  if (dialect.cycle9 !== "yes") {
    refuse("controller profile " + dialect.profile + " does not confirm cycle 9 DWELL TIME, which this post writes");
  }
  var t = Number(s.toFixed(3));
  if (!(t > 0) || t > 3600) refuse("dwell " + s + " s is outside 0.001 to 3600 s");
  block("CYCL DEF 9.0 DWELL TIME");
  block("CYCL DEF 9.1 DWELL " + t);
  cycleSig = ""; // define the machining cycle again before its next call
}
function dwellAtDepth() {
  var p = properties;
  if (pendingDwell === null || !sameHole(p) || Math.abs(p.Z - pendingDwell.z) > CYCLE_TOL) return;
  dwellWords(pendingDwell.s);
  pendingDwell = null;
}
function owedDwell() {
  if (pendingDwell !== null) refuse("drilling dwell without a feed move to the hole bottom");
}
function onCycle() {
  if (!inSection) refuse("drilling cycle outside an operation section");
  closeHole();
  owedDwell();
  dwellTaken = 0;
  var p = properties, type = String(p.CycleType);
  var tap = type === "TAP", floating = tap && p.TappingMode === "floating";
  // #6547: a peck that is at least the whole travel from R to the depth is one
  // plunge: the chain of PECK and of DEEP is then the chain of DRILL, which
  // cycle 200 does with Q202 = the whole depth (the auto peck of a hole up to
  // four diameters deep is three diameters, so it is one plunge for most holes).
  var travel = Number(p.R) - Number(p.Z);
  var onePlunge = (type === "PECK" || type === "DEEP") && finite(p.Q) && p.Q > 0 && finite(travel) &&
    p.Q >= travel - CYCLE_TOL && (dialect.drillC200 === "q211" || dialect.drillC200 === "q395");
  var chained = (type === "PECK" || type === "DEEP") && !onePlunge;
  var name = tap ? (floating ? "cycle 206" : "cycle 207") : (chained ? type + " chain" : "cycle 200");
  function bad(why) { refuse("drilling cycle " + type + ": " + why); }
  if (["SPOT", "DRILL", "PECK", "DEEP", "TAP"].indexOf(type) === -1) bad("unsupported cycle kind");
  var kind = toolKindWord();
  if (tap !== (kind === "tap")) bad(tap ? "a tapping cycle requires a tap tool" : "a tap tool cuts only in a tapping cycle");
  if (p.A !== undefined || p.B !== undefined || p.C !== undefined) bad("rotary or tilted hole");
  var x = required(p.X, "hole X"), y = required(p.Y, "hole Y"), r = required(p.R, "hole R");
  var bottom = required(p.Z, "hole depth"), entry = required(p.EntryZ, "hole entry");
  // The tool stands over the hole at R: the stream rapids there first.
  if (Math.abs(lastPoint[0] - x) > CYCLE_TOL || Math.abs(lastPoint[1] - y) > CYCLE_TOL ||
      Math.abs(lastPoint[2] - r) > CYCLE_TOL) {
    bad("the tool is not at the hole's R plane when the cycle starts");
  }
  var clearance = r - entry, depth = bottom - entry;
  if (clearance < 0 || clearance > 99999.9999 || depth >= 0 || depth < -99999.9999) {
    bad("needs a nonnegative R clearance and a negative depth below the hole entry");
  }
  if (finite(p.ChainBottomZ) && Math.abs(p.ChainBottomZ - bottom) > CYCLE_TOL) bad("the depth disagrees with the hole chain bottom");
  var dwell = finite(p.P) ? Number(p.P) : 0;
  if (!(dwell >= 0) || dwell > 3600) bad("invalid dwell");
  if (chained) {
    // #4224: the checked chain posts as L blocks; cycle 9 dwells at its depth.
    hole = { x: x, y: y, r: r, steps: [], native: false, name: name, hop: null, hopDone: false };
    if (dwell > 0) pendingDwell = { z: bottom, s: dwell };
    dwellTaken = dwell;
    return;
  }
  var feedIn = finite(p.FeedRate) ? p.FeedRate : p.ChainFeedRate;
  var feed = rate(feedIn, machine.feedRateMax, "cycle feed");
  var words = [qword(200, clearance), qword(201, depth)];
  var text;
  if (tap) {
    var rpm = rate(section.SpindleSpeed, machine.spindleMax, "SpindleSpeed");
    if (rpm !== Math.round(rpm)) bad("tapping needs an integral spindle speed to state the pitch");
    if (floating) {
      if (Math.abs(feedIn - feed) > 0.0000005) bad("the floating tapping feed cannot be written at the control's feed resolution");
      if (dwell > 0.5) bad("cycle 206 dwell must be at most 0.5 s to avoid wedging the tap");
      text = "206 " + tapName(bad, 206, "TAPPING");
      words.push(qword(206, feed), qword(211, dwell));
    } else {
      var pitch = feedIn / rpm;
      if (pitch < 0.0001 || pitch > 99.9999 || Math.abs(pitch - Math.round(pitch * 10000) / 10000) > 0.0000005) {
        bad("the tapping feed and spindle speed give no pitch at the control's resolution");
      }
      if (machine.rigidTapping === false) bad("rigid tapping is unavailable on this machine; select a floating holder explicitly if installed");
      if (dwell !== 0) bad("cycle 207 has no dwell parameter");
      text = "207 " + tapName(bad, 207, "RIGID TAPPING");
      words.push(qword(239, pitch));
    }
  } else {
    if (dialect.drillC200 !== "q211" && dialect.drillC200 !== "q395") {
      bad("controller profile " + dialect.profile + " has cycle 200 level " + dialect.drillC200 + ", not the q211 or q395 level that this post writes");
    }
    // One plunge: the plunging depth is the whole depth.
    text = "200 DRILLING";
    words.push(qword(206, feed), qword(202, -depth), qword(210, 0));
  }
  // #6547: Q204 is the Z where the chain leaves the hole (the hop plane), so
  // the moves between holes stay at the second set-up clearance.
  var hop = finite(p.HopZ) && p.HopZ > r + CYCLE_TOL && p.HopZ - entry <= 99999.9999 ? p.HopZ : null;
  words.push(qword(203, local(entry, "Z")), qword(204, hop === null ? clearance : hop - entry));
  if (!tap) words.push(qword(211, dwell));
  // Q395 = 0: Q201 is measured to the tool tip, as on the q211 level that
  // has no Q395 (iTNC 530 Cycle Programming 670388-24, printed p74).
  if (!tap && dialect.drillC200 === "q395") words.push(qword(395, 0));
  dwellTaken = tap && !floating ? 0 : dwell;
  if (tap && !floating) rigidTapped = true;
  var sig = text + "|" + words.join("|");
  if (sig !== cycleSig) { cycleDef(text, words); cycleSig = sig; }
  block("CYCL CALL");
  // DEEP has no rapid to R in its chain (it lifts to the hop plane at once).
  var up = tap ? { rapid: false, z: r, f: feedIn } : { rapid: true, z: r, optional: type === "DEEP" && hop !== null };
  hole = {
    x: x, y: y, r: r, native: true, name: name, hop: hop, hopDone: false,
    steps: [{ rapid: false, z: bottom, f: feedIn }, up]
  };
}
// #4095 step 3b: "<name> NEW" or the short "<name>" by the flag tapNames.
// The TNC 640 34059x-09 and -10 manuals print both forms: tapNames is
// unknown there, and a tapping cycle is refused by name.
function tapName(bad, cycle, name) {
  if (dialect.tapNames === "new") return name + " NEW";
  if (dialect.tapNames === "short") return name;
  return bad("controller profile " + dialect.profile + " (NC " + dialect.nc.id + "-" +
    (dialect.nc.release < 10 ? "0" : "") + dialect.nc.release + ") does not confirm the name text of cycle " +
    cycle + ", which this post writes");
}
// The engine sends the cycle's dwell after onCycle: the cycle wrote it.
function onDwell(seconds) {
  if (!(Math.abs(Number(seconds) - dwellTaken) <= CYCLE_TOL)) refuse("dwell " + seconds + " s outside a drilling cycle that writes it");
  dwellTaken = 0;
}
function finite(v) { return typeof v === "number" && isFinite(v); }

// Refuse before the host can substitute an ordinary motion or comment for a
// record that requests a material change, spindle synchronization or probing.
function onRadiusCompensation() { refuse("unsupported control cutter compensation"); }
function onThreadCycle() { refuse("unsupported threading cycle"); }
function onThreadCycleEnd() { refuse("unsupported threading cycle"); }
function onPartLoading() { refuse("unsupported part loading"); }
function onPartUnloading() { refuse("unsupported part unloading"); }
function onPartTransfer() { refuse("unsupported part transfer"); }
function onProbe() { refuse("unsupported probing"); }
function onProbeMove() { refuse("unsupported probing"); }
function onProbeRetreat() { refuse("unsupported probing"); }
function onProbeGuard() { refuse("unsupported probing"); }
function onProbeResult() { refuse("unsupported probing"); }
function onPlasma() { refuse("unsupported plasma operation"); }
function onTorchOn() { refuse("unsupported torch operation"); }
function onTorchOff() { refuse("unsupported torch operation"); }
// The host also sends informational program notes here. Preserve their complete
// text (including the accuracy bound) and strip control-language delimiters.
// A WARN record still blocks the program through the failOnWarning manifest.
function onComment(text) {
  // Preserve word boundaries in multiline notes before the host replaces
  // non-printable characters with question marks.
  var singleLine = String(text || "").replace(/\s+/g, " ");
  var words = commentText(singleLine).match(/.{1,72}(?: |$)|.{1,72}/g) || [];
  for (var i = 0; i < words.length; ++i) block("; " + words[i].trim());
}

// ------------------------------------------------------------ smoothing
// #4095 (the Klartext use of the #4226 flags): a section's smoothing ask
// (PARAM Smoothing / SmoothingMode, #616) is cycle 32 TOLERANCE, 533 190-22
// section 8.10 (pages 509-511): "CYCL DEF 32.0 TOLERANCE", "CYCL DEF 32.1
// T<mm>" and, where the control takes it, "CYCL DEF 32.2 HSC-MODE:<0|1>
// TA<deg>" (0 finish, 1 rough; TA is the rotary-axis tolerance). The
// cycle is DEF active. A cycle 32 with T only gets HSC-MODE and TA 0 from
// the control. The resolver's g62Mode says if the control takes HSC-MODE
// ("option2": only with software option 2 in installed_options, which the
// manual states for 340 422 and the 340 49x software), and g62TMaxUm is the largest T
// on the 1 um grid (0: no cycle 32). T 0 is the machine builder's
// tolerance, so a T that rounds to 0 is refused. This post moves no
// rotary axis, so it writes TA0. A rough ask where HSC-MODE cannot be
// written is refused: this post fails on each warning. The section end
// resets the cycle (the manual: redefine it and answer the tolerance with
// NO ENT, which leaves "CYCL DEF 32.1" with no T), so that no tolerance
// goes into the next operation. docs/decisions/4095-itnc530-releases.md.
// For NC 340 422 the manual 375 738-24 puts the finish/rough parameter of
// cycle 32 in software option 2 (printed p6, p451) and shows the same
// 32.0/32.1/32.2 HSC-MODE TA words (p453), so its g62Mode is "option2".
var smoothActive = false;
function smoothRefuse(why) {
  refuse("smoothing " + why + " - refused, not posted");
}
function smoothOn() {
  if (section.Smoothing === undefined) {
    if (section.SmoothingMode !== undefined) smoothRefuse("mode " + section.SmoothingMode + " without a tolerance");
    return;
  }
  var who = "controller profile " + dialect.profile;
  var maxUm = Number(dialect.g62TMaxUm);
  if (!(maxUm > 0)) smoothRefuse("tolerance " + section.Smoothing + " mm: " + who + " has no cycle 32 TOLERANCE");
  var um = Math.round(Number(section.Smoothing.toFixed(3)) * 1000);
  if (!(um > 0)) {
    smoothRefuse("tolerance " + section.Smoothing + " mm writes T0 at 0.001 mm, which the control reads as the" +
      " machine builder's tolerance - the smallest T is 0.001 mm");
  }
  var t = String(Number((um / 1000).toFixed(3)));
  if (um > maxUm) {
    smoothRefuse("tolerance T" + t + " mm is above the largest T of " + who + " (" +
      String(Number((maxUm / 1000).toFixed(3))) + " mm)");
  }
  var mode = String(dialect.g62Mode);
  var opt2 = Array.isArray(dialect.options) && dialect.options.indexOf(2) >= 0;
  var hsc = mode === "yes" || (mode === "option2" && opt2);
  if (hsc && section.SmoothingMode === undefined) smoothRefuse("tolerance without a finish or rough mode");
  if (!hsc && section.SmoothingMode === "rough") {
    smoothRefuse("mode rough: " + who + (mode === "option2"
      ? " takes CYCL DEF 32.2 HSC-MODE only with software option 2 (HSC machining), which the machine file does not list"
      : " has no documented HSC-MODE") + "; ask for finish smoothing, or none");
  }
  block("CYCL DEF 32.0 TOLERANCE");
  block("CYCL DEF 32.1 T" + t);
  if (hsc) block("CYCL DEF 32.2 HSC-MODE:" + (section.SmoothingMode === "rough" ? "1" : "0") + " TA0");
  smoothActive = true;
}
function smoothOff() {
  if (!smoothActive) return;
  block("CYCL DEF 32.0 TOLERANCE");
  block("CYCL DEF 32.1");
  smoothActive = false;
}

// ------------------------------------------------------------ plate review (#6547)
var running = null;   // spindle and coolant still on from the last operation: {tool, rpm, flood, rigid}
var rigidTapped = false; // the operation used cycle 207: it runs the spindle itself
// #6547: the tip-height stop (M0 after the tool call of a new tool) is the
// installation's check that the tool and holder clear. It stays on by default;
// a shop that checks the tool length at the presetter can turn it off.
declaredOptions = {
  tipHeightStop: {
    type: "boolean",
    title: "Tip-height stop after a tool change",
    group: "Behavior",
    description: "Write the comments and an M0 stop to check the tool tip height after the TOOL CALL of a new tool. A call of the tool that is already in the spindle never writes it",
    default: true,
  },
};
function tipHeightStop() {
  return typeof postOptions === "undefined" || !postOptions || postOptions.tipHeightStop !== false;
}
