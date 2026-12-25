//! Boundary draft rows and material-side diagnostics.
//! Provenance: existing CamCraft Boundary page entries; explicit side-kind handling for #4717.

use super::{BoundaryMode, BoundaryShape, ChainSide, ExtraBoundary, GeoSel, PickShape, State, shape_of};

/// A boundary entry's role, as the page's dropdown names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Include,
    Exclude,
    /// 2D Contour only: the rings are cut only inside it (`BoundaryMode::Limit`).
    Limit,
    /// Open boundary, machining side A: the side holding more of the
    /// operation's own area (`ChainSide::Inside`).
    OpenA,
    /// Open boundary, machining side B: the other side (`Outside`).
    OpenB,
}

impl Role {
    pub const ALL: [Role; 5] = [Role::Include, Role::Exclude, Role::Limit, Role::OpenA, Role::OpenB];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Role::Include => "Include",
            Role::Exclude => "Exclude",
            Role::Limit => "Limit (Contour: cut only inside)",
            Role::OpenA => "Open - machine side A",
            Role::OpenB => "Open - machine side B",
        }
    }

    #[must_use]
    pub fn is_open(self) -> bool {
        matches!(self, Role::OpenA | Role::OpenB)
    }
}

/// Where an entry lives in the draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryRef {
    Extra(usize),
    Open,
}

/// One row of the list, read off the draft.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub at: EntryRef,
    pub role: Role,
    /// The picks; empty for the stock outline / part silhouette.
    pub picks: Vec<GeoSel>,
    /// What the picks spell; `None` for stock / silhouette (closed).
    pub shape: Option<PickShape>,
    /// "3 edges, open chain", "stock outline", ...
    pub summary: String,
    /// What is wrong with the entry as it stands, if anything.
    pub issue: Option<String>,
}

fn role_of_extra(b: &ExtraBoundary) -> Role {
    match b.mode {
        BoundaryMode::Include => Role::Include,
        BoundaryMode::Exclude => Role::Exclude,
        BoundaryMode::Limit => Role::Limit,
    }
}

/// The list, extras in order, the open boundary last.
#[must_use]
pub fn entries(state: &State) -> Vec<Entry> {
    let a = &state.op_ui.area;
    let mut out = Vec::with_capacity(a.extra.len() + 1);
    for (i, b) in a.extra.iter().enumerate() {
        let role = role_of_extra(b);
        let (picks, shape, summary) = match &b.shape {
            BoundaryShape::Picks(p) => {
                let s = shape_of(state, p);
                let summary = s.summary();
                (p.clone(), Some(s), summary)
            }
            BoundaryShape::Stock => (Vec::new(), None, "stock outline, closed".to_owned()),
            BoundaryShape::Silhouette => (Vec::new(), None, "part silhouette, closed".to_owned()),
        };
        let issue = match &shape {
            Some(PickShape::Open { .. } | PickShape::Chains { .. }) => Some(format!(
                "an {} must enclose an area and these picks are an open chain - double-click an edge or 'Extend to loop' to close it, or 'Use as open boundary'",
                role.label()
            )),
            Some(PickShape::Invalid(why)) => Some(why.clone()),
            _ => None,
        };
        out.push(Entry { at: EntryRef::Extra(i), role, picks, shape, summary, issue });
    }
    if let Some(o) = &a.open {
        let s = shape_of(state, &o.picks);
        let mut issue = match &s {
            PickShape::Invalid(why) => Some(why.clone()),
            _ => None,
        };
        let role = match o.side {
            ChainSide::Inside => Role::OpenA,
            ChainSide::Outside => Role::OpenB,
            ChainSide::Left | ChainSide::Right => {
                issue = Some(format!("{} is a sketch Contour side; choose Boundary side A or B", o.side.word()));
                Role::OpenA
            }
        };
        out.push(Entry { at: EntryRef::Open, role, picks: o.picks.clone(), summary: s.summary(), shape: Some(s), issue });
    }
    out
}
