//! M-a: the graduated egui shell — the dock, the View3D-texture law and
//! the frame every shell draws, moved from the M1.4.1 spike binary into the
//! lib (docs/spike-egui-go-no-go.md, migration step M-a). The law is the
//! spike's, unchanged; what changed is where it lives and that the panes
//! are stubs that name their migration step.
//!
//! Since #31 this file holds only what any shell shares - `shell_layout`,
//! the dock tabs, the viewport panel, the simulation readouts and the
//! headless proof - and compiles for every target, wasm32 included. The
//! native window (winit's loop, the surface, GPU bring-up, the per-frame
//! draw) lives in `shell_window`, built only off wasm32.
//! Provenance: our own code, graduated from our own spike, specced from the
//! egui/egui-wgpu docs and vendored sources; no HSMWorks material
//! involved.

// The unified-wgpu guarantee from the S0 resolution test: every wgpu type in
// this file names egui_wgpu's re-export, so Renderer and View3D cannot drift
// apart onto different wgpu majors.
use egui_wgpu::wgpu;

use crate::interact;
use crate::state::State;

use super::icons;
use super::workspace::{self, PaneBody, Workspace};
use super::machine_editor;
use super::unsaved_prompt;
use super::pages;
use super::panes;
use super::post_refusal;
use super::theme;
use super::viewport_hud;

pub(crate) const VIEW3D_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Ribbon strip height: the rows and gaps of the theme plus its cell box
/// (`theme::ribbon_h`) - 88 at the dark defaults. The panel sizes it live
/// from `theme::current()`; this const is the test fixture's number.
#[cfg(test)]
pub(crate) const RIBBON_H: f32 = theme::ribbon_h(&theme::Tokens::DARK);

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) enum Tab {
    Viewport,
    Browser,
    Properties,
    /// #6570: retired (a window now); kept for saved setups, dropped on load.
    Machines,
    AiChat,
    /// #3892: retired - the tool library is its own window now. Kept
    /// because a saved panel setup can name it; `setups::decode` drops it.
    Tools,
    DebugInfo,
    /// #5503: the Issues card (revD slice 10), the bottom card under the
    /// view; folded, it is the Issues pill at the view's lower left.
    Issues,
    /// #7534: the read-only Operation graph panel (View > Panels, listed
    /// while the "DEBUG Operation graph" setting is on).
    OperationGraph,
}

impl Tab {
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Tab::Viewport => "Viewport",
            Tab::Browser => "Browser",
            Tab::Properties => "Properties",
            Tab::Machines => "Machines",
            Tab::AiChat => "AI Chat",
            Tab::Tools => "Tool library",
            Tab::DebugInfo => "Debug info",
            Tab::Issues => "Issues",
            Tab::OperationGraph => super::operation_graph::ROW,
        }
    }
}

/// The whole shell for one egui pass: keyboard shortcuts, the ribbon and
/// status strips, and the three-leaf dock. Shared by the live frame (draw)
/// and the frame tests (tests.rs) so the two can never disagree about
/// layout; the borrow order is deliberate - each pane reborrows `state` in
/// sequence, the dock tabs only after the strips end.
pub(crate) fn shell_layout(
    ui: &mut egui::Ui,
    state: &mut State,
    dock: &mut Workspace,
    tex: egui::TextureId,
    icons: Option<&icons::IconSet>,
    viewport_points: &mut [f32; 2],
    left_press: &mut Option<[f32; 2]>,
) {
    // The document's theme lands here, on the frame edge (M6.1 C): the
    // world singleton is the truth (command law - undo, the picker, and
    // a project load all move it between frames), and resolution lives
    // on this side of the seam (layering). The per-frame cost is a
    // clone and an equality test; the parse and the style swap happen
    // only on the change edge, before `current()` is read below.
    state.sync_theme(ui.ctx());
    // #853 Part 2: put the CJK fallback back on the frame edge if a re-theme
    // (`set_fonts`) dropped it. `add` is idempotent, so this only pays when
    // the definitions changed.
    super::workspace::cjk_fonts::sync(ui.ctx());
    // #5268: the kit's widget registry holds one frame (no growth).
    super::layout::kit_frame_start();
    // Ephemeral hover clears every frame before anything recomputes it (the
    // imgui App::draw law); the viewport's update_hover and the property-page
    // chip hovers then own it until the pointer moves on.
    state.geo_hover_drawn = state.geo_hover.take();
    state.geo_row_marked.clear();
    super::ui_scale::frame(ui.ctx(), state);
    panes::shortcuts(ui, state);
    // #1450: a model file dropped on the window goes through Model's import;
    // #2950: a drop with a machine or post file goes to those lists instead.
    if !super::setup_file_drop::take(ui, state) {
        super::file_drop::take_drop(ui, state);
    }
    // The live theme, read once per pass: the strips and every pane below
    // share one token table, so the widget path and the painted ink cannot
    // disagree on a retheme (M6.1 A). `ribbon_h` tracks the cell box.
    let pal = theme::current();
    // The View door's checkmarks read the dock as it stands; a toggle the
    // door files lands right after the ribbon, before the dock lays out.
    dock.settle(state);
    // The menus, ribbon and status strip share the same operation counts.
    state.refresh_generation_counts();
    egui::Panel::top("menu_bar")
        .frame(egui::Frame::NONE)
        .exact_size(panes::menu_bar_h(&pal))
        .show(ui, |ui| panes::app_bar(ui, &mut *state, &pal, icons));
    // #5889: one window height decides the panel and the labels.
    let window_h = ui.max_rect().height();
    egui::Panel::top("ribbon")
        .frame(egui::Frame::NONE)
        .exact_size(panes::ribbon_panel_h_for(&pal, window_h, state.ribbon_view.folded))
        .show(ui, |ui| {
            let _s = crate::frame_cost::span("ui/ribbon");
            panes::ribbon(ui, &mut *state, &pal, icons, panes::ribbon_labels(window_h));
        });
    dock.settle(state);
    egui::Panel::bottom("status")
        .frame(egui::Frame::NONE)
        .exact_size(theme::status_h(&pal))
        .show(ui, |ui| {
            let _s = crate::frame_cost::span("ui/status");
            panes::status(ui, &mut *state, &pal, icons);
        });
    // #667: the Setups page pick sweep runs here, once a frame, whatever
    // the workspace shows. Viewport clicks route inside the workspace (the
    // view draws before the cards, #5229), so the sweep brackets it:
    // a properties pane that will not draw this frame - closed, or behind
    // another tab in its leaf - disarms every pick BEFORE the dock, and a
    // drawn pane's rows mark their setups during it, the rest disarmed
    // AFTER it. A pick left armed at a frame's end therefore had its rows
    // on screen that frame, and the next frame's click sees the result:
    // no frame where a hidden draft takes a click.
    state.properties_shown = dock.is_shown(&Tab::Properties);
    state.sweep_text_profile();
    if !state.properties_shown {
        crate::axis_pick::disarm_all(state);
        // #673: the locate draft's form is on that pane too - dropped here, before the dock routes a viewport release to it.
        crate::locate_pick::disarm(state);
    }
    state.locate_form_drawn = false;
    // #7030: the native application bar is 34 points tall. The cards keep no
    // top margin; the ribbon has its own bottom gap and the sides keep 8.
    let central = egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 4 });
    // #2384: the start page stands in for the dock while it is up. The
    // kit's page is its own central panel (#5961).
    if super::home::is_open(state) {
        super::home::page(ui, state);
    } else {
        egui::CentralPanel::default().frame(central).show(ui, |ui| {
            // #4483: the fold law turns folded side cards into pills.
            if dock.hold_folds() {
                ui.ctx().request_repaint();
            }
            // #5354: the 3D view is the ground under the cards; the target
            // covers it, and the visible view keeps its own lens (`view_lens`).
            let ground = workspace::ground_of(ui);
            state.ground_rect = (parr(ground.min), parr(ground.max));
            // #5228: the panes draw as cards over the view, through the seam.
            dock.show(ui, &pal, &mut ShellTabs {
                state: &mut *state,
                tex,
                icons,
                viewport_points,
                left_press,
            });
            dock.chips(ui, state, &pal);
        });
    }
    // A locate draft whose form the dock did not draw is dropped (#566).
    crate::locate_pick::sweep(state);
    // #5958: an API key entry that no pane drew drops the typed key.
    state.ai_chat.settings.sweep_editor();
    state.sweep_text_profile();
    crate::axis_pick::disarm_hidden(state); // #664/#667: undrawn rows' picks stop
    // Last, so it floats over the dock: the #2397 tool shape editor - the
    // body, the profile and the holder in their own window, with the
    // settings in Properties. An in-app egui::Window - this is the shell's
    // only kind of extra surface; the single-OS-window law stands. Closed
    // by default (`state.tool_shape_editor` is None on a fresh State), so
    // no panel below it ever moves in the snapshot until something opens it.
    let windows = crate::frame_cost::span("ui/windows");
    // #7413: it opens above the Issues card, or its pill (drawn this frame).
    let clear = dock.rect_of(&Tab::Issues).or_else(|| solidcraft_ui_registry::rect_of("viewport_status:row"));
    pages::tool_shape_editor_window(ui.ctx(), state, clear);
    // #3892: the tool library - same window law, closed on a fresh State.
    super::tool_library_dialog::tool_library_window(ui.ctx(), state);
    // #4493: the per-user Settings window - same window law, closed on a fresh State.
    super::settings_window::window(ui.ctx(), state);
    // M1.7d: the G-code viewer - same window law as the tool editor (an
    // in-app egui::Window over the dock; the single-OS-window law
    // stands). None on a fresh State, closed by ✖, reopened by the next
    // successful post, so the snapshot never moves until a post happens.
    super::gcode_view::gcode_window(ui.ctx(), state);
    // #265, #5955: the post's Details and a failed import's notice (None on a fresh State).
    post_refusal::details(ui.ctx(), state);
    super::import_failure::notice(ui.ctx(), state);
    // M3.3 stage C: the machine editor - same window law as both above
    // (in-app egui::Window over the dock, None on a fresh State, so
    // snapshots never move until the Setup pane opens it).
    machine_editor::window(ui.ctx(), state);
    super::machines_window::window(ui.ctx(), state); // #6570: same window law
    // #1696: the Report an issue window - same window law (closed on a fresh State, opened by the status strip's Report door).
    super::report::window(ui.ctx(), state);
    super::tips::window(ui.ctx(), state);
    super::post_dialog::window(ui.ctx(), state);
    super::post_process_window::window(ui.ctx(), state); // #6571: same window law
    // #339 slice 6: the fixture library dialogs (None on a fresh State).
    super::fixture_library_dialog::window(ui.ctx(), state);
    // #2339: the Panel setups window - same window law, closed by default.
    super::panel_setups::window(ui.ctx(), state);
    // #3393: the cut recipe kit window, drawn here and not in the browser
    // pane, so the kit reads its words from the catalog.
    super::browser_pane::cut_recipe_dialog::window(ui.ctx(), state);
    super::guided_setup::window(ui.ctx(), state);
    super::step_units_prompt::window(ui.ctx(), state); // #1874: the length unit of a STEP file that states none.
    // #1863: the DXF units prompt (None on a fresh State).
    super::dxf_units_dialog::window(ui.ctx(), state);
    // #3608: the changed-on-disk prompt of a held Save (None on a fresh State).
    super::overwrite_prompt::window(ui.ctx(), state);
    // #5489: the machine-mode prompt (None on a fresh State).
    super::machine_mode_prompt::window(ui.ctx(), state);
    super::kit_prompt::live_approval::window(ui.ctx(), state); // #7033: a live call waits for the operator.
    // #107: the unsaved-changes prompt, last so it sits over everything.
    unsaved_prompt::window(ui.ctx(), state);
    drop(windows);
    // #1507: the panes set the row hover after the viewport drew; a change
    // needs one more frame for the highlight to follow (or clear).
    if state.geo_hover != state.geo_hover_drawn {
        ui.ctx().request_repaint();
    }
}

/// Feed this pass's CPU-texture deltas (the font atlas first of all) to the
/// renderer. 0.36's TexturesDelta asserts on drop unless drained - consume,
/// don't peek (the S1 panic this replaced was exactly that).
/// egui-wgpu 0.36 binds one buffer slice per mesh, including meshes with
/// no vertices or indices. wgpu 30 rejects those zero-length slices.
pub(crate) fn renderable_paint_job(job: &egui::ClippedPrimitive) -> bool {
    match &job.primitive {
        egui::epaint::Primitive::Mesh(mesh) =>
            !mesh.vertices.is_empty() && !mesh.indices.is_empty(),
        egui::epaint::Primitive::Callback(_) => true,
    }
}


struct ShellTabs<'a> {
    state: &'a mut State,
    tex: egui::TextureId,
    icons: Option<&'a icons::IconSet>,
    viewport_points: &'a mut [f32; 2],
    left_press: &'a mut Option<[f32; 2]>,
}

/// The pane bodies, as the workspace seam draws them (#5228). The seam
/// owns the permanence law (the viewport never closes or floats).
impl PaneBody for ShellTabs<'_> {
    fn ground(&self) -> Option<egui::TextureId> {
        Some(self.tex)
    }

    fn draw(&mut self, ui: &mut egui::Ui, tab: &Tab) {
        match tab {
            Tab::Viewport => {
                let _s = crate::frame_cost::span("ui/viewport");
                let (tex, points, press) = (self.tex, &mut *self.viewport_points, &mut *self.left_press);
                // #8304: the view shows the setup that plays.
                crate::play_setup::seen_mut(self.state, |state| viewport_panel(ui, state, tex, points, press));
            }
            Tab::Browser => {
                // Same seam, same table: every reader of the live theme
                // calls `current()` (M6.1 C makes it document state).
                let _s = crate::frame_cost::span("ui/browser");
                let pal = theme::current();
                panes::browser(ui, self.state, &pal, self.icons);
            }
            Tab::Properties => {
                let _s = crate::frame_cost::span("ui/properties");
                let pal = theme::current();
                pages::properties(ui, self.state, &pal);
            }
            // #3892, #6570: the tool library and Machines are windows; a saved dock's old tab drops on load.
            Tab::Tools | Tab::Machines => {}
            Tab::AiChat => super::ai_chat::draw(ui, self.state),
            Tab::DebugInfo => super::debug_info::draw(ui, self.state),
            Tab::OperationGraph => super::operation_graph::draw(ui, self.state),
            Tab::Issues => {
                let _s = crate::frame_cost::span("ui/issues");
                let pal = theme::current();
                super::issues_card::draw(ui, self.state, &pal);
            }
        }
    }
}

/// The viewport tab: the 3D image, the pointer law, and the screen-space
/// overlays. M-e moved the law to `crate::interact`, where the retired
/// imgui shell had it first: a short LMB press picks (Ctrl adds, the
/// gesture table), an LMB drag past the click-travel threshold orbits (a
/// Ctrl/Shift drag in Edge/Face mode with an op open draws a pick box
/// instead, #979 - `crate::box_pick`), MMB and RMB do what the mouse
/// mapping says (#7549, `nav_input`), wheel dollies toward the cursor.
/// Direct touch keeps its tap/one-finger-orbit law even when a mouse nav
/// tool is latched;
/// `viewport_touch` takes ownership when two fingers appear, so their
/// midpoint pans and pinch zooms without also orbiting or releasing a pick.
/// egui's press/drag bookkeeping differs from winit's raw stream, so the
/// gestures are read off `ui.input` directly, the same CLICK_TRAVEL_PX law
/// applied by hand; the spike's simplified mapping is retired.
fn viewport_panel(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: egui::TextureId,
    viewport_points: &mut [f32; 2],
    left_press: &mut Option<[f32; 2]>,
) {
    // The camera orbits in the mounted machine's frame (#1993): a lathe
    // shows its spindle axis across the screen.
    crate::view_frame::sync(state);
    // M1.7c move simulation: the timeline is rebuilt from the world on
    // every document change (`cached_script`, keyed on `doc_version`),
    // which is why a document switch needs no reset - the playhead simply
    // indexes the new program. #5506: the transport is the playback card
    // at the bottom of the view (`playback_card`); the lines about the
    // run (a hidden stock, an early stop, the calculation before
    // playback) keep their strip at the top, BEFORE the image, so they
    // are never under a card. All of it draws only while the ribbon cell
    // is armed: a snapshot with no simulation running sees zero churn.
    // The playhead is immediate-mode view state (AGENTS.md's explicit
    // exemption), never a command.
    let mut sim_marker: Option<([f64; 3], [f64; 3])> = None;
    // The frame's script: one `cached_script` call serves the clock, the card and the marker.
    let mut sim_script = None;
    if state.sim.is_some() {
        let sc = crate::frame_cost::time("ui/viewport.sim_script", || cached_script(state));
        sim_script = Some(std::sync::Arc::clone(&sc));
        // Clamp a stalled frame's dt: a hiccup never teleports the tool
        // through material. Held while the stock removal is calculated.
        crate::play_precalc::advance_playhead(state, f64::from(ui.input(|i| i.stable_dt).clamp(0.0, 0.1)), sc.total.max(0.0));
        let top = ui.cursor().min.y;
        // #5741: the strip also says a truncated timeline, so it reads the frame's script.
        crate::play_precalc::transport_row(ui, state, &sc);
        if ui.cursor().min.y > top {
            ui.separator();
        }
    }
    // M2.3 stage B: the Deviate verdict bar, parallel to the transport -
    // it takes its strip before the image, and draws only while the
    // sheet is armed (a snapshot with no verdict sees zero churn). The
    // sentence is re-derived from the frozen verdict every frame through
    // the one pure string (program_readout, #7052 - the status line
    // says the same thing at arming time, from the same function). The
    // buttons fly the camera to the worst rest and gouge cells: a
    // located verdict you cannot look at is only half located. Ephemeral
    // like every other camera move - no command.
    if let Some(ps) = &state.program_sim {
        let mut fly: Option<[f64; 3]> = None;
        let placed = crate::play_setup::verdict(state).is_some(); // #8304
        let mut export = false;
        ui.add(egui::Label::new(crate::program_readout::program_readout(ps, state.units())).wrap()); // #7052: own row, wraps
        ui.horizontal(|ui| {
            if placed && ps.dev.rest_cells > 0
                && let Some(q) = ps.dev.max_rest_at
                && ui.button("Frame rest").on_hover_text("Look at the worst uncut cell").clicked()
            {
                fly = Some([q.x, q.y, q.z]);
            }
            if placed && ps.dev.gouge_cells > 0
                && let Some(q) = ps.dev.max_gouge_at
                && ui.button("Frame gouge").on_hover_text("Look at the deepest overcut cell").clicked()
            {
                fly = Some([q.x, q.y, q.z]);
            }
            // M7.2 D: what the program leaves, out as a mesh.
            if crate::browser_files::button(
                ui,
                state.browser_refusal_of(&crate::state::CommandKind::ExportStockDialog),
                "Export STL",
                "Write the machined stock as an STL mesh (extracted from the traced field)",
            ) {
                export = true;
            }
        });
        if let Some(p) = fly {
            crate::actions::frame_at(state, p);
        }
        if export {
            state.pending.push_back(crate::state::CommandKind::ExportStockDialog);
        }
        ui.separator();
    }
    let mut avail = ui.available_size();
    // #5506: the playback card takes the bottom of the view's room, below
    // the strips above. A room too short for it gives the card up, never a strip.
    let mut card = None;
    if state.sim.is_some() {
        let (view, c) = super::playback_card::split(ui, egui::Rect::from_min_size(ui.cursor().min, avail));
        avail = view.size();
        card = c;
    }
    if avail.x > 1.0 && avail.y > 1.0 {
        // The 3D extent deferral (last frame's layout sizes next frame's
        // target); `interact` hit-tests pointers against viewport_rect,
        // set below - no separate size channel since M-g.
        *viewport_points = [avail.x.max(1.0), avail.y.max(1.0)];
    }
    // #5354: the target covers the ground under the cards; this image is
    // the visible view's part of it, and the one widget that takes the
    // view's pointer (a card over the ground takes its own).
    let at = egui::Rect::from_min_size(ui.cursor().min, avail);
    // The crop is the frame's one lens decision (`State::view_cut`), the
    // same one the 3D pass draws by: the part shown is the part drawn.
    let uv = super::view_lens::crop_of(state);
    let resp = ui.put(
        at,
        egui::Image::from_texture(egui::load::SizedTexture::new(tex, avail))
            .uv(uv)
            .max_size(avail)
            .sense(egui::Sense::click_and_drag()),
    );
    // The pane's rect is the projection screen, so hit-tests take the same
    // global pointer coords imgui's viewport_rect fed the raw-event path.
    let ([rx0, ry0], [rx1, ry1]) = (parr(resp.rect.min), parr(resp.rect.max));
    state.viewport_rect = ([rx0, ry0], [rx1, ry1]);
    let stopped = match (card, &sim_script) {
        (Some(card), Some(sc)) => super::playback_card::draw(ui, state, card, sc),
        (None, Some(sc)) => super::playback_card::draw_bare(ui, state, at, sc),
        _ => false,
    };
    if stopped {
        state.sim = None;
    }
    if let (Some(sim), Some(sc)) = (state.sim, &sim_script)
        && !sc.is_empty()
    {
        // #4266: ONE display frame - the marker sits on the carried
        // tip, the same pose the tool body draws from
        // (`world::sim_tool_tris`), not the original program point.
        sim_marker = sim_marker_pose(sc, sim.t);
    }
    let pal = theme::current();
    super::file_drop::paint_hint(ui, resp.rect, &pal);
    // #2257, #5955: a press on a notice over the view is the notice's, never a pick.
    let over_overlay = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| super::view_notices::covers(ui.ctx(), p));
    let hot = resp.hovered() && !over_overlay;
    state.viewport_hot = hot;
    super::nav_input::keys::update(ui, state, hot);
    let (rw, rh) = (rx1 - rx0, ry1 - ry0);
    // The M1.5 corner furniture, laid out from the pane rect alone: the
    // pointer law consults it before it arms any gesture, the overlay
    // pass draws it last, and both calls see the same rects.
    // #5892: the toolbar's buttons are the person's choice.
    let toolbar = super::viewport_toolbar::items(state);
    let mut hud = viewport_hud::Hud::with_items(resp.rect, state.move_handles || state.rotate_handles, &toolbar);

    // One wheel notch must dolly by one line in both shells: egui bakes
    // `line_scroll_speed` pixels into smooth_scroll_delta, so undo it here
    // (the imgui shell sees raw mouse_wheel = notches).
    let line_px = ui
        .ctx()
        .options(|o| o.input_options.line_scroll_speed)
        .max(1.0);
    let (
        pos,
        mods,
        mid_press,
        right_press,
        left_pressed,
        left_released,
        other_released,
        motion,
        scroll,
        touch,
        any_touches,
        touch_input,
    ) = ui.input(|a| {
        let p = &a.pointer;
        (
            p.interact_pos().or_else(|| p.hover_pos()),
            // #5890: the release of a double-click picks tangent faces.
            interact::Mods { double: p.button_double_clicked(egui::PointerButton::Primary), ..interact::Mods::from(a.modifiers) },
            p.button_pressed(egui::PointerButton::Middle),
            p.button_pressed(egui::PointerButton::Secondary),
            p.button_pressed(egui::PointerButton::Primary),
            p.button_released(egui::PointerButton::Primary),
            p.button_released(egui::PointerButton::Middle)
                || p.button_released(egui::PointerButton::Secondary),
            // Frame-to-frame pointer delta. egui's `motion()` only
            // fills from raw OS motion events (never from PointerMoved
            // in a kittest harness), while `delta()` tracks every
            // position change in both the window and the harness - the
            // per-frame motion both shells want.
            p.delta(),
            a.smooth_scroll_delta,
            a.multi_touch(),
            a.any_touches(),
            super::viewport_touch::owns_input(a),
        )
    });
    let touch_can_start = touch.is_some_and(|touch| {
        hot && resp.rect.contains(touch.center_pos)
            && hud.as_ref().is_none_or(|h| !h.contains(touch.center_pos))
    });
    let touch_frame =
        super::viewport_touch::update(state, touch, any_touches, touch_can_start, resp.rect);
    if touch_frame.started {
        left_press.take();
        crate::move_drag::cancel(state);
        crate::turn_drag::cancel(state);
    }
    let touch_owns_input = touch_input || touch_frame.active;
    if mid_press || right_press || left_pressed {
        state.trackpad_navigation = false;
    }
    let trackpad_consumed_scroll = ui.input(|input| {
        super::viewport_trackpad::update(state, input, pos, resp.rect, hot && !touch_owns_input)
    });
    // #6717: the 3D mouse moves the view while the window is focused -
    // the gate SolidCraft uses (the page with the camera), not the
    // pointer's. The reader wakes the loop while the cap moves; the
    // repaint keeps frames coming between its wakes.
    let space_mouse_moved = ui.input(|input| super::space_mouse::update(state, input.focused));
    if space_mouse_moved {
        ui.ctx().request_repaint();
    }

    // Presses - only over the pane, like the imgui hot-window gate. A press
    // is remembered, not acted on: the release decides pick vs orbit. The
    // corner furniture answers first (M1.5): a press inside it acts at
    // press time and is never remembered, so the release-pick below sees
    // no press to release and the motion pass sees nothing to promote -
    // the whole gesture is absorbed, exactly like a ribbon button's.
    if !touch_frame.active && hot && let Some(p) = pos {
        let over_hud = hud.as_ref().is_some_and(|h| h.contains(p));
        if let Some(h) = &hud
            && over_hud
            && left_pressed
            && viewport_hud::click(state, h, p)
        {
            let toolbar = super::viewport_toolbar::items(state);
            hud = viewport_hud::Hud::with_items(resp.rect, state.move_handles || state.rotate_handles, &toolbar);
        }
        // #5892: a right-click on the toolbar opens its settings page.
        if over_hud && right_press && hud.as_ref().is_some_and(|h| h.bar.contains(p)) {
            super::settings_window::open_at(state, super::settings_window::Section::Toolbar);
        }
        if !over_hud && interact::inside_viewport(state, parr(p)) {
            if state.look_at_plane_armed && left_pressed {
                // #2834: the armed "Look at a work plane" takes this press.
                crate::look_at_plane::click(state, parr(p));
            } else if state.look_at_armed && left_pressed {
                // #2818: the armed "Look at" takes this one press. It is
                // never remembered, so the release picks nothing.
                crate::look_at::click(state, parr(p));
            } else if !touch_owns_input && let Some(tool) = state.nav_tool {
                // A nav tool owns every mouse button. Direct touch keeps
                // the tap/orbit law and leaves the latched mouse tool intact.
                if left_pressed || mid_press || right_press {
                    state.drag = Some(tool);
                }
            } else {
                // #7549: the mouse mapping decides what a middle or right drag does.
                super::nav_input::press(ui.ctx(), state, mid_press, right_press);
                // #1198 b: a press on a move ball starts the body drag and is
                // never remembered as a pick/orbit press - the ball wins.
                // #2047: a press on a turn ring likewise starts the turn.
                // #7549: a left press in a middle drag's chord is no pick.
                if left_pressed && !super::nav_input::left_is_chord(ui.ctx(), state) && !crate::move_drag::press(state, parr(p)) && !crate::turn_drag::press(state, parr(p)) {
                    *left_press = Some(parr(p));
                }
            }
        }
        if !trackpad_consumed_scroll && !touch_owns_input && let Some(p) = pos && rw > 1.0 && rh > 1.0 {
            // #7558: the wheel settings (smooth, speed, reverse, cursor) live in `nav_input::wheel`.
            let steps = super::nav_input::wheel::wheel_steps(ui.ctx(), &state.wheel, scroll.y, line_px);
            if steps != 0.0 {
                let [x, y] = parr(p);
                let ndc = [(x - rx0) / rw * 2.0 - 1.0, 1.0 - (y - ry0) / rh * 2.0];
                super::nav_input::wheel::zoom_at(state, ndc, (rw / rh) as f64, steps, true);
            }
        }
    }

    // #1198 b: Escape drops a body drag in flight - nothing reaches history.
    let handle_drag = state.body_drag.is_some() || state.body_turn.is_some();
    if handle_drag
        && ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Escape)
        })
    {
        crate::move_drag::cancel(state);
        crate::turn_drag::cancel(state);
    }
    // #4565: Escape drops the Model page's alignment draft and its preview.
    if crate::model_align_pick::live(state).is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        crate::model_align_pick::cancel(state);
    }
    // The window lost focus (Alt+Tab) or the pointer left it mid-drag: the
    // release may never arrive, or arrive later from elsewhere - drop the
    // drag so that no later release sends a move or a turn.
    if (state.body_drag.is_some() || state.body_turn.is_some())
        && ui.input(|i| {
            !i.focused || i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false) | egui::Event::PointerGone))
        })
    {
        crate::move_drag::cancel(state);
        crate::turn_drag::cancel(state);
    }
    // Releases. A short press released inside the pane is a pick; a same-
    // frame press+release (fast click) is handled here, not at the press.
    // A body drag's release is its one command, never a pick.
    if !touch_frame.active && left_released && (state.body_drag.is_some() || state.body_turn.is_some()) {
        left_press.take();
        crate::move_drag::resnap(state, mods.shift);
        crate::turn_drag::resnap(state, mods.shift);
        crate::move_drag::release(state);
        crate::turn_drag::release(state);
    } else if !touch_frame.active && left_released {
        let press = left_press.take();
        if state.drag.is_some() {
            state.drag = None;
        }
        // #979: a pick box's release adds what it holds, as one command.
        if let Some(mut b) = state.pick_box.take() {
            if let Some(p) = pos {
                b[1] = parr(p);
            }
            crate::box_pick::finish(state, b);
        }
        if let (Some(q), Some(p)) = (press, pos)
            && (p - egui::pos2(q[0], q[1])).length() <= interact::CLICK_TRAVEL_PX
            && interact::inside_viewport(state, parr(p))
        {
            crate::play_setup::pick_at(state, parr(p), mods);
        }
    }
    if !touch_frame.active && other_released && state.drag.is_some() {
        state.drag = None;
    }
    super::nav_input::chord(ui.ctx(), state, touch_frame.active);

    // Motion: drags move the camera; a held-but-not-yet-dragging left
    // button promotes to orbit past the travel threshold. Hover recomputes
    // every frame (imgui checks inside draw, so a parked cursor keeps its
    // feature outline); interact gates it on drag/hot/inside itself.
    if state.body_drag.is_some() || state.body_turn.is_some() {
        if motion != egui::Vec2::ZERO
            && let Some(p) = pos
        {
            crate::move_drag::motion_snapped(state, parr(p), mods.shift);
            crate::turn_drag::motion_snapped(state, parr(p), mods.shift);
        } else {
            crate::move_drag::resnap(state, mods.shift);
            crate::turn_drag::resnap(state, mods.shift);
        }
    } else if !touch_frame.active && motion != egui::Vec2::ZERO {
        match state.drag {
            Some(mode) => super::nav_input::drag(state, mode, motion),
            None => {
                if let Some(b) = state.pick_box.as_mut()
                    && let Some(p) = pos
                {
                    b[1] = parr(p); // #979: the rubber band follows
                } else if let (Some(q), Some(p)) = (*left_press, pos)
                    && p.distance(egui::pos2(q[0], q[1])) > interact::CLICK_TRAVEL_PX
                {
                    // #979, #7549, #7559: the left-drag law (`nav_input::left_drag`).
                    use super::nav_input::LeftDrag;
                    match super::nav_input::left_drag(ui.ctx(), state, mods) {
                        LeftDrag::Box => state.pick_box = Some([q, parr(p)]),
                        LeftDrag::Camera(mode) => {
                            state.drag = Some(mode);
                            super::nav_input::drag(state, mode, motion);
                        }
                        LeftDrag::Nothing => {}
                    }
                }
            }
        }
    }
    if super::world_verts::hover_ready(ui.ctx(), state) && !touch_frame.active && let Some(p) = pos {
        crate::frame_cost::time("ui/viewport.hover", || interact::update_hover(state, parr(p), left_press.is_some() || state.body_drag.is_some() || state.body_turn.is_some()));
    }

    // Screen-space overlays on the image: axis/anchor/gizmo labels and the
    // hovered feature's outline, projected through the same camera math.
    if rw > 1.0 && rh > 1.0 {
        let aspect = (rw / rh) as f64;
        // 0.36 has no Style::text_style lookup - text_styles is the map.
        let font = ui
            .style()
            .text_styles
            .get(&egui::TextStyle::Small)
            .cloned()
            .unwrap_or_else(|| egui::FontId::proportional(11.0));
        let to_px = |uv: [f32; 2]| egui::pos2(rx0 + uv[0] * rw, ry0 + uv[1] * rh);
        let rgb8 = |rgb: [f32; 3]| {
            egui::Color32::from_rgb(
                (rgb[0] * 255.0).clamp(0.0, 255.0) as u8,
                (rgb[1] * 255.0).clamp(0.0, 255.0) as u8,
                (rgb[2] * 255.0).clamp(0.0, 255.0) as u8,
            )
        };
        // #195: the origin triads, chunky - a dark outline, then the axis
        // colour - over the 1 px GPU lines (a wgpu line has no width).
        let pal = super::theme::current();
        let shade = pal.handle_shade;
        let segs = crate::frame_cost::time("ui/viewport.gizmos", || interact::gizmo_segments(state, aspect));
        for (a, b, _) in &segs {
            ui.painter().line_segment([to_px(*a), to_px(*b)], egui::Stroke::new(interact::GIZMO_OUTLINE_PX, shade));
        }
        for (a, b, rgb) in &segs {
            ui.painter().line_segment([to_px(*a), to_px(*b)], egui::Stroke::new(interact::GIZMO_STROKE_PX, rgb8(*rgb)));
        }
        super::move_handles::draw(ui, state, pos.map(parr), resp.rect, &font);
        super::turn_handles::draw(ui, state, pos.map(parr), resp.rect, &font);
        let axis_font = egui::FontId::proportional((font.size * 1.4).max(14.0));
        for (uv, rgb, text) in crate::frame_cost::time("ui/viewport.labels", || interact::overlay_labels(state, aspect)) {
            let at = to_px(uv);
            if interact::is_axis_label(&text) {
                // Bigger, with a shadow, so a letter reads on any ground.
                ui.painter().text(at + egui::vec2(1.0, 1.0), egui::Align2::LEFT_TOP, &text, axis_font.clone(), shade);
                ui.painter().text(at, egui::Align2::LEFT_TOP, text, axis_font.clone(), super::ground_ink::text_ink(rgb));
            } else {
                ui.painter().text(at, egui::Align2::LEFT_TOP, text, font.clone(), super::ground_ink::text_ink(rgb));
            }
        }
        // #738: the alignment draft's picks - filled faces, bold edges, discs.
        crate::frame_cost::time("ui/viewport.align_pick", || crate::align_pick_viz::paint(ui.painter(), egui::Rect::from_min_size(to_px([0.0, 0.0]), egui::vec2(rw, rh)), state, aspect));
        // #2055: "Do not touch" protected faces and edges while this operation is selected.
        crate::frame_cost::time("ui/viewport.avoid_marks", || {
            crate::avoid_viz::paint(
                ui.painter(),
                egui::Rect::from_min_size(to_px([0.0, 0.0]), egui::vec2(rw, rh)),
                state,
                aspect,
            );
        });
        // #709: picked points, violet and never occluded; the hover over them.
        for (a, b) in crate::vertex_pick::picked_point_marks(state, aspect) {
            ui.painter().line_segment([to_px(a), to_px(b)], egui::Stroke::new(2.0, rgb8(super::ground_ink::overlay(super::ground_ink::Overlay::Pick))));
        }
        // #1171 / #6918: the wire sync rulings and the Tilted plane's face preview, violet like the other pick marks.
        for (a, b) in crate::wire_sync_pick::segments(state, aspect).into_iter().chain(crate::tilt_face_pick::segments(state, aspect)) {
            ui.painter().line_segment([to_px(a), to_px(b)], egui::Stroke::new(1.5, rgb8(super::ground_ink::overlay(super::ground_ink::Overlay::Pick))));
        }
        // #1505/#1507: selected picks and the viewport hover
        // as thick, haloed strokes over the model.
        crate::frame_cost::time("ui/viewport.pick_ink", || crate::pick_ink::paint(ui.painter(), state, aspect, to_px, rgb8));
        // #1507: the Geometry-list row hover, strong: a dark halo, then the
        // row-hover ink.
        {
            let ink = rgb8(super::ground_ink::overlay(super::ground_ink::Overlay::RowHover));
            let halo = pal.pick_halo;
            crate::frame_cost::time("ui/viewport.row_hover", || {
                crate::pick_highlight_mesh::paint_row_hover(
                    ui.painter(),
                    state,
                    aspect,
                    &to_px,
                    interact::ROW_HOVER_PX,
                    interact::ROW_HOVER_HALO_PX,
                    ink,
                    halo,
                );
            });
        }
        // #979: the pick box's rubber band - solid for a window, dashed
        // for a crossing box.
        if let Some(b) = state.pick_box {
            crate::box_pick::paint(ui.painter(), b, rgb8(super::ground_ink::overlay(super::ground_ink::Overlay::Hover)));
        }
        // The machined mesh's hovered facet (#25): the hover ink's yellow,
        // a veil over the class colour and its outline.
        if let Some(tri) = crate::machined::hover_facet_uv(state, aspect) {
            let ink = super::theme::current().viewport_hover;
            ui.painter().add(egui::Shape::convex_polygon(
                tri.iter().map(|uv| to_px(*uv)).collect(),
                super::ground_ink::facet_veil(ink),
                egui::Stroke::new(1.5, ink),
            ));
        }
        // #819: fixture plate grids - hole crosses, dowel diamonds, and
        // the names along row A and column 1.
        let plates = crate::frame_cost::time("ui/viewport.plates", || crate::plate_viz::plate_marks(state, aspect));
        for (a, b, dowel) in &plates.segs {
            let ink = if *dowel { pal.plate_dowel } else { pal.plate_hole };
            ui.painter().line_segment([to_px(*a), to_px(*b)], egui::Stroke::new(1.5, ink));
        }
        for (uv, text) in plates.labels {
            ui.painter().text(to_px(uv), egui::Align2::LEFT_BOTTOM, text, font.clone(), pal.plate_hole);
        }
        // The Boundary group's marks (M11.5 UX): role-coloured picked
        // edges, the edge a click would take, chain ends, machined side.
        crate::boundary_viz::paint(ui.painter(), state, aspect, &to_px);
        // #1732: a Slot's hand-typed A and B, following the page draft.
        for m in crate::frame_cost::time("ui/viewport.slot_marks", || crate::slot_manual_viz::slot_marks(state, aspect)) {
            ui.painter().line_segment(
                [to_px(m.a), to_px(m.b)],
                egui::Stroke::new(m.width, super::colorvision::ink(m.rgb)),
            );
        }
        // The tool marker, last of the scene-space furniture but under the
        // chrome: a white ring at the tool point with three stubs along the
        // axes it actually moves on, projected through the same camera math
        // as the labels. Stubs keep screen-space length (a zoomed-out view
        // must not lose the marker) and drop when they project away, so a
        // behind-the-camera point never draws garbage.
        if let Some((p, axis)) = sim_marker {
            let mvp = state.cam.mvp(aspect);
            if let Some(u) = interact::project_uv(&mvp, p) {
                let c = egui::pos2(rx0 + u[0] * rw, ry0 + u[1] * rh);
                for (d, rgb) in [
                    ([4.0, 0.0, 0.0], (235u8, 90, 90)),
                    ([0.0, 4.0, 0.0], (90, 210, 110)),
                    ([0.0, 0.0, 4.0], (100, 140, 255)),
                ] {
                    let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                    if let Some(v) = interact::project_uv(&mvp, q) {
                        let dir = egui::pos2(rx0 + v[0] * rw, ry0 + v[1] * rh) - c;
                        let len = dir.length();
                        if len > 0.5 {
                            let k = len.min(12.0) / len;
                            ui.painter().line_segment(
                                [c, c + dir * k],
                                egui::Stroke::new(
                                    1.5,
                                    egui::Color32::from_rgb(rgb.0, rgb.1, rgb.2),
                                ),
                            );
                        }
                    }
                }
                // The tool axis (M5.1 stage G): a white stub up the
                // spindle, so a leaning head LEANS in the viewport and
                // the mid-turn law has a visible referent. It points
                // tip-to-spindle, standing in where the tool's real
                // body would be; on a prismatic path it is the Z stub
                // a hair longer and reads as before.
                let tip = [
                    p[0] + axis[0] * 10.0,
                    p[1] + axis[1] * 10.0,
                    p[2] + axis[2] * 10.0,
                ];
                if let Some(v) = interact::project_uv(&mvp, tip) {
                    let dir = egui::pos2(rx0 + v[0] * rw, ry0 + v[1] * rh) - c;
                    let len = dir.length();
                    if len > 0.5 {
                        let k = len.min(26.0) / len;
                        ui.painter().line_segment(
                            [c, c + dir * k],
                            egui::Stroke::new(2.0, super::ground_ink::cube().marker[0]),
                        );
                    }
                }
                ui.painter().circle_stroke(
                    c,
                    5.0,
                    egui::Stroke::new(1.5, super::ground_ink::cube().marker[1]),
                );
                ui.painter()
                    .circle_filled(c, 2.0, super::ground_ink::cube().marker[2]);
            }
        }
        // The G-code viewer's sync cursor: the move that line posts,
        // drawn amber over the paths - the segment arriving at the
        // scroll line's position, plus a ring at its end. Same display
        // law as the tool marker: reads view state, never the world,
        // and drops points that project behind the camera.
        if let Some((a, b)) = gcode_segment(state) {
            let mvp = state.cam.mvp(aspect);
            let pa = interact::project_uv(&mvp, a)
                .map(|u| egui::pos2(rx0 + u[0] * rw, ry0 + u[1] * rh));
            let pb = interact::project_uv(&mvp, b)
                .map(|u| egui::pos2(rx0 + u[0] * rw, ry0 + u[1] * rh));
            let amber = pal.gcode_line;
            if let (Some(pa), Some(pb)) = (pa, pb) {
                ui.painter()
                    .line_segment([pa, pb], egui::Stroke::new(2.5, amber));
            }
            if let Some(pb) = pb {
                ui.painter().circle_stroke(pb, 4.0, egui::Stroke::new(1.5, amber));
            }
        }
        // The Deviate verdict, located: a ring at the worst rest cell
        // (the sheet's amber) and the worst gouge (its red) - the two
        // numbers that carry the sentence in the verdict bar, drawn
        // where they happened. Same display law as every other overlay:
        // reads the frozen verdict, never the world, and drops points
        // that project behind the camera.
        if let Some(ps) = crate::play_setup::verdict(state) {
            let mvp = state.cam.mvp(aspect);
            // M13.4: the rings wear the colour-vision palette (Off's
            // rest/gouge round to the 250,184,51 / 230,46,36 they were).
            let pal = super::colorvision::palette_of(&state.session_prefs);
            for (q, col) in [
                (ps.dev.max_rest_at, super::colorvision::ink(pal.rest)),
                (ps.dev.max_gouge_at, super::colorvision::ink(pal.gouge)),
            ] {
                let Some(q) = q else { continue };
                if let Some(u) = interact::project_uv(&mvp, [q.x, q.y, q.z]) {
                    let c = egui::pos2(rx0 + u[0] * rw, ry0 + u[1] * rh);
                    ui.painter().circle_stroke(c, 6.0, egui::Stroke::new(2.0, col));
                    ui.painter().circle_filled(c, 1.5, col);
                }
            }
        }
        // Empty document: the viewport is the largest surface on screen,
        // and on a fresh document it is a bare ground with an origin
        // triad. One dim line names the door that fills it, so the shell
        // never shows an unexplained void (the browser's empty groups say
        // the same kind of thing one pane over).
        let empty = {
            use camcraft_app::model;
            model::model_entities(&state.world).is_empty()
                && !model::named_entities(&state.world)
                    .iter()
                    .any(|(_, e)| model::is_operation(&state.world, e))
        };
        // The bottom furniture (#1198 fix round): one placement, measured
        // with the frame's fonts, decides where the ribbon's neighbours sit -
        // the empty-document line and the control legend - so none of them
        // lands on another or on the view cube.
        let furn = super::viewport_layout::furniture_with_bar(
            ui.ctx(),
            resp.rect,
            !empty,
            hud.as_ref().map(|h| h.compass),
            &font,
            hud.as_ref().map_or_else(|| super::viewport_bar::bar_rect_for(resp.rect, toolbar.len()), |h| h.bar),
            &super::nav_input::preset_of(state).legend(),
        );
        if let (Some(r), Some(g)) = (furn.placed.empty, &furn.empty_text) {
            ui.painter().galley_with_override_text_color(
                r.min,
                g.clone(),
                super::theme::current().empty_hint,
            );
        }
        // #5231: the hint line under the Display pill (or the live mode
        // while dragging), and the heights key card at the top-left.
        super::viewport_hint::paint(ui, &furn, state, &font);
        let cube = hud.as_ref().map(|h| h.compass);
        let key = crate::frame_cost::time("ui/viewport.heights_key", || {
            super::heights_key::paint(ui, resp.rect, state, cube, furn.placed.bar, &font)
        });
        crate::frame_cost::time("ui/viewport.height_labels", || {
            let labels = crate::radial_view::height_labels(state, aspect)
                .into_iter()
                .map(|(uv, rgb, name)| (to_px(uv), super::ground_ink::text_ink(rgb), name));
            paint_height_labels(ui.painter(), resp.rect, &font, [key, cube], labels);
        });
        // #5505: the move-type key takes the same place; it draws only when the heights key does not.
        crate::frame_cost::time("ui/viewport.move_key", || {
            super::move_key::paint(ui, resp.rect, state, hud.as_ref().map(|h| h.compass), furn.placed.bar, &font);
        });
        // The corner furniture paints last of all: opaque over the scene,
        // and it lights the feature a click would command.
        if let Some(h) = &hud {
            let hp = if state.drag.is_none() {
                pos.filter(|p| h.contains(*p) && (hot || h.on_turn_button(*p)))
            } else {
                None
            };
            if let Some(action) = viewport_hud::draw(ui, h, state, hp, font) {
                viewport_hud::apply(state, action);
            }
            if let Some(controls) = h.controls {
                super::viewport_bar::controls::draw(ui, state, controls);
            }
            super::display_menu::draw(ui, state, h.nav_rect(viewport_hud::Nav::Display), resp.rect);
        }
    }
    // #5955: the progress card and the toasts, over everything the view draws.
    super::view_notices::paint(ui, resp.rect, hud.as_ref().map(|h| h.bar), toolbar.len(), state);
    // The furniture asks for the pointer's hand, not the crosshair.
    if hot && hud.as_ref().is_some_and(|h| pos.is_some_and(|p| h.nav_contains(p))) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

mod simulation;
pub(crate) use simulation::{cached_script, gcode_segment, sim_marker_pose, sim_place};
#[cfg(test)]
pub(crate) use simulation::sim_script;

fn paint_height_labels(
    painter: &egui::Painter,
    pane: egui::Rect,
    font: &egui::FontId,
    furniture: [Option<egui::Rect>; 2],
    labels: impl Iterator<Item = (egui::Pos2, egui::Color32, &'static str)>,
) {
    const MARGIN: f32 = 4.0;
    const GAP: f32 = 2.0;
    let mut labels: Vec<_> = labels
        .map(|(at, color, name)| {
            let galley = painter.layout_no_wrap(name.to_owned(), font.clone(), color);
            (at, color, galley)
        })
        .collect();
    labels.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));

    let line_height = labels
        .iter()
        .map(|(_, _, galley)| galley.size().y)
        .fold(0.0, f32::max);
    let row_step = line_height + GAP;
    let mut first_y = pane.top() + MARGIN;
    let last_start = pane.bottom() - MARGIN - line_height
        - row_step * labels.len().saturating_sub(1) as f32;
    if first_y > last_start {
        return;
    }
    for (index, (at, color, galley)) in labels.into_iter().enumerate() {
        let size = galley.size();
        // Use the same range for all rows before adding their spacing.
        let offset = row_step * index as f32;
        first_y = (at.y - size.y * 0.5 - offset).clamp(first_y, last_start);
        let y = first_y + offset;
        let right = (pane.right() - MARGIN - size.x).max(pane.left());
        let x = (at.x + MARGIN).clamp(pane.left(), right);
        let clear = |x| {
            let bounds = egui::Rect::from_min_size(egui::pos2(x, y), size);
            (pane.left()..=right).contains(&x)
                && furniture.iter().flatten().all(|rect| !rect.intersects(bounds))
        };
        let beside_furniture = furniture.iter().flatten().flat_map(|rect| {
            [rect.left() - MARGIN - size.x, rect.right() + MARGIN]
        });
        let Some(x) = std::iter::once(x)
            .chain(beside_furniture)
            .filter(|x| clear(*x))
            .min_by(|a, b| (*a - x).abs().total_cmp(&(*b - x).abs()))
        else {
            continue;
        };
        painter.galley(egui::pos2(x, y), galley, color);
    }
}

#[test]
fn height_labels_fit_near_the_bottom_at_fractional_scale() {
    use egui::{FontId, Rect, Shape, pos2};

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.25);
    let pane = Rect::from_min_max(pos2(0.0, 0.0), pos2(500.0, 500.0));
    let blocker = Rect::from_min_max(pos2(10.0, 400.0), pos2(150.0, 500.0));
    let names = ["Clearance", "Retract", "Top", "Bottom"];
    let input = egui::RawInput { screen_rect: Some(pane), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        let text_color = ui.visuals().text_color();
        let labels = names.into_iter().map(|name| (pos2(25.0, 500.0), text_color, name));
        let painter = ui.ctx().layer_painter(egui::LayerId::background());
        paint_height_labels(&painter, pane, &FontId::proportional(11.25), [Some(blocker), None], labels);
    });
    output.textures_delta.clear();
    let bounds: Vec<_> = output.shapes.iter().filter_map(|shape| match &shape.shape {
        Shape::Text(text) if names.contains(&text.galley.text()) => {
            Some(Rect::from_min_size(text.pos, text.galley.size()))
        }
        _ => None,
    }).collect();
    assert_eq!(bounds.len(), names.len());
    for bounds in &bounds {
        assert!(pane.contains_rect(*bounds));
        assert!(!blocker.intersects(*bounds));
    }
    assert!(bounds.windows(2).all(|pair| pair[0].bottom() < pair[1].top()));
}

/// egui Pos2 -> the `[f32; 2]` convention interact.rs speaks (0.36 has no
/// `to_array` on Pos2).
fn parr(p: egui::Pos2) -> [f32; 2] {
    [p.x, p.y]
}

/// Headless proof (the M-a gate, graduated from the spike's S2 gate): no
/// window, no surface - `headless_gpu::device()` (software adapter first,
/// else hardware; the same choice as tests/gpu_render.rs), View3D on the shell's Rgba8Unorm offscreen
/// format, the SEEDED document rendered (block + stock + region + cached
/// path through set_overlay), and the readback showing a solid footprint of
/// changed pixels. The second half of the proof is the world itself:
/// Contour1 carries a non-empty cached toolpath, i.e. seed -> commands ->
/// generate worked. Native only: it blocks on the adapter and on the
/// readback, which a browser cannot (#31).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod headless {
    use camcraft_app::model;

    use crate::state::{CommandKind, State};
    use crate::viewport::{Camera, View3D};

    use super::VIEW3D_FORMAT;
    use super::wgpu;
    use super::super::world;

    /// `open`: the file named on the command line (#2648), drawn in place
    /// of the seeded document; `None` runs the seeded proof. Ok carries
    /// what was drawn, for the run's last line.
    pub(crate) fn run(open: Option<CommandKind>) -> Result<String, String> {
        let (state, cam, must_draw, said) = match open {
            Some(cmd) => {
                let opened = crate::headless_open::open(cmd)?;
                let cam = opened.state.cam;
                (opened.state, cam, opened.has_geometry, opened.said)
            }
            None => {
                let (state, op_ok) = seeded()?;
                // Same vantage the gpu_render smoke tests use on equivalent parts.
                let cam = Camera {
                    target: [0.0, 0.0, 20.0],
                    yaw: -0.9,
                    pitch: 0.5,
                    dist: 160.0,
                    ..Camera::default()
                };
                (state, cam, true, format!("seeded document, command world; Contour1 cached {op_ok} moves"))
            }
        };

        // Software adapter first, else the hardware one (#615: macOS's
        // Metal has no software fallback).
        let gpu = crate::headless_gpu::device()?;
        diag_info!("headless: {} adapter {}", gpu.kind.label(), gpu.name);
        let (device, queue) = (gpu.device, gpu.queue);

        let mut view = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            View3D::new(&device, VIEW3D_FORMAT, 320, 240)
        }))
        .map_err(|_| "View3D pipeline panicked on validation".to_string())?;
        let scene = world::collect(&state);
        view.set_document(&device, &queue, &scene.parts);
        view.set_overlay(&device, &queue, &scene.overlay.flat());
        view.set_arrows(&device, &queue, &scene.arrows.flat());
        view.set_marks(&device, &queue, &scene.marks.flat());

        let (w, h) = view.extent();
        let mvp = cam.mvp(f64::from(w.max(1)) / f64::from(h.max(1)));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("egui-shell-headless"),
        });
        view.render(&queue, &mut encoder, &mvp, cam.eye_f32(), state.display);
        queue.submit([encoder.finish()]);

        let (rgba, w, h) = view
            .snapshot_rgba(&device, &queue)
            .ok_or_else(|| "no readback path".to_string())?;
        // The corner pixel is untouched clear color; anything differing from
        // it by the gpu_render epsilon is rasterized geometry (the format-
        // agnostic assertion - no assumptions about shading brightness).
        let bg: [u8; 4] = rgba
            .first_chunk::<4>()
            .copied()
            .ok_or_else(|| "empty readback".to_string())?;
        let changed = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| {
                p.iter().zip(bg).any(|(a, b)| {
                    i32::from(*a) - i32::from(b) > 6 || i32::from(b) - i32::from(*a) > 6
                })
            })
            .count();
        let total = (w as usize * h as usize).max(1);
        if must_draw && changed * 20 < total {
            // less than 5% of the frame: the document did not rasterize
            return Err(format!("readback looks empty ({changed}/{total} changed px)"));
        }
        diag_info!("headless snapshot: {w}x{h}, {}% pixels changed", changed * 100 / total);
        Ok(said)
    }

    /// The seeded proof document, with Contour1's cached move count.
    fn seeded() -> Result<(State, usize), String> {
        let mut state = State::new();
        world::seed(&mut state);
        state.pending.push_back(CommandKind::FrameAll);
        state.drain_actions();
        let op_ok = model::find_by_name(&state.world, "Contour1")
            .and_then(|e| model::toolpath_of(&state.world, &e))
            .map_or(0, |tp| tp.path.moves.len());
        if op_ok == 0 {
            return Err(format!(
                "seed produced no cached toolpath for Contour1 (status: {})",
                state.status
            ));
        }
        Ok((state, op_ok))
    }
}
