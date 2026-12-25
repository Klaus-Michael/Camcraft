//! The 'Do not touch' guard on the emitter's links (#7407): with a
//! keep-out set, every retract, cylinder index and plunge the emitter
//! writes is read against it, and a link that comes within the clearance
//! is refused by name, with the remedy (`Keepout::link`).
//!
//! Provenance: our own (#7407); the keep-out law is `rotary_keepout`'s.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::rotary_keepout::Keepout;
use super::Emitter;

impl<'a> Emitter<'a> {
    /// The same emitter, its links held clear of `keep` (#7407).
    pub(in super::super) fn keeping(mut self, keep: Option<&'a Keepout>) -> Self {
        self.keep = keep;
        self
    }

    fn keep_with(&self, at: Point3, check: impl FnOnce(&Keepout) -> Result<(), GenError>) -> Result<(), GenError> {
        let Some(k) = self.keep else { return Ok(()) };
        if self.tilted() {
            return Err(GenError::invalid_at(
                format!(
                    "{}: 'Do not touch' reads the links with the tool on the radial, and a lead or side \
                     tilt leans it off the radial - set the tool lead and side tilt to 0",
                    self.kind
                ),
                at,
            ));
        }
        check(k)
    }

    /// The link chord `a..b` of ball centres read against the keep-out;
    /// always clear when none is set. The keep-out reads the tool on the
    /// radial, so a lead or lag (#7342: links posed off the radial) is
    /// refused by name, never read as if radial.
    pub(super) fn kept(&self, a: Point3, b: Point3) -> Result<(), GenError> {
        self.keep_with(a, |k| k.link(self.ax, self.kind, &[a, b]))
    }

    /// A chain of centres read against the keep-out under one held tool
    /// axis pose (tangential leads, #6762).
    pub(super) fn kept_posed(&self, cs: &[Point3], pose: [f64; 3]) -> Result<(), GenError> {
        let Some(&at) = cs.first() else { return Ok(()) };
        self.keep_with(at, |k| k.link_posed(self.ax, self.kind, cs, pose))
    }
}

#[cfg(test)]
mod tests {
    use crate::geometry::Triangle;
    use crate::tools::ToolGeom;
    use crate::verify::{AvoidItem, AvoidSpec, Cutter};

    use super::super::super::axis::Axis;
    use super::super::super::rotary_flow_unwrap::basis;
    use super::super::super::tilt::AxisControl;
    use super::*;

    /// #7342 with #7493: the leaned entry turns the tool in the air and
    /// the retract holds the leaned cut pose, but the keep-out reads every
    /// link with the tool on the radial. A lean with a keep-out set is
    /// refused at the first link, before the leaned turn is written; with
    /// no lean the same link plans, as on main.
    #[test]
    fn a_lean_with_a_keep_out_is_refused_before_the_turn() {
        let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
        let b = basis(&ax).expect("a basis");
        let g = ToolGeom { radius: 3.0, nose_radius: 3.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 20.0 };
        // A plate far down the axis that no link comes near.
        let far = Triangle::new(Point3::new(-200.0, 0.0, 0.0), Point3::new(-201.0, 0.0, 0.0), Point3::new(-200.0, 1.0, 0.0));
        let item = AvoidItem { label: "plate".into(), tris: vec![far], edges: Vec::new() };
        let spec = AvoidSpec { items: vec![item], cutter: Cutter::flat(&g), clearance: 1.0 };
        let keep = Keepout::of(&spec, 3.0, &|t| t.to_vec()).expect("an item is protected");
        let pass: Vec<Point3> = (0..8).map(|k| f64::from(k) * 0.05).map(|th| Point3::new(10.0, 13.0 * th.cos(), 13.0 * th.sin())).collect();
        let plan = |c: &AxisControl, keep: Option<&Keepout>| {
            let mut e = Emitter::new(&ax, &b, c, 3.0, 20.0, 500.0, 200.0).named("Rotary Guided").keeping(keep);
            e.aim(&pass)?;
            e.open(pass[0])?;
            e.pass(&pass)
        };
        let lead = AxisControl { lead_deg: 10.0, ..AxisControl::default() };
        let radial = AxisControl::default();
        plan(&radial, Some(&keep)).expect("no lean: the link reads clear, as on main");
        plan(&lead, None).expect("a lean with no keep-out plans, as #7342 does");
        let why = plan(&lead, Some(&keep)).expect_err("a lean with a keep-out").to_string();
        assert!(why.contains("Rotary Guided: 'Do not touch' reads the links with the tool on the radial"), "{why}");
        assert!(why.contains("set the tool lead and side tilt to 0"), "the refusal says the remedy: {why}");
        let e = Emitter::new(&ax, &b, &lead, 3.0, 20.0, 500.0, 200.0).named("Rotary Guided").keeping(Some(&keep));
        let lr = super::super::LeadRead { radius: 1.5, hop: 16.0, model: (&[], &[]), tol: 0.01, column: None };
        let l_why = e.plan_in(lr, &pass, 16.0).err().expect("a lean with a keep-out lead-in");
        assert!(l_why.contains("set the tool lead and side tilt to 0"), "{l_why}");
    }
}
