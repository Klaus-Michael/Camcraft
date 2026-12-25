//! #8438: the stock-corner read, once per change of its inputs.
//!
//! The Work zero page, its footer, the Setups box panel and the Issues
//! card all ask where the material is. The program sim runs when the
//! document changes, not on every frame.
//!
//! The key is the command history (`identity`, `top_id`) and the
//! document edit revision. `doc_version` is not the key alone: a command
//! moves the history step and leaves `doc_version` where it was.
//!
//! Provenance: our own cache. The frame-cost rule is
//! `crates/ui/AGENTS.md`. No vendor material.

use std::collections::HashMap;
use std::sync::Mutex;

use camcraft_app::stock_corner::{self, Read};

use crate::state::State;

/// What a corner read was computed from. Not `doc_version` alone.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    identity: u64,
    top: Option<u64>,
    docs: u64,
}

struct Slot {
    stamp: Stamp,
    by_setup: HashMap<String, Read>,
    off_lines: HashMap<String, Option<String>>,
    origin_words: HashMap<(String, [u64; 3], u8), String>,
    computes: u64,
}

/// Held on [`State`]. An interior lock so a shared `&State` can fill it.
pub struct CornerCache {
    slot: Mutex<Slot>,
}

impl Default for CornerCache {
    fn default() -> Self {
        Self {
            slot: Mutex::new(Slot {
                // Not a real stamp, so the first read always misses.
                stamp: Stamp { identity: u64::MAX, top: Some(u64::MAX), docs: u64::MAX },
                by_setup: HashMap::new(),
                off_lines: HashMap::new(),
                origin_words: HashMap::new(),
                computes: 0,
            }),
        }
    }
}

fn stamp_of(state: &State) -> Stamp {
    Stamp {
        identity: state.history.identity(),
        top: state.history.top_id(),
        docs: state.doc_version,
    }
}

impl CornerCache {
    fn lock_slot(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The corner read for `setup` (`None`: the active setup). A second ask
/// with the same history step and document revision does not run the sim.
#[must_use]
pub(crate) fn read(state: &State, setup: Option<&str>) -> Read {
    let key = camcraft_app::setup::effective(&state.world, setup)
        .unwrap_or_else(|| setup.unwrap_or("").to_owned());
    let stamp = stamp_of(state);
    {
        let slot = state.stock_corners.lock_slot();
        if slot.stamp == stamp
            && let Some(found) = slot.by_setup.get(&key)
        {
            return found.clone();
        }
    }
    let ask = if key.is_empty() {
        None
    } else {
        Some(key.as_str())
    };
    let found = stock_corner::read(&state.world, ask);
    let mut slot = state.stock_corners.lock_slot();
    if slot.stamp != stamp {
        slot.by_setup.clear();
        slot.off_lines.clear();
        slot.origin_words.clear();
        slot.stamp = stamp;
    }
    slot.computes += 1;
    slot.by_setup.insert(key, found.clone());
    found
}

/// The cached `origin_words` line for `setup` (`None`: active) and `pos`,
/// so still frames of the Work zero header do not call `held_stock::rough`
/// through `has_material` on every frame (#8577).
#[must_use]
pub(crate) fn origin_words(
    state: &State,
    setup: Option<&str>,
    unit: camcraft_app::geometry::units::Unit,
    len: &dyn Fn(f64) -> String,
) -> String {
    let key = camcraft_app::setup::effective(&state.world, setup)
        .unwrap_or_else(|| setup.unwrap_or("").to_owned());
    let pos = camcraft_app::setup::wcs_entity(&state.world, setup)
        .and_then(|e| camcraft_app::model::transform_of(&state.world, &e))
        .map_or([0.0_f64; 3], |l| [l.pos.x, l.pos.y, l.pos.z]);
    let wkey = (key.clone(), pos.map(f64::to_bits), unit as u8);
    let stamp = stamp_of(state);
    {
        let slot = state.stock_corners.lock_slot();
        if slot.stamp == stamp
            && let Some(cached) = slot.origin_words.get(&wkey)
        {
            return cached.clone();
        }
    }
    let found = read(state, setup);
    let words = camcraft_app::setup_origin::origin_words_with(&state.world, setup, &found, len);
    let mut slot = state.stock_corners.lock_slot();
    if slot.stamp != stamp {
        slot.by_setup.clear();
        slot.off_lines.clear();
        slot.origin_words.clear();
        slot.stamp = stamp;
    }
    slot.computes += 1;
    slot.origin_words.insert(wkey, words.clone());
    words
}

/// The cached Issues row cause for `name`'s stored work zero, computed once
/// per change of its inputs.
#[must_use]
pub(crate) fn off_line(state: &State, name: &str) -> Option<String> {
    let stamp = stamp_of(state);
    {
        let slot = state.stock_corners.lock_slot();
        if slot.stamp == stamp
            && let Some(cached) = slot.off_lines.get(name)
        {
            return cached.clone();
        }
    }
    let found = read(state, Some(name));
    let cause = stock_corner::off_line(&state.world, name, &found);
    let mut slot = state.stock_corners.lock_slot();
    if slot.stamp != stamp {
        slot.by_setup.clear();
        slot.off_lines.clear();
        slot.origin_words.clear();
        slot.stamp = stamp;
    }
    slot.off_lines.insert(name.to_owned(), cause.clone());
    cause
}

/// How many times the sim ran for a corner. The counter test reads it.
#[cfg(test)]
pub(crate) fn computes(state: &State) -> u64 {
    state.stock_corners.lock_slot().computes
}

#[cfg(test)]
mod tests {
    use camcraft_app::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
    use camcraft_app::commands::{
        ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, SetStock,
        SetSetupStockSource, SetWcsOrigin,
    };
    use camcraft_app::geometry::Point3;
    use camcraft_app::stock::StockShape;
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::schema::Location;
    use camcraft_app::setup_stock::StockSource;
    use camcraft_app::tools::catalog;

    use crate::state::State;

    fn face_to_18() -> OpParams {
        OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            tilt: None,
            stepover: 8.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(18.0),
            top_z: None,
            stepdown: None,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            blend_turns: false,
            blend_radius: None,
            picks: Default::default(),
        }
    }

    fn block_100() -> State {
        let mut state = State::new();
        let draft = SetupGuideDraft {
            name: Some("S1".into()),
            block: Some(SetupGuideBlock {
                size: [100.0, 60.0, 20.0],
                location: Location {
                    pos: Point3::new(50.0, 30.0, 0.0),
                    ..Location::default()
                },
            }),
            origin: Some(Point3::new(0.0, 0.0, 20.0)),
            ..Default::default()
        };
        draft.finish(&state.world, &mut state.history).expect("guide");
        state
    }

    fn box_of(read: &camcraft_app::stock_corner::Read) -> camcraft_app::geometry::Aabb {
        match read {
            camcraft_app::stock_corner::Read::Box(b) => *b,
            other => panic!("expected a box, got {other:?}"),
        }
    }

    /// A second ask on a still document does not run the sim again.
    #[test]
    fn a_still_read_computes_nothing_again() {
        let state = block_100();
        let first = box_of(&super::read(&state, None));
        let n = super::computes(&state);
        let second = box_of(&super::read(&state, None));
        assert_eq!(super::computes(&state), n, "a still frame computes nothing");
        assert_eq!(first.min.z, second.min.z);
        assert_eq!(first.max.z, second.max.z);
        let u = state.units();
        let _ = super::origin_words(&state, None, u, &|v| camcraft_app::units::len(v, u, 2));
        let nw = super::computes(&state);
        let _ = super::origin_words(&state, None, u, &|v| camcraft_app::units::len(v, u, 2));
        assert_eq!(super::computes(&state), nw, "a still origin_words read computes nothing");
    }

    /// Replacing the stock is a new input. The history step moves and
    /// `doc_version` does not, and the next read computes again.
    #[test]
    fn a_replaced_stock_box_computes_again() {
        let mut state = block_100();
        let before = box_of(&super::read(&state, None));
        assert_eq!(super::computes(&state), 1);
        let docs = state.doc_version;
        let location = Location {
            pos: Point3::new(50.0, 30.0, 0.0),
            ..Location::default()
        };
        state.history.execute(
            &state.world,
            SetStock::new(
                &state.world,
                StockShape::Box { dx: 80.0, dy: 40.0, dz: 12.0 },
                location,
            )
            .expect("stock"),
        );
        assert_eq!(state.doc_version, docs, "a command does not bump doc_version");
        let after = box_of(&super::read(&state, None));
        assert_eq!(super::computes(&state), 2, "a changed stock box computes again");
        assert!(
            (after.max.x - before.max.x).abs() > 0.5 || (after.max.z - before.max.z).abs() > 0.5,
            "the box moved: before {before:?} after {after:?}"
        );
    }

    /// The page grid and the Issues row read the material top, not the raw block.
    #[test]
    fn the_page_and_the_issues_row_use_the_material_top() {
        let mut state = State::new();
        let draft = SetupGuideDraft {
            name: Some("S1".into()),
            block: Some(SetupGuideBlock {
                size: [100.0, 60.0, 20.0],
                location: Location {
                    pos: Point3::new(50.0, 30.0, 0.0),
                    ..Location::default()
                },
            }),
            origin: Some(Point3::new(0.0, 0.0, 20.0)),
            ..Default::default()
        };
        draft
            .finish(&state.world, &mut state.history)
            .expect("guide");
        let tool = catalog()
            .into_iter()
            .find(|(n, _)| *n == "EM-0800-4FL")
            .map(|(_, t)| t)
            .expect("tool");
        state.history.execute(
            &state.world,
            AddTool::new(&state.world, "EM-0800-4FL", tool).expect("add"),
        );
        state.history.execute(
            &state.world,
            CreateOperation::new(
                &state.world,
                "Face1",
                "EM-0800-4FL",
                SrcRef::Stock,
                face_to_18(),
            )
            .expect("face"),
        );
        state.history.execute(
            &state.world,
            GenerateOperation::new(&state.world, "Face1").expect("generate"),
        );
        state.history.execute(
            &state.world,
            CreateSetup::new(&state.world, Some("S2"), Some("S1")).expect("S2"),
        );
        state.history.execute(
            &state.world,
            SetSetupStockSource::new(&state.world, "S2", StockSource::FromPrevious).expect("carry"),
        );
        state.history.execute(
            &state.world,
            ActivateSetup::new(&state.world, Some("S2")).expect("active"),
        );

        // The job is built before the first read. A command moves the
        // history step and leaves `doc_version`, so a read taken earlier
        // would not be this box.
        let (box_, what) = crate::interact::anchor_reference(&state).expect("a box");
        assert_eq!(what, "stock box");
        assert!(
            (box_.max.z - 18.0).abs() < 0.05,
            "the page grid is the material top, not Z20: {box_:?}"
        );
        assert!(
            (box_.min.x).abs() < 0.05 && (box_.max.x - 100.0).abs() < 0.05,
            "the face keeps the raw sides: {box_:?}"
        );

        let raw = Location {
            pos: Point3::new(0.0, 0.0, 20.0),
            ..Location::default()
        };
        state.history.execute(
            &state.world,
            SetWcsOrigin::for_setup(&state.world, Some("S2"), raw).expect("store"),
        );
        let rows = crate::egui_app::issues_card::rows::collect(&state);
        let row = rows
            .iter()
            .find(|r| r.cause.contains("off the material"))
            .expect("a distance row");
        assert!(
            row.cause.contains("2.00"),
            "the raw top is 2 mm above what is left: {}",
            row.cause
        );
    }
}
