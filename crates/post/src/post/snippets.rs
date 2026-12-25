//! Built-in post snippets (#2072 slice 1): short hook fragments that a
//! post author copies into a `.cps` script.
//!
//! Provenance: original text, written from the RS-274 / ISO 6983 word
//! forms (NIST RS274NGC interpreter, version 3: G0-G3, G17, G20/G21,
//! G40, G49, G53, G54-G59, G80-G83, G90, M3, M5, M6, M8, M9, M30) and
//! this repository's own hook contract (`docs/CNC-INTERMEDIATE.md`, "The
//! hook contract"). No text from another CAM product.
//!
//! A snippet is a fragment of top-level `function` declarations, plus a
//! `var snippet...` where a snippet keeps state between hooks.
//! It runs on top of [`BLANK_TEMPLATE`] (see [`compose`]): the template
//! gives the manifest keys and an empty stub for every hook, and the
//! fragment, written after it, replaces the stubs of the hooks it
//! defines. No two snippets define the same name, so a post may
//! take any set of them together. A snippet that cannot write a block
//! safely refuses with `throw new Error(...)`, the engine's refusal
//! shape (a `message()` is only a counted warning). Nothing in the
//! shipped posts calls this module.

use super::preview::BLANK_TEMPLATE;

/// One built-in snippet: its library entry and its hook fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinSnippet {
    /// Stable id, kebab-case.
    pub id: &'static str,
    /// The name a library shows.
    pub name: &'static str,
    /// The library group: `Program`, `Tool`, `Motion`, `Cycle` or `Setup`.
    pub category: &'static str,
    /// One line on what the fragment writes and what it refuses.
    pub description: &'static str,
    /// The JS fragment: top-level `function` declarations and `var snippet...` state.
    pub code: &'static str,
}

/// The snippet with this id, if any.
#[must_use]
pub fn find(id: &str) -> Option<&'static BuiltinSnippet> {
    BUILTIN_SNIPPETS.iter().find(|s| s.id == id)
}

/// A whole script: [`BLANK_TEMPLATE`] with each fragment after it, in
/// order, so each fragment's hooks replace the template's empty stubs.
#[must_use]
pub fn compose(snippets: &[&BuiltinSnippet]) -> String {
    let mut cps = String::from(BLANK_TEMPLATE);
    for s in snippets {
        cps.push_str("\n// snippet: ");
        cps.push_str(s.id);
        cps.push('\n');
        cps.push_str(s.code);
    }
    cps
}

/// The built-in library, in the order a program uses the hooks.
pub const BUILTIN_SNIPPETS: &[BuiltinSnippet] = &[
    BuiltinSnippet {
        id: "program-start",
        name: "Program start",
        category: "Program",
        description: "Writes the % mark, the O-number, the units word from the machine file and a modal safety block (G90 G17 G40 G49 G80 G94); retracts Z in machine coordinates when the machine states a safe retract.",
        code: r#"
function snippetStartLength(v) { return machine.units === "inch" ? v / 25.4 : v; }
function onOpen() {
  if (machine.units !== "mm" && machine.units !== "inch") {
    throw new Error("program-start snippet: machine units '" + machine.units + "' are neither mm nor inch");
  }
  writeln("%");
  var n = String(programNumber);
  while (n.length < 4) n = "0" + n;
  writeBlock("O" + n);
  writeBlock(machine.units === "inch" ? "G20" : "G21");
  writeBlock("G90", "G17", "G40", "G49", "G80", "G94");
  if (machine.safeRetractZ !== null && machine.safeRetractZ !== undefined) {
    writeBlock("G53", "G0", "Z" + formatUnit(snippetStartLength(Number(machine.safeRetractZ)), 4));
  }
}
"#,
    },
    BuiltinSnippet {
        id: "program-end",
        name: "Program end",
        category: "Program",
        description: "Stops the spindle and the coolant, retracts Z in machine coordinates when the machine states a safe retract, ends the program with M30 and closes it with %.",
        code: r#"
function snippetEndLength(v) { return machine.units === "inch" ? v / 25.4 : v; }
function onClose() {
  writeBlock("M5");
  writeBlock("M9");
  if (machine.safeRetractZ !== null && machine.safeRetractZ !== undefined) {
    writeBlock("G53", "G0", "Z" + formatUnit(snippetEndLength(Number(machine.safeRetractZ)), 4));
  }
  writeBlock("M30");
  writeln("%");
}
"#,
    },
    BuiltinSnippet {
        id: "comments",
        name: "Comments",
        category: "Program",
        description: "Writes every comment the engine sends (model warnings included) as an RS-274 ( ) comment, its full text kept.",
        code: r#"
function onComment(s) { writeComment(commentText(s)); }
"#,
    },
    BuiltinSnippet {
        id: "tool-change",
        name: "Tool change",
        category: "Tool",
        description: "Writes a comment with the tool name, T<n> M6 and G43 H<n> (the tool's length offset, so each Z after it is the tool tip); refuses a tool number that is not a whole number from 1.",
        code: r#"
function onToolChange(number, name) {
  var t = Number(number);
  if (!(t >= 1) || Math.floor(t) !== t) {
    throw new Error("tool-change snippet: tool number '" + number + "' is not a whole number from 1");
  }
  writeComment("T" + t + " " + commentText(name));
  writeBlock("T" + t, "M6");
  writeBlock("G43", "H" + t);
}
"#,
    },
    BuiltinSnippet {
        id: "spindle-speed",
        name: "Spindle speed",
        category: "Tool",
        description: "Writes S<rpm> M3; refuses a speed that is not above zero and a speed above the machine's spindle maximum when the machine states one.",
        code: r#"
function onSpindleSpeed() {
  var rpm = Number(properties.SpindleSpeed);
  if (!(rpm > 0) || !isFinite(rpm)) {
    throw new Error("spindle-speed snippet: spindle speed '" + properties.SpindleSpeed + "' is not above zero");
  }
  if (machine.spindleMax > 0 && rpm > machine.spindleMax) {
    throw new Error("spindle-speed snippet: " + rpm + " rpm is above the machine's spindle maximum of " + machine.spindleMax + " rpm");
  }
  writeBlock("S" + Math.round(rpm), "M3");
}
"#,
    },
    BuiltinSnippet {
        id: "coolant",
        name: "Flood coolant",
        category: "Tool",
        description: "Turns on the machine's own flood code before the first move of each section and writes M9 at the section end; refuses a machine that states no flood coolant.",
        code: r#"
function snippetFloodCode() {
  var list = machine.coolants || [];
  for (var i = 0; i < list.length; i++) {
    var c = list[i];
    var name = typeof c === "string" ? c : String(c.name || "");
    var code = typeof c === "string" ? "" : String(c.mCode || "");
    if (name.toLowerCase() === "flood" && /^M[0-9]+$/.test(code)) return code;
  }
  return null;
}
var snippetCoolantOn = false;
function onCommand() {
  if (snippetCoolantOn) return;
  var code = snippetFloodCode();
  if (code === null) {
    throw new Error("coolant snippet: the machine file states no flood coolant code");
  }
  writeBlock(code);
  snippetCoolantOn = true;
}
function onSectionEnd() { if (snippetCoolantOn) writeBlock("M9"); snippetCoolantOn = false; }
"#,
    },
    BuiltinSnippet {
        id: "linear-motion",
        name: "Rapid and linear moves",
        category: "Motion",
        description: "Writes G0 X Y Z for rapids and G1 X Y Z F for feeds and plunges, in the machine's units; leaves out a canned cycle's own chain when the drill-cycle snippet is in the post; refuses a feed move without a feed.",
        code: r#"
function snippetLinearLength(v) { return formatUnit(machine.units === "inch" ? Number(v) / 25.4 : Number(v), 4); }
function snippetLinearFeed(f) {
  if (!(Number(f) > 0)) {
    throw new Error("linear-motion snippet: a feed move has no feed rate");
  }
  return machine.units === "inch" ? formatUnit(Number(f) / 25.4, 2) : formatFeed(Number(f));
}
function onRapid() {
  if (typeof snippetCycleChain === "function" && snippetCycleChain(true)) return;
  writeBlock("G0", "X" + snippetLinearLength(properties.X), "Y" + snippetLinearLength(properties.Y), "Z" + snippetLinearLength(properties.Z));
}
function onLinear() {
  if (typeof snippetCycleChain === "function" && snippetCycleChain(false)) return;
  writeBlock("G1", "X" + snippetLinearLength(properties.X), "Y" + snippetLinearLength(properties.Y), "Z" + snippetLinearLength(properties.Z),
    "F" + snippetLinearFeed(properties.FeedRate));
}
function onPlunge() { onLinear(); }
"#,
    },
    BuiltinSnippet {
        id: "arc-motion",
        name: "Arcs in the XY plane",
        category: "Motion",
        description: "Writes G17 G2/G3 X Y Z I J F with I J the centre less the start point; refuses an arc in the XZ or YZ plane and an arc without a feed.",
        code: r#"
function snippetArcLength(v) { return formatUnit(machine.units === "inch" ? Number(v) / 25.4 : Number(v), 4); }
function onCircular() {
  if (typeof snippetCycleChain === "function" && snippetCycleChain(false)) return;
  if (properties.CircularPlane !== "XY") {
    throw new Error("arc-motion snippet: an arc in the " + properties.CircularPlane + " plane is not supported, only XY");
  }
  var f = Number(properties.FeedRate);
  if (!(f > 0)) {
    throw new Error("arc-motion snippet: an arc has no feed rate");
  }
  var c = properties.IJKIncrement;
  var i = Number(c.I) - Number(properties.StartX);
  var j = Number(c.J) - Number(properties.StartY);
  writeBlock("G17", properties.CircularDirection === "CCW" ? "G3" : "G2",
    "X" + snippetArcLength(properties.X), "Y" + snippetArcLength(properties.Y), "Z" + snippetArcLength(properties.Z),
    "I" + snippetArcLength(i), "J" + snippetArcLength(j),
    "F" + (machine.units === "inch" ? formatUnit(f / 25.4, 2) : formatFeed(f)));
}
"#,
    },
    BuiltinSnippet {
        id: "drill-cycle",
        name: "Drilling cycles",
        category: "Cycle",
        description: "Writes G99 G81 (or G82 with a dwell) for drill and spot holes, G99 G83 with Q for peck and deep holes, and G80 after each hole; the motion snippets then leave out the hole's own chain (its XY, at or below R); refuses every other cycle type, and a cut that leaves the hole before a rapid.",
        code: r#"
function snippetCycleLength(v) { return formatUnit(machine.units === "inch" ? Number(v) / 25.4 : Number(v), 4); }
var snippetCycleHole = null;
function snippetCycleChain(rapid) {
  var h = snippetCycleHole;
  if (h === null) return false;
  if (Math.abs(Number(properties.X) - h.x) < 1e-6 && Math.abs(Number(properties.Y) - h.y) < 1e-6
      && Number(properties.Z) <= h.r + 1e-6) {
    return true;
  }
  snippetCycleHole = null;
  if (!rapid) {
    throw new Error("drill-cycle snippet: a cutting move leaves the hole at X" + h.x + " Y" + h.y + " before a rapid ends the cycle's chain");
  }
  return false;
}
function onSection() { snippetCycleHole = null; }
function onCyclePoint() {
  snippetCycleHole = null;
  var type = properties.CycleType;
  var words = ["G99"];
  var dwell = Number(properties.P) || 0;
  if (type === "DRILL" || type === "SPOT") {
    words.push(dwell > 0 ? "G82" : "G81");
  } else if (type === "PECK" || type === "DEEP") {
    if (!(Number(properties.Q) > 0)) {
      throw new Error("drill-cycle snippet: a " + type + " cycle has no peck depth");
    }
    words.push("G83");
  } else {
    throw new Error("drill-cycle snippet: cycle type " + type + " is not supported, only DRILL, SPOT, PECK and DEEP");
  }
  words.push("X" + snippetCycleLength(properties.X), "Y" + snippetCycleLength(properties.Y),
    "Z" + snippetCycleLength(properties.Z), "R" + snippetCycleLength(properties.R));
  if (words[1] === "G83") words.push("Q" + snippetCycleLength(properties.Q));
  if (words[1] === "G82") words.push("P" + formatUnit(dwell, 3));
  var f = Number(properties.FeedRate);
  if (f > 0) words.push("F" + (machine.units === "inch" ? formatUnit(f / 25.4, 2) : formatFeed(f)));
  writeBlock.apply(null, words);
  snippetCycleHole = { x: Number(properties.X), y: Number(properties.Y), r: Number(properties.R) };
}
function onCycleEnd() { writeBlock("G80"); }
"#,
    },
    BuiltinSnippet {
        id: "work-offset",
        name: "Work offset",
        category: "Setup",
        description: "Writes the setup's work offset word (G54 to G59) when the stream states one; refuses any other value.",
        code: r#"
function onParameter(name, value) {
  if (name !== "WorkOffset") return;
  var w = String(value);
  if (!/^G5[4-9]$/.test(w)) {
    throw new Error("work-offset snippet: work offset '" + w + "' is not one of G54 to G59");
  }
  writeBlock(w);
}
"#,
    },
];
