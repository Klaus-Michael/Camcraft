//! Shared validation and emission helper for user-supplied
//! `programStartLines` / `programEndLines` post options (#7217).
//!
//! Provenance: RS-274 / ISO 6983 tracked machine-state words per #7216/#7217,
//! LinuxCNC remap manual and G-code overview, grblHAL wiki (active
//! comments: `py,`, `abort,`, the log and probe files) per #7992;
//! original clean-room JS prelude helper.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
///
/// The guard is an allow-list (review 6414333564): a deny-list of words
/// always misses the next word that someone did not think of (`G51`
/// scaling, `G16` polar, `G65` macro call, a builder's own sub-call M code).
/// It reads each line as RS-274 words (a letter and its number), not as a
/// text prefix, so a line number or a missing space cannot hide a word
/// (`N10G1X5`, `G1.`, `G01X5`). First, each character of the line, also in
/// a comment, must be printable ASCII or a tab: the line is written as it
/// is, and a control that reads a carriage return (or U+2028, U+0085 ...)
/// as the end of a block would run the words after it. Then each `( ... )`
/// comment is refused (#7992) whose text, with its spaces removed and in
/// any case, starts with:
/// - `PY`: LinuxCNC runs the Python text of a `py,` hot comment (remap
///   manual); each other word of this family (`pyrun,`, `pyreload`) too;
/// - `ABORT,`: it stops the program (LinuxCNC remap manual; grblHAL wiki
///   "Expressions and flow control", error 253);
/// - `RPY`: a LinuxCNC comment that sets the orientation of later moves;
/// - `LOGOPEN`, `LOGAPPEND`, `PROBEOPEN`: they open a file on the control
///   at a path typed in the line, and `LOGOPEN` empties it (LinuxCNC G-code
///   overview).
///
/// `MSG`, `DEBUG`, `PRINT`, `LOG,`, `LOGCLOSE`, `PROBECLOSE` and each other
/// comment pass. After the `( ... )`
/// comments are removed, the whole line must be made of these words, else
/// it is refused:
/// - `N` with a number (a line number);
/// - `G4` (dwell), the one G word that the option is for;
/// - an `M` word with a plain number that is not on the program-flow list:
///   stop or end (`M0`-`M2`, `M30`, `M60`), spindle and tool (`M3`-`M6`,
///   `M13`, `M14`, `M19`, `M29` rigid tap, `M61` set the current tool), a
///   restore of the modal state (`M72`, `M73`), sub-program and macro calls,
///   jumps and repeats (`M47`, `M96`-`M99`, `M198`, `M199`);
/// - `P`, `Q` and `L` with a number, only on a line that has `G4` or an
///   allowed `M` word (the dwell time or the argument of the M code).
///
/// Each other letter (axis, `T`, `S`, `F`, `H`, `D`, `R`, `O`, `I`-`K` ...),
/// a letter without a number, a stray digit, `#`, `[`, `=`, `/`, `%`, an open
/// comment and text after `;` is refused. `;` is not taken as a comment:
/// a control or a DNC tool that reads it as the end of a block would run
/// the words after it, so the line is refused when text follows it.
pub const PROGRAM_LINES_JS: &str = r##"
var PROGRAM_LINES_M_REFUSED = [0, 1, 2, 3, 4, 5, 6, 13, 14, 19, 29, 30, 47,
  60, 61, 72, 73, 96, 97, 98, 99, 198, 199];
function programLineForbiddenWord(line) {
  var odd = /[^\x20-\x7E\t]/.exec(line);
  if (odd !== null) {
    var code = odd[0].charCodeAt(0).toString(16).toUpperCase();
    return "character U+" + ("0000" + code).slice(-4);
  }
  var comments = line.match(/\([^)]*\)/g) || [];
  for (var c = 0; c < comments.length; c++) {
    var body = comments[c].slice(1, -1).replace(/\s+/g, "").toUpperCase();
    if (/^(PY|ABORT,|RPY|LOGOPEN|LOGAPPEND|PROBEOPEN)/.test(body)) return "comment that the control runs: " + comments[c];
  }
  var text = line.replace(/\([^)]*\)/g, " ").toUpperCase();
  var semi = text.indexOf(";");
  if (semi >= 0) {
    if (text.slice(semi + 1).trim()) return ";" + text.slice(semi + 1).trim();
    text = text.slice(0, semi);
  }
  var word = /^\s*([A-Z])\s*([-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+))/;
  var hasCode = false;
  var args = [];
  var rest = text;
  while (rest.trim()) {
    var m = word.exec(rest);
    if (m === null) return rest.trim().split(/\s+/)[0];
    rest = rest.slice(m[0].length);
    var letter = m[1];
    var value = m[2];
    var num = parseFloat(value);
    if (isNaN(num)) return letter + value;
    if (letter === "N") continue;
    if (letter === "P" || letter === "Q" || letter === "L") { args.push(letter + value); continue; }
    if (letter === "G") {
      if (num !== 4) return letter + value;
      hasCode = true;
      continue;
    }
    if (letter === "M") {
      if (!/^[0-9]+$/.test(value)) return letter + value;
      if (PROGRAM_LINES_M_REFUSED.indexOf(parseInt(value, 10)) >= 0) return letter + value;
      hasCode = true;
      continue;
    }
    return letter + value;
  }
  if (args.length > 0 && !hasCode) return args[0];
  return null;
}
function programLines(raw, label) {
  if (raw === null || raw === undefined) return [];
  var text = String(raw);
  if (!text.trim()) return [];
  var lines = text.split(/\r?\n/);
  var out = [];
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i].trim();
    if (!line) continue;
    var bad = programLineForbiddenWord(line);
    if (bad !== null) {
      var shown = line.replace(/[^\x20-\x7E\t]/g, "?");
      throw new Error(label + " refuses line " + (i + 1) + " ('" + shown + "'): only M codes, G4 dwell, N, P/Q/L arguments and comments in plain ASCII may pass (" + bad + ")");
    }
    out.push(line);
  }
  return out;
}
function writeProgramLines(lines) {
  for (var i = 0; i < lines.length; i++) writeln(lines[i]);
}
function writeStartProgramLines() {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions : {};
  programLines(o.programEndLines, "Program end lines");
  writeProgramLines(programLines(o.programStartLines, "Program start lines"));
}
function writeEndProgramLines() {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions : {};
  writeProgramLines(programLines(o.programEndLines, "Program end lines"));
}
"##;
