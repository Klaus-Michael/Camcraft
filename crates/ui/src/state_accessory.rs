//! Built-in accessory state (#789): the "Add accessory…" dialog's draft,
//! each placed accessory row's size draft (one per accessory, by name),
//! and the handlers its commands land through. Placing is the undoable
//! `InsertAccessory`; resizing a placed one is the undoable
//! `SetAccessory`. The drafts are view state, never history.
//! Provenance: our own dialog state over our own accessory commands.

use camcraft_app::accessory::{self, Accessory};
use camcraft_app::commands::{AccessoryPlacement, InsertAccessory, SetAccessory, from_euler_degrees};
use camcraft_app::fixture;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::schema::Location;

use super::{ErrorScope, FixtureLibDialog, State};

/// The stock's default height over the jaws for parallels: 1/4 in.
pub const DEFAULT_ABOVE: f64 = 6.35;

/// "Add accessory…": the picked kind, its (editable) figures, and where
/// it goes - at a typed pose, (parallels) under the stock in a vise, or
/// (a lathe chuck, #1468) fitted to the stock.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessoryDraft {
    /// The Fixtures node's setup (`""` - the implicit setup).
    pub setup: String,
    pub params: Accessory,
    /// The setup's built-in vises, for the parallels fit.
    pub vises: Vec<String>,
    /// Parallels: fit under the stock in this vise (`None` - by pose).
    pub in_vise: Option<String>,
    /// The stock's top over the jaws, mm (the parallels fit).
    pub above: f64,
    /// A lathe chuck: fit it to the setup's stock (`false` - by pose).
    /// Opens ticked when the setup's stock is round.
    pub on_stock: bool,
    /// The accessory frame's origin, mm.
    pub pos: [f64; 3],
    pub yaw_deg: f64,
    pub error: Option<String>,
}

/// Why `kind` cannot be opened: no built-in accessory of that name. The
/// words the MCP `add_accessory` tool refuses with (#7002).
fn no_builtin_accessory(kind: &str) -> String {
    format!("no built-in accessory '{kind}' (one of {})", accessory::KINDS.join(", "))
}

impl AccessoryDraft {
    /// Pick kind `kind` (an `accessory::KINDS` key): its defaults replace
    /// the draft's figures. A kind with no default is refused by name
    /// (#7002): the figures stay as they were, the reason goes in
    /// `error`, and it comes back for the caller to raise in the status.
    pub fn pick(&mut self, kind: &str) -> Option<String> {
        let Some(a) = Accessory::default_of(kind) else {
            let msg = no_builtin_accessory(kind);
            self.error = Some(msg.clone());
            return Some(msg);
        };
        self.params = a;
        self.error = None;
        None
    }

    /// Is this a lathe chuck the Place button fits to the stock? An
    /// inside grip never is: the stock's box does not give its bore.
    #[must_use]
    pub fn fits_stock(&self) -> bool {
        self.on_stock && accessory::chuck::is_chuck(&self.params) && self.params.grip() != Some(accessory::chuck::Grip::Inside)
    }

    /// Where the Place button puts it, refused by name when the yaw is not a
    /// finite angle. The yaw goes through the app's finite-angle law
    /// (#6884): `quat_from_euler` substitutes identity for a non-finite
    /// angle, so a NaN yaw used to place the accessory unrotated and say
    /// nothing.
    pub fn placement(&self) -> Result<AccessoryPlacement, String> {
        Ok(match (&self.params, &self.in_vise) {
            (Accessory::Parallels { .. }, Some(vise)) => {
                AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: self.above }
            }
            _ if self.fits_stock() => AccessoryPlacement::OnStock,
            _ => AccessoryPlacement::At(Location {
                pos: Point3::new(self.pos[0], self.pos[1], self.pos[2]),
                rot: from_euler_degrees([0.0, 0.0, self.yaw_deg])
                    .map_err(|err| format!("accessory not placed: {err}"))?,
            }),
        })
    }
}

/// One accessory row's size draft: `value` is what the fields show and
/// Apply sends; `live` the parameters it was taken from. When the live
/// parameters move (Apply, undo, redo) the draft follows them.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessorySizeDraft {
    pub live: Accessory,
    pub value: Accessory,
}

impl State {
    /// Open the accessory dialog over `setup`'s Fixtures node, on
    /// parallels - fitted into the setup's first built-in vise, if any.
    pub fn open_accessory_dialog(&mut self, setup: String) {
        self.open_accessory_dialog_on(accessory::KINDS[0], setup);
    }

    /// Open the dialog on `kind` rather than on `KINDS[0]` (#7002: the
    /// kind is a parameter so the refusal below has one honest test).
    /// A kind with no default is refused by name and opens nothing: no
    /// size is ever made up for it.
    pub fn open_accessory_dialog_on(&mut self, kind: &str, setup: String) {
        let declared = (!setup.is_empty()).then_some(setup.as_str());
        let vises: Vec<String> = fixture::tagged(&self.world, declared)
            .into_iter()
            .filter(|(_, e)| fixture::def_of(&self.world, e).is_some_and(|d| d.vise.is_some()))
            .map(|(n, _)| n)
            .collect();
        let Some(params) = Accessory::default_of(kind) else {
            self.refuse(ErrorScope::Setup, no_builtin_accessory(kind));
            return;
        };
        let in_vise = vises.first().cloned();
        // The block that the setup takes over, not its own old copy; where the carry
        // is refused (a lathe) there is the copy only.
        let on_stock = camcraft_app::setup_stock::effective_stock_aabb(&self.world, declared)
            .or_else(|| model::stock_world_aabb_for(&self.world, declared))
            .is_some_and(|b| accessory::chuck::stock_is_round(&b));
        self.fixture_lib = Some(FixtureLibDialog::Accessory(AccessoryDraft {
            setup,
            params,
            vises,
            in_vise,
            above: DEFAULT_ABOVE,
            on_stock,
            pos: [0.0; 3],
            yaw_deg: 0.0,
            error: None,
        }));
    }

    /// `CommandKind::InsertAccessory`: one `InsertAccessory`. Closes the
    /// dialog on success; a refusal is named in it and in the status.
    pub(super) fn insert_accessory(&mut self, setup: Option<String>, params: &Accessory, placement: AccessoryPlacement) {
        match InsertAccessory::new(&self.world, params, setup.as_deref(), placement) {
            Ok(command) => {
                let name = command.name().to_owned();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("placed {name}");
                self.fixture_lib = None;
            }
            Err(err) => {
                let msg = format!("accessory not placed: {err}");
                if let Some(FixtureLibDialog::Accessory(d)) = self.fixture_lib.as_mut() {
                    d.error = Some(msg.clone());
                }
                self.refuse(ErrorScope::Setup, msg);
            }
        }
    }

    /// `CommandKind::SetAccessory`: one `SetAccessory`.
    pub(super) fn set_accessory(&mut self, name: &str, params: Accessory) {
        match SetAccessory::new(&self.world, name, params) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.accessory_sizes.remove(name);
                *self.status = format!("{name}: resized");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("accessory not changed: {err}")),
        }
    }

    /// Accessory `name`'s size draft, `live` its parameters in the world
    /// now: kept while they stand still, refreshed once they move. Each
    /// row has its own, so two rows never reset each other's typing.
    pub fn accessory_size_draft(&mut self, name: &str, live: &Accessory) -> &mut Accessory {
        let d = self
            .accessory_sizes
            .entry(name.to_owned())
            .or_insert_with(|| AccessorySizeDraft { live: live.clone(), value: live.clone() });
        if &d.live != live {
            *d = AccessorySizeDraft { live: live.clone(), value: live.clone() };
        }
        &mut d.value
    }

    /// Drop the drafts of accessories that are gone (deleted, renamed or
    /// no longer built-in accessories).
    pub fn retire_accessory_size_drafts(&mut self) {
        let world = &self.world;
        self.accessory_sizes.retain(|name, _| {
            model::find_by_name(world, name)
                .and_then(|e| fixture::def_of(world, &e))
                .is_some_and(|d| d.accessory.is_some())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::commands::SetStock;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    /// #8682: a new chuck is closed on the stock when that is round. In a setup that takes
    /// over the stock this is the block of the setup before it, not the old copy.
    #[test]
    fn the_round_tick_reads_the_stock_that_the_setup_takes_over() {
        use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
        use camcraft_app::setup_stock::StockSource;
        let bar = StockShape::Cylinder { diameter: 60.0, height: 20.0 };
        let plate = StockShape::Box { dx: 90.0, dy: 40.0, dz: 20.0 };
        for (first, then, source, round) in [
            (&plate, &bar, StockSource::FromPrevious, true),
            (&bar, &plate, StockSource::FromPrevious, false),
            (&bar, &plate, StockSource::Own, true),
        ] {
            let mut st = State::new();
            let w = &st.world;
            let h = &mut st.history;
            h.execute(w, SetStock::new(w, first.clone(), Location::default()).expect("stock"));
            h.execute(w, CreateSetup::new(w, Some("Setup1"), None).expect("Setup1"));
            h.execute(w, CreateSetup::new(w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
            // A copy starts from its own stock until the user says otherwise.
            if source == StockSource::FromPrevious {
                h.execute(w, SetSetupStockSource::new(w, "Setup2", source).expect("source"));
            }
            h.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("activate"));
            h.execute(w, SetStock::new(w, then.clone(), Location::default()).expect("changed"));
            st.open_accessory_dialog("Setup2".into());
            let Some(FixtureLibDialog::Accessory(d)) = st.fixture_lib.as_ref() else { panic!("open") };
            assert_eq!(d.on_stock, round, "{first:?}, then {then:?}, {source:?}");
        }
    }
}
