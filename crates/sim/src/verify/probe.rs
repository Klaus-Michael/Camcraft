//! The cutter as the solid law reads it: the tool assembly as a stack of
//! convex solids of revolution (flat band, point cone, toroidal corner,
//! ball) and the tool frame a move is measured in. The tip shapes are
//! the standard machine-tool handbook side views, the same ones
//! [`Tool::profile`] draws; the frame is plain linear algebra. Our own
//! design; no vendor source.

use camcraft_tools::holder_profile::HolderStack;
use camcraft_tools::tool_sanity::is_flat_drill_angle;
use camcraft_tools::undercut::{Head, Undercut};

use super::body_bands::{BodyBands, NeckBands};
#[path = "probe_frame.rs"]
mod probe_frame;
pub(super) use probe_frame::Frame;
#[path = "probe_atom.rs"]
mod probe_atom;
#[path = "probe_outline.rs"]
mod probe_outline;
pub use probe_outline::Outline;
use crate::tools::{Tool, ToolGeom, ToolKind};

/// The tool assembly: the cutting atom (radius, corner, point cone)
/// over `flute_len`, then the shank and holder bands - the same stack
/// the reach laws collide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cutter {
    pub radius: f64,
    /// 0 square end, `radius` ball, between bull nose.
    pub corner_r: f64,
    /// Included point angle in degrees (drill, taper); 0 for none.
    pub tip_angle: f64,
    pub flute_len: f64,
    pub shank_radius: f64,
    pub shank_len: f64,
    pub holder_radius: f64,
    pub holder_len: f64,
    /// A modelled tool body's bands (#835), standing in for the holder
    /// band: the shape the fixture laws sweep and the simulation draws.
    /// `None` reads the holder cylinder, as always.
    pub body: Option<BodyBands>,
    /// A necked tool's drawn shank bands (#852), standing in for the
    /// shank cylinder over the shank span. `None` reads the stated shank
    /// cylinder, as always.
    pub neck: Option<NeckBands>,
    /// An undercut cutter's head (#1444): a dovetail's frustum or a
    /// lollipop's ball stands in for the square flute atom, and the
    /// undercut law reads the head and neck from it. `None` is every
    /// other tool, as always.
    pub undercut: Option<Undercut>,
    /// A meridian cutter's drawn outline (#3370): a form mill or a flat-
    /// or ball-tip taper. Its atoms stand in for the tip and flute atoms,
    /// and its pilot band is steel that does not cut. `None` is every
    /// other tool, as always.
    pub outline: Option<Outline>,
    /// A counterbore's pilot (#4990): `(radius, length)` below the
    /// cutting face, the narrow atom the face stands on. `None` is
    /// every other tool, as always.
    pub pilot: Option<(f64, f64)>,
}

impl Cutter {
    /// The square-ended stack of a [`ToolGeom`]: never smaller than the
    /// real cutter at the same tip (a ball, bull or point sits inside
    /// the flat cylinder), so a verdict read with it can only over-report.
    pub fn flat(g: &ToolGeom) -> Self {
        Self {
            radius: g.radius,
            corner_r: 0.0,
            tip_angle: 0.0,
            flute_len: g.flute_len,
            shank_radius: g.shank_radius,
            shank_len: g.shank_len,
            holder_radius: g.holder_radius,
            holder_len: g.holder_len,
            body: None,
            neck: None,
            undercut: None,
            outline: None,
            pilot: None,
        }
    }

    /// The same cutter with its holder read as the body's band stack
    /// `stack` (#835) - `tool_body::stack` of the tool `g` describes.
    /// A stack that is the plain holder cylinder, or does not fit `g`
    /// ([`BodyBands::of`]), leaves the cylinder: it can only over-report.
    #[must_use]
    /// Its drawn neck (#852) rides the same way ([`NeckBands::of`]).
    pub fn with_body(self, g: &ToolGeom, stack: &HolderStack) -> Self {
        Self { body: BodyBands::of(g, stack), neck: NeckBands::of(g, stack), ..self }
    }

    /// The shank as `(bottom above the tip, radius, length)` bands,
    /// bottom-up: the drawn neck's bands, or the one stated cylinder.
    #[must_use]
    pub fn shank_bands(&self) -> Vec<(f64, f64, f64)> {
        match &self.neck {
            Some(n) => n.bands().iter().map(|h| (h.above, h.r, h.len)).collect(),
            None => vec![(self.flute_len, self.shank_radius, self.shank_len)],
        }
    }

    /// What stands above the shank as `(bottom above the tip, radius,
    /// length)` bands, bottom-up: the body's bands, or the one holder
    /// cylinder.
    #[must_use]
    pub fn holder_bands(&self) -> Vec<(f64, f64, f64)> {
        match &self.body {
            Some(b) => b.bands().iter().map(|h| (h.above, h.r, h.len)).collect(),
            None => vec![(self.flute_len + self.shank_len, self.holder_radius, self.holder_len)],
        }
    }

    /// The tool's own tip, by kind - exactly the side view
    /// [`Tool::profile`] draws: ball, bull corner, drill/taper point.
    pub fn of(t: &Tool) -> Self {
        let mut c = Self::flat(&t.geom());
        match t.kind {
            ToolKind::BallNose => c.corner_r = c.radius,
            ToolKind::BullNose => c.corner_r = t.corner_r,
            // #3370 review: a flat or ball taper's tip is its outline; with
            // none (a refused meridian, or one `judged` drops) the flat
            // cylinder stands in, never a sharp cone inside the real tip.
            ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill if !t.is_flat_drill() && t.tip_form.is_sharp() => {
                c.tip_angle = t.tip_angle;
            }
            _ => {}
        }
        c.undercut = Undercut::of(t);
        c.outline = Outline::of(t);
        c.pilot = camcraft_tools::hole_kinds::pilot(t);
        c
    }

    /// The stack the model law (b2) judges with (M13.7): `real` when it
    /// is the tip of exactly this `ToolGeom` - its square stack equals
    /// [`Self::flat`]`(g)`, so only the tip differs and the real tip
    /// sits inside the square one - else the square stack. A tip that
    /// disagrees with the geometry the other laws read is never
    /// trusted to clear a move: the fallback can only over-report.
    /// Its body bands (#835) ride along only while they still fit `g`
    /// ([`BodyBands::of`]'s law); else the holder cylinder stands in.
    #[must_use]
    pub fn judged(g: &ToolGeom, real: Option<Self>) -> Self {
        let flat = Self::flat(g);
        match real {
            Some(c) if Self { corner_r: 0.0, tip_angle: 0.0, body: None, neck: None, undercut: None, outline: None, pilot: None, ..c } == flat => {
                // #1444: a head rides only while it is this geometry's.
                let fits = |u: &Undercut| {
                    (u.r - g.radius).abs() <= 1e-9 && (u.height - g.flute_len).abs() <= 1e-9 && (u.neck_r - g.shank_radius).abs() <= 1e-9
                };
                let c = Self { undercut: c.undercut.filter(fits), outline: c.outline.filter(|o| o.fits(g.radius, g.flute_len)), ..c };
                let fits = c.body.is_some_and(|b| {
                    let top = g.flute_len + g.shank_len + g.holder_len;
                    let stack = HolderStack { bands: b.bands().to_vec(), top, neck: Vec::new() };
                    BodyBands::of(g, &stack).is_some()
                });
                // #852: a neck rides only while it still fits `g`.
                let neck = c.neck.filter(|n| n.fits(g));
                Self { body: if fits { c.body } else { None }, neck, ..c }
            }
            _ => flat,
        }
    }

    /// The sag of the outline's concave split (#3370), for the tests.
    #[cfg(test)]
    pub(super) const OUTLINE_SAG: f64 = probe_outline::SAG;

    /// Top of the pilot band (#3370): steel at the tip that does not
    /// cut, so its contact with the part is a collision; 0 for none.
    #[must_use]
    pub fn pilot_top(&self) -> f64 {
        self.outline.map_or(0.0, |o| o.pilot_top())
    }

    /// Top of the steel at the tip that does not cut (#3370 review): a
    /// form mill's pilot band, or a counterbore's pilot (#4990); 0 for
    /// none. The rotary law reads it as body, never as the cut.
    #[must_use]
    pub fn pilot_band(&self) -> f64 {
        if self.outline.is_some() {
            return self.pilot_top();
        }
        self.read_pilot().map_or(0.0, |(_, len)| len)
    }

    /// Height above the tip where the cutting profile first reaches
    /// its full radius: the tip atom's top (ball/bull corner, point
    /// cone), 0 for a square end or a stack that describes no tool.
    #[must_use]
    pub fn tip_height(&self) -> f64 {
        if self.outline.is_some() {
            return probe_outline::rise_to(&self.atoms(), self.radius).unwrap_or(0.0);
        }
        let atoms = self.atoms();
        // #4990: a pilot is flat but narrow; the full radius starts at
        // the cutting face above it.
        if let (Some(_), Some(a)) = (self.read_pilot(), atoms.first()) {
            return a.z1;
        }
        atoms.first().filter(|a| !a.is_flat()).map_or(0.0, |a| a.z1)
    }

    /// The pilot the atoms read (#4990): inside the flute radius and
    /// below the flute top, else `None` (the flat cylinder stands in,
    /// which can only over-report).
    pub(super) fn read_pilot(&self) -> Option<(f64, f64)> {
        self.pilot.filter(|&(pr, len)| {
            pr.is_finite() && pr > 0.0 && pr < self.radius && len.is_finite() && len > 0.0 && len < self.flute_len
        })
    }

    /// Height above the tip at which the cutting surface stands at
    /// radial distance `rho` from the axis (#106): 0 inside a square
    /// end or a bull's flat, the corner arc's rise outside it (a ball
    /// is a bull with no flat), `rho / tan(half angle)` up a point
    /// cone. A `rho` past the tip atom, or a stack that describes no
    /// tool, reads 0 - the tip plane, which can only over-report.
    #[must_use]
    pub fn lift_at(&self, rho: f64) -> f64 {
        if !(rho.is_finite() && rho > 0.0) {
            return 0.0;
        }
        if self.outline.is_some() {
            return probe_outline::rise_to(&self.atoms(), rho).unwrap_or(0.0);
        }
        let Some(a) = self.atoms().into_iter().next() else { return 0.0 };
        if let Some((pr, _)) = self.read_pilot() {
            return if rho <= pr { 0.0 } else { a.z1 };
        }
        let s = match a.prof {
            Prof::Flat(_) => 0.0,
            Prof::Bull { flat, cr } => {
                let e = rho - flat;
                if e <= 0.0 { 0.0 } else if e >= cr { a.z1 } else { cr - (cr * cr - e * e).max(0.0).sqrt() }
            }
            Prof::Cone { k, .. } => rho / k,
            // A dovetail's bottom is flat; a ball rises as a sphere.
            Prof::Dove { .. } => 0.0,
            Prof::Zone { rc, sc, rad } => {
                let e = rho - rc;
                if e <= 0.0 { 0.0 } else if e >= rad { sc } else { sc - (rad * rad - e * e).max(0.0).sqrt() }
            }
            Prof::Ball(r) => if rho >= r { r } else { r - (r * r - rho * rho).max(0.0).sqrt() },
            Prof::Frus { r0, k } => if k > 0.0 { (rho - r0) / k } else { 0.0 },
        };
        if s.is_finite() { s.clamp(0.0, a.z1.max(0.0)) } else { 0.0 }
    }

    /// The atoms bottom-up, heights above the tip. Empty when the
    /// numbers describe no tool (the caller fails closed).
    pub(super) fn atoms(&self) -> Vec<Atom> {
        let ok = |v: f64| v.is_finite() && v >= 0.0;
        let r = self.radius;
        if !(r.is_finite() && r > 0.0) || ![self.flute_len, self.shank_len, self.holder_len].into_iter().all(ok) {
            return Vec::new();
        }
        let fl = self.flute_len;
        let mut v = Vec::with_capacity(4);
        let mut z: f64 = 0.0;
        let tan_half = (self.tip_angle.to_radians() * 0.5).tan();
        let cr = if self.corner_r.is_finite() { self.corner_r.clamp(0.0, r) } else { 0.0 };
        // #1444: an undercut head is its own atom. The disc is the
        // square flute atom below; the frustum and the ball replace it
        // (the ball whole, over the neck's start: the atoms are a
        // union, and the neck leaves the ball inside it).
        let form = self.outline.and_then(|o| o.atoms());
        let head = self.undercut.and_then(|u| match u.head {
            Head::Disc { .. } => None,
            Head::Dove { cot, corner_r } => Some(dove_atoms(r, fl, cot, corner_r)),
            Head::Ball => Some(vec![Atom { z0: 0.0, z1: 2.0 * r, prof: Prof::Ball(r), cap: false, seat: false }]),
        });
        if let Some(atoms) = form {
            // #3370: the outline; a flute band past its top, if any.
            for a in atoms {
                z = z.max(a.z1);
                v.push(a);
            }
        } else if let Some(atoms) = head {
            for a in atoms {
                if a.z1 > a.z0 {
                    v.push(a);
                }
            }
            z = fl;
        } else if self.tip_angle > 0.0
            && self.tip_angle < 180.0
            && !is_flat_drill_angle(self.tip_angle)
            && tan_half.is_finite()
            && tan_half > 0.0
        {
            let top = (r / tan_half).min(fl);
            if top > 0.0 {
                v.push(Atom { z0: 0.0, z1: top, prof: Prof::Cone { k: tan_half, r }, cap: false, seat: false });
                z = top;
            }
        } else if let Some((pr, len)) = self.read_pilot() {
            // #4990: the pilot below, the cutting face on its top.
            v.push(Atom { z0: 0.0, z1: len, prof: Prof::Flat(pr), cap: false, seat: false });
            z = len;
        } else if cr > 0.0 {
            let top = cr.min(fl);
            if top > 0.0 {
                v.push(Atom { z0: 0.0, z1: top, prof: Prof::Bull { flat: r - cr, cr }, cap: false, seat: false });
                z = top;
            }
        }
        if fl > z {
            // #1444: a disc head's top face cuts the roof it stands under.
            // #4990: over a pilot, the bottom is the cutting face.
            let seat = z > 0.0 && self.read_pilot().is_some();
            v.push(Atom { z0: z, z1: fl, prof: Prof::Flat(r), cap: self.undercut.is_some(), seat });
        }
        let mut band = |z0: f64, len: f64, br: f64| {
            if len > 0.0 && br.is_finite() && br > 0.0 {
                v.push(Atom { z0, z1: z0 + len, prof: Prof::Flat(br), cap: false, seat: false });
            }
        };
        for (above, r, len) in self.shank_bands() {
            band(above, len, r);
        }
        match &self.body {
            Some(b) => {
                for h in b.bands() {
                    band(h.above, h.len, h.r);
                }
            }
            None => band(fl + self.shank_len, self.holder_len, self.holder_radius),
        }
        v
    }
}

/// An atom's radius profile above its own bottom `s = z - z0`.
#[derive(Clone, Copy, Debug)]
pub(super) enum Prof {
    Flat(f64),
    /// Toroidal corner: rho = flat + sqrt(cr^2 - (cr - s)^2); a ball is
    /// `flat = 0`.
    Bull { flat: f64, cr: f64 },
    /// Point cone, capped at the flute radius.
    Cone { k: f64, r: f64 },
    /// Dovetail head (#1444): rho = r - k s, widest at its bottom.
    Dove { r: f64, k: f64 },
    /// Torus zone (#4004): rho = rc + sqrt(rad^2 - (s - sc)^2), a
    /// dovetail corner arc continuing past its equator.
    Zone { rc: f64, sc: f64, rad: f64 },
    /// Lollipop head (#1444): the whole ball of radius r over [0, 2r].
    Ball(f64),
    /// Frustum of a meridian outline (#3370): rho = r0 + k s.
    Frus { r0: f64, k: f64 },
}

fn dove_atoms(r: f64, fl: f64, cot: f64, corner_r: f64) -> Vec<Atom> {
    if corner_r <= 0.0 {
        return vec![Atom { z0: 0.0, z1: fl, prof: Prof::Dove { r, k: cot }, cap: true, seat: false }];
    }
    let h = 1.0_f64.hypot(cot);
    let s_tan = corner_r * (1.0 + cot / h);
    let r_tan = r - corner_r + corner_r / h;
    let zone = Prof::Zone { rc: r - corner_r, sc: corner_r, rad: corner_r };
    if fl - s_tan < camcraft_tools::meridian::MIN_LEN {
        vec![Atom { z0: 0.0, z1: fl, prof: zone, cap: true, seat: false }]
    } else {
        vec![
            Atom { z0: 0.0, z1: s_tan, prof: zone, cap: false, seat: false },
            Atom { z0: s_tan, z1: fl, prof: Prof::Dove { r: r_tan, k: cot }, cap: true, seat: false },
        ]
    }
}

/// One convex solid of revolution about the tool axis over local
/// heights `[z0, z1]`; its profile is concave in z. It is also
/// non-decreasing, but for the undercut heads (#1444): a dovetail falls
/// and a ball rises then falls, so [`Atom::rho_peak`] reads the largest
/// radius of a span, never the span's top.
#[derive(Clone, Copy, Debug)]
pub(super) struct Atom {
    pub z0: f64,
    pub z1: f64,
    pub prof: Prof,
    /// The atom's top is a cutting face that may stand ON the part - an
    /// undercut head under its roof (#1444): the solid law grants it the
    /// allowance the tip gets, so contact is not a gouge. False for
    /// every other atom, whose top is read to its full height.
    pub cap: bool,
    /// The atom's bottom is a cutting face that may stand ON the part -
    /// a counterbore's face over its pilot (#4990): the solid law grants
    /// it the allowance the tip gets. False for every other atom, whose
    /// bottom is read from its own height.
    pub seat: bool,
}
