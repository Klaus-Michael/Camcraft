//! The turning chain (#1973): the rotaries that turn the work, stacked
//! as the machine file's tree nests them - a table-table trunnion's A
//! cradle carrying its C platter - in place of one rotary line. Each
//! link is the rotary's line in the path frame with every joint at its
//! kinematic zero (where the path frame and the machine frame agree);
//! a positive joint angle turns the WORK right-handed about the link's
//! direction. A point riding the last link is placed in the machine
//! frame by turning it about the last link's line, then about each
//! parent's in turn - the child moves with its parent, so its line is
//! read at home and carried, never re-stated.
//!
//! The track is the program as the machine runs it: per path move, the
//! post's own solved stretches (tip and tool axis in the path frame,
//! joint angles at each end), joints moving linearly between the ends of
//! each stretch, as a controller interpolates one block. A chain of one
//! link and no track is the one-rotary line of M13.8 (2), word for word
//! ([`TurningChain::single`]).
//!
//! Provenance: rigid motion as a product of rotations about fixed lines
//! (Craig, "Introduction to Robotics", joint transforms; Rodrigues'
//! formula); RS-274 / ISO 841 rotary addresses. Our own design; no
//! vendor source consulted.

use crate::geometry::Point3;

use super::posed_steel::turn_about;
use super::rotary::RotaryAxis;

/// One rotary of a chain that turns the work, at the chain's home.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainLink {
    /// The rotary's letter, for the reports.
    pub name: String,
    /// Its line in the path frame with every joint at zero: a point on
    /// it and its direction. A positive joint turns the work
    /// right-handed about `dir`.
    pub line: RotaryAxis,
}

/// One stretch of a path move as the machine runs it: the tip and the
/// tool axis in the path frame, and the joint angles (radians, one per
/// link, parent first) at each end. Between the ends every joint moves
/// linearly - one block of the post.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainSpan {
    /// The path move this stretch belongs to.
    pub at: usize,
    /// The tip at the start and at the end, in the path frame.
    pub tip: [Point3; 2],
    /// The unit tool axis at the start and at the end, in the path frame.
    pub axis: [[f64; 3]; 2],
    /// The joints at the start and at the end.
    pub joints: [Vec<f64>; 2],
}

/// The rotaries that turn the work, parent first, and the track the
/// machine runs them along (empty: no track is known).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurningChain {
    pub links: Vec<ChainLink>,
    pub track: Vec<ChainSpan>,
}

impl TurningChain {
    /// The chain of one rotary line and no track: the one-rotary law.
    #[must_use]
    pub fn one(name: &str, line: RotaryAxis) -> Self {
        Self { links: vec![ChainLink { name: name.to_owned(), line }], track: Vec::new() }
    }

    /// The one rotary line this chain is, when it is one link with no
    /// track: then every law reads it exactly as M13.8 (2)'s line.
    #[must_use]
    pub fn single(&self) -> Option<RotaryAxis> {
        match self.links.as_slice() {
            [l] if self.track.is_empty() => Some(l.line),
            _ => None,
        }
    }

    /// Whether the chain stacks two or more rotaries: the machine frame
    /// is then the track's, never one line's.
    #[must_use]
    pub fn stacked(&self) -> bool {
        self.links.len() >= 2
    }

    /// `p` (path frame) carried to the machine frame at `joints`: turned
    /// about the last link's line, then each parent's. None when the
    /// joints do not match the links or anything is not finite.
    #[must_use]
    pub fn place(&self, joints: &[f64], p: Point3) -> Option<Point3> {
        if joints.len() != self.links.len() || !joints.iter().all(|t| t.is_finite()) {
            return None;
        }
        let mut q = p;
        for (l, &t) in self.links.iter().zip(joints).rev() {
            q = turn_about(&l.line, q, t);
        }
        q.is_finite().then_some(q)
    }

    /// The direction `v` (path frame) carried to the machine frame at
    /// `joints` - [`Self::place`] without the lines' positions.
    #[must_use]
    pub fn turn(&self, joints: &[f64], v: [f64; 3]) -> Option<[f64; 3]> {
        let o = Point3::new(0.0, 0.0, 0.0);
        let free = Self {
            links: self
                .links
                .iter()
                .map(|l| ChainLink { name: String::new(), line: RotaryAxis { origin: o, dir: l.line.dir } })
                .collect(),
            track: Vec::new(),
        };
        free.place(joints, Point3::new(v[0], v[1], v[2])).map(|q| [q.x, q.y, q.z])
    }
}
