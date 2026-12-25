//! Fixtures that stand on each other (#8329). On the machine nothing hangs
//! in the air: when a block, a vise or a riser under the part is modelled
//! with a gap over the fixture below it, it stands on that fixture, and the
//! lower one is higher than the model shows. Every fixture verdict then read
//! the lower one in the wrong place, so the post is held by name with the
//! distance.
//!
//! Provenance: our own design; a stack of workholding that stands on the
//! machine table is plain shop practice (machine-tool handbooks). The plan
//! overlap is convex clipping (Sutherland and Hodgman, 1974).
//!
//! ## The laws here
//!
//! - **Who is judged.** Each fixture whose underside lies under the plan of
//!   the stock, or that has a face pointing down at or below the stock's
//!   bottom under that plan, and each fixture that one of these stands on. A
//!   clamp, a jaw bolted to its vise or plate and a lathe chuck do not stand
//!   on what is under them ([`stands`]). A base with a recessed underside has
//!   its lowest faces beside the stock box, yet its recess ceiling points
//!   down under the stock, and the fixture is judged.
//! - **Faces, not boxes.** Every face that points down is read against every
//!   face of the lower one that points up, over the area that they share, and
//!   the share must be at least 0.001 mm wide: a sliver of an STL's rounding
//!   is no contact. A stud beside or inside the upper one hides no gap and
//!   makes none.
//! - **Only a chain of flat seats clears** ([`chain`], [`pair`]). A gap is held
//!   unless the same fixture rests with a flat, level face on something that
//!   stands on the table, directly or through such contacts only. The rule
//!   reads planes, not the size of a triangle, and it can only be wrong on the
//!   safe side: the user can confirm a right gap.
//! - **The budget clears nothing.** Each fixture that was not read is named.
//! - **The lowest one stands on the table.** With no fixture under it there
//!   is no gap to judge.
//! - **One contact carries.** Whether the upper one tips on it is not judged.
//! - **The user's word** ([`GapWord`]) stands for the gap that was shown: this
//!   setup, each lower fixture with its distance, and the fixtures that were
//!   not read. Another gap asks again.
//! - **Every setup**, also one with its own stock, live at the post gate and
//!   never in a stamp, as every workholding law.

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::accessory::Accessory;
use crate::geometry::{Aabb, Triangle};
use crate::schema::FixtureDef;
use crate::{fixture, model, setup};

mod chain;
mod pair;
mod plan;
use chain::Held;
use plan::{MIN_AREA, P2, area, ccw, clip, plan2, rect, volume6};

/// Two faces nearer than this touch, mm: over file and float dust, under any
/// gap that a modelled height is wrong by.
pub const CONTACT_TOL: f64 = 0.02;
/// The most face pairs one gate run reads.
const PAIR_BUDGET: usize = 40_000_000;

/// The user's word that a gap under a fixture is right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GapWord {
    pub setup: String,
    /// The fixture under the gap.
    pub over: String,
    /// The distance, mm; `None` when no gap was measured.
    pub gap: Option<f64>,
    /// Each other gap: the fixture under it and the distance, mm.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<(String, f64)>,
    /// Each lower fixture that the face budget did not read, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
}

impl GapWord {
    /// Is this the word for `now`? The distance may differ by file dust only.
    #[must_use]
    pub fn stands_for(&self, now: &GapWord) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-4;
        let same = match (self.gap, now.gap) {
            (Some(a), Some(b)) => near(a, b),
            (None, None) => true,
            _ => false,
        };
        let also = self.also.len() == now.also.len() && self.also.iter().zip(&now.also).all(|(a, b)| a.0 == b.0 && near(a.1, b.1));
        same && also && self.setup == now.setup && self.over == now.over && self.unread == now.unread
    }
}

/// A fixture that stands on nothing, over another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub fixture: String,
    /// The setup, the fixture under the gap and the distance.
    pub word: GapWord,
    /// The fixtures that it rests on; none of them is shown to stand.
    pub rests: Vec<String>,
    /// The user said that this gap is right.
    pub confirmed: bool,
}

impl Gap {
    #[must_use]
    pub fn text(&self) -> String {
        let low = &self.word.over;
        let setup = if self.word.setup.is_empty() { String::new() } else { format!("setup '{}': ", self.word.setup) };
        let not_read = match self.word.unread.as_slice() {
            [] => None,
            [one] => Some(format!("the gap between fixture '{}' and fixture '{one}'", self.fixture)),
            many => Some(format!("the gaps between fixture '{}' and the fixtures '{}'", self.fixture, many.join("', '"))),
        }
        .map(|what| {
            format!(
                "{what} could not be judged: the meshes have too many faces - simplify them, or compare the heights with \
                 the machine and confirm the gap"
            )
        });
        let nothing = match self.rests.as_slice() {
            [] => "stands on nothing".to_owned(),
            [on] => format!("rests only on '{on}', which is not shown to stand"),
            on => format!("rests only on '{}', and the heights under these do not agree or are not shown", on.join("', '")),
        };
        let measured = self.word.gap.map(|gap| {
            if gap == 0.0 {
                return format!(
                    "fixture '{}' touches fixture '{low}' on a line or a slope only, so the heights under it could not be judged - \
                     compare them with the machine, and confirm that the gap is right",
                    self.fixture
                );
            }
            format!(
                "fixture '{}' is modelled {gap:.3} mm over fixture '{low}' and {nothing} - on the machine \
                 it stands on '{low}', so the checks read '{low}' {gap:.3} mm too low; correct the heights, or confirm that the gap is right",
                self.fixture
            )
        });
        let also = self.word.also.iter().map(|(low, gap)| {
            if *gap == 0.0 {
                format!("it touches fixture '{low}' on a line or a slope only")
            } else {
                format!("it is {gap:.3} mm over fixture '{low}'")
            }
        });
        let measured = measured.map(|first| std::iter::once(first).chain(also).collect::<Vec<_>>().join("; also "));
        format!("{setup}{}", [measured, not_read].into_iter().flatten().collect::<Vec<_>>().join("; also "))
    }
}

/// One fixture under judgement.
struct Steel {
    name: String,
    def: FixtureDef,
    solid: Aabb,
    /// The faces at its lowest Z, seen from above; its box when it has none.
    under: Vec<[P2; 3]>,
    /// Its faces that point up and that point down.
    up: Vec<Triangle>,
    down: Vec<Triangle>,
}

/// Does this fixture stand on what is under it? A new accessory decides here.
fn stands(d: &FixtureDef) -> bool {
    d.mod_jaw.is_none()
        && match &d.accessory {
            Some(
                Accessory::StrapClamp { .. }
                | Accessory::SoftJaw { .. }
                | Accessory::ThreeJawChuck(_)
                | Accessory::FourJawChuck(_)
                | Accessory::ColletChuck(_),
            ) => false,
            Some(Accessory::Parallels { .. } | Accessory::Block { .. } | Accessory::StepBlock { .. } | Accessory::RotarySubplate { .. })
            | None => true,
        }
}

impl Steel {
    fn read(world: &World, name: String, e: &Entity) -> Option<Self> {
        let def = fixture::def_of(world, e)?;
        let solid = model::entity_world_aabb(world, e)?;
        let mut all = model::world_facets(world, e)?;
        all.retain(|t| [t.a, t.b, t.c].iter().all(|p| p.is_finite()));
        let out = if volume6(&all) < 0.0 { -1.0 } else { 1.0 };
        let floor = solid.min.z + CONTACT_TOL;
        let flat = |t: &&Triangle| [t.a, t.b, t.c].iter().all(|p| p.z <= floor) && plan2(t).abs() > MIN_AREA;
        let mut under: Vec<[P2; 3]> = all.iter().filter(flat).map(ccw).collect();
        if under.is_empty() {
            under = rect(&solid); // a bar on its side, or a tilted one
        }
        let up = all.iter().filter(|t| out * plan2(t) > MIN_AREA).copied().collect();
        let down = all.iter().filter(|t| out * plan2(t) < -MIN_AREA).copied().collect();
        Some(Self { name, def, solid, under, up, down })
    }

    /// Is a face that points down under the stock? Who is judged reads the
    /// faces, not the box of the whole fixture (#8329 pre-check A): a base
    /// with a recessed underside has its lowest faces beside the stock box,
    /// yet its recess ceiling points down under the stock and the fixture
    /// stands over it. `under` keeps the distance of the lowest faces.
    fn under_stock(&self, stock: &Aabb) -> bool {
        let plan = rect(stock);
        let covers = |u: &[P2; 3]| plan.iter().any(|s| area(&clip(u, s)) > MIN_AREA);
        let low = |t: &&Triangle| [t.a, t.b, t.c].iter().all(|p| p.z <= stock.min.z + CONTACT_TOL);
        self.solid.min.z < stock.max.z
            && (self.under.iter().any(covers) || self.down.iter().filter(low).any(|t| covers(&ccw(t))))
    }
}

/// Each gap of one setup, from the part down.
fn of_setup(world: &World, name: &str, declared: Option<&str>, pairs: &mut usize) -> Vec<Gap> {
    let Some(stock) = model::stock_world_aabb_for(world, declared) else { return Vec::new() };
    let all: Vec<Steel> = fixture::tagged(world, declared).into_iter().filter_map(|(n, e)| Steel::read(world, n, &e)).collect();
    let first = (0..all.len()).filter(|&i| all[i].under_stock(&stock)).collect();
    let names = |of: &[usize]| of.iter().map(|&k| all[k].name.clone()).collect::<Vec<_>>();
    let word = |h: &Held| {
        let first = h.gaps.first();
        let over = first.map(|g| g.0).or(h.unread.first().copied()).map(|k| all[k].name.clone()).unwrap_or_default();
        let also = h.gaps.iter().skip(1).map(|&(k, g)| (all[k].name.clone(), g)).collect();
        GapWord { setup: name.to_owned(), over, gap: first.map(|g| g.1), also, unread: names(&h.unread) }
    };
    let said = |h: &Held| all[h.i].def.gap_word.as_ref().is_some_and(|w| w.stands_for(&word(h)));
    let held = chain::held(&all, first, pairs, said);
    held.iter()
        .map(|h| Gap { fixture: all[h.i].name.clone(), word: word(h), rests: names(&h.rests), confirmed: said(h) })
        .collect()
}

/// Each gap in the setups that the program cuts in, the confirmed ones too.
#[must_use]
pub fn gaps(world: &World) -> Vec<Gap> {
    let (mut out, mut seen, mut pairs) = (Vec::new(), Vec::new(), PAIR_BUDGET);
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let here = setup::effective(world, op.setup.as_deref());
        if !seen.contains(&here) {
            out.extend(of_setup(world, here.as_deref().unwrap_or_default(), op.setup.as_deref(), &mut pairs));
            seen.push(here);
        }
    }
    out
}

/// The gate's clause: one problem for each gap that nobody confirmed.
#[must_use]
pub fn stack_problems(world: &World) -> Vec<String> {
    gaps(world).iter().filter(|g| !g.confirmed).map(Gap::text).collect()
}
