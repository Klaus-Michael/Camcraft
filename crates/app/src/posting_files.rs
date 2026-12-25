//! The shipped post scripts and machine library by name, read from disk
//! at run time through `camcraft_post::data_dir` (#2282): the desktop
//! executable holds no compiled-in post script or machine file. The
//! browser build (`wasm32`) has no disk and keeps a compiled-in copy.
//!
//! Provenance: our own registry; the file layout is the release
//! packages' `assets/posts` and `assets/machines` beside the executable.

use camcraft_post::data_dir::DataFiles;
use camcraft_post::data_scan::FolderScan;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// A shipped data file, by its file name inside its `assets/<kind>`
/// directory. A type of its own so no caller takes the name for the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetFile(pub &'static str);

impl AsRef<str> for AssetFile {
    fn as_ref(&self) -> &str {
        self.0
    }
}

/// The default machine's file in `assets/machines`: a plain 3-axis VMC.
pub const DEFAULT_MCH_FILE: AssetFile = AssetFile("3axis-vmc.mch");

/// The post scripts that ship with the app (name, file in `assets/posts`),
/// read from disk at run time (#2282, [`builtin_post_text`]). `PostRef::Builtin` means
/// the first entry (the default document's post, the meaning of a
/// project with no post key); a named built-in addresses an entry by
/// name, which survives registry growth the way an index never could.
/// Entry 0 is Fanuc and stays Fanuc - the goldens and every pre-stage-B
/// file say so.
pub const BUILTINS: &[(&str, AssetFile)] = &[
    ("Fanuc", AssetFile("fanuc.cps")),
    ("Haas", AssetFile("haas.cps")),
    ("Siemens 840D", AssetFile("sinumerik.cps")),
    ("Siemens 810M", AssetFile("sinumerik-810m.cps")),
    ("Heidenhain", AssetFile("heidenhain.cps")),
    ("Mazak", AssetFile("mazak.cps")),
    ("Tormach PathPilot", AssetFile("tormach.cps")),
    // #710: grbl-family controllers (hobby and small-shop routers and mills).
    ("grblHAL", AssetFile("grblhal.cps")),
    // Synthetos TinyG: the other grbl-family controller, no canned cycles, M0 after each tool change.
    ("TinyG", AssetFile("tinyg.cps")),
    // #2303: stock LinuxCNC (RS274NGC as linuxcnc.org documents it), no PathPilot conventions.
    ("LinuxCNC", AssetFile("linuxcnc.cps")),
    // #2481: classic Grbl 1.1 - no canned cycles (drilling as plain moves), M0 tool change, 80-character lines.
    ("Grbl 1.1", AssetFile("grbl.cps")),
    // #3192: FluidNC (ESP32, grbl-derived) - the Grbl 1.1 words, M0 tool change; not verified on a machine.
    ("FluidNC", AssetFile("fluidnc.cps")),
    ("Doosan DNM", AssetFile("doosan-dnm.cps")),
    ("Makera Carvera", AssetFile("carvera.cps")),
    ("Mach4", AssetFile("mach4.cps")),
    // #1914: RichAuto DSP A11 routers (Laguna Swift, Grizzly) - one tool, drilling as plain moves, the .mmg block format.
    ("RichAuto DSP A11", AssetFile("richauto.cps")),
    // #2482: Mach3 Mill, 3-axis - canned cycles with G98, T M6 + G43 H, dwell unit by option.
    ("Mach3", AssetFile("mach3.cps")),
    // #6316: Centroid CNC12 / Acorn Mill, 3-axis (drafted; not yet verified on a machine).
    ("Centroid CNC12 Mill", AssetFile("centroid-mill.cps")),
    ("Heidenhain Klartext", AssetFile("heidenhain-klartext.cps")),
    ("Fanuc Lathe", AssetFile("fanuc-lathe.cps")),
    // #6330: Haas classic and NGC lathe post (drafted; requires air cut report before supported).
    ("Haas Lathe", AssetFile("haas-lathe.cps")),
    ("Tormach PathPilot Lathe", AssetFile("tormach-lathe.cps")),
    // #6332: Siemens Sinumerik 801T / 808D turning (Siemens mode); drafted, not verified on a control.
    ("Siemens Sinumerik Lathe", AssetFile("sinumerik-lathe.cps")),
    // #6316: Centroid CNC12 / Acorn Lathe, 2-axis turning (drafted; not yet verified on a machine).
    ("Centroid CNC12 Lathe", AssetFile("centroid-lathe.cps")),
    // #6331: Doosan / DN Solutions Puma 2-axis X/Z single-turret lathe (FANUC system A); drafted, not yet verified on a machine.
    ("Doosan Puma Lathe", AssetFile("doosan-puma-lathe.cps")),
    // #671: the plasma dialect, from UM10720 §6-7 and the PathPilot
    // post guidelines; it serves plasma tables only (`PLASMA_POSTS`).
    ("Tormach PathPilot Plasma", AssetFile("tormach-plasma.cps")),
    // #533: the generic RS-274 wire EDM post; every EDM code is the
    // machine's `edm.codes` (#290 D5). It serves wire EDMs only.
    ("Generic ISO Wire EDM", AssetFile("wire-iso.cps")),
    // #617: the Sodick 2-axis wire post, its words from Sodick's 1998
    // operation manual (Mark 21 / EX21); not verified on a control.
    ("Sodick Wire EDM (Mark 21)", AssetFile("sodick-wire.cps")),
    // #4045: the Sodick LN2W dialect (AQ400L / AQ600L): the start sequence
    // of a machine owner, vertical 2-axis cuts (taper: #4075); not verified on a control.
    ("Sodick Wire EDM (LN2W)", AssetFile("sodick-ln2w.cps")),
    (super::agie::POST, AssetFile("agie-native.cps")),
    // #2700: the G-EDM 2-axis wire post for G-RBLv3 (Grbl-family words,
    // spark power set at the controller); not verified on a control.
    ("G-EDM Wire EDM", AssetFile("g-edm.cps")),
    // #7518: the Brother HS series wire dialect (HS-70A first), from Brother's
    // HS-70A, HS-50A and HS-300 manuals; not verified on a control.
    ("Brother HS Wire EDM", AssetFile("brother-hs-wire.cps")),
    // #542: the generic ISO-style sinker post; every EDM code is the
    // machine's `edm.codes` (#290 D5). It serves sinker EDMs only.
    ("Sinker EDM (ISO)", AssetFile("sinker-iso.cps")),
    // #4081: Grbl 1.1 laser mode (S as power, M3 pierce, M4 cut), from the
    // public Grbl wiki; it serves laser cutters only. Not verified on a control.
    ("Grbl 1.1 Laser", AssetFile("grbl-laser.cps")),
];

/// The built-in machine LIBRARY (M3.3 stage C), checker grammar - the
/// files the Setup pane's machine group lists by name, the way
/// `BUILTINS` lists posts. Same law as the post registry: addressed
/// by name (a Setup that names "Mill-turn" still names it after the
/// library grows), and entry 0 stays the plain VMC, because the
/// first-shipped default is what old sessions remember. Unlike posts,
/// a machine choice is not stored as a reference - the document
/// mounts the parsed machine itself - so the name here is a picker
/// label and an install-time default, never a file's identity.
pub const MACHINES: &[(&str, AssetFile)] = &[
    ("VMC 3-axis", AssetFile("vmc.mch")),
    ("Fehlmann Picomax 55 (iTNC 530)", AssetFile("fehlmann-picomax55.mch")),
    ("Tilt-head 5-axis", AssetFile("tilthead.mch")),
    ("Mill-turn", AssetFile("millturn.mch")),
    ("Lathe", AssetFile("lathe.mch")),
    // #131: an inch machine; pairs with the "Tormach PathPilot" post.
    ("Tormach 770MX", AssetFile("tormach-770mx.mch")),
    // #170: the other Tormach mills, each from its own operator's manual.
    ("Tormach 770MX (ML)", AssetFile("tormach-770mx-ml.mch")),
    // #785: the 770MX with Tormach's microARC 4 (TD10749) as an A about X.
    ("Tormach 770MX + microARC 4", AssetFile("tormach-770mx-microarc4.mch")),
    // #5666: the same unit on the right side of the table; `axis` [-1, 0, 0].
    ("Tormach 770MX + microARC 4 (right side)", AssetFile("tormach-770mx-microarc4-right.mch")),
    ("Tormach 770M", AssetFile("tormach-770m.mch")),
    ("Tormach 1100MX", AssetFile("tormach-1100mx.mch")),
    ("Tormach 1500MX", AssetFile("tormach-1500mx.mch")),
    ("Tormach PCNC 440", AssetFile("tormach-pcnc440.mch")),
    ("Tormach 1100M", AssetFile("tormach-1100m.mch")),
    // #170: the Mach3-era R8 mills, each from its own operator's manual.
    ("Tormach PCNC 770", AssetFile("tormach-pcnc770.mch")),
    ("Tormach PCNC 770 (Series 3)", AssetFile("tormach-pcnc770-s3.mch")),
    ("Tormach PCNC 1100 (Series I)", AssetFile("tormach-pcnc1100-s1.mch")),
    ("Tormach PCNC 1100 (Series II)", AssetFile("tormach-pcnc1100-s2.mch")),
    ("Tormach PCNC 1100 (Series 3)", AssetFile("tormach-pcnc1100-s3.mch")),
    // #618: the M+ upgrade kits - the M's figures with the MX's axis speeds.
    ("Tormach 770M+", AssetFile("tormach-770m-plus.mch")),
    ("Tormach 1100M+", AssetFile("tormach-1100m-plus.mch")),
    // #710: a generic grbl-family router / mill; pairs with the "grblHAL" post.
    ("grblHAL 3-axis", AssetFile("grblhal-3axis.mch")),
    ("grblHAL 4-axis", AssetFile("grblhal-4axis.mch")),
    // A generic TinyG router / mill; pairs with the "TinyG" post.
    ("TinyG 3-axis", AssetFile("tinyg-3axis.mch")),
    // #2303: a generic LinuxCNC mill; pairs with the "LinuxCNC" post. It states no
    // safe_retract and no rigid_tapping: the user states them for the real machine.
    ("LinuxCNC 3-axis", AssetFile("linuxcnc-3axis.mch")),
    ("LinuxCNC 4-axis", AssetFile("linuxcnc-4axis.mch")), // #6743: the same generic mill with an A rotary about X (an EXAMPLE template).
    ("Mikron WF3 DCM (LinuxCNC)", AssetFile("mikron-wf3-dcm-linuxcnc.mch")), // #3244: a 3-axis mill (LinuxCNC EtherCAT retrofit; paulsvc/linuxcnc-mill2-config).
    ("Grbl 3-axis", AssetFile("grbl-3axis.mch")), // #2481: a generic Grbl 1.1 router / mill; pairs with the "Grbl 1.1" post.
    ("Grbl 4-axis", AssetFile("grbl-4axis.mch")), // #8076: the same with an A about X (an EXAMPLE template).
    ("3040 router (FluidNC)", AssetFile("fluidnc-3040.mch")), // #3192: a generic 3040 hobby router (typical values, the owner confirms them); pairs with the "FluidNC" post.
    ("FluidNC 4-axis", AssetFile("fluidnc-4axis.mch")), // #8076: a FluidNC mill with an A about X (an EXAMPLE template).
    // #620: the PathPilot routers, each from its own manual / spec sheet
    // (the plain xsTECH from its spec sheet and knowledge base: no manual).
    ("Tormach 24R", AssetFile("tormach-24r.mch")),
    ("Tormach xsTECH Pro", AssetFile("tormach-xstech-pro.mch")),
    ("Tormach xsTECH", AssetFile("tormach-xstech.mch")),
    // #669: the plasma table, from UM10720 §2 and the 03/24 spec sheet.
    ("Tormach 1300PL", AssetFile("tormach-1300pl.mch")),
    // #611: Tormach's lathes, from their operator manuals (UM10753, UM10225).
    ("Tormach 8L", AssetFile("tormach-8l.mch")),
    ("Tormach 15L Slant-PRO", AssetFile("tormach-15l-slant-pro.mch")),
    // #619: the 15LX (UM10860 §3.1).
    ("Tormach 15LX Slant-PRO", AssetFile("tormach-15lx-slant-pro.mch")),
    // #707: Makera's desktop mills, from Makera's product spec tables.
    ("Makera Carvera", AssetFile("makera-carvera.mch")),
    ("Makera Carvera Air", AssetFile("makera-carvera-air.mch")),
    // #868: the Z1 (manual quick-change, air blast); posted through the Carvera post.
    ("Makera Z1", AssetFile("makera-z1.mch")),
    // The Z1 Pro: the Z1 frame with ball screws and 2000 mm/min; same Carvera post.
    ("Makera Z1 Pro", AssetFile("makera-z1-pro.mch")),
    // #728: Sienci's AltMill routers (SLB-EXT, grblHAL); pair with the "grblHAL" post.
    ("Sienci AltMill 2x4", AssetFile("sienci-altmill-2x4.mch")),
    ("Sienci AltMill 4x4", AssetFile("sienci-altmill-4x4.mch")),
    ("Sienci AltMill 4x8", AssetFile("sienci-altmill-4x8.mch")),
    // #3038: the 1000x1500 frame, the smaller of the owner's and Ooznest's travel; Estlcam control, so no post is
    // named until #3735 (sources in docs/decisions/3038-workbee-estlcam.md).
    ("Ooznest WorkBee 1000x1500 (Estlcam)", AssetFile("ooznest-workbee-1000x1500.mch")),
    ("Maxicam S0609", AssetFile("maxicam-s0609.mch")),
    // #3071: hobby router frames from the makers' published figures, on the
    // "Grbl 1.1" post (sources in docs/decisions/3071-hobby-routers.md).
    ("Carbide 3D Shapeoko 5 Pro 4x4", AssetFile("carbide3d-shapeoko-5-pro-4x4.mch")),
    ("Carbide 3D Shapeoko 5 Pro 4x2", AssetFile("carbide3d-shapeoko-5-pro-4x2.mch")),
    ("Carbide 3D Shapeoko 5 Pro 2x2", AssetFile("carbide3d-shapeoko-5-pro-2x2.mch")),
    ("Inventables X-Carve 2021 1000 mm", AssetFile("inventables-x-carve-1000.mch")),
    ("Inventables X-Carve Pro 4x4", AssetFile("inventables-x-carve-pro-4x4.mch")),
    ("Inventables X-Carve Pro 4x2", AssetFile("inventables-x-carve-pro-4x2.mch")),
    // #4750: the 3030-PROVer Ultra (710 W spindle, Grbl 1.1h) from SainSmart's published
    // figures (sources in docs/decisions/4750-genmitsu-3030-prover-ultra.md).
    ("SainSmart Genmitsu 3030-PROVer Ultra", AssetFile("sainsmart-genmitsu-3030-prover-ultra.mch")),
    // #614: Doosan DNM 5700 VMC (Fanuc 0i-MF). #1433: the plain 3-axis
    // machine, and the catalog's optional A table as its own entry (no
    // published nose_to_axis, so that one refuses until a setup states it).
    ("Doosan DNM 5700", AssetFile("doosan-dnm-3axis.mch")),
    ("Doosan DNM 5700 + rotary table", AssetFile("doosan-dnm.mch")),
    // #1976: public Haas specifications; configurations and sources in docs/decisions/1976-haas-machines.md.
    ("Haas VF-2", AssetFile("haas-vf2.mch")),
    // #1984: the VF-2 with an HRT210 4th axis (A about X); sources in the file's description.
    ("Haas VF-2 + HRT210", AssetFile("haas-vf2-hrt210.mch")),
    ("Haas VF-2SS", AssetFile("haas-vf2ss.mch")),
    // #3682: extended Y-axis VF-2SS YT (508 mm Y travel); sources in docs/decisions/3682-haas-vf2ss-yt.md.
    ("Haas VF-2SS YT", AssetFile("haas-vf2ssyt.mch")),
    ("Haas Mini Mill", AssetFile("haas-mini-mill.mch")),
    ("Haas DT-1", AssetFile("haas-dt1.mch")),
    ("Haas DM-1", AssetFile("haas-dm1.mch")),
    // #5083: a VF-7 with the classic (pre-NGC) control; typical values, sources in docs/decisions/5083-haas-classic-control.md.
    ("Haas VF-7 Classic", AssetFile("haas-vf7-classic.mch")),
    // #2888: EMCO VMC-200 3-axis VMC (Siemens Sinumerik 810M).
    ("EMCO VMC-200", AssetFile("emco-vmc-200.mch")),
    // #1135: the empty sinker template (no `edm.codes`); pairs with the
    // "Sinker EDM (ISO)" post, which refuses by name until the user fills the codes.
    ("Sinker EDM 3-axis (template)", AssetFile("sinker-edm.mch")),
    // #1501: a Sodick wire EDM, X Y U V travels and taper from Sodick's published
    // ALC series specifications (docs/decisions/1501-sodick-alc400g.md).
    ("Sodick ALC400G", AssetFile("sodick-alc400g.mch")),
    // #4045: the Sodick AQ600L with the LN2W control; its default post is
    // the LN2W dialect (docs/decisions/4045-sodick-ln2w-dialect.md).
    ("Sodick AQ600L", AssetFile("sodick-aq600l.mch")),
    ("AGIECUT Classic 2S (template)", AssetFile("agiecut-classic-2s.mch")),
    // #2701: the G-EDM DIY wire template; no travel, guide height or
    // condition invented (assets/machines/AGENTS.md); names the G-EDM post.
    ("G-EDM Wire EDM (template)", AssetFile("g-edm.mch")),
    // #7518: the Brother HS-70A; no travel invented (the manuals state none),
    // example conditions marked EXAMPLE; names the Brother HS post.
    ("Brother HS-70A", AssetFile("brother-hs70a.mch")),
    // #1970: an XYZAC table-table trunnion for the Mach4 post; every
    // number is invented and the file says EXAMPLE.
    ("AC trunnion 5-axis (Mach4, example)", AssetFile("ac-trunnion-mach4.mch")),
    // #4081: the generic Grbl laser cutter template (X and Y; no travel and no
    // rate invented); names the "Grbl 1.1 Laser" post.
    ("Grbl laser cutter (template)", AssetFile("grbl-laser.mch")),
    // #7522: a horizontal A-swivel / B-rotary table-table (G550 layout) for
    // the Fanuc post's G43.4 output; it matches the five-axis mill of the
    // game Milling Machine Simulator 2. Unknown values say EXAMPLE.
    ("Horizontal 5-axis A/B (G550-style, MMS2)", AssetFile("horizontal-ab-5axis-g550style.mch")),
];

fn post_dir() -> &'static DataFiles {
    static F: OnceLock<DataFiles> = OnceLock::new();
    F.get_or_init(|| DataFiles::from_process("posts"))
}

#[cfg(not(target_arch = "wasm32"))]
fn machine_dir() -> &'static DataFiles {
    static F: OnceLock<DataFiles> = OnceLock::new();
    F.get_or_init(|| DataFiles::from_process("machines"))
}

/// The post and machine folders as last read (#2380): read at the first
/// call and again at [`rescan`] (the Refresh buttons), never per frame.
/// The scan itself is `camcraft_post::data_scan`; this cache binds it to
/// the tables above and to the folders of this process. A name that a
/// document needs and that has no file is still refused by name when the
/// text is read (`builtin_post_text`, `builtin_machine_text`, #2319).
type Scans = (FolderScan, FolderScan);
static SCANS: Mutex<Option<Scans>> = Mutex::new(None);
static SCAN_READS: AtomicU64 = AtomicU64::new(0);

/// How many times this process read the two folders (first use and each
/// [`rescan`]): the log and the tests see that a Refresh read them again.
#[must_use]
pub fn scan_reads() -> u64 {
    SCAN_READS.load(Ordering::Relaxed)
}

#[cfg(target_arch = "wasm32")]
fn read_scans() -> Scans {
    // The browser build has no folder: every table entry is compiled in.
    let all = |t: &[(&'static str, AssetFile)]| FolderScan { present: t.iter().map(|(n, _)| *n).collect(), ..FolderScan::default() };
    (all(BUILTINS), all(MACHINES))
}

#[cfg(not(target_arch = "wasm32"))]
fn read_scans() -> Scans {
    let one = |files: &DataFiles, ext: &str, table: &[(&'static str, AssetFile)], hidden: &[AssetFile]| match files.dir() {
        Ok(dir) => camcraft_post::data_scan::scan_folder(dir, ext, table, hidden),
        Err(why) => FolderScan { problem: Some(why), ..FolderScan::default() },
    };
    let posts = one(post_dir(), "cps", BUILTINS, &[]);
    let machines = one(machine_dir(), "mch", MACHINES, &[DEFAULT_MCH_FILE]);
    for (kind, s) in [("posts", &posts), ("machines", &machines)] {
        for note in &s.skipped {
            tracing::warn!("{kind} folder: {note}");
        }
        match &s.problem {
            Some(why) => tracing::error!("{kind} folder: {why}"),
            None => tracing::info!("{kind} folder: {} shipped, {} other file(s)", s.present.len(), s.extra.len()),
        }
    }
    (posts, machines)
}

fn counted_read() -> Scans {
    SCAN_READS.fetch_add(1, Ordering::Relaxed);
    read_scans()
}

fn with_scans<T>(f: impl FnOnce(&Scans) -> T) -> T {
    let mut g = SCANS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(g.get_or_insert_with(counted_read))
}

/// The post folder as last read (read at first use).
#[must_use]
pub fn post_scan() -> FolderScan {
    with_scans(|s| s.0.clone())
}

/// The machine folder as last read (read at first use).
#[must_use]
pub fn machine_scan() -> FolderScan {
    with_scans(|s| s.1.clone())
}

/// Read both folders again (the Refresh buttons call this).
pub fn rescan() {
    *SCANS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(counted_read());
}

/// One read-once cell per table entry: the text lives in static storage
/// for the life of the process (no leak, no second copy), so a caller
/// gets a `&'static str` the way it did from the compiled-in copy.
type Cell = OnceLock<Result<String, String>>;
static POST_TEXT: [Cell; BUILTINS.len()] = [const { OnceLock::new() }; BUILTINS.len()];
static MACHINE_TEXT: [Cell; MACHINES.len()] = [const { OnceLock::new() }; MACHINES.len()];

fn read(kind: &'static str, file: AssetFile) -> Result<String, String> {
    #[cfg(target_arch = "wasm32")]
    {
        embedded(kind, file.0).map(str::to_owned).ok_or_else(|| format!("{} is not in this build", file.0))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let files = if kind == "posts" { post_dir() } else { machine_dir() };
        let got = files.dir().and_then(|dir| camcraft_post::data_dir::read_file(dir, file.0));
        // Once per file (the cells cache it): which file on disk a post or
        // machine came from, because a user's edit there changes the G-code.
        match (&got, files.path_of(file.0)) {
            (Ok(_), Ok(path)) => tracing::info!("read shipped {kind} file {}", path.display()),
            (Err(why), _) => tracing::error!("shipped {kind} file {}: {why}", file.0),
            (Ok(_), Err(_)) => {}
        }
        got
    }
}

fn cached(cell: &'static Cell, kind: &'static str, file: AssetFile) -> Result<&'static str, String> {
    cell.get_or_init(|| read(kind, file)).as_deref().map_err(Clone::clone)
}

/// Read a shipped post by registry name. Refuse an unknown name or missing asset.
pub fn builtin_post_text(name: &str) -> Result<&'static str, String> {
    #[cfg(test)]
    if let Some(script) = crate::posting_readback::fixture_builtin_post(name) { return Ok(script); }
    registered_post_text(name)
}

fn registered_post_text(name: &str) -> Result<&'static str, String> {
    let i = BUILTINS.iter().position(|(n, _)| *n == name)
        .ok_or_else(|| format!("built-in post {name} is not in the registry"))?;
    let (cell, (_, file)) = POST_TEXT.get(i).zip(BUILTINS.get(i)).ok_or_else(|| format!("built-in post {name}: no slot"))?;
    cached(cell, "posts", *file).map_err(|why| format!("built-in post {name}: {why}"))
}

/// Where a shipped post script is read from - the file a user sees as
/// the one that made the program (#2282). `None` in the browser build.
#[must_use]
pub fn builtin_post_path(name: &str) -> Option<PathBuf> {
    let (_, file) = BUILTINS.iter().find(|(n, _)| *n == name)?;
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    post_dir().path_of(file.0).ok()
}

/// The text of a shipped machine file by its library name, read once.
pub fn builtin_machine_text(name: &str) -> Result<&'static str, String> {
    let i = MACHINES
        .iter()
        .position(|(n, _)| *n == name)
        .ok_or_else(|| format!("machine {name} is not in the built-in library"))?;
    let (cell, (_, file)) =
        MACHINE_TEXT.get(i).zip(MACHINES.get(i)).ok_or_else(|| format!("built-in machine {name}: no slot"))?;
    cached(cell, "machines", *file).map_err(|why| format!("built-in machine {name}: {why}"))
}

/// The default machine's text (`assets/machines/3axis-vmc.mch`), read
/// from disk at each call. Nothing is kept here: the post keeps only the
/// parsed machine that passed its check (`default_machine_checked`), so a
/// broken file that the user repairs posts without a restart (#2319).
pub fn default_mch_text() -> Result<String, String> {
    read("machines", DEFAULT_MCH_FILE).map_err(|why| format!("default machine: {why}"))
}

/// Cache the shipped posts in registry order. Return the first read error.
pub fn shipped_posts() -> Result<&'static [(&'static str, &'static str)], String> {
    static ALL: OnceLock<Result<Vec<(&'static str, &'static str)>, String>> = OnceLock::new();
    ALL.get_or_init(|| BUILTINS.iter().map(|(n, _)| registered_post_text(n).map(|t| (*n, t))).collect())
        .as_deref()
        .map_err(Clone::clone)
}

/// Every shipped machine as (library name, text), in library order - or
/// the first that does not read. Built once, like [`shipped_posts`].
pub fn shipped_machines() -> Result<&'static [(&'static str, &'static str)], String> {
    static ALL: OnceLock<Result<Vec<(&'static str, &'static str)>, String>> = OnceLock::new();
    ALL.get_or_init(|| MACHINES.iter().map(|(n, _)| builtin_machine_text(n).map(|t| (*n, t))).collect())
        .as_deref()
        .map_err(Clone::clone)
}

#[cfg(any(target_arch = "wasm32", test))]
fn embedded(kind: &str, file: &str) -> Option<&'static str> {
    match (kind, file) {
        ("posts", "fanuc.cps") => Some(include_str!("../../../assets/posts/fanuc.cps")),
        ("posts", "haas.cps") => Some(include_str!("../../../assets/posts/haas.cps")),
        ("posts", "sinumerik.cps") => Some(include_str!("../../../assets/posts/sinumerik.cps")),
        ("posts", "sinumerik-810m.cps") => Some(include_str!("../../../assets/posts/sinumerik-810m.cps")),
        ("posts", "heidenhain.cps") => Some(include_str!("../../../assets/posts/heidenhain.cps")),
        ("posts", "heidenhain-klartext.cps") => Some(include_str!("../../../assets/posts/heidenhain-klartext.cps")),
        ("posts", "mazak.cps") => Some(include_str!("../../../assets/posts/mazak.cps")),
        ("posts", "tormach.cps") => Some(include_str!("../../../assets/posts/tormach.cps")),
        ("posts", "grblhal.cps") => Some(include_str!("../../../assets/posts/grblhal.cps")),
        ("posts", "tinyg.cps") => Some(include_str!("../../../assets/posts/tinyg.cps")),
        ("posts", "linuxcnc.cps") => Some(include_str!("../../../assets/posts/linuxcnc.cps")),
        ("posts", "grbl.cps") => Some(include_str!("../../../assets/posts/grbl.cps")),
        ("posts", "fluidnc.cps") => Some(include_str!("../../../assets/posts/fluidnc.cps")),
        ("posts", "doosan-dnm.cps") => Some(include_str!("../../../assets/posts/doosan-dnm.cps")),
        ("posts", "carvera.cps") => Some(include_str!("../../../assets/posts/carvera.cps")),
        ("posts", "mach4.cps") => Some(include_str!("../../../assets/posts/mach4.cps")),
        ("posts", "richauto.cps") => Some(include_str!("../../../assets/posts/richauto.cps")),
        ("posts", "mach3.cps") => Some(include_str!("../../../assets/posts/mach3.cps")),
        ("posts", "centroid-mill.cps") => Some(include_str!("../../../assets/posts/centroid-mill.cps")),
        ("posts", "fanuc-lathe.cps") => Some(include_str!("../../../assets/posts/fanuc-lathe.cps")),
        ("posts", "haas-lathe.cps") => Some(include_str!("../../../assets/posts/haas-lathe.cps")),
        ("posts", "tormach-lathe.cps") => Some(include_str!("../../../assets/posts/tormach-lathe.cps")),
        ("posts", "sinumerik-lathe.cps") => Some(include_str!("../../../assets/posts/sinumerik-lathe.cps")),
        ("posts", "centroid-lathe.cps") => Some(include_str!("../../../assets/posts/centroid-lathe.cps")),
        ("posts", "doosan-puma-lathe.cps") => Some(include_str!("../../../assets/posts/doosan-puma-lathe.cps")),
        ("posts", "tormach-plasma.cps") => Some(include_str!("../../../assets/posts/tormach-plasma.cps")),
        ("posts", "wire-iso.cps") => Some(include_str!("../../../assets/posts/wire-iso.cps")),
        ("posts", "agie-native.cps") => Some(include_str!("../../../assets/posts/agie-native.cps")),
        ("posts", "sodick-wire.cps") => Some(include_str!("../../../assets/posts/sodick-wire.cps")),
        ("posts", "sodick-ln2w.cps") => Some(include_str!("../../../assets/posts/sodick-ln2w.cps")),
        ("posts", "g-edm.cps") => Some(include_str!("../../../assets/posts/g-edm.cps")),
        ("posts", "brother-hs-wire.cps") => Some(include_str!("../../../assets/posts/brother-hs-wire.cps")),
        ("posts", "sinker-iso.cps") => Some(include_str!("../../../assets/posts/sinker-iso.cps")),
        ("posts", "grbl-laser.cps") => Some(include_str!("../../../assets/posts/grbl-laser.cps")),
        ("machines", "vmc.mch") => Some(include_str!("../../../assets/machines/vmc.mch")),
        ("machines", "fehlmann-picomax55.mch") => Some(include_str!("../../../assets/machines/fehlmann-picomax55.mch")),
        ("machines", "tilthead.mch") => Some(include_str!("../../../assets/machines/tilthead.mch")),
        ("machines", "millturn.mch") => Some(include_str!("../../../assets/machines/millturn.mch")),
        ("machines", "lathe.mch") => Some(include_str!("../../../assets/machines/lathe.mch")),
        ("machines", "tormach-770mx.mch") => Some(include_str!("../../../assets/machines/tormach-770mx.mch")),
        ("machines", "tormach-770mx-ml.mch") => Some(include_str!("../../../assets/machines/tormach-770mx-ml.mch")),
        ("machines", "tormach-770mx-microarc4.mch") => Some(include_str!("../../../assets/machines/tormach-770mx-microarc4.mch")),
        ("machines", "tormach-770mx-microarc4-right.mch") => Some(include_str!("../../../assets/machines/tormach-770mx-microarc4-right.mch")),
        ("machines", "tormach-770m.mch") => Some(include_str!("../../../assets/machines/tormach-770m.mch")),
        ("machines", "tormach-1100mx.mch") => Some(include_str!("../../../assets/machines/tormach-1100mx.mch")),
        ("machines", "tormach-1500mx.mch") => Some(include_str!("../../../assets/machines/tormach-1500mx.mch")),
        ("machines", "tormach-pcnc440.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc440.mch")),
        ("machines", "tormach-1100m.mch") => Some(include_str!("../../../assets/machines/tormach-1100m.mch")),
        ("machines", "tormach-pcnc770.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc770.mch")),
        ("machines", "tormach-pcnc770-s3.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc770-s3.mch")),
        ("machines", "tormach-pcnc1100-s1.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc1100-s1.mch")),
        ("machines", "tormach-pcnc1100-s2.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc1100-s2.mch")),
        ("machines", "tormach-pcnc1100-s3.mch") => Some(include_str!("../../../assets/machines/tormach-pcnc1100-s3.mch")),
        ("machines", "tormach-770m-plus.mch") => Some(include_str!("../../../assets/machines/tormach-770m-plus.mch")),
        ("machines", "tormach-1100m-plus.mch") => Some(include_str!("../../../assets/machines/tormach-1100m-plus.mch")),
        ("machines", "grblhal-3axis.mch") => Some(include_str!("../../../assets/machines/grblhal-3axis.mch")),
        ("machines", "grblhal-4axis.mch") => Some(include_str!("../../../assets/machines/grblhal-4axis.mch")),
        ("machines", "tinyg-3axis.mch") => Some(include_str!("../../../assets/machines/tinyg-3axis.mch")),
        ("machines", "linuxcnc-3axis.mch") => Some(include_str!("../../../assets/machines/linuxcnc-3axis.mch")),
        ("machines", "linuxcnc-4axis.mch") => Some(include_str!("../../../assets/machines/linuxcnc-4axis.mch")),
        ("machines", "mikron-wf3-dcm-linuxcnc.mch") => Some(include_str!("../../../assets/machines/mikron-wf3-dcm-linuxcnc.mch")),
        ("machines", "grbl-4axis.mch") => Some(include_str!("../../../assets/machines/grbl-4axis.mch")),
        ("machines", "grbl-3axis.mch") => Some(include_str!("../../../assets/machines/grbl-3axis.mch")),
        ("machines", "fluidnc-3040.mch") => Some(include_str!("../../../assets/machines/fluidnc-3040.mch")),
        ("machines", "fluidnc-4axis.mch") => Some(include_str!("../../../assets/machines/fluidnc-4axis.mch")),
        ("machines", "ooznest-workbee-1000x1500.mch") => Some(include_str!("../../../assets/machines/ooznest-workbee-1000x1500.mch")),
        ("machines", "maxicam-s0609.mch") => Some(include_str!("../../../assets/machines/maxicam-s0609.mch")),
        ("machines", "carbide3d-shapeoko-5-pro-4x4.mch") => Some(include_str!("../../../assets/machines/carbide3d-shapeoko-5-pro-4x4.mch")),
        ("machines", "carbide3d-shapeoko-5-pro-4x2.mch") => Some(include_str!("../../../assets/machines/carbide3d-shapeoko-5-pro-4x2.mch")),
        ("machines", "carbide3d-shapeoko-5-pro-2x2.mch") => Some(include_str!("../../../assets/machines/carbide3d-shapeoko-5-pro-2x2.mch")),
        ("machines", "inventables-x-carve-1000.mch") => Some(include_str!("../../../assets/machines/inventables-x-carve-1000.mch")),
        ("machines", "inventables-x-carve-pro-4x4.mch") => Some(include_str!("../../../assets/machines/inventables-x-carve-pro-4x4.mch")),
        ("machines", "inventables-x-carve-pro-4x2.mch") => Some(include_str!("../../../assets/machines/inventables-x-carve-pro-4x2.mch")),
        ("machines", "sainsmart-genmitsu-3030-prover-ultra.mch") => Some(include_str!("../../../assets/machines/sainsmart-genmitsu-3030-prover-ultra.mch")),
        ("machines", "tormach-24r.mch") => Some(include_str!("../../../assets/machines/tormach-24r.mch")),
        ("machines", "tormach-xstech-pro.mch") => Some(include_str!("../../../assets/machines/tormach-xstech-pro.mch")),
        ("machines", "tormach-xstech.mch") => Some(include_str!("../../../assets/machines/tormach-xstech.mch")),
        ("machines", "tormach-1300pl.mch") => Some(include_str!("../../../assets/machines/tormach-1300pl.mch")),
        ("machines", "tormach-8l.mch") => Some(include_str!("../../../assets/machines/tormach-8l.mch")),
        ("machines", "tormach-15l-slant-pro.mch") => Some(include_str!("../../../assets/machines/tormach-15l-slant-pro.mch")),
        ("machines", "tormach-15lx-slant-pro.mch") => Some(include_str!("../../../assets/machines/tormach-15lx-slant-pro.mch")),
        ("machines", "makera-carvera.mch") => Some(include_str!("../../../assets/machines/makera-carvera.mch")),
        ("machines", "makera-carvera-air.mch") => Some(include_str!("../../../assets/machines/makera-carvera-air.mch")),
        ("machines", "makera-z1.mch") => Some(include_str!("../../../assets/machines/makera-z1.mch")),
        ("machines", "makera-z1-pro.mch") => Some(include_str!("../../../assets/machines/makera-z1-pro.mch")),
        ("machines", "sienci-altmill-2x4.mch") => Some(include_str!("../../../assets/machines/sienci-altmill-2x4.mch")),
        ("machines", "sienci-altmill-4x4.mch") => Some(include_str!("../../../assets/machines/sienci-altmill-4x4.mch")),
        ("machines", "sienci-altmill-4x8.mch") => Some(include_str!("../../../assets/machines/sienci-altmill-4x8.mch")),
        ("machines", "doosan-dnm-3axis.mch") => Some(include_str!("../../../assets/machines/doosan-dnm-3axis.mch")),
        ("machines", "doosan-dnm.mch") => Some(include_str!("../../../assets/machines/doosan-dnm.mch")),
        ("machines", "haas-vf2.mch") => Some(include_str!("../../../assets/machines/haas-vf2.mch")),
        ("machines", "haas-vf2-hrt210.mch") => Some(include_str!("../../../assets/machines/haas-vf2-hrt210.mch")),
        ("machines", "haas-vf2ss.mch") => Some(include_str!("../../../assets/machines/haas-vf2ss.mch")),
        ("machines", "haas-vf2ssyt.mch") => Some(include_str!("../../../assets/machines/haas-vf2ssyt.mch")),
        ("machines", "haas-mini-mill.mch") => Some(include_str!("../../../assets/machines/haas-mini-mill.mch")),
        ("machines", "haas-dt1.mch") => Some(include_str!("../../../assets/machines/haas-dt1.mch")),
        ("machines", "haas-dm1.mch") => Some(include_str!("../../../assets/machines/haas-dm1.mch")),
        ("machines", "haas-vf7-classic.mch") => Some(include_str!("../../../assets/machines/haas-vf7-classic.mch")),
        ("machines", "emco-vmc-200.mch") => Some(include_str!("../../../assets/machines/emco-vmc-200.mch")),
        ("machines", "sinker-edm.mch") => Some(include_str!("../../../assets/machines/sinker-edm.mch")),
        ("machines", "sodick-alc400g.mch") => Some(include_str!("../../../assets/machines/sodick-alc400g.mch")),
        ("machines", "sodick-aq600l.mch") => Some(include_str!("../../../assets/machines/sodick-aq600l.mch")),
        ("machines", "agiecut-classic-2s.mch") => Some(include_str!("../../../assets/machines/agiecut-classic-2s.mch")),
        ("machines", "g-edm.mch") => Some(include_str!("../../../assets/machines/g-edm.mch")),
        ("machines", "brother-hs70a.mch") => Some(include_str!("../../../assets/machines/brother-hs70a.mch")),
        ("machines", "ac-trunnion-mach4.mch") => Some(include_str!("../../../assets/machines/ac-trunnion-mach4.mch")),
        ("machines", "grbl-laser.mch") => Some(include_str!("../../../assets/machines/grbl-laser.mch")),
        ("machines", "horizontal-ab-5axis-g550style.mch") => {
            Some(include_str!("../../../assets/machines/horizontal-ab-5axis-g550style.mch"))
        }
        ("machines", "3axis-vmc.mch") => Some(include_str!("../../../assets/machines/3axis-vmc.mch")),
        _ => None,
    }
}

/// Review of #2293: the browser list holds every table file, with the
/// same text as on disk - a post added to a table but not to `embedded`
/// fails here, not only in the `wasm32` build.
#[cfg(test)]
#[test]
fn the_browser_list_matches_the_disk_tables() {
    let posts = BUILTINS.iter().map(|(_, f)| ("posts", f.0));
    let machines = MACHINES.iter().map(|(_, f)| ("machines", f.0)).chain([("machines", DEFAULT_MCH_FILE.0)]);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    for (kind, file) in posts.chain(machines) {
        let disk = std::fs::read_to_string(assets.join(kind).join(file)).unwrap_or_else(|e| panic!("{kind}/{file}: {e}"));
        assert_eq!(embedded(kind, file), Some(disk.as_str()), "{kind}/{file} is missing from embedded() or differs");
    }
}
