//! Platform-independent geometry and data for a custom window title bar.
//!
//! The native host owns dragging, resizing, and window commands. It passes
//! this contract the laid-out bar and receives the hit regions and action
//! names to use.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `crates/ui-kit/src/window_chrome.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). SolidCraft records its window-chrome
//! source as VectorCraft `crates/ui-egui/src/titlebar.rs` (MIT OR Apache-2.0).
//! CamCraft keeps only the platform-independent contract and adds checked
//! size conversion helpers; it ports no native frame, glyphs, or app UI.

use egui::{Id, Rect, pos2};

pub mod caption;
mod native;

pub use native::{drag_area, maximized, systems_window};

/// The application bar's height in logical points.
pub const HEIGHT: f32 = 34.0;

/// One native-style caption button.
pub const BUTTON_WIDTH: f32 = 46.0;

/// Room reserved for Minimize, Maximize/Restore, and Close.
pub const WIDTH: f32 = 3.0 * BUTTON_WIDTH;

/// Room used by the macOS traffic lights when the bar integrates with them.
pub const TRAFFIC_LIGHTS: f32 = 76.0;

/// Install the caption input bridge once for an egui context.
pub fn install(ctx: &egui::Context) {
    let key = egui::Id::NULL.with("camcraft-system-caption-installed");
    if !ctx.data(|data| data.get_temp::<bool>(key).unwrap_or(false)) {
        ctx.add_plugin(SystemCaption);
        ctx.data_mut(|data| data.insert_temp(key, true));
    }
}

struct SystemCaption;

impl egui::Plugin for SystemCaption {
    fn debug_name(&self) -> &'static str {
        "camcraft_system_caption"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Some(window) = input
            .viewports
            .get(&input.viewport_id)
            .and_then(|viewport| viewport.native_window)
        else {
            return;
        };
        if let Some(reported) = caption::take_reported(window) {
            give_reported(ctx, input, &reported);
        }
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        native::publish_caption(ui.ctx());
    }
}

fn click(
    pos: egui::Pos2,
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
) -> [egui::Event; 3] {
    let button_event = |pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    [
        egui::Event::PointerMoved(pos),
        button_event(true),
        button_event(false),
    ]
}

fn give_reported(ctx: &egui::Context, input: &mut egui::RawInput, reported: &caption::Reported) {
    let at = |(x, y): (i32, i32)| {
        pos2(
            x as f32 / reported.pixels_per_point,
            y as f32 / reported.pixels_per_point,
        )
    };
    let modifiers = ctx.input(|input| input.modifiers);
    let mut first = Vec::new();
    for press in &reported.presses {
        first.extend(click(at(*press), egui::PointerButton::Primary, modifiers));
    }
    for press in &reported.secondary_clicks {
        first.extend(click(at(*press), egui::PointerButton::Secondary, modifiers));
    }
    match reported.pointer {
        caption::PointerChange::Left => first.push(egui::Event::PointerGone),
        caption::PointerChange::Moved(pointer) => {
            input.events.push(egui::Event::PointerMoved(at(pointer)));
        }
        caption::PointerChange::Same => {
            if let Some(pointer) = reported.pointer_at
                && input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerGone))
            {
                input.events.push(egui::Event::PointerMoved(at(pointer)));
            }
        }
    }
    input.events.splice(0..0, first);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caption {
    Minimize,
    Maximize,
    Close,
}

/// Left-to-right caption order.
pub const CAPTIONS: [Caption; 3] = [Caption::Minimize, Caption::Maximize, Caption::Close];

#[must_use]
pub fn caption_id(caption: Caption) -> Id {
    let name = match caption {
        Caption::Minimize => "minimize",
        Caption::Maximize => "maximize",
        Caption::Close => "close",
    };
    Id::unique("camcraft-titlebar-caption").with(name)
}

/// A command for the window host. The UI kit returns one; it does not send
/// viewport commands or close application state itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    Maximize,
    Restore,
    Toggle,
    Close,
}

impl WindowAction {
    pub const ALL: [Self; 5] = [
        Self::Minimize,
        Self::Maximize,
        Self::Restore,
        Self::Toggle,
        Self::Close,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Restore => "restore",
            Self::Toggle => "toggle",
            Self::Close => "close",
        }
    }

    pub fn parse(name: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|action| action.name() == name)
            .ok_or_else(|| {
                format!(
                    "unknown window action `{name}` (minimize, maximize, restore, toggle, close)"
                )
            })
    }
}

/// Which platform-owned regions share the application bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TitleBar {
    /// The host keeps macOS traffic lights over the left end of the bar.
    pub traffic_lights: bool,
    /// The app draws and handles the three caption buttons at the right.
    pub caption_buttons: bool,
    /// The host omits the caption buttons and gives their room to content.
    pub hide_caption_buttons: bool,
}

/// Geometry derived from one title-bar rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarLayout {
    /// The empty region the native host may treat as a drag caption.
    pub drag: Option<Rect>,
    /// Space left for the application controls and document tabs.
    pub content: Rect,
    /// The complete caption-button region, flush with the right edge.
    pub captions: Option<Rect>,
}

impl TitleBar {
    #[must_use]
    pub fn shows_caption_buttons(self) -> bool {
        self.caption_buttons && !self.hide_caption_buttons
    }

    /// Partition `bar` without allowing content to enter the reserved caption
    /// area. Very narrow rectangles shrink the content to zero.
    #[must_use]
    pub fn layout(self, bar: Rect) -> TitleBarLayout {
        let caption_left = if self.shows_caption_buttons() {
            (bar.right() - WIDTH).max(bar.left())
        } else {
            bar.right()
        };
        let left = (bar.left()
            + if self.traffic_lights {
                TRAFFIC_LIGHTS
            } else {
                0.0
            })
        .clamp(bar.left(), caption_left);
        TitleBarLayout {
            drag: (self.traffic_lights || self.caption_buttons).then_some(bar),
            content: Rect::from_min_max(pos2(left, bar.top()), pos2(caption_left, bar.bottom())),
            captions: self
                .shows_caption_buttons()
                .then(|| Rect::from_min_max(pos2(caption_left, bar.top()), bar.right_bottom())),
        }
    }
}

/// The physical window size Windows should use after moving between DPIs.
///
/// The logical size stays the same. The result uses the same nearest-integer
/// rounding as winit's physical-size application.
pub fn dpi_scaled_size(size: (i32, i32), old_dpi: u32, new_dpi: u32) -> Option<(i32, i32)> {
    if old_dpi == 0 || new_dpi == 0 || size.0 <= 0 || size.1 <= 0 {
        return None;
    }
    let (old_scale, new_scale) = (f64::from(old_dpi) / 96.0, f64::from(new_dpi) / 96.0);
    let scale = |value: i32| {
        (f64::from(value) / old_scale * new_scale)
            .round()
            .clamp(1.0, f64::from(i32::MAX)) as i32
    };
    Some((scale(size.0), scale(size.1)))
}

#[cfg(test)]
mod tests;
