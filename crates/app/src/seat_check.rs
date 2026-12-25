//! Does the workholding of a later setup stand at the machined stock that
//! the setup takes over (#8305)? `fixture_carried` finds steel INSIDE that
//! stock. This is the other half: a vise, its parallels, a chuck or a plate
//! that stands off it. On the machine the part lies down on them, so the
//! jaws stand higher on the part, or nearer to it, than every fixture
//! verdict of the setup read.
//!
//! Provenance: our own design, the counterpart of the #321 clause; seating a
//! part on the vise floor or on parallels is plain vise practice
//! (machine-tool handbooks).
//!
//! ## The laws here
//!
//! - **The geometry as it stands.** What carries the part is the top of the
//!   parallels that stand on the vise floor, else the floor. A gap over it,
//!   steel past it, jaws that do not touch the part within [`TOL`], or
//!   parallels off the floor hold the post, whatever put them there.
//! - **Not known holds too.** A stock that cannot be read, or a vise that is
//!   tilted, is named; it is never passed over. A stock that only waits for
//!   an operation is held by that operation.
//! - **Without a vise, something must be shown to carry the part**
//!   (`carriers::who_carries`): a plate, a block or parallels that touch it. A
//!   vise that has the part keeps its own rule.
//! - **A part can hang in the jaws** with nothing under it. The user says so
//!   ([`Hang`]), for these numbers only: a change of one of them asks again.
//!   It never covers a jaw that does not touch.
//! - **What cannot be judged can be checked by eye** ([`Finding::by_eye`]): an
//!   imported fixture, or steel that fits a stock with no exact sides within one
//!   grid cell. It answers "the document cannot know", never "the document says
//!   no": what is further off has its number and is held. One word, one cause.
//! - **A spare vise holds nothing.** With no stock over its jaw opening at
//!   any height it is noted, not held.
//! - **An imported fixture says nothing about its seat**: a warning.
//! - **Nothing moves by itself.** Each finding carries the steps that seat
//!   the steel again; only `commands::SeatFixture` runs them.
//! - **Live, never in a stamp**, as every workholding law, and only where a
//!   setup takes over stock: a setup's own stock is the user's word.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

pub(crate) use self::kept::keeps;
pub use self::kept::{forget, judgements};
pub use self::seen::Hang;
use self::seen::{seen_word, unless_seen};
use crate::accessory::Accessory;
use crate::geometry::Aabb;
use crate::held_stock::{self, Foot, Held, Plan, TOL};
use crate::posting::{GateProblemKind, GateReport, GateWarning};
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::{fixture, model, setup};

#[path = "seat_check_alone.rs"]
mod alone;
#[path = "seat_check_carriers.rs"]
mod carriers;
#[path = "seat_check_inside.rs"]
mod inside;
#[path = "seat_check_judged.rs"]
mod judged;
#[path = "seat_check_kept.rs"]
mod kept;
#[path = "seat_check_other.rs"]
mod other;
#[path = "seat_check_seen.rs"]
mod seen;
#[path = "seat_check_shims.rs"]
mod shims;
#[path = "seat_check_soft.rs"]
mod soft;
#[path = "seat_check_vise.rs"]
mod vise_seat;

/// What a finding does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// It holds the post.
    Hold,
    /// The post says it: something was not judged.
    Unchecked,
    /// Only the Issues card says it.
    Note,
}

/// One change that seats a fixture again.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Vise(String, Box<ViseParams>),
    Accessory(String, Accessory),
    Move(String, Location),
    /// Slide the adjustable mod vise block of this name to the stock again.
    Refit(String),
}

/// What is wrong, or not judged, with one fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub fixture: String,
    /// Its effective setup, and the one that leaves the stock.
    pub setup: String,
    pub from: String,
    pub level: Level,
    /// The stable name of the finding, for a client.
    pub kind: &'static str,
    /// What was found, in words.
    pub what: String,
    /// How far up seating it again takes it, mm (negative: down).
    pub up: f64,
    /// The jaw opening or the grip diameter, now and seated again, when it changes.
    pub opening: Option<(f64, f64)>,
    pub steps: Vec<Step>,
    /// Why it cannot be seated again as it is.
    pub refusal: Option<String>,
    /// The word that lets the part hang at this height, where one is enough.
    pub hang: Option<Hang>,
}

impl Finding {
    /// Can `commands::SeatFixture` seat it again?
    #[must_use]
    pub fn seats(&self) -> bool {
        self.refusal.is_none() && !self.steps.is_empty()
    }

    /// What seating it again changes: "2.000 mm up, grip from 53.720 to 48.000 mm".
    #[must_use]
    pub fn change(&self) -> String {
        let mut out = Vec::new();
        if self.up.abs() > TOL {
            out.push(format!("{:.3} mm {}", self.up.abs(), if self.up > 0.0 { "up" } else { "down" }));
        }
        if let Some((a, b)) = self.opening {
            out.push(format!("grip from {a:.3} to {b:.3} mm"));
        }
        if out.is_empty() { "it moves to the stock".into() } else { out.join(", ") }
    }

    /// Can the user answer it by a look at the machine, where the document does
    /// not know enough?
    #[must_use]
    pub fn by_eye(&self) -> bool {
        self.hang.is_some() && [NOT_KNOWN, NOT_CHECKED, carriers::LOWER].contains(&self.kind)
    }

    /// The finding for the post and the Issues card.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("setup '{}': fixture '{}': {}", self.setup, self.fixture, self.what);
        if self.by_eye() {
            out.push_str(". Compare the model with the machine, and confirm only when they agree");
        }
        if self.level != Level::Hold {
            return out;
        }
        if self.kind == HOLDS_NOTHING {
            // It is parked: no part lies on it, on the machine either.
            let seat = match &self.refusal {
                Some(why) => format!("It cannot be seated on the stock as it is: {why}. Place it by hand"),
                None => format!("Seat it on the stock ({})", self.change()),
            };
            out.push_str(&format!(". {seat}, delete it, or model what holds the part"));
        } else if let Some(why) = &self.refusal {
            out.push_str(&format!(". It cannot be seated again as it is: {why}"));
        } else if !self.steps.is_empty() {
            out.push_str(&format!(
                ". On the machine the part lies on the steel, so the checks read the jaws in the wrong place - seat it on the stock again ({})",
                self.change()
            ));
        }
        if self.held_unseen() {
            out.push_str(", or confirm that something which is not in the model holds the part");
        } else if self.hang.is_some() && !self.by_eye() {
            out.push_str(", or confirm that the part is held at this height with nothing under it");
        }
        out
    }
}

/// A fixture under judgement.
struct Steel {
    name: String,
    def: FixtureDef,
    at: Location,
    /// Its box in the setup. It is wider than a turned fixture: only for heights.
    solid: Option<Aabb>,
    /// Its outline from above in its own frame; `None` when it is tilted.
    outline: Option<Foot>,
    /// Its steel, where only that says if it can carry.
    mesh: Option<FixtureMesh>,
}

impl Steel {
    /// Its outline from above: in its own frame, so also for a turned one. The
    /// box in the setup when it is tilted.
    fn footprint(&self) -> Option<(Plan, Foot)> {
        let own = Plan::of(&self.at).zip(self.outline);
        own.or_else(|| self.solid.map(|b| (Plan::WORLD, ((b.min.x, b.max.x), (b.min.y, b.max.y)))))
    }
}

/// The outline of a fixture in its own frame.
fn outline_of(world: &World, e: &flecs_ecs::prelude::Entity) -> Option<Foot> {
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let facets = model::facets_of(world, e)?;
    let points = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (x, y) = points.fold((none, none), |(x, y), p| ((x.0.min(p.x), x.1.max(p.x)), (y.0.min(p.y), y.1.max(p.y))));
    (x.0 <= x.1 && y.0 <= y.1).then_some((x, y))
}

/// One setup under judgement.
struct Scene<'a> {
    world: &'a World,
    held: Held,
    all: Aabb,
    tagged: Vec<Steel>,
    setup: String,
    /// The user's word for what is checked by eye, as the setup stands.
    word: Option<Hang>,
}

fn finding(fixture: &str, setup: &str, from: &str, level: Level, kind: &'static str, what: String) -> Finding {
    Finding {
        fixture: fixture.to_owned(),
        setup: setup.to_owned(),
        from: from.to_owned(),
        level,
        kind,
        what,
        up: 0.0,
        opening: None,
        steps: Vec::new(),
        refusal: None,
        hang: None,
    }
}

impl Scene<'_> {
    fn hold(&self, fixture: &str) -> Finding {
        finding(fixture, &self.setup, &self.held.from, Level::Hold, "fixture_off_the_stock", String::new())
    }

    fn unchecked(&self, fixture: &str, what: String) -> Finding {
        finding(fixture, &self.setup, &self.held.from, Level::Unchecked, NOT_CHECKED, what)
    }

    /// The word for a part that hangs, with the numbers it stands for.
    fn hang(&self, mut at: Vec<f64>, steel: &[&Steel]) -> Hang {
        at.push(self.all.min.z);
        for s in steel {
            let (p, q) = (s.at.pos, s.at.rot);
            at.extend([p.x, p.y, p.z, q[0], q[1], q[2], q[3]]);
            // Every size of it, so that none has to be named here.
            at.extend(seen::sizes(&s.def));
        }
        Hang { setup: self.setup.clone(), at }
    }

    /// `f`, unless the user's word for exactly this stands on `steel`.
    fn unless_said(&self, f: Finding, steel: &Steel) -> Option<Finding> {
        let said = steel.def.hangs.as_ref().zip(f.hang.as_ref()).is_some_and(|(said, now)| said.stands_for(now));
        (!said).then_some(f)
    }
}

/// A fixture that holds nothing here: said in the Issues card only.
fn note(s: &Scene, v: &Steel, what: &str) -> Finding {
    let mut f = s.unchecked(&v.name, what.to_owned());
    f.level = Level::Note;
    f
}

const NOT_CHECKED: &str = "fixture_seat_not_checked";
/// A vise with nothing in it, and nothing else holds the part.
const HOLDS_NOTHING: &str = "fixture_holds_nothing";
/// The kind of a seat that cannot be judged.
const NOT_KNOWN: &str = "fixture_seat_not_known";

/// Is the seat of this fixture one that the document knows?
fn has_seat(d: &FixtureDef) -> bool {
    d.vise.is_some() || carriers::has_top(d) || d.accessory.as_ref().is_some_and(crate::accessory::chuck::is_chuck)
}

/// A mesh whose seat nothing describes: an imported vise, a clamp, a fixture
/// drawn from a profile.
fn is_plain(d: &FixtureDef) -> bool {
    d.vise.is_none() && d.plate.plate.is_none() && d.mod_jaw.is_none() && d.accessory.is_none()
}

/// Every fixture that does not stand at the machined stock of its setup, or
/// whose seat is not judged. It can run the program simulation: once for
/// each change of the document, never on a frame. The answer is kept, for the
/// gate, the warnings, the Issues and MCP ([`judgements`]).
#[must_use]
pub fn findings(world: &World) -> Vec<Finding> {
    kept::findings(world)
}

fn of_setup(world: &World, name: String, from: String, out: &mut Vec<Finding>) {
    let tagged: Vec<Steel> = fixture::tagged(world, Some(&name))
        .into_iter()
        .filter_map(|(n, e)| {
            let def = fixture::def_of(world, &e)?;
            let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
                .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
                .flatten();
            let at = model::transform_of(world, &e).unwrap_or_default();
            Some(Steel { name: n, def, at, solid: model::entity_world_aabb(world, &e), outline: outline_of(world, &e), mesh })
        })
        .collect();
    let word = seen_word(world, &name, &tagged);
    for s in tagged.iter().filter(|s| is_plain(&s.def)) {
        let what = format!("an imported or drawn fixture: its seat is not checked against the stock that '{from}' leaves");
        out.extend(unless_seen(finding(&s.name, &name, &from, Level::Unchecked, NOT_CHECKED, what), word.as_ref(), s));
    }
    // A step block or a clamp alone is read too: it can be what carries the part.
    // Imported fixtures alone can stand inside a stock that nothing cut yet.
    let plain = tagged.iter().all(|s| is_plain(&s.def));
    if tagged.is_empty() || (plain && !held_stock::untouched(world, &name)) {
        return;
    }
    if let Some(op) = held_stock::waits(world, &name) {
        for s in tagged.iter().filter(|s| has_seat(&s.def)) {
            let what = format!("its seat is not known yet: {op} has no current toolpath");
            out.push(finding(&s.name, &name, &from, Level::Note, "fixture_seat_waits", what));
        }
        return;
    }
    let read = held_stock::rough(world, Some(&name)).and_then(|h| match h {
        Some(h) => h.whole().map(|all| (h, all)),
        None => Err(format!("'{name}' has no stock")),
    });
    let (held, all) = match read {
        Ok(ok) => ok,
        Err(why) => {
            for s in tagged.iter().filter(|s| has_seat(&s.def)) {
                let what = format!("its seat cannot be judged: {why}");
                out.push(finding(&s.name, &name, &from, Level::Hold, NOT_KNOWN, what));
            }
            return;
        }
    };
    let mut scene = Scene { world, held, all, tagged, setup: name, word };
    if scene.held.pieces > 1
        && let Some(s) = scene.tagged.iter().find(|s| has_seat(&s.def))
    {
        out.push(scene.unchecked(
            &s.name,
            format!(
                "the stock that '{}' leaves is in {} pieces, and only the one with the part is held. The rest is still in the stock of '{2}': give '{2}' its own stock to clamp where it stood",
                scene.held.from, scene.held.pieces, scene.setup
            ),
        ));
    }
    let holders = if plain { Vec::new() } else { judged::steel(&scene, out) };
    inside::steel_inside(world, &scene, out);
    if !plain && !scene.held.exact() {
        // The same questions at the usual contact: what differs within the cell.
        scene.held.tol = TOL;
        let mut within = Vec::new();
        judged::steel(&scene, &mut within);
        seen::within_a_cell(&scene, &holders, &within, out);
    }
}

/// Does `f` hold the post: a hold, in a setup that posts?
#[must_use]
pub fn holds(world: &World, f: &Finding) -> bool {
    f.level == Level::Hold && first_op(world, f).is_some()
}

/// The first operation of the program that cuts in the setup of `f`.
fn first_op(world: &World, f: &Finding) -> Option<String> {
    let here = |e: &flecs_ecs::prelude::Entity| crate::program_entry::effective_setup(world, e).as_deref() == Some(f.setup.as_str());
    crate::active_program::active(world).into_iter().find(|(_, e)| here(e)).map(|(n, _)| n)
}

/// What a written program of `setups` says besides: each seat that was not
/// judged.
pub(crate) fn said(world: &World, setups: &[String]) -> Vec<String> {
    // An operation that names no setup is in the first one.
    let first = setup::first(world).unwrap_or_default();
    let here = |f: &Finding| setups.iter().any(|s| *s == f.setup || (s.is_empty() && f.setup == first));
    let mine = |f: &Finding| f.level == Level::Unchecked && here(f) && first_op(world, f).is_some();
    findings(world).iter().filter(|f| mine(f)).map(Finding::text).collect()
}

/// The post gate's clause. A warning goes on the first operation of the setup.
pub(crate) fn judge(world: &World, gate: &mut GateReport) {
    for f in findings(world) {
        let Some(op) = first_op(world, &f) else { continue };
        match f.level {
            Level::Hold => gate.add(GateProblemKind::CarriedFixture, [f.text()]),
            Level::Unchecked => gate.warnings.push(GateWarning { op, kind: f.kind, message: f.text() }),
            Level::Note => {}
        }
    }
}
