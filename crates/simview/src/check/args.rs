//! The command line of `camcraft-sim check` (#2586): each value is read
//! and refused by name here, before any file is judged.
//! Provenance: our own command line; G54..G59 are the RS-274/NGC work
//! offset words.

use std::collections::BTreeMap;

pub const USAGE: &str = "\
camcraft-sim check - judge a posted 3-axis G-code file (headless)

USAGE:
    camcraft-sim check <file.nc> --stock <box> --tools <T map> (--post <file.cps> | --dialect <name>)
                       [--machine <file.mch>] [--wcs G54=x,y,z]... [--fixture <box>]... [--cell <mm>]
                       [--start x,y,z] [--passive-m <M codes>] [--indexed-a +X|-X] [--comp radius|wear]
    camcraft-sim check <file.nc> --job <directory|project> (--post <file.cps> | --dialect <name>)
                       [--setup <name>] [--machine <file.mch>] [--wcs G54=x,y,z]... [--cell <mm>]
                       [--start x,y,z] [--passive-m <M codes>] [--comp radius|wear]

    --job      the sim job of one setup, which gives the stock, the tools, the workholding
               and the work offset: a camcraft.sim-bundle.v1 directory in the setup frame, or
               a .cc or .camproj project (the camcraft-cli beside camcraft-sim writes the job
               to a temporary folder, and it is removed). --stock, --tools, --fixture and
               --indexed-a are refused with it, and so is a program that uses another work
               offset than the job's, or G10, G52 or G92. What the job does not state
               exactly is named as not judged (a mesh stock, a tool with no holder, no
               workholding or a partial list of it). Exit 0 does not say that the program
               matches the job's planned toolpaths or spares its part: neither is compared
    --setup    the setup of the project; needed when it has more than one
    <box>      x0,y0,z0,x1,y1,z1 in mm, in the frame of the program's first work offset
    <T map>    T1=6,T2=10:ball,T3=8:flute=20:holder=40x50:shank=8x30,T4=6:probe
               the diameter in mm, then optional words: `ball`, `probe`, `flute=<length>`,
               `shank=<diameter>x<length>`, `holder=<diameter>x<length>`,
               `center-cut` or `no-center-cut` (the tool has an edge at its centre, or has
               none; a `ball` tool has one). A straight plunge into material by a tool
               that states neither is not judged
    --post     the post's manifest gives the dialect, units, work offsets and kinds served
    --dialect  rs274, linuxcnc, fanuc, haas, tormach, grblhal, tinyg or carvera (overrides the post's)
    --machine  the machine file: travel limits and the machine model (its URDF model
               where the file states kinematics.default.urdf, else a generated one)
    --wcs      the machine position of a work offset (one for each offset)
    --fixture  a fixture box, in the frame of the stock
    --cell     the stock grid cell in mm (default: from the smallest tool)
    --start    the tool tip before the first move, in mm, in the frame of its work offset;
               without it (or when the first move is not a G0 or G1 in G90 that states
               X, Y and Z) the first move sweep is not judged, and the exit is not 0
    --passive-m  machine M codes that move no axis, such as 10,11 or M10,M11 (a clamp,
               a door); each one is kept and moves nothing. A code that the parser
               reads (M0 to M9, M30, M88, M89) or M98/M99 is refused
    --indexed-a  the machine has an indexed A axis about X, through the work offset's
               Y0 Z0: +X (or X) for the ISO 841 sense, -X for the reversed one. An A word
               alone on a block turns the part. The moves cut at an A index other than 0
               are judged on the stock in the part frame (--stock states the part at A0)
               and against the X, Y and Z travel at their program words; the fixtures and
               the machine model are not judged on them
    --comp     what the D register of a G41/G42 program holds; D<n> belongs to T<n>:
               radius (control: D<n> is the --tools radius of T<n>, the program is the
               contour) or wear (the program is the cutter-centre path, D<n> is 0). Without
               it a G41/G42 program is refused: the two readings cut a full radius apart

EXIT:
    0  each check ran and passed (this needs --start)
    1  bad input (a file that cannot be read, a malformed value, a word the slice refuses)
    2  a check failed (each finding names its NC line)
    3  one or more checks were not judged (each is named)
";

/// One tool of the T map, in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolSpec {
    pub diameter: f64,
    pub ball: bool,
    /// A touch probe: it measures and removes no stock, so a stopped spindle is not a finding (#7966).
    pub probe: bool,
    pub flute: Option<f64>,
    /// (diameter, length)
    pub shank: Option<(f64, f64)>,
    /// (diameter, length)
    pub holder: Option<(f64, f64)>,
    /// The tool has an edge at its centre (#7967); `None`: not stated.
    pub center_cut: Option<bool>,
}

/// The parsed command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub program: String,
    pub machine: Option<String>,
    pub post: Option<String>,
    pub dialect: Option<String>,
    /// x0, y0, z0, x1, y1, z1
    pub stock: [f64; 6],
    pub tools: BTreeMap<u32, ToolSpec>,
    /// Offset number (1 = G54 .. 6 = G59) to its machine position.
    pub wcs: BTreeMap<u8, [f64; 3]>,
    pub fixtures: Vec<[f64; 6]>,
    pub cell: Option<f64>,
    /// The tool tip before the first move, in its work frame.
    pub start: Option<[f64; 3]>,
    /// Machine M codes that move no axis (`--passive-m`, #4723).
    pub passive_m: Vec<u16>,
    /// `--indexed-a` (#5091): the machine's indexed A axis about X.
    pub indexed_a: Option<camcraft_gcode::IndexedA>,
    /// `--comp` (#4784): what the program's D register holds.
    pub comp: Option<camcraft_gcode::DReading>,
    /// `--job` (#2588): the sim job that gives `stock`, `tools` and `fixtures`, which
    /// then stay empty.
    pub job: Option<String>,
    /// `--setup`: the setup of a `--job` project.
    pub setup: Option<String>,
}

/// What the command line asks for: a run, or the help text.
pub enum Parsed {
    Run(Box<Args>),
    Help,
}

/// Read the arguments after the word `check`.
pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut a = Args::default();
    let (mut stock, mut tools) = (None, false);
    let mut it = args.iter();
    while let Some(word) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or_else(|| format!("{name} needs a value"));
        match word.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "--job" => {
                if a.job.replace(value("--job")?).is_some() {
                    return Err("--job is given two times".into());
                }
            }
            "--setup" => {
                if a.setup.replace(value("--setup")?).is_some() {
                    return Err("--setup is given two times".into());
                }
            }
            "--machine" => a.machine = Some(value("--machine")?),
            "--post" => a.post = Some(value("--post")?),
            "--dialect" => a.dialect = Some(value("--dialect")?),
            "--stock" => stock = Some(boxed("--stock", &value("--stock")?)?),
            "--fixture" => a.fixtures.push(boxed("--fixture", &value("--fixture")?)?),
            "--tools" => {
                tool_map(&value("--tools")?, &mut a.tools)?;
                tools = true;
            }
            "--wcs" => {
                let (n, at) = wcs(&value("--wcs")?)?;
                if a.wcs.insert(n, at).is_some() {
                    return Err(format!("--wcs states G{} two times", 53 + u32::from(n)));
                }
            }
            "--cell" => {
                let v = value("--cell")?;
                a.cell = Some(number("--cell", &v).filter(|c| *c > 0.0).ok_or("--cell must be a positive number")?);
            }
            "--start" => {
                let v = numbers("--start", &value("--start")?, ',', 3)?;
                if a.start.replace([v[0], v[1], v[2]]).is_some() {
                    return Err("--start is given two times".into());
                }
            }
            "--passive-m" => passive_m(&value("--passive-m")?, &mut a.passive_m)?,
            "--indexed-a" => {
                let reversed = match value("--indexed-a")?.trim() {
                    "+X" | "X" | "+x" | "x" => false,
                    "-X" | "-x" => true,
                    other => return Err(format!("--indexed-a needs +X or -X (the A axis turns about X), not {other:?}")),
                };
                if a.indexed_a.replace(camcraft_gcode::IndexedA { reversed }).is_some() {
                    return Err("--indexed-a is given two times".into());
                }
            }
            "--comp" => {
                let v = value("--comp")?;
                let reading = camcraft_gcode::DReading::from_name(&v).ok_or_else(|| format!("--comp needs radius or wear, not {v:?}"))?;
                if a.comp.replace(reading).is_some() {
                    return Err("--comp is given two times".into());
                }
            }
            o if o.starts_with("--") => return Err(format!("unknown option {o:?} (try check --help)")),
            o if a.program.is_empty() => a.program = o.to_owned(),
            o => return Err(format!("one G-code file only: {o:?} is a second one (try check --help)")),
        }
    }
    if a.program.is_empty() {
        return Err("expected a G-code file (try check --help)".into());
    }
    super::job::check_options(&a, stock.is_some(), tools)?;
    if a.job.is_none() {
        a.stock = stock.ok_or("--stock is required: the stock box x0,y0,z0,x1,y1,z1")?;
        if !tools {
            return Err("--tools is required: a T map such as T1=6,T2=10:ball".into());
        }
    }
    if a.post.is_none() && a.dialect.is_none() {
        return Err("name the post (--post <file.cps>) or the dialect (--dialect <name>)".into());
    }
    Ok(Parsed::Run(Box::new(a)))
}

/// A finite number, or `None`.
fn number(_name: &str, s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Finite numbers separated by `sep`, exactly `n` of them.
fn numbers(name: &str, s: &str, sep: char, n: usize) -> Result<Vec<f64>, String> {
    let v: Vec<Option<f64>> = s.split(sep).map(|w| number(name, w)).collect();
    if v.len() != n || v.iter().any(Option::is_none) {
        return Err(format!("{name} needs {n} finite numbers separated by '{sep}', not {s:?}"));
    }
    Ok(v.into_iter().flatten().collect())
}

/// A box x0,y0,z0,x1,y1,z1 with each minimum under its maximum.
fn boxed(name: &str, s: &str) -> Result<[f64; 6], String> {
    let v = numbers(name, s, ',', 6)?;
    let b = [v[0], v[1], v[2], v[3], v[4], v[5]];
    if !(b[0] < b[3] && b[1] < b[4] && b[2] < b[5]) {
        return Err(format!("{name} needs x0 < x1, y0 < y1, z0 < z1, not {s:?}"));
    }
    Ok(b)
}

/// `G54=x,y,z`: the offset number (1..6) and its machine position.
fn wcs(s: &str) -> Result<(u8, [f64; 3]), String> {
    let (word, at) = s.split_once('=').ok_or_else(|| format!("--wcs needs G54=x,y,z, not {s:?}"))?;
    let n = match word.trim().to_ascii_uppercase().as_str() {
        "G54" => 1,
        "G55" => 2,
        "G56" => 3,
        "G57" => 4,
        "G58" => 5,
        "G59" => 6,
        other => return Err(format!("--wcs names {other:?}: use G54 to G59")),
    };
    let v = numbers("--wcs", at, ',', 3)?;
    Ok((n, [v[0], v[1], v[2]]))
}

/// `10,11` or `M10,M11` into `out`: each item is a whole M code 0..65535.
/// The parser refuses a code that it reads itself (#4723).
fn passive_m(s: &str, out: &mut Vec<u16>) -> Result<(), String> {
    for item in s.split(',').map(str::trim) {
        let digits = item.strip_prefix(['M', 'm']).unwrap_or(item);
        let code = digits
            .parse::<u16>()
            .ok()
            .filter(|_| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| format!("--passive-m needs M codes such as 10,11 or M10,M11 (0 to 65535), not {item:?}"))?;
        out.push(code);
    }
    Ok(())
}

/// A positive length, by the name of its word.
fn length(word: &str, s: &str) -> Result<f64, String> {
    number(word, s).filter(|v| *v > 0.0).ok_or_else(|| format!("--tools: {word} must be a positive length, not {s:?}"))
}

/// `<diameter>x<length>`, each positive.
fn band(word: &str, s: &str) -> Result<(f64, f64), String> {
    let (d, l) = s.split_once(['x', 'X']).ok_or_else(|| format!("--tools: {word} needs <diameter>x<length>, not {s:?}"))?;
    Ok((length(word, d)?, length(word, l)?))
}

/// `T1=6,T2=10:ball,...` into `out`. A tool stated two times refuses.
fn tool_map(s: &str, out: &mut BTreeMap<u32, ToolSpec>) -> Result<(), String> {
    if s.to_ascii_lowercase().ends_with(".camtools") {
        return Err(format!(
            "--tools {s:?}: a .camtools library is not read yet (#4465: its reader is in camcraft-app, \
             and it states no T numbers); give a T map such as T1=6,T2=10:ball"
        ));
    }
    for item in s.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let (t, rest) = item.split_once('=').ok_or_else(|| format!("--tools: {item:?} needs T<n>=<diameter>"))?;
        let n = t
            .trim()
            .strip_prefix(['T', 't'])
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or_else(|| format!("--tools: {t:?} is not a tool number such as T1"))?;
        let mut words = rest.split(':');
        let d = length(&format!("T{n} diameter"), words.next().unwrap_or_default())?;
        let mut spec = ToolSpec { diameter: d, ball: false, probe: false, flute: None, shank: None, holder: None, center_cut: None };
        for w in words {
            match w.split_once('=') {
                None if w == "ball" => spec.ball = true,
                None if w == "probe" => spec.probe = true,
                None if w == "center-cut" || w == "no-center-cut" => {
                    if spec.center_cut.replace(w == "center-cut").is_some() {
                        return Err(format!("--tools: T{n} states center-cut or no-center-cut two times"));
                    }
                }
                Some(("flute", v)) => spec.flute = Some(length("flute", v)?),
                Some(("shank", v)) => spec.shank = Some(band("shank", v)?),
                Some(("holder", v)) => spec.holder = Some(band("holder", v)?),
                _ => return Err(format!("--tools: T{n}: unknown word {w:?} (ball, probe, flute=, shank=, holder=, center-cut, no-center-cut)")),
            }
        }
        if spec.ball {
            spec.center_cut.get_or_insert(true);
        }
        if out.insert(n, spec).is_some() {
            return Err(format!("--tools states T{n} two times"));
        }
    }
    if out.is_empty() {
        return Err("--tools states no tool".into());
    }
    Ok(())
}
