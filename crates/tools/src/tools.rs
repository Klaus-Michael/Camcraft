//! Cutting tools: the parameters that define a cutter and the starter
//! catalog the UI lists.
//!
//! Provenance: end mill / ball nose / bull nose geometry and the
//! diameter-flute-shank-holder stack are standard machine-tool handbook
//! descriptions; the drill point angle and the tap pitch are the handbook
//! cone and the published ISO 261 metric coarse pitches. The catalog's
//! sizes are ordinary metric stock; the speeds and feeds are our own
//! numbers, set for aluminum with carbide tooling at typical chip loads -
//! general published practice, no vendor library copied.
//!
//! The threading insert's crest width (0.866 x pitch) and 60-degree
//! included V are the published metric thread profile's own geometry
//! read as blade practice - machine-tool handbook threading chapters.
//!
//! Pure module: no flecs, no I/O. Commands persist a `Tool` on a `ToolDef`
//! component; the operation layer reads radii and lengths out of it for
//! generation and the shank-reach law in `verify`.

pub use crate::cutting::{ToolMaterial, WorkMaterial};
pub use crate::turning_data::TurningData;
pub use crate::thread_hand::ThreadHand;
pub use crate::cutter_hand::CutterHand;
pub use crate::taper::TaperTip;
pub use crate::form_mill::{FormPreset, FormSpec};
pub use crate::noncutting::{probe_tool, torch_tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    EndMill,
    BallNose,
    BullNose,
    /// Twist drill: a conical point (`tip_angle` included degrees) behind
    /// a straight-diameter flute. Only `Drill` reads `tip_angle`.
    Drill,
    /// Rigid tap: a thread-forming cylinder; `pitch` (mm/rev) is what the
    /// tapping cycle feeds at - rpm x pitch. Only `Tap` reads `pitch`.
    Tap,
    /// Boring bar: single-point, hole-sized by the slide, profiled as a
    /// plain cylinder. On a drilling cycle the diameter is the whole
    /// tool (the G86 family sizes by the slide); from M5.2 F the
    /// turning kind also reads `nose_radius` - the ground nose the bar
    /// rides a hole's wall on, exactly the number the OD kinds carry
    /// in the same field.
    Bore,
    /// Turning insert (M5.2 stage A): the lathe's single-point cutter -
    /// the WORK spins, the insert traverses. `nose_radius` (inert for
    /// every other kind) is the circle the cut rides: the facing verdict
    /// sweeps it about the axis, and on a revolved work that revolved
    /// disk IS the cut volume (a sphere's and a disk's revolve share
    /// their meridian section). Only `Turning` reads it.
    Turning,
    /// Grooving/parting blade (M5.2 stage C): a full-width cutter whose
    /// meridian footprint is a rectangle - `width` (inert for every
    /// other kind) is the band it occupies along the axis, and its cut
    /// is every radius OUTSIDE the tip across that band. The blade
    /// verdict reads the band, not a swept ball: a grooved part is
    /// undercut by design and no sphere can judge one honestly (see
    /// `crate::turning::revolve`). Only `Groove` reads `width`.
    Groove,
    /// Threading insert (M5.2 stage D): the V-form blade cut to one
    /// thread's profile. `width` is the V's opening at its crest
    /// line and `tip_angle` the flanks' INCLUDED angle (60 for the
    /// metric forms) - the same two fields the drill's cone and the
    /// tap's pitch ride, now read as the form the helical pass
    /// revolves. Only `Threading` reads either.
    Thread,
    /// Form gauge (M5.2 stage E2): a blade whose edge is a curve -
    /// the meridian arc it stamps. `width` is the ground band along
    /// the axis and `nose_radius` the crown's arc RADIUS in the
    /// work's meridian plane (the sagitta the revolve verdict
    /// bends the floor by - not an envelope ball: a gauge is
    /// judged on the meridian, and `geom` never carries this one).
    /// Only `Form` reads either.
    Form,
    /// Chamfer mill (M2.4 B): a cone widening upward from its virtual
    /// sharp tip, straight land above. `tip_angle` is the cone's
    /// INCLUDED angle across the axis - the same field the drill's
    /// point and the thread's V ride - and the 2D chamfer's congruence
    /// door reads it: a 45-degree chamfer takes a 90-degree cone, the
    /// shop's catalog law. Only `Taper` reads it among the mill kinds.
    Taper,
    /// Touch probe (#108): a spindle-mounted stylus that measures, never
    /// cuts. `diameter` is the stylus BALL's, `flute_len` the stylus
    /// length below the probe body (`shank_*`); `corner_r` is the ball
    /// radius by law (a probe tip is a sphere). It turns no spindle and
    /// removes no stock: only the Probe operation mounts it.
    Probe,
    /// Plasma torch (#670): the arc cuts a kerf through the plate.
    /// `diameter` IS the kerf width (≈ 1.5x the nozzle orifice, set by
    /// the consumables, amperage and material - confirm by a test cut;
    /// Tormach's 1300PL guidance), so every offset reads radius =
    /// kerf / 2. It turns no spindle: `rpm` must be 0 (a stated rpm is
    /// refused by name, [`Tool::torch_refusal`]). Only the plasma
    /// operations mount it.
    Torch,
    /// Abrasive waterjet nozzle: diameter is the stream kerf, rpm is zero.
    Waterjet,
    /// Laser cutting head (#4081): `diameter` is the beam kerf, rpm is
    /// zero, and it has no corner radius and no cutting data rows (the
    /// laser operation states the power and the feed). Only the laser
    /// operations mount it.
    Laser,
    /// Sinker EDM electrode (#541): a rectangular solid burned straight
    /// down Z. `diameter` is its X size and `width` its Y size (both
    /// across the burning face), `flute_len` its length below the
    /// holder (the deepest burn it can make without burying its
    /// pickup), and `shank_len` the pickup offset - the distance from
    /// the electrode's top face up to the pickup reference the control
    /// measures from. It turns no spindle: `rpm` is 0 by law and a
    /// corner radius is refused ([`Tool::torch_refusal`]). Only the
    /// sinker operations mount it. See [`crate::electrode`].
    Electrode,
    /// Multi-form thread mill (#894, [`crate::thread_mill`]): rows of
    /// teeth ground at ONE `pitch`, so a single helical revolution cuts
    /// every thread the cutting length (`flute_len`) spans. `diameter`
    /// is the cutter's across the tooth crests, `tip_angle` the form's
    /// INCLUDED flank angle (60 for ISO metric and unified threads).
    ThreadMill,
    /// Single-form thread mill (#894): one row of teeth, so it cuts any
    /// pitch from `pitch_min` to `pitch` (its coarsest) by riding one
    /// helical turn per thread. `diameter` and `tip_angle` read as on
    /// the multi-form; `flute_len` is the tooth's own axial height.
    ThreadMillSingle,
    /// Wire EDM wire (#2011): diameter is the wire diameter in mm
    /// (`[0.02, 1.0]`), `material_group` the wire material (e.g. `"brass"`).
    /// Turns no spindle (`rpm` must be 0) and has no corner radius.
    Wire,
    /// T-slot cutter (#1444, [`crate::undercut`]): a flat disc head on a
    /// narrower neck. `diameter` is the head's, `flute_len` the head's
    /// height, `shank_d` the neck's diameter (under the head's) and
    /// `shank_len` the neck's length. It cuts sideways only: only the
    /// Slot Undercut operation mounts it.
    TSlot,
    /// Keyseat (Woodruff) cutter (#1444): the same disc-on-a-neck solid
    /// as the T-slot cutter, thinner, read the same way.
    Keyseat,
    /// Dovetail cutter (#1444): a head widest at its corner radius
    /// equator (at the tip when `corner_r` is 0) that narrows upward.
    /// `tip_angle` is the angle between the bottom face and the flank
    /// in degrees (60 for a 60 degree dovetail), `diameter` the widest
    /// head diameter, `corner_r` the bottom corner radius, and
    /// `flute_len` the head's height.
    Dovetail,
    /// Lollipop (undercut ball) cutter (#1444): a ball of `diameter` on
    /// a narrower neck. `flute_len` is the height above the tip where
    /// the neck leaves the ball (from the ball's centre up).
    Lollipop,
    /// Form mill (#3369, [`crate::form_mill`]): a router-style cutter
    /// whose edge is the drawn outline in `form`, with an optional pilot
    /// bearing at the tip. `diameter` and `flute_len` are the outline's
    /// widest cut and its top. No operation cuts with it yet.
    FormMill,
    /// Reamer (#3573, [`crate::hole_kinds`]): a finishing cylinder for a drilled hole; `tip_angle` is
    /// the lead chamfer's INCLUDED angle and `tip_diameter` its front diameter (both 0: square front).
    Reamer,
    /// Counterbore (#3573, [`crate::hole_kinds`]): a flat-bottomed cutter for a hole's mouth;
    /// `tip_diameter` is the pilot's diameter (0: none), `width` its length below the cutting face.
    Counterbore,
    /// Spot drill (#897, [`crate::spot_kinds`]): a rigid point; `tip_angle` is its INCLUDED angle.
    /// One 90 degree head spots and chamfers as one tool number (the 2D Chamfer rides its cone).
    SpotDrill,
    /// Center drill (#897, [`crate::spot_kinds`]): `tip_diameter` and `width` are the pilot,
    /// `tip_angle` the countersink cone's INCLUDED angle (60 degrees by the public standards).
    CenterDrill,
}

impl core::fmt::Display for ToolKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let s = match self {
            ToolKind::EndMill => "flat end mill",
            ToolKind::BallNose => "ball-nose",
            ToolKind::BullNose => "bull-nose",
            ToolKind::Drill => "drill",
            ToolKind::Tap => "tap",
            ToolKind::Bore => "boring bar",
            ToolKind::Turning => "turning insert",
            ToolKind::Groove => "grooving blade",
            ToolKind::Thread => "threading insert",
            ToolKind::Form => "form gauge",
            ToolKind::Taper => "chamfer mill",
            ToolKind::Probe => "touch probe",
            ToolKind::Torch => "plasma torch",
            ToolKind::Waterjet => "waterjet nozzle",
            ToolKind::Laser => "laser head",
            ToolKind::Electrode => "sinker electrode",
            ToolKind::ThreadMill => "thread mill",
            ToolKind::ThreadMillSingle => "single-form thread mill",
            ToolKind::Wire => "wire",
            ToolKind::TSlot => "T-slot cutter",
            ToolKind::Keyseat => "keyseat cutter",
            ToolKind::Dovetail => "dovetail cutter",
            ToolKind::Lollipop => "lollipop cutter",
            ToolKind::FormMill => "form mill",
            ToolKind::Reamer => "reamer",
            ToolKind::Counterbore => "counterbore",
            ToolKind::SpotDrill => "spot drill",
            ToolKind::CenterDrill => "center drill",
        };
        f.write_str(s)
    }
}

/// The cutting tool and what rides above it. Radii are coaxial with the
/// spindle; lengths stack upward from the cut edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolGeom {
    pub radius: f64,
    /// The envelope law's ball (M5.2 A): the turning insert's nose
    /// circle, or 0.0 when the tool has no separate cut circle and the
    /// radius above IS it (every mill kind). Inert for the rest of the
    /// laws - the shank bands read the stack below unchanged.
    pub nose_radius: f64,
    /// Usable flute length below the shank.
    pub flute_len: f64,
    pub shank_radius: f64,
    pub shank_len: f64,
    pub holder_radius: f64,
    pub holder_len: f64,
}

/// One rotating cutter, coaxial with the spindle: a cutting body of
/// `diameter`/`flute_len` (corner rounded by `corner_r`), a plain shank,
/// and whatever holder the setup assumes above it. Radii live as
/// diameters here; `ToolGeom` takes the halved coaxial stack.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub kind: ToolKind,
    pub diameter: f64,
    /// Corner radius: 0 for a square end mill, d/2 for a ball, between
    /// for a bull.
    pub corner_r: f64,
    /// Point angle in degrees, included across the cone: 118 is the
    /// general-purpose twist-drill standard. On a threading insert it
    /// is the flanks' INCLUDED angle of the V (60 for the metric
    /// forms); inert for the rest - every other kind reads it as 0.0
    /// and draws flat.
    pub tip_angle: f64,
    /// The profile a thread mill's teeth are ground to (#987): it decides
    /// the thread depth, and `tip_angle` must agree with it. Inert on
    /// every other kind; older tools default to the ISO 60-degree form.
    pub thread_form: crate::thread_form::ThreadForm,
    /// Thread pitch in mm per turn (ISO coarse for the catalog taps).
    /// Inert unless kind is Tap, where the cycle feeds at rpm x pitch,
    /// or a thread mill (#894): the multi-form's one pitch, the
    /// single-form's coarsest.
    pub pitch: f64,
    /// The finest pitch a single-form thread mill cuts, mm (#894): with
    /// `pitch` it is the tool's pitch range. Inert (0.0) on every other
    /// kind.
    pub pitch_min: f64,
    /// Tap thread hand; older tools default to right-hand.
    pub thread_hand: crate::thread_hand::ThreadHand,
    /// The cutter's hand (#4031): right-hand cutters run M3, left-hand
    /// ones need the spindle reversed (M4). Separate from `thread_hand`:
    /// a left-hand tap cuts a left thread while its spindle may still
    /// turn right, so the two hands are stated apart. Older tools
    /// default to right-hand.
    pub cutter_hand: crate::cutter_hand::CutterHand,
    /// Insert nose radius in mm (the ISO corner circle ground into the
    /// tip): 0.8 is common roughing stock. Inert unless kind is
    /// Turning, where it is the circle the facing verdict sweeps, or
    /// Form, where it is the crown's arc radius the revolve verdict
    /// bends its floor by, or Bore, where it is the ground nose the
    /// bar rides a hole's wall on (M5.2 F: the envelope verdict
    /// rolls THIS circle about the centers, as law (f) reads it for
    /// every turning steel) - every other kind reads it as 0.0 and
    /// rolls its own radius.
    pub nose_radius: f64,
    /// Blade width in mm along the axis (the grooving/parting insert's
    /// ground side-to-side size): 3.0 is common cutoff stock. On a
    /// threading insert it is the V's opening width at its crest line
    /// (the handbook's 0.866 x pitch for the metric forms); inert for
    /// the rest - every other kind reads it as 0.0 and sweeps its own
    /// circle.
    pub width: f64,
    pub flute_len: f64,
    pub shank_d: f64,
    pub shank_len: f64,
    pub holder_d: f64,
    pub holder_len: f64,
    /// Free-text material the numbers were picked for ("aluminum").
    pub material_group: String,
    /// Suggested starting spindle speed (rpm) and feed (mm/min) for that
    /// material - the machine operator's starting point, not a limit.
    pub rpm: f64,
    pub feed: f64,
    /// What the cutting edge is made of (M13.2) - the column of the
    /// cutting-data table the feeds-and-speeds suggestion reads.
    /// `None` = not stated, and nothing is suggested for it.
    pub tool_material: Option<ToolMaterial>,
    /// Cutting edges (flutes, z) (M13.2): the feed-per-tooth multiplier
    /// and the chip-thickness reading of the power estimate. `None` =
    /// not stated; a stated count is 1..=32.
    pub flutes: Option<u32>,
    /// Can the tool plunge axially into solid material (M11.3, the
    /// user's safety call)? Public practice: twist drills, ball and bull
    /// noses and the ordinary 2-4 flute end mills cut to center - the
    /// whole starter catalog is `true`; a shell / face mill or an insert
    /// cutter with a center hole is not, and its entries may then only
    /// helix or ramp into solid (or the op is refused by name).
    pub center_cutting: bool,
    /// Lathe tool orientation (#630, [`crate::orientation`]): the
    /// LinuxCNC 1-9 code that says where the control point the
    /// operator touches off stands on the nose circle. `None` = not
    /// stated, read as the kind's default
    /// ([`crate::orientation::default_for`]). On a grooving blade it
    /// names the touched-off corner of the tip edge (#641,
    /// [`crate::orientation::blade_corner`]); inert on every other kind.
    pub orientation: Option<u8>,
    /// Part number, vendor, coating, helix and notes (#898): catalog
    /// facts no generator or law reads.
    pub catalog: crate::catalog_fields::ToolCatalog,
    /// Cutting data per workpiece material (#890): `rpm` / `feed` above
    /// stay the running numbers and the fallback; empty = none stated.
    pub cutting: Vec<crate::cutting_rows::CuttingRow>,
    /// A sinker electrode's section (#1152, [`crate::electrode`]): a
    /// closed outline in mm about the burn point, extruded along Z.
    /// Empty = a rectangular face (`diameter` x `width`). Inert on
    /// every other kind.
    pub outline: Vec<[f64; 2]>,
    /// Turning cutting data (#891, [`crate::turning_data`]): surface
    /// speed, feed per rev and the tool's max-rpm clamp. `None` = not
    /// stated - the turning ops then post the constant `rpm` (G97) as
    /// before. Read only by the turning operations (threading aside).
    pub turning: Option<crate::turning_data::TurningData>,
    /// #3368: a chamfer mill's tip ([`crate::taper`]) - sharp (the
    /// default), flat or ball. Sharp on every other kind.
    pub tip_form: TaperTip,
    /// #3368: a flat tip's diameter in mm (the cone extended down to the
    /// tip face); 0 for a sharp tip.
    pub tip_diameter: f64,
    /// #3369: a form mill's outline and pilot ([`crate::form_mill`]);
    /// `None` on every other kind.
    pub form: Option<FormSpec>,
    /// #6120: indexable milling cutter facts (nominal vs max diameter,
    /// lead angle, APMX, max ramp angle, insert grade, body material,
    /// seat count and engaged edges). `None` on solid tools.
    pub indexable: Option<crate::milling_cutter::IndexableFacts>,
    /// #7127: the operator loads this tool by hand (a wired touch probe);
    /// it never goes through the tool changer. The posts write a load
    /// stop and an unload stop for it instead of a tool change, and the
    /// changer-capacity check does not count it. False on every tool
    /// that does not state it.
    pub manual_load: bool,
    /// #6137: the tool maker's stated maximum chip load, mm per tooth.
    /// `None` = not stated, and it checks nothing. A stated one is finite
    /// and over zero (`why_not_sane`); a feed edit whose chip load is
    /// over it is refused by name, never clamped (`cutting_limits`).
    pub max_chip_load: Option<f64>,
}

impl Tool {
    /// The orientation the posts read: the stated code, else the
    /// kind's default; None for a kind that has none.
    #[must_use]
    pub fn lathe_orientation(&self) -> Option<u8> {
        self.orientation.or_else(|| crate::orientation::default_for(self.kind))
    }

    /// Finite, positive where it must be, and geometrically consistent:
    /// a corner radius cannot exceed half the diameter, lengths cannot be
    /// negative. The gate every tool command runs before writing. The
    /// rules live in [`Tool::why_not_sane`] (#1186), which names the
    /// first one broken.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.why_not_sane().is_none()
    }

    /// The torch's own refusal, by name (#670): a plasma torch stating a
    /// spindle speed asks the program for an S word a torch has not.
    /// `None` for every other kind and for a torch at rpm 0.
    #[must_use]
    pub fn torch_refusal(&self) -> Option<String> {
        // #541: the sinker electrode's door rides the same seam - the
        // AddTool / ChangeTool / library refusals already call this.
        if self.kind == ToolKind::Waterjet {
            return crate::waterjet::refusal(self);
        }
        if self.kind == ToolKind::Laser {
            return crate::laser::refusal(self);
        }
        if self.kind == ToolKind::Wire {
            return crate::wire::refusal(self);
        }
        if self.kind == ToolKind::Electrode {
            return crate::electrode::refusal(self);
        }
        (self.kind == ToolKind::Torch && self.rpm != 0.0).then(|| {
            format!(
                "a plasma torch turns no spindle - its rpm must be 0 (it states {}); the kerf width is the torch's diameter",
                self.rpm
            )
        })
    }

    /// The corner radius the tip really has (#263). A ball nose's or a
    /// probe's tip is a sphere, so its corner is half the diameter
    /// whatever `corner_r` holds - the radius every reader already cuts
    /// and judges with (`Cutter::of`, [`Tool::profile`], the stock sim's
    /// sphere atom). Every other kind answers its own field; only the
    /// bull nose reads it.
    #[must_use]
    pub fn tip_corner_r(&self) -> f64 {
        match self.kind {
            ToolKind::BallNose | ToolKind::Probe => self.diameter * 0.5,
            _ => self.corner_r,
        }
    }

    /// The same tool as the verifier sees it: coaxial radii upward from
    /// the cutting edge.
    #[must_use]
    pub fn geom(&self) -> ToolGeom {
        ToolGeom {
            radius: self.diameter * 0.5,
            nose_radius: match self.kind {
                // The envelope law rolls the CENTER path with this
                // circle: the turning insert's nose (stage A) and,
                // from M5.2 F, the boring bar's - a bore ride walks
                // the nose center just like the OD rides, so the
                // verdict must roll the same ball. The blade kinds
                // (Groove, Thread, Form) are judged on the
                // meridian, not by a rolled ball: their ground
                // geometry rides the op params, and their ToolGeom
                // nose stays 0.0 by law.
                ToolKind::Turning | ToolKind::Bore => self.nose_radius,
                _ => 0.0,
            },
            flute_len: self.flute_len,
            shank_radius: self.shank_d * 0.5,
            shank_len: self.shank_len,
            holder_radius: self.holder_d * 0.5,
            holder_len: self.holder_len,
        }
    }

    /// The tool's side profile as an axisymmetric outline: (z, radius)
    /// points from the tip center at `z = 0` up the right side of the
    /// revolve to `(flute_len + shank_len + holder_len, 0)` at the top.
    /// The band breakpoints are exactly what the shank-reach law sweeps
    /// (`verify`'s bands start at `flute_len` and `flute_len + shank_len`
    /// and skip the zero-length ones - so does this), which is what lets
    /// the editor's preview draw the very geometry the checker collides.
    ///
    /// Tip by kind: a flat rim on an end mill, a sampled hemispherical
    /// dome on a ball nose, a toroidal corner (clamped to what the
    /// diameter and the flute allow) on a bull nose, a cone on a twist
    /// drill (inert `tip_angle` of 0 reads as the flat it degenerates
    /// to), and a plain cylinder on a tap or boring bar. Degenerate
    /// numbers (a half-typed draft) yield a shorter picture, never a NaN
    /// and never a panic - the drawing Prime Directive mirrors `is_sane`.
    ///
    /// Provenance: our own `Tool` schema; the tip shapes are the standard
    /// machine-tool handbook side views.
    #[must_use]
    pub fn profile(&self) -> Vec<(f64, f64)> {
        let r = self.diameter.max(0.0) * 0.5;
        let zc = self.flute_len.max(0.0);
        let zs = zc + self.shank_len.max(0.0);
        let zh = zs + self.holder_len.max(0.0);
        let cr = self.corner_r.clamp(0.0, r).min(zc);
        let mut p: Vec<(f64, f64)> = Vec::new();
        add_pt(&mut p, 0.0, 0.0);
        // Where the neck step starts: the flute top, or (#1444) above it
        // where a lollipop ball meets its neck.
        let mut neck_from = zc;
        match self.kind {
            ToolKind::BallNose | ToolKind::Probe => {
                let steps = 24;
                let top = r.min(zc);
                for i in 1..steps {
                    let z = top * f64::from(i) / f64::from(steps);
                    add_pt(&mut p, z, dome_radius(r, z));
                }
                add_pt(&mut p, top, dome_radius(r, top));
            }
            ToolKind::BullNose => {
                add_pt(&mut p, 0.0, r - cr);
                let steps = 12;
                for i in 1..steps {
                    let t = std::f64::consts::FRAC_PI_2 * f64::from(i) / f64::from(steps);
                    add_pt(&mut p, cr * (1.0 - t.cos()), r - cr + cr * t.sin());
                }
                add_pt(&mut p, cr, r);
            }
            // The insert's nose circle lives in the MERIDIAN of the
            // work's spin, not this side view - the facing verdict
            // reads it through `geom` - so the picture is the plain
            // envelope the shank laws collide with - and so it is for
            // the blade: its truth is the band `width` in the work's
            // meridian, which the turning verdicts read off `Tool`,
            // not off this cylinder.
            ToolKind::EndMill | ToolKind::Tap | ToolKind::Bore | ToolKind::Turning
            | ToolKind::Groove | ToolKind::Thread | ToolKind::Form | ToolKind::Torch
            | ToolKind::Electrode | ToolKind::Waterjet | ToolKind::Laser | ToolKind::Wire
            // A thread mill draws as the cylinder its tooth crests
            // sweep (#894) - the envelope the reach laws read.
            | ToolKind::ThreadMill | ToolKind::ThreadMillSingle
            // A T-slot or keyseat head is a flat disc (#1444); the
            // narrower neck above it is the shared shank step.
            | ToolKind::TSlot | ToolKind::Keyseat => add_pt(&mut p, 0.0, r),
            // A dovetail narrows upward and a lollipop is a ball
            // (#1444): the head draws its own flute top.
            ToolKind::Dovetail | ToolKind::Lollipop => neck_from = crate::undercut::head_outline(self, &mut p),
            // #3369: a form mill draws its outline, arcs flattened outside.
            ToolKind::FormMill => {
                if !crate::form_mill::outline(self, &mut p) {
                    add_pt(&mut p, 0.0, r);
                }
            }
            // #3573, #897: the hole kinds draw their lead, pilot or cone; else the flat rim.
            ToolKind::Reamer | ToolKind::Counterbore | ToolKind::CenterDrill => {
                if !crate::hole_kinds::outline(self, &mut p) {
                    add_pt(&mut p, 0.0, r);
                }
            }
            // The chamfer mill's cone is the same picture read the
            // other way in purpose - apex at the tip center opening
            // upward to the full radius - so it shares the drill's
            // line math exactly (a 90-degree cone meets r at z = r).
            ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill => {
                // The point cone: apex at the tip center, opening at
                // half the included angle, meeting the full radius at
                // z = r / tan(tip/2) - or the flute top first, clamped,
                // with the straight land above drawn by the shared band
                // step. A 180-degree flat-bottom drill (#3902) draws the
                // flat rim (0, r); nonsense angles (0, negative) fall
                // through straight to the flute shoulder.
                // #3368: a flat or ball taper tip draws its own face first.
                if !crate::taper::outline(self, r, zc, &mut p) {
                    let flat_drill = self.is_flat_drill();
                    let tan_half = (self.tip_angle.to_radians() * 0.5).tan();
                    if !flat_drill && self.tip_angle > 0.0 && self.tip_angle < 180.0 && tan_half > 0.0 && tan_half.is_finite() {
                        let zr = (r / tan_half).min(zc);
                        add_pt(&mut p, zr, (zr * tan_half).min(r));
                    } else if flat_drill {
                        add_pt(&mut p, 0.0, r);
                    }
                }
            }
        }
        if !matches!(self.kind, ToolKind::Dovetail | ToolKind::Lollipop) {
            add_pt(&mut p, zc, r);
        }
        let sr = self.shank_d.max(0.0) * 0.5;
        if zs > neck_from {
            add_pt(&mut p, neck_from, sr);
            add_pt(&mut p, zs, sr);
        }
        let hr = self.holder_d.max(0.0) * 0.5;
        if zh > zs {
            add_pt(&mut p, zs, hr);
            add_pt(&mut p, zh, hr);
        }
        add_pt(&mut p, zh, 0.0);
        p
    }
}

/// Append unless it equals the previous point: the band steps share a z
/// with the wall's top, and duplicates only thicken the polyline.
pub(crate) fn add_pt(p: &mut Vec<(f64, f64)>, z: f64, r: f64) {
    if p.last().copied() != Some((z, r)) {
        p.push((z, r));
    }
}

/// A sphere of radius `rad`, tip at z=0, center at z=rad: the cross-section
/// radius at height z. The `max(0.0)` before the sqrt is the clamped
/// half-typed-draft guard (rounding at the pole cannot go negative;
/// nonsense z can, and the Prime Directive says it renders short, not NaN).
pub(crate) fn dome_radius(rad: f64, z: f64) -> f64 {
    (2.0 * rad * z - z * z).max(0.0).sqrt()
}

/// The starter catalog: name, then tool, in display order - the tool
/// library pane lists these top to bottom. Ordinary metric sizes in a
/// 2-flute/4-flute ladder; shanks step up to the next common gauge so
/// the shank-reach law has something wider than the flute to collide
/// with. The values are data (#741): `assets/tools/catalog.json`,
/// embedded and read by [`crate::catalog_asset`].
#[must_use]
pub fn catalog() -> Vec<(&'static str, Tool)> {
    crate::catalog_asset::shipped().iter().map(|(n, t)| (n.as_str(), t.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_sane_and_geom_matches() {
        for (name, t) in catalog() {
            assert!(t.is_sane(), "{name}");
            let g = t.geom();
            assert_eq!(g.radius, t.diameter * 0.5);
            assert_eq!(g.shank_radius, t.shank_d * 0.5);
        }
    }

    #[test]
    fn degenerate_tools_are_refused() {
        let base = catalog().remove(0).1;
        assert!(!Tool { diameter: 0.0, ..base.clone() }.is_sane());
        assert!(!Tool { diameter: f64::NAN, ..base.clone() }.is_sane());
        assert!(!Tool { corner_r: base.diameter, ..base.clone() }.is_sane());
        assert!(!Tool { flute_len: -1.0, ..base.clone() }.is_sane());
        assert!(!Tool { rpm: 0.0, ..base }.is_sane());
        // Kind-conditional: a drill point must self-center, a tap must
        // have a thread to derive its feed from.
        let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0400").unwrap().1;
        assert!(!Tool { tip_angle: 200.0, ..drill.clone() }.is_sane());
        assert!(!Tool { tip_angle: 45.0, ..drill.clone() }.is_sane());
        assert!(!Tool { pitch: -1.0, ..drill }.is_sane());
        let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M6").unwrap().1;
        assert!(!Tool { pitch: 0.0, ..tap }.is_sane());
    }

    /// #263: a ball's corner is its ball. A ball nose saved with any
    /// corner field still answers half its diameter - the radius the
    /// readers cut with - while a bull nose answers its own field.
    #[test]
    fn a_ball_noses_corner_is_half_its_diameter_whatever_the_field_holds() {
        let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).unwrap().1;
        let ball = tool("BN-0600");
        for stale in [0.0, 1.0, ball.diameter * 0.5] {
            let b = Tool { corner_r: stale, ..ball.clone() };
            assert_eq!(b.tip_corner_r(), ball.diameter * 0.5, "corner field {stale}");
        }
        let bull = Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..ball };
        assert_eq!(bull.tip_corner_r(), 1.0);
    }

    /// The preview-drawing law: the profile's band breakpoints are the
    /// same z's `verify` sweeps for shank and holder reach, and each band
    /// carries that band's radius. If the checker and the picture ever
    /// disagree about where a band starts, this fails.
    #[test]
    fn profile_segments_match_the_collision_bands() {
        let near = |p: &[(f64, f64)], z: f64, r: f64| {
            p.iter().any(|&(pz, pr)| (pz - z).abs() < 1e-9 && (pr - r).abs() < 1e-9)
        };
        for (name, t) in catalog() {
            let g = t.geom();
            let p = t.profile();
            assert!(p.len() >= 3, "{name}: an outline needs vertices");
            assert_eq!(p[0], (0.0, 0.0), "{name}: tip center first");
            // #1444: a lollipop's neck starts inside its ball; the union
            // draws the neck from where the ball narrows to it.
            let neck_z = match crate::undercut::Undercut::of(&t) {
                Some(u) if u.head == crate::undercut::Head::Ball => u.r + (u.r * u.r - u.neck_r * u.neck_r).sqrt(),
                _ => g.flute_len,
            };
            assert!(
                p.iter().any(|&(pz, pr)| (pz - neck_z).abs() < 1e-9 && (pr - g.shank_radius).abs() < 1e-6),
                "{name}: the shank band must start where verify says"
            );
            assert!(
                near(&p, g.flute_len + g.shank_len, g.holder_radius),
                "{name}: the holder band must start at flute + shank"
            );
            assert!(
                near(&p, g.flute_len + g.shank_len + g.holder_len, 0.0),
                "{name}: the outline must end on the axis at the top"
            );
            // z is non-decreasing along the outline - the picture never
            // runs backwards, whatever the numbers are.
            assert!(
                p.windows(2).all(|w| w[0].0 <= w[1].0 + 1e-12),
                "{name}: profile z ran backwards: {p:?}"
            );
        }
    }

    #[test]
    fn profile_degeneracies_draw_short_never_wrong() {
        let base = catalog()[3].1.clone();
        // A zero-length holder contributes nothing: the picture tops out
        // at the shank, exactly as verify skips that band.
        let no_holder = Tool { holder_len: 0.0, ..base.clone() };
        let p = no_holder.profile();
        let z_max = p.iter().map(|q| q.0).fold(0.0f64, f64::max);
        assert_eq!(z_max, base.flute_len + base.shank_len);
        // A half-typed draft (all zeros) is a point, not a panic, and no
        // NaN rides anywhere in the polyline.
        let blank = Tool {
            diameter: 0.0,
            corner_r: 0.0,
            flute_len: 0.0,
            shank_d: 0.0,
            shank_len: 0.0,
            holder_d: 0.0,
            holder_len: 0.0,
            ..base.clone()
        };
        let p = blank.profile();
        assert_eq!(p, vec![(0.0, 0.0)], "an empty tool is one point");
        // A negative typed length clamps to zero rather than pointing down.
        let neg = Tool { shank_len: -5.0, ..base };
        assert!(neg.profile().iter().all(|q| q.0 >= 0.0 && q.0.is_finite()));
    }

    #[test]
    fn tip_shapes_read_from_the_kind() {
        // Ball: a dome - center on the axis, widening to full radius at
        // z = d/2, all strictly inside the cutting envelope before that.
        let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").unwrap().1;
        let p = ball.profile();
        let r = ball.diameter * 0.5;
        assert!(p.iter().any(|&(z, rad)| (z - r).abs() < 1e-9 && (rad - r).abs() < 1e-9));
        assert!(
            p.iter()
                .all(|&(z, rad)| z >= ball.flute_len - 1e-9 || rad <= r + 1e-9),
            "the cutting body must not grow outside the tool: {p:?}"
        );
        assert!(p[1].1 < p[2].1, "a dome opens widening, not narrowing");
        // Bull: flat center, a rounded corner, full radius by z = corner_r.
        let bull = catalog().into_iter().find(|(n, _)| *n == "BB-1000-R1").unwrap().1;
        let p = bull.profile();
        let (r, cr) = (bull.diameter * 0.5, bull.corner_r);
        assert_eq!(p[1], (0.0, r - cr), "flat runs from the axis to the corner");
        assert!(p.iter().any(|&(z, rad)| (z - cr).abs() < 1e-9 && (rad - r).abs() < 1e-9));
        // End mill: nothing between the tip and the wall.
        let em = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").unwrap().1;
        let p = em.profile();
        assert_eq!(&p[..2], &[(0.0, 0.0), (0.0, em.diameter * 0.5)]);
        // Drill: a cone from the axis, meeting full radius at the
        // handbook height r / tan(tip/2), then the straight land.
        let dr = catalog().into_iter().find(|(n, _)| *n == "DR-0400").unwrap().1;
        let p = dr.profile();
        let (r, zr) = (dr.diameter * 0.5, dr.diameter * 0.5 / (118.0_f64.to_radians() * 0.5).tan());
        assert!(p[1].0 > 0.0 && p[1].1 > 0.0, "a drill opens from a point, not a flat rim");
        assert!(p.iter().any(|&(z, rad)| (z - zr).abs() < 1e-6 && (rad - r).abs() < 1e-6));
        // Tap: a plain cylinder - pitch is a feed number, never drawn.
        let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M6").unwrap().1;
        let p = tap.profile();
        assert_eq!(&p[..2], &[(0.0, 0.0), (0.0, tap.diameter * 0.5)]);
        // Chamfer mill: the cone the 2D chamfer's congruence door
        // reads - a 90-degree included angle opens at 45 degrees from
        // the axis, meeting the full radius at z = r / tan(45) = r,
        // the handbook picture of the shop's own catalog page.
        let cm = catalog().into_iter().find(|(n, _)| *n == "CM-0400-90").unwrap().1;
        let p = cm.profile();
        assert!(p[1].0 > 0.0 && p[1].1 > 0.0, "a cone opens from its virtual sharp, not a flat rim");
        assert!(p.iter().any(|&(z, rad)| (z - cm.diameter * 0.5).abs() < 1e-6 && (rad - cm.diameter * 0.5).abs() < 1e-6));
        assert!(!Tool { tip_angle: 0.0, ..cm.clone() }.is_sane(), "a zero cone is a cylinder in disguise");
    }
}
