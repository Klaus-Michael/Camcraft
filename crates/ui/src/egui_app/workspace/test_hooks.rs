//! Test-only hooks of the workspace seam (#5228, engine #5229): the
//! arrangements that the layout, fold and panel-setup tests build by hand
//! (a tab beside another, a card below another, a float), and a snapshot
//! of the arrangement to compare. The tests call these, so no test names
//! the panel engine either.
//! Provenance: our own code; no HSMWorks material involved.

use egui::Rect;
use solidcraft_panel_layout::{Destination, Mutation, Point, RelativePlacement, SectionId, SectionLocation, Size, Zone};

use solidcraft_ui_kit::panel_runtime::{HostControlTarget, HostPointerTarget, egui_rect};

use super::{engine, places, Workspace};
use crate::egui_app::shell::Tab;

/// A button of the kit's card chrome.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Chrome {
    /// The fold arrow (collapse / expand).
    Collapse,
    /// The panel actions menu button.
    Menu,
}

/// Where a new card goes, relative to the card it is placed against.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Side {
    Below,
}

/// One tab of the arrangement as the user sees it: its title, its surface
/// (0 is a docked card, 1 a floating one), where its card is (its side,
/// its column and its place in that column, or its float rect), how big
/// (the column's width, the card's share of the column's height), whether
/// it is the active tab of its card, and whether that card is folded. The
/// place is the engine's, so an arrangement that never drew compares too.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaneSnapshot {
    pub(crate) tab: &'static str,
    pub(crate) surface: usize,
    pub(crate) zone: &'static str,
    /// (column rank on its side, card rank in its column).
    pub(crate) slot: (usize, usize),
    pub(crate) width: f32,
    pub(crate) weight: f32,
    /// A floating card's rect; `Rect::NOTHING` for a docked one.
    pub(crate) float: Rect,
    pub(crate) active: bool,
    pub(crate) folded: bool,
}

fn zone_name(z: Zone) -> &'static str {
    match z {
        Zone::Left => "left",
        Zone::Right => "right",
        Zone::Bottom => "bottom",
        Zone::Floating => "floating",
        Zone::Window => "window",
    }
}

impl Workspace {
    fn act(&mut self, steps: Vec<Mutation>) {
        if let Some(e) = self.engine.as_mut() {
            let result = e.apply(steps);
            assert!(result.is_ok(), "test arrangement refused: {result:?}");
        }
    }

    /// Each open tab, sorted by title, a folded card's tabs too (as
    /// saved: back in the engine, collapsed, at the open width).
    pub(crate) fn arrangement(&self) -> Vec<PaneSnapshot> {
        let Some(layout) = self.layout() else { return Vec::new() };
        let Ok(layout) = super::fold::saved_copy(layout, &self.folds) else { return Vec::new() };
        let mut out: Vec<PaneSnapshot> = Vec::new();
        for s in &layout.sections {
            let zone = s.location.zone();
            let column = s.column.as_ref();
            let col_rank = column.and_then(|c| layout.columns.iter().filter(|k| k.zone == zone).position(|k| &k.id == c)).unwrap_or(0);
            let sec_rank = layout.sections.iter().filter(|o| o.location.zone() == zone && o.column.as_ref() == column).position(|o| o.id == s.id).unwrap_or(0);
            let float = match &s.location {
                SectionLocation::Floating { origin } => Rect::from_min_size(egui::pos2(origin.x, origin.y), egui::vec2(s.size.width, s.size.height)),
                _ => Rect::NOTHING,
            };
            let width = places::column_width(&layout, s).unwrap_or(s.size.width);
            for i in &s.tabs {
                let Some(tab) = engine::tab_of(&i.0) else { continue };
                out.push(PaneSnapshot {
                    tab: tab.title(),
                    surface: usize::from(zone == Zone::Floating),
                    zone: zone_name(zone),
                    slot: (col_rank, sec_rank),
                    width,
                    weight: s.weight,
                    float,
                    active: s.active == *i,
                    folded: s.collapsed,
                });
            }
        }
        out.sort_by_key(|l| l.tab);
        out
    }

    /// The rect of each floating card as the engine holds it, in section
    /// order.
    pub(crate) fn floats(&self) -> Vec<Rect> {
        let Some(layout) = self.layout() else { return Vec::new() };
        layout
            .sections
            .iter()
            .filter_map(|s| match &s.location {
                SectionLocation::Floating { origin } => Some(Rect::from_min_size(egui::pos2(origin.x, origin.y), egui::vec2(s.size.width, s.size.height))),
                _ => None,
            })
            .collect()
    }

    /// Add `tab` to the card that holds `anchor`, as its active tab.
    pub(crate) fn add_tab_beside(&mut self, anchor: &Tab, tab: Tab) {
        let Some(s) = self.layout().and_then(|l| places::section_of(l, anchor)) else { return };
        let (section, index) = (s.id.clone(), s.tabs.len());
        let (Some(kind), Some(instance)) = (engine::kind_of(&tab), engine::instance_of(&tab)) else { return };
        self.act(vec![
            Mutation::Open { kind, instance: instance.clone(), destination: Some(Destination::JoinTab { section, index }) },
            Mutation::Activate { instance },
        ]);
    }

    /// Make `tab` the active tab of its card.
    pub(crate) fn activate(&mut self, tab: &Tab) {
        if let Some(instance) = engine::instance_of(tab) {
            self.act(vec![Mutation::Activate { instance }]);
        }
    }

    /// Place `tab` in a new card on the `side` of the card that holds
    /// `anchor`; the anchor keeps the share `frac` of their height.
    pub(crate) fn split_pane(&mut self, anchor: &Tab, side: Side, frac: f32, tab: Tab) {
        let Some(s) = self.layout().and_then(|l| places::section_of(l, anchor)) else { return };
        let section = s.id.clone();
        let Side::Below = side;
        let (Some(kind), Some(instance)) = (engine::kind_of(&tab), engine::instance_of(&tab)) else { return };
        let new_section = SectionId::new(format!("test.{}", instance.0)).unwrap();
        let share = frac.clamp(0.1, 0.9);
        self.act(vec![Mutation::Open {
            kind,
            instance,
            destination: Some(Destination::Relative {
                section,
                placement: RelativePlacement::Below,
                new_section,
                new_column: None,
                size: Size { width: engine::PROPERTIES_WIDTH, height: 600.0 * (1.0 - share) / share },
            }),
        }]);
    }

    /// Open `tab` in a floating card of its own, at `rect` when given.
    pub(crate) fn float(&mut self, tab: Tab, rect: Option<Rect>) {
        let rect = rect.unwrap_or_else(|| Rect::from_min_size(egui::pos2(200.0, 160.0), egui::vec2(320.0, 260.0)));
        let open = self.is_open(&tab);
        let (Some(kind), Some(instance)) = (engine::kind_of(&tab), engine::instance_of(&tab)) else { return };
        let destination = Destination::NewSection {
            section: SectionId::new(format!("float.{}", instance.0)).unwrap(),
            index: self.layout().map_or(0, |l| l.sections.len()),
            location: SectionLocation::Floating { origin: Point { x: rect.min.x, y: rect.min.y } },
            size: Size { width: rect.width(), height: rect.height() },
        };
        let step = if open { Mutation::Move { instance, destination } } else { Mutation::Open { kind, instance, destination: Some(destination) } };
        self.act(vec![step]);
    }

    /// Move the floating card that holds `tab` to `rect`, as a drag of its
    /// header or of its edge does (#7534).
    pub(crate) fn move_float(&mut self, tab: &Tab, rect: Rect) {
        let Some(section) = self.layout().and_then(|l| places::section_of(l, tab)).map(|s| s.id.clone()) else { return };
        self.act(vec![Mutation::SetFloatingRect {
            section,
            origin: Point { x: rect.min.x, y: rect.min.y },
            size: Size { width: rect.width(), height: rect.height() },
        }]);
    }

    /// Whether `tab` is in the card below the 3D view (#7534).
    pub(crate) fn is_below_view(&self, tab: &Tab) -> bool {
        self.layout().and_then(|l| places::section_of(l, tab)).is_some_and(super::below_view::is_below)
    }

    /// Place `tab` in the bottom row, under the view.
    pub(crate) fn place_bottom(&mut self, tab: Tab) {
        let index = self.layout().map_or(0, |l| l.sections.len());
        let (Some(kind), Some(instance)) = (engine::kind_of(&tab), engine::instance_of(&tab)) else { return };
        let destination = Destination::NewSection {
            section: SectionId::new(format!("bottom.{}", instance.0)).unwrap(),
            index,
            location: SectionLocation::Dock { zone: Zone::Bottom },
            size: Size { width: 600.0, height: 200.0 },
        };
        let step = if self.is_open(&tab) { Mutation::Move { instance, destination } } else { Mutation::Open { kind, instance, destination: Some(destination) } };
        self.act(vec![step]);
    }

    /// The rect of a chrome button of the card of `tab`, as the last frame
    /// drew it.
    pub(crate) fn chrome(&self, tab: &Tab, which: Chrome) -> Option<Rect> {
        let instance = engine::instance_of(tab)?;
        let target = match which {
            Chrome::Collapse => HostPointerTarget::Collapse { instance },
            Chrome::Menu => HostPointerTarget::Menu { instance },
        };
        let frame = self.engine.as_ref()?.frame()?;
        frame.controls.iter().find(|c| c.target == HostControlTarget::Pointer(target.clone())).map(|c| egui_rect(c.bounds))
    }

    /// Set the width of the column that holds `tab`, as a drag of its
    /// resize handle does.
    pub(crate) fn set_width(&mut self, tab: &Tab, width: f32) {
        let Some(column) = self.layout().and_then(|l| places::section_of(l, tab)).and_then(|s| s.column.clone()) else { return };
        self.act(vec![Mutation::SetColumnWidth { column, width }]);
    }

    /// Whether a card's actions menu stood open in the last frame.
    pub(crate) fn menu_open(&self) -> bool {
        self.engine.as_ref().and_then(|e| e.frame()).is_some_and(|f| f.menu_bounds.is_some())
    }

    /// The open width the fold of `tab` keeps, if folded.
    pub(crate) fn fold_width(&self, tab: &Tab) -> Option<f32> {
        self.folds.iter().find(|f| f.tabs.contains(tab)).map(|f| f.width)
    }
}

/// An old setup, as an older build of CamCraft saved it (egui_dock's form).
pub(crate) fn old_setup(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/egui_dock_setups/{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}
