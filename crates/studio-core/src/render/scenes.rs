//! Preview scenes.
//!
//! `window` composes a desktop window; `controls` is the full control sheet
//! modelled after msstyleEditor's Control Demo (`Dialogs/ControlDemoDialog.cs`,
//! MIT): push buttons, radio buttons, checkboxes (incl. tri-state), edits,
//! combo boxes, group box + spinner, link, progress bars in all states,
//! listbox, listview, treeview, trackbar, scrollbars, tab control, toolbar,
//! menu bar and status bar.
//!
//! Every interactive element is emitted as a [`Widget`] region; the state
//! machine lives in [`crate::render::ui::UiState`] so clicks behave like Win32.

use std::collections::HashMap;

use crate::color::{Color, Margins, Rect};
use crate::render::scene::{Align, Region, Scene, TextItem};
use crate::render::ui::{Action, FrameStyle, UiState, Widget};
use crate::vista::propstream::PropValue;
use crate::vista::VisualStyle;

const CANVAS_W: i32 = 980;
const CANVAS_H: i32 = 800;

const TEXT: Color = Color::rgb(0x1c, 0x1c, 0x1c);
const MUTED: Color = Color::rgb(0x6b, 0x6b, 0x6b);
const DISABLED_TEXT: Color = Color::rgb(0x8c, 0x8c, 0x8c);
const LINK: Color = Color::rgb(0x00, 0x66, 0xcc);

struct Ctx<'a> {
    style: &'a VisualStyle,
    ui: &'a UiState,
    scene: Scene,
    labels: HashMap<String, String>,
    combo_rects: HashMap<String, Rect>,
}

fn window_canvas_layout(ui: &UiState, default_w: i32, default_h: i32) -> (i32, i32, Rect) {
    let (raw_w, raw_h) = ui.window_size().unwrap_or((default_w, default_h));
    let win_w = raw_w.clamp(420, 2400);
    let win_h = raw_h.clamp(300, 1600);
    if ui.window_maximized() {
        (win_w, win_h, Rect::new(0, 0, win_w, win_h))
    } else {
        // Authentic Windows 10 DWM shadow bleed area around the window frame
        // (covers TOPSHADOW up to 36px, LEFTSHADOW/RIGHTSHADOW up to 44px,
        // and BOTTOMSHADOW up to 78px so shadow-encoded rounded corners never clip).
        let (pad_l, pad_t, pad_r, pad_b) = (44, 36, 44, 78);
        let cw = win_w + pad_l + pad_r;
        let ch = win_h + pad_t + pad_b;
        (cw, ch, Rect::new(pad_l, pad_t, pad_l + win_w, pad_t + win_h))
    }
}

impl<'a> Ctx<'a> {
    fn new_with_cache(
        style: &'a VisualStyle,
        ui: &'a UiState,
        cache: crate::render::scene::ImageCache,
    ) -> Ctx<'a> {
        Self::new_sized_with_cache(style, ui, cache, CANVAS_W, CANVAS_H)
    }

    fn new_sized_with_cache(
        style: &'a VisualStyle,
        ui: &'a UiState,
        cache: crate::render::scene::ImageCache,
        w: i32,
        h: i32,
    ) -> Ctx<'a> {
        let bg = if ui.transparent_bg() {
            Color::rgba(0, 0, 0, 0)
        } else {
            Color::rgb(0x1b, 0x1e, 0x21)
        };
        let mut scene = Scene::with_cache(w, h, bg, cache);
        if !ui.transparent_bg() {
            scene.canvas.vertical_gradient(
                Rect::new(0, 0, w, h),
                Color::rgb(0x33, 0x38, 0x3d),
                Color::rgb(0x16, 0x18, 0x1b),
            );
        }
        Ctx {
            style,
            ui,
            scene,
            labels: HashMap::new(),
            combo_rects: HashMap::new(),
        }
    }

    fn widget(&mut self, id: &str, action: Action, label: &str) -> Option<Widget> {
        self.labels.insert(id.to_string(), label.to_string());
        Some(Widget {
            id: id.to_string(),
            action,
        })
    }

    fn draw(
        &mut self,
        class: &str,
        part: &str,
        state: &str,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        let Some(cls) = self.style.class_by_name(class) else {
            return false;
        };
        let Some(part) = cls.parts.values().find(|p| p.name == part) else {
            return false;
        };
        let state_id = part
            .states
            .values()
            .find(|s| s.name == state)
            .map(|s| s.id)
            .unwrap_or(0);
        self.draw_state(class, part.id, state_id, rect, widget)
    }

    fn draw_state(
        &mut self,
        class: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        // While inspecting, the forced state wins so the user can preview every
        // style of the control without changing its interactive state.
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        self.scene
            .draw_widget(self.style, class, part_id, state_id, rect, widget)
    }

    fn paint_atlas_state(&mut self, part_id: i32, state_id: i32, rect: Rect, margins: Margins) -> bool {
        self.scene
            .paint_atlas_nine(self.style, "DWMWindow", part_id, state_id, rect, margins)
    }
    /// Draws a decorative part with an explicit sizing override, no hit region.
    fn paint_sizing(
        &mut self,
        class: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        sizing: i32,
    ) -> bool {
        self.scene
            .paint_widget_sizing(self.style, class, part_id, state_id, rect, Some(sizing))
    }
    /// Draws a decorative part without adding a hit region.
    fn paint(&mut self, class: &str, part_id: i32, state_id: i32, rect: Rect) -> bool {
        self.scene
            .paint_widget(self.style, class, part_id, state_id, rect)
    }
    /// Scrollbar track: repeat the state slice along the scroll axis.
    /// Like [`Ctx::draw_state`], but keys out the image's corner colour
    /// (`TRANSPARENT` parts such as scrollbar arrows).
    fn draw_state_keyed(
        &mut self,
        class: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        self.scene
            .draw_part_keyed(self.style, class, part_id, state_id, rect, widget)
    }
    fn draw_track(
        &mut self,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
        _horizontal: bool,
    ) -> bool {
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        // Follow authentic uxtheme.dll SIZINGTYPE (0=TRUESIZE, 1=STRETCH, 2=TILE);
        // default to 1 (STRETCH) only when omitted (as in stock Aero tracks).
        let sizing = match self
            .style
            .effective_prop_map("ScrollBar", part_id, state_id)
            .get(&crate::render::scene::ids::SIZINGTYPE)
            .map(|p| &p.value)
        {
            Some(PropValue::Enum(st)) => *st,
            _ => 1,
        };
        self.scene.draw_widget_override(
            self.style,
            "ScrollBar",
            part_id,
            state_id,
            rect,
            widget,
            Some(sizing),
        )
    }
    /// Like [`Ctx::draw_state`] but forces `SIZINGTYPE` (1 = stretch). Used by
    /// the scrollbar, whose track/thumb parts omit the property in Aero.
    fn draw_state_sizing(
        &mut self,
        class: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
        sizing: i32,
    ) -> bool {
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        self.scene.draw_widget_override(
            self.style,
            class,
            part_id,
            state_id,
            rect,
            widget,
            Some(sizing),
        )
    }
    /// Registers a hit region without painting (flat colour strips).
    fn hit(
        &mut self,
        class: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        let style = self.style;
        self.scene.push_region(style, class, part_id, state_id, rect, widget)
    }

    fn text(
        &mut self,
        rect: Rect,
        text: impl Into<String>,
        color: Color,
        size: i32,
        bold: bool,
        align: Align,
    ) {
        self.scene.push_text(TextItem {
            rect,
            text: text.into(),
            color,
            size,
            bold,
            align,
            class: None,
            part: None,
            state: None,
        });
    }

    fn section(&mut self, x: i32, y: i32, text: &str) {
        self.text(Rect::new(x, y, x + 200, y + 16), text, MUTED, 12, false, Align::Left);
    }

    /// Text colour a themed part uses for its caption, falling back to `sysmetrics.WINDOWTEXT`.
    fn text_color(&self, class: &str, part_id: i32, state_id: i32) -> Color {
        let map = self.style.effective_prop_map(class, part_id, state_id);
        match map.get(&crate::render::scene::ids::TEXTCOLOR).map(|p| &p.value) {
            Some(PropValue::Color(c)) => *c,
            _ => sys_color(self.style, crate::render::scene::ids::WINDOWTEXT, TEXT),
        }
    }

    fn disabled_color(&self) -> Color {
        sys_color(self.style, crate::render::scene::ids::GRAYTEXT, DISABLED_TEXT)
    }

    fn muted_color(&self) -> Color {
        sys_color(self.style, crate::render::scene::ids::GRAYTEXT, MUTED)
    }

    /// Remove any earlier text items occluded by an opaque popup/dropdown rect
    /// so underlying labels never bleed through on top of menus in the HTML text layer.
    fn occlude_texts(&mut self, rect: Rect) {
        self.scene.texts.retain(|t| {
            let r = t.rect;
            r.right <= rect.left || r.left >= rect.right || r.bottom <= rect.top || r.top >= rect.bottom
        });
    }
}

/// Toolbar separator + drop-down button, so the demo covers parts 5, 2 and 7.
fn toolbar_extra(c: &mut Ctx, ui: &UiState, x: i32, toolbar: Rect) {
    let separator = Rect::new(x, toolbar.top + 8, x + 2, toolbar.bottom - 8);
    c.draw_state("Toolbar", 5, 1, separator, None);
    let rect = Rect::new(x + 10, toolbar.top + 4, x + 54, toolbar.bottom - 4);
    let id = "toolbar_dropdown";
    let state = if ui.is_pressed(id) {
        3
    } else if ui.is_hover(id) {
        2
    } else {
        1
    };
    let widget = c.widget(id, Action::Press, "Toolbar.DROPDOWNBUTTON");
    let drew = c.draw_state("Toolbar", 2, state, rect, widget);
    c.glyph_fallback("Toolbar", 2, state, rect, 1, drew);
}
fn atlas_size(style: &VisualStyle, part: i32) -> Option<(i32, i32)> {
    let resolved = style.effective_prop_map("DWMWindow", part, 1);
    let area = match resolved.get(&crate::render::scene::ids::ATLASRECT).map(|p| &p.value) {
        Some(PropValue::Rect(area)) => *area,
        _ => return None,
    };
    let count = match resolved.get(&crate::render::scene::ids::IMAGECOUNT).map(|p| &p.value) {
        Some(PropValue::Int(n)) if *n > 1 => *n,
        _ => 1,
    };
    let horizontal = matches!(
        resolved.get(&crate::render::scene::ids::IMAGELAYOUT).map(|p| &p.value),
        Some(PropValue::Enum(0) | PropValue::Int(0))
    );
    if count > 1 {
        if horizontal {
            Some(((area.width() / count).max(1), area.height()))
        } else {
            Some((area.width(), (area.height() / count).max(1)))
        }
    } else {
        Some((area.width(), area.height()))
    }
}
/// Draws the window frame + caption; returns the client rectangle.
fn window_chrome(c: &mut Ctx, win: Rect, title: &str, ui: &UiState) -> Rect {
    if ui.frame_style() == FrameStyle::Modern && c.style.class_by_name("DWMWindow").is_some() {
        return modern_chrome(c, win, title, ui);
    }
    // Frame metrics come from the theme's own images: some themes use a much
    // thicker border or a taller caption than Aero's 8/32, and alpha in the
    // caption/frame images is how themes fake rounded corners.
    let caption = c
        .scene
        .image_slice_size(c.style, "Window", 1, 1)
        .map(|(_, h)| h)
        .unwrap_or(32)
        .clamp(20, 72);
    let left_w = c
        .scene
        .image_slice_size(c.style, "Window", 7, 1)
        .map(|(w, _)| w)
        .unwrap_or(8)
        .clamp(1, 40);
    let right_w = c
        .scene
        .image_slice_size(c.style, "Window", 8, 1)
        .map(|(w, _)| w)
        .unwrap_or(8)
        .clamp(1, 40);
    let bottom_h = c
        .scene
        .image_slice_size(c.style, "Window", 9, 1)
        .map(|(_, h)| h)
        .unwrap_or(8)
        .clamp(1, 40);
    let client = Rect::new(
        win.left + left_w,
        win.top + caption,
        win.right - right_w,
        win.bottom - bottom_h,
    );

    // The client background is not defined by msstyles (Windows paints it with
    // the system window colour), so use the neutral control colour instead of
    // the legacy Window.DIALOG part, which carries unrelated colour values.
    let client_bg = sys_color(c.style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0));
    c.scene.canvas.fill_rect(client, client_bg);

    let active = ui.window_active();
    let frame_state = if active { 1 } else { 2 };
    c.draw_state(
        "Window",
        7,
        frame_state,
        Rect::new(win.left, win.top + caption, win.left + left_w, win.bottom - bottom_h),
        None,
    );
    c.draw_state(
        "Window",
        8,
        frame_state,
        Rect::new(win.right - right_w, win.top + caption, win.right, win.bottom - bottom_h),
        None,
    );
    c.draw_state(
        "Window",
        9,
        frame_state,
        Rect::new(win.left + left_w, win.bottom - bottom_h, win.right - right_w, win.bottom),
        None,
    );

    let caption_rect = Rect::new(win.left, win.top, win.right, win.top + caption);
    c.scene.window_rect = Some(win);
    c.scene.caption_rect = Some(caption_rect);
    c.draw_state("Window", 1, frame_state, caption_rect, None);
    let text_color = match c
        .style
        .effective_prop_map("Window", 1, frame_state)
        .get(&crate::render::scene::ids::TEXTCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(color)) => *color,
        _ => Color::rgb(0x1a, 0x1a, 0x1a),
    };
    c.text(
        Rect::new(
            caption_rect.left + left_w + 8,
            caption_rect.top + (caption - 20) / 2,
            caption_rect.right - 220,
            caption_rect.top + (caption - 20) / 2 + 20,
        ),
        title,
        text_color,
        13,
        false,
        Align::Left,
    );

    // Caption buttons: natural theme size, placed from the right frame edge.
    let captions = [
        ("cap_close", "CLOSEBUTTON", 18, 2),
        ("cap_max", "MAXBUTTON", 17, 1),
        ("cap_min", "MINBUTTON", 15, 0),
    ];
    let button_size = |c: &Ctx, part: i32| {
        c.scene
            .image_slice_size(c.style, "Window", part, 1)
            .map(|(w, h)| (w.clamp(20, 60), h.clamp(16, 40)))
            .unwrap_or((38, 24))
    };
    let gap = 2;
    let mut right = win.right - right_w - 2;
    for (id, part, pid, kind) in captions {
        let (bw, bh) = button_size(c, pid);
        let y = win.top + (caption - bh) / 2;
        let rect = Rect::new(right - bw, y, right, y + bh);
        let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else if active { 1 } else { 5 };
        let widget = c.widget(id, Action::Press, &format!("Window.{part}"));
        c.draw_state("Window", pid, state, rect, widget);
        let contrast = c
            .scene
            .image_slice_center_contrast(c.style, "Window", pid, state)
            .unwrap_or(0);
        if contrast < 40 {
            let average = c
                .scene
                .image_slice_stats(c.style, "Window", pid, state)
                .map(|(_, _, avg)| avg)
                .unwrap_or(200);
            let glyph = if average > 140 {
                Color::rgb(0x33, 0x33, 0x33)
            } else {
                Color::rgb(0xff, 0xff, 0xff)
            };
            caption_glyph(c, kind, rect, glyph);
        }
        right = rect.left - gap;
    }

    client
}

/// Modern (DWM-composited) window frame: rounded corners, thin border and the
/// `DWMWindow` atlas glyphs for the caption buttons. The caption body itself is
/// painted by DWM (not by a themed bitmap), so it uses the theme's text colour
/// plus a neutral surface. Basic themes keep the classic `Window` frame instead.
fn modern_chrome(c: &mut Ctx, win: Rect, title: &str, ui: &UiState) -> Rect {
    // Respect explicit preset selection: Win11 uses native rounded frame,
    // Win10/Win8 use DWMWindow atlas composition (which supports fake rounded
    // corners on Win10). Under Auto, follow the theme's detected platform.
    use crate::render::frame::ModernPreset;
    let use_rounded = match ui.modern_preset() {
        ModernPreset::Win11 => true,
        ModernPreset::Win10 | ModernPreset::Win8 => false,
        ModernPreset::Auto => c.style.platform == crate::platform::Platform::Win11,
    };
    if use_rounded {
        modern_chrome_rounded(c, win, title, ui)
    } else {
        modern_chrome_atlas(c, win, title, ui)
    }
}

fn modern_chrome_rounded(c: &mut Ctx, win: Rect, title: &str, ui: &UiState) -> Rect {
    let metrics = crate::render::frame::metrics(c.style, ui.modern_preset());
    let maximized = ui.window_maximized();
    let radius = if maximized { 0 } else { metrics.radius.max(0) };
    let caption_h = metrics.caption_height.max(24);
    let border_w = if maximized { 0 } else { metrics.border.clamp(1, 6) };
    let border = Color::rgb(0xc4, 0xc8, 0xcc);

    if metrics.shadow && !maximized {
        c.scene.canvas.fill_round_rect(
            Rect::new(win.left - 5, win.top - 3, win.right + 5, win.bottom + 9),
            radius + 5,
            Color::rgba(0x00, 0x00, 0x00, 36),
        );
    }
    c.scene.canvas.fill_round_rect(win, radius, border);
    let inner = win.inset(Margins::new(border_w, border_w, border_w, border_w));
    let surface = Color::rgb(0xff, 0xff, 0xff);
    c.scene.canvas.fill_round_rect(inner, (radius - border_w).max(0), surface);

    let active = ui.window_active();
    let frame_state = if active { 1 } else { 2 };
    let caption_bottom = inner.top + caption_h;
    let cap_rect = Rect::new(inner.left, inner.top, inner.right, caption_bottom);
    c.scene.window_rect = Some(win);
    c.scene.caption_rect = Some(cap_rect);
    let top_m = match c
        .style
        .effective_prop_map("DWMWindow", 46, frame_state)
        .get(&crate::render::scene::ids::SIZINGMARGINS)
        .map(|p| &p.value)
    {
        Some(PropValue::Margins(m)) => *m,
        _ => Margins::new(4, 4, 4, 1),
    };
    c.scene.paint_atlas_nine(c.style, "DWMWindow", 46, frame_state, cap_rect, top_m);
    let client = Rect::new(inner.left, caption_bottom, inner.right, inner.bottom);
    let client_bg = sys_color(c.style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0));
    c.scene.canvas.fill_rect(client, client_bg);

    let text_color = match c
        .style
        .effective_prop_map("DWMWindow", 46, frame_state)
        .get(&crate::render::scene::ids::TEXTCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(color)) => *color,
        _ => if active { Color::rgb(0x1a, 0x1a, 0x1a) } else { Color::rgb(0x7a, 0x7a, 0x7a) },
    };
    let title_top = inner.top + (caption_h - 20) / 2;
    c.text(
        Rect::new(inner.left + 14, title_top, inner.right - metrics.button_w * 3 - 40, title_top + 20),
        title,
        text_color,
        13,
        false,
        Align::Left,
    );

    let max_glyph = if maximized { 27 } else { 19 };
    let max_label = if maximized { "DWMWindow.BUTTONRESTOREGLYPH96" } else { "DWMWindow.BUTTONMAXGLYPH96" };
    let glyphs = if active {
        [
            ("cap_close", 7, 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
            ("cap_max", 3, max_glyph, max_label),
            ("cap_min", 5, 23, "DWMWindow.BUTTONMINGLYPH96"),
        ]
    } else {
        [
            ("cap_close", 8, 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
            ("cap_max", 4, max_glyph, max_label),
            ("cap_min", 6, 23, "DWMWindow.BUTTONMINGLYPH96"),
        ]
    };
    let button_h = metrics.button_h;
    let button_top = inner.top + (caption_h - button_h) / 2;
    let mut cursor_right = win.right - border_w;
    for (id, btn_part, glyph_part, label) in glyphs {
        let bw = crate::render::frame::atlas_button_logical_size(c.style, btn_part)
            .map(|(w, _)| w)
            .unwrap_or(metrics.button_w);
        let rect = Rect::new(cursor_right - bw, button_top, cursor_right, button_top + button_h);
        cursor_right -= bw;
        let glyph_inactive = match c.style.effective_prop_map("DWMWindow", glyph_part, 1).get(&crate::render::scene::ids::IMAGECOUNT).map(|p| &p.value) {
            Some(PropValue::Int(n)) if *n >= 5 => 5,
            Some(PropValue::Int(n)) if *n >= 4 => 4,
            _ => 1,
        };
        let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else if active { 1 } else { glyph_inactive };
        let btn_props = c.style.effective_prop_map("DWMWindow", btn_part, state);
        let btn_margins = match btn_props.get(&crate::render::scene::ids::SIZINGMARGINS).map(|p| &p.value) {
            Some(PropValue::Margins(m)) => *m,
            _ => Margins::new(2, 2, 2, 2),
        };
        let cm = match btn_props.get(&crate::render::scene::ids::CONTENTMARGINS).map(|p| &p.value) {
            Some(PropValue::Margins(m)) => *m,
            _ => Margins::default(),
        };
        let bg_rect = Rect::new(
            rect.left - cm.left,
            rect.top - cm.top,
            rect.right + cm.right,
            rect.bottom + cm.bottom,
        );
        let drew_btn = c.scene.paint_atlas_nine(c.style, "DWMWindow", btn_part, state, bg_rect, btn_margins);
        if !drew_btn && state >= 2 {
            let bg = if id == "cap_close" {
                if state == 3 { Color::rgb(0xc4, 0x2b, 0x1c) } else { Color::rgb(0xe8, 0x11, 0x23) }
            } else if state == 3 {
                Color::rgb(0xd6, 0xd6, 0xd6)
            } else {
                Color::rgb(0xe8, 0xe8, 0xe8)
            };
            c.scene.canvas.fill_round_rect(rect, 4, bg);
        }
        let widget = c.widget(id, Action::Press, label);
        c.draw_state("DWMWindow", glyph_part, state, rect, widget);
    }

    client
}
fn modern_chrome_atlas(c: &mut Ctx, win: Rect, title: &str, ui: &UiState) -> Rect {
    let active = ui.window_active();
    let maximized = ui.window_maximized();
    let frame_state = if active { 1 } else { 2 };
    let metrics = crate::render::frame::metrics(c.style, ui.modern_preset());
    let caption_h = metrics.caption_height.max(24);

    // Authentic Windows 10 uDWM.dll framing:
    // - TOPFRAME (46) spans the titlebar [win.left..win.right, win.top..win.top + caption_h].
    // - LEFTFRAME (31), RIGHTFRAME (33), BOTTOMFRAME (1) render a 1px border on normal windows
    //   (and are omitted when maximized). If a theme leaves them transparent (alpha=0),
    //   painting them is a natural no-op just like in real Win10 DWM.
    // - TOPSHADOW (47), BOTTOMSHADOW (2), LEFTSHADOW (32), RIGHTSHADOW (34) render strictly
    //   outside `win` at their exact atlas dimensions and SIZINGMARGINS (omitted when maximized).
    //   This naturally reproduces both stock Win10 shadows and third-party themes that draw
    //   rounded corners inside TOPSHADOW/BOTTOMSHADOW without any special-case hacks.
    // Authentic Win10 uDWM: non-maximized windows always reserve a 1px outer frame edge;
    // transparent LEFTFRAME/RIGHTFRAME/BOTTOMFRAME slices naturally paint as no-ops
    // without shifting the client area or caption buttons.
    let border_l = if maximized { 0 } else { 1 };
    let border_r = if maximized { 0 } else { 1 };
    let border_b = if maximized { 0 } else { 1 };

    let part_sizing_margins = |part_id: i32, fallback: Margins| -> Margins {
        match c
            .style
            .effective_prop_map("DWMWindow", part_id, frame_state)
            .get(&crate::render::scene::ids::SIZINGMARGINS)
            .map(|p| &p.value)
        {
            Some(PropValue::Margins(m)) => *m,
            _ => fallback,
        }
    };

    if metrics.shadow && !maximized {
        let top_sh_sz = atlas_size(c.style, 47);
        let bot_sh_sz = atlas_size(c.style, 2);
        let left_sh_sz = atlas_size(c.style, 32);
        let right_sh_sz = atlas_size(c.style, 34);

        let shadow_l = left_sh_sz.map(|(w, _)| (w - 1).max(0)).unwrap_or(26);
        let shadow_r = right_sh_sz.map(|(w, _)| (w - 1).max(0)).unwrap_or(26);

        let mut drew_real_shadow = false;
        if let Some((_, sh_h)) = top_sh_sz {
            let m = part_sizing_margins(47, Margins::new(38, 38, 0, 0));
            drew_real_shadow |= c.paint_atlas_state(
                47,
                frame_state,
                Rect::new(win.left - shadow_l, win.top - sh_h, win.right + shadow_r, win.top),
                m,
            );
        }
        if let Some((_, sh_h)) = bot_sh_sz {
            let m = part_sizing_margins(2, Margins::new(38, 38, 0, 0));
            drew_real_shadow |= c.paint_atlas_state(
                2,
                frame_state,
                Rect::new(win.left - shadow_l, win.bottom, win.right + shadow_r, win.bottom + sh_h),
                m,
            );
        }
        if let Some((sh_w, _)) = left_sh_sz {
            let m = part_sizing_margins(32, Margins::new(0, 0, 13, 13));
            drew_real_shadow |= c.paint_atlas_state(
                32,
                frame_state,
                Rect::new(win.left - (sh_w - 1), win.top, win.left + 1, win.bottom),
                m,
            );
        }
        if let Some((sh_w, _)) = right_sh_sz {
            let m = part_sizing_margins(34, Margins::new(0, 0, 13, 13));
            drew_real_shadow |= c.paint_atlas_state(
                34,
                frame_state,
                Rect::new(win.right - 1, win.top, win.right + (sh_w - 1), win.bottom),
                m,
            );
        }
        if !drew_real_shadow {
            c.scene.canvas.fill_round_rect(
                Rect::new(win.left - 5, win.top - 3, win.right + 5, win.bottom + 9),
                5,
                Color::rgba(0x00, 0x00, 0x00, 36),
            );
        }
    }

    let caption_bottom = win.top + caption_h;
    let client = Rect::new(
        win.left + border_l,
        caption_bottom,
        win.right - border_r,
        win.bottom - border_b,
    );

    c.scene.window_rect = Some(win);
    c.scene.caption_rect = Some(Rect::new(win.left, win.top, win.right, caption_bottom));

    // Paint TOPFRAME (46) across the titlebar using its authentic SIZINGMARGINS.
    let top_m = part_sizing_margins(46, Margins::new(2, 2, 1, 1));
    c.paint_atlas_state(
        46,
        frame_state,
        Rect::new(win.left, win.top, win.right, caption_bottom),
        top_m,
    );

    // Paint 1px Win10 side & bottom frames on non-maximized windows.
    if !maximized {
        let m_b = part_sizing_margins(1, Margins::new(1, 1, 0, 1));
        c.paint_atlas_state(
            1,
            frame_state,
            Rect::new(win.left, win.bottom - border_b, win.right, win.bottom),
            m_b,
        );
        let m_l = part_sizing_margins(31, Margins::new(1, 0, 0, 0));
        c.paint_atlas_state(
            31,
            frame_state,
            Rect::new(win.left, caption_bottom, win.left + border_l, win.bottom - border_b),
            m_l,
        );
        let m_r = part_sizing_margins(33, Margins::new(0, 1, 1, 1));
        c.paint_atlas_state(
            33,
            frame_state,
            Rect::new(win.right - border_r, caption_bottom, win.right, win.bottom - border_b),
            m_r,
        );
    }

    // Title text colour from DWMWindow.TOPFRAME(ACTIVE/INACTIVE).
    let text_color = match c
        .style
        .effective_prop_map("DWMWindow", 46, frame_state)
        .get(&crate::render::scene::ids::TEXTCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(color)) => *color,
        _ => if active { Color::rgb(0x1a, 0x1a, 0x1a) } else { Color::rgb(0x7a, 0x7a, 0x7a) },
    };
    let title_top = win.top + (caption_h - 20) / 2;
    let icon_y = win.top + (caption_h - 14) / 2;
    let icon_r = Rect::new(win.left + border_l + 8, icon_y, win.left + border_l + 22, icon_y + 14);
    c.scene.canvas.fill_round_rect(icon_r, 2, Color::rgba(0x4a, 0x55, 0x68, 210));
    c.scene.canvas.fill_rect(
        Rect::new(icon_r.left + 2, icon_r.top + 4, icon_r.right - 2, icon_r.bottom - 2),
        Color::rgba(0xff, 0xff, 0xff, 220),
    );
    c.text(
        Rect::new(
            win.left + border_l + 28,
            title_top,
            win.right - border_r - metrics.button_w * 3 - 24,
            title_top + 20,
        ),
        title,
        text_color,
        13,
        false,
        Align::Left,
    );

    // Windows 10 DWM caption buttons (Minimize / Maximize or Restore / Close).
    let max_glyph = if maximized { 27 } else { 19 };
    let max_label = if maximized {
        "DWMWindow.BUTTONRESTOREGLYPH96"
    } else {
        "DWMWindow.BUTTONMAXGLYPH96"
    };
    // Lay out caption buttons right-to-left using each button's own ATLASRECT - CONTENTMARGINS width.
    let glyphs = if active {
        [
            ("cap_close", 7, 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
            ("cap_max", 3, max_glyph, max_label),
            ("cap_min", 5, 23, "DWMWindow.BUTTONMINGLYPH96"),
        ]
    } else {
        [
            ("cap_close", 8, 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
            ("cap_max", 4, max_glyph, max_label),
            ("cap_min", 6, 23, "DWMWindow.BUTTONMINGLYPH96"),
        ]
    };
    let button_h = caption_h;
    let button_top = win.top;
    let mut cursor_right = win.right - border_r;
    for (id, btn_part, glyph_part, label) in glyphs {
        let bw = crate::render::frame::atlas_button_logical_size(c.style, btn_part)
            .map(|(w, _)| w)
            .unwrap_or(metrics.button_w);
        let rect = Rect::new(cursor_right - bw, button_top, cursor_right, button_top + button_h);
        cursor_right -= bw;
        let glyph_inactive = match c
            .style
            .effective_prop_map("DWMWindow", glyph_part, 1)
            .get(&crate::render::scene::ids::IMAGECOUNT)
            .map(|p| &p.value)
        {
            Some(PropValue::Int(n)) if *n >= 5 => 5,
            Some(PropValue::Int(n)) if *n >= 4 => 4,
            _ => 1,
        };
        let state = if ui.is_pressed(id) {
            3
        } else if ui.is_hover(id) {
            2
        } else if active {
            1
        } else {
            glyph_inactive
        };
        let btn_props = c.style.effective_prop_map("DWMWindow", btn_part, state);
        let btn_margins = match btn_props
            .get(&crate::render::scene::ids::SIZINGMARGINS)
            .map(|p| &p.value)
        {
            Some(PropValue::Margins(m)) => *m,
            _ => Margins::new(2, 2, 2, 2),
        };
        let cm = match btn_props
            .get(&crate::render::scene::ids::CONTENTMARGINS)
            .map(|p| &p.value)
        {
            Some(PropValue::Margins(m)) => *m,
            _ => Margins::default(),
        };
        let bg_rect = Rect::new(
            rect.left - cm.left,
            rect.top - cm.top,
            rect.right + cm.right,
            rect.bottom + cm.bottom,
        );
        let drew_btn = c.scene.paint_atlas_nine(c.style, "DWMWindow", btn_part, state, bg_rect, btn_margins);
        if !drew_btn && state >= 2 {
            let bg = if id == "cap_close" {
                if state == 3 { Color::rgb(0xc4, 0x2b, 0x1c) } else { Color::rgb(0xe8, 0x11, 0x23) }
            } else if state == 3 {
                Color::rgb(0xd6, 0xd6, 0xd6)
            } else {
                Color::rgb(0xe8, 0xe8, 0xe8)
            };
            c.scene.canvas.fill_rect(rect, bg);
        }
        let widget = c.widget(id, Action::Press, label);
        c.draw_state("DWMWindow", glyph_part, state, rect, widget);
    }

    // Fill client area cleanly after caption buttons so positive bottom CONTENTMARGINS
    // cannot bleed into the client surface.
    let client_bg = sys_color(c.style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0));
    c.scene.canvas.fill_rect(client, client_bg);

    client
}
// --- controls scene ---------------------------------------------------------

const MENUS: [(&str, &[&str]); 4] = [
    ("文件", &["新建", "打开", "保存", "---", "退出"]),
    ("编辑", &["撤销", "重做", "---", "全选"]),
    ("查看", &["工具栏", "状态栏", "---", "主题列表"]),
    ("帮助", &["使用说明", "关于"]),
];

/// Full control sheet. Canvas 980×800.
pub fn controls_scene(style: &VisualStyle, ui: &UiState) -> Scene {
    controls_scene_with_cache(
        style,
        ui,
        std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
    )
}

pub fn controls_scene_with_cache(
    style: &VisualStyle,
    ui: &UiState,
    cache: crate::render::scene::ImageCache,
) -> Scene {
    let (cw, ch, win) = window_canvas_layout(ui, 920, 740);
    let mut c = Ctx::new_sized_with_cache(style, ui, cache, cw, ch);
    let client = window_chrome(&mut c, win, "控件预览 — 对照 Windows 控件行为", ui);

    // Menu bar.
    let menu = Rect::new(client.left, client.top, client.right, client.top + 26);
    draw_menu_bar(&mut c, menu, ui);

    // Toolbar.
    let toolbar = Rect::new(client.left, menu.bottom, client.right, menu.bottom + 34);
    c.draw("Toolbar", "Common Properties", "Common", toolbar, None);
    for (i, label) in ["B", "I", "U"].iter().enumerate() {
        let x = toolbar.left + 8 + i as i32 * 38;
        let id = format!("toolbar_{i}");
        let state = if ui.is_pressed(&id) { 3 } else if ui.is_hover(&id) { 2 } else { 1 };
        let widget = c.widget(&id, Action::Press, &format!("Toolbar.BUTTON · {label}"));
        c.draw_state("Toolbar", 1, state, Rect::new(x, toolbar.top + 3, x + 32, toolbar.bottom - 3), widget);
        c.text(
            Rect::new(x, toolbar.top + 7, x + 32, toolbar.bottom - 4),
            *label,
            TEXT,
            13,
            true,
            Align::Center,
        );
    }

    toolbar_extra(&mut c, ui, toolbar.left + 8 + 3 * 38 + 8, toolbar);
    let status = Rect::new(client.left, client.bottom - 26, client.right, client.bottom);
    let body = Rect::new(client.left + 16, toolbar.bottom + 12, client.right - 16, status.top - 12);

    let col = |i: i32| body.left + i * 208;
    let label_y = body.top;

    // Section: pushbuttons, radios, checkboxes, edits.
    c.section(col(0), label_y, "Pushbutton");
    push_button(&mut c, ui, "btn_standard", Rect::new(col(0), label_y + 18, col(0) + 180, label_y + 46), "标准按钮", 1);
    push_button(&mut c, ui, "btn_disabled", Rect::new(col(0), label_y + 52, col(0) + 180, label_y + 80), "禁用", 4);
    push_button(&mut c, ui, "btn_default", Rect::new(col(0), label_y + 86, col(0) + 180, label_y + 114), "默认按钮", 5);
    command_link(&mut c, ui, "command_link", Rect::new(col(0), label_y + 120, col(0) + 180, label_y + 166), "命令链接", "点击我查看命令链接");

    c.section(col(1), label_y, "Radiobutton");
    radio(&mut c, ui, "radio_unset", Rect::new(col(1), label_y + 18, col(1) + 18, label_y + 36), "未选中", false);
    radio(&mut c, ui, "radio_disabled", Rect::new(col(1), label_y + 44, col(1) + 18, label_y + 62), "未选中（禁用）", true);
    radio(&mut c, ui, "radio_set", Rect::new(col(1), label_y + 70, col(1) + 18, label_y + 88), "已选中", false);

    c.section(col(2), label_y, "Checkbox");
    let checks = [
        ("chk_unchecked", "未选中", false, false),
        ("chk_unchecked_disabled", "未选中（禁用）", false, true),
        ("chk_checked", "已选中", true, false),
        ("chk_checked_disabled", "已选中（禁用）", true, true),
        ("chk_tristate", "三态（混合）", false, false),
        ("chk_tristate_disabled", "三态（禁用）", false, true),
    ];
    for (i, (id, label, checked, disabled)) in checks.iter().enumerate() {
        let y = label_y + 18 + i as i32 * 26;
        checkbox(&mut c, ui, id, Rect::new(col(2), y, col(2) + 18, y + 18), label, *checked, *disabled, id.starts_with("chk_tristate"));
    }

    c.section(col(3), label_y, "Edit");
    edit(&mut c, ui, "edit_normal", Rect::new(col(3), label_y + 18, col(3) + 178, label_y + 44), "normal", false, false, false);
    edit(&mut c, ui, "edit_disabled", Rect::new(col(3), label_y + 50, col(3) + 178, label_y + 76), "disabled", true, false, false);
    edit(&mut c, ui, "edit_password", Rect::new(col(3), label_y + 82, col(3) + 178, label_y + 108), "••••••••", false, true, false);
    edit(&mut c, ui, "edit_readonly", Rect::new(col(3), label_y + 114, col(3) + 178, label_y + 140), "readonly", false, false, true);
    c.section(col(3), label_y + 148, "Combobox");
    combo(&mut c, ui, "combo_editable", Rect::new(col(3), label_y + 166, col(3) + 178, label_y + 192), true, false);
    combo(&mut c, ui, "combo_list", Rect::new(col(3), label_y + 198, col(3) + 178, label_y + 224), false, false);
    combo(&mut c, ui, "combo_simple", Rect::new(col(3), label_y + 230, col(3) + 178, label_y + 256), false, true);

    // Section: group box + spinner, link, progress bars, listbox, listview.
    let row2 = label_y + 270;
    c.draw("Button", "GROUPBOX", "NORMAL", Rect::new(col(0), row2, col(0) + 180, row2 + 78), None);
    c.text(Rect::new(col(0), row2, col(0) + 180, row2 + 16), "分组框", TEXT, 12, false, Align::Center);
    c.text(Rect::new(col(0) + 10, row2 + 24, col(0) + 70, row2 + 40), "Spinner:", TEXT, 12, false, Align::Left);
    let spin_rect = Rect::new(col(0) + 76, row2 + 22, col(0) + 158, row2 + 46);
    edit(&mut c, ui, "spin_edit", spin_rect, &ui.spin_value("spin").to_string(), false, false, false);
    spin_buttons(&mut c, ui, "spin", Rect::new(col(0) + 158, row2 + 22, col(0) + 174, row2 + 46));

    c.section(col(0), row2 + 90, "Link");
    link(&mut c, "example.com", Rect::new(col(0), row2 + 108, col(0) + 180, row2 + 126));
    c.section(col(1), row2, "Progressbar");
    progress(&mut c, ui, "prog_normal", Rect::new(col(1), row2 + 18, col(1) + 150, row2 + 38), 0.7, 1, "Normal");
    progress(&mut c, ui, "prog_error", Rect::new(col(1), row2 + 46, col(1) + 150, row2 + 66), 0.5, 2, "Error");
    progress(&mut c, ui, "prog_paused", Rect::new(col(1), row2 + 74, col(1) + 150, row2 + 94), 0.3, 3, "Paused");
    progress(&mut c, ui, "prog_marquee", Rect::new(col(1), row2 + 102, col(1) + 150, row2 + 122), 0.0, 0, "Marquee");

    c.section(col(2), row2, "Listbox");
    listbox(&mut c, ui, "listbox", Rect::new(col(2), row2 + 18, col(2) + 178, row2 + 158));

    c.section(col(3), row2, "ListView");
    list_view(&mut c, ui, "listview", Rect::new(col(3), row2 + 18, col(3) + 178, row2 + 158));

    // Section: treeview, trackbar, scrollbars, tabs.
    let row3 = row2 + 176;
    c.section(col(0), row3, "TreeView");
    tree_view(&mut c, ui, "treeview", Rect::new(col(0), row3 + 18, col(0) + 178, row3 + 158));

    c.section(col(1), row3, "TrackBar");
    trackbar(&mut c, ui, "trackbar", Rect::new(col(1), row3 + 24, col(1) + 170, row3 + 54));
    c.section(col(1), row3 + 80, "ScrollBar");
    scrollbar(&mut c, ui, "scrollbar_h", Rect::new(col(1), row3 + 98, col(1) + 170, row3 + 115), true);
    scrollbar(&mut c, ui, "scrollbar_v", Rect::new(col(1) + 184, row3 + 18, col(1) + 201, row3 + 148), false);

    c.section(col(2), row3, "Tab");
    tabs(&mut c, ui, "tabs", Rect::new(col(2), row3 + 18, col(2) + 370, row3 + 158));

    // Status bar last so it covers the content edge.
    let hover_text = ui
        .hover()
        .and_then(|id| c.labels.get(id).cloned())
        .unwrap_or_else(|| "就绪 — 悬停高亮，点击按 Windows 逻辑操作，按 E 检查元素".to_string());
    c.draw("Status", "PANE", "Common", status, None);
    // Size grip in the bottom-right corner (Status part 3).
    if c.style
        .class_by_name("Status")
        .map(|class| class.parts.contains_key(&3))
        .unwrap_or(false)
    {
        let grip = Rect::new(status.right - 16, status.bottom - 16, status.right, status.bottom);
        c.draw_state_keyed("Status", 3, 1, grip, None);
    }
    c.text(
        Rect::new(status.left + 10, status.top + 5, status.right - 22, status.bottom - 3),
        hover_text,
        TEXT,
        12,
        false,
        Align::Left,
    );

    // Combo drop-downs and menus are overlays drawn last.
    draw_combo_popup(&mut c, ui);
    draw_menu_popup(&mut c, ui, menu);

    c.scene
}

fn push_button(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, label: &str, base: i32) {
    let state = if base == 4 {
        4
    } else if ui.is_pressed(id) {
        3
    } else if ui.is_hover(id) {
        2
    } else {
        base
    };
    let widget = c.widget(id, Action::Press, &format!("Button.PUSHBUTTON · {label}"));
    c.draw_state("Button", 1, state, rect, widget);
    let color = if base == 4 {
        DISABLED_TEXT
    } else {
        c.text_color("Button", 1, state)
    };
    c.text(
        Rect::new(rect.left + 4, rect.top + 5, rect.right - 4, rect.bottom - 3),
        label,
        color,
        13,
        false,
        Align::Center,
    );
}

fn command_link(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, title: &str, note: &str) {
    let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
    let widget = c.widget(id, Action::Press, "Button.COMMANDLINK");
    c.draw_state("Button", 6, state, rect, widget);
    c.text(
        Rect::new(rect.left + 10, rect.top + 5, rect.right - 34, rect.top + 21),
        title,
        TEXT,
        12,
        true,
        Align::Left,
    );
    c.text(
        Rect::new(rect.left + 10, rect.top + 21, rect.right - 34, rect.bottom - 4),
        note,
        MUTED,
        10,
        false,
        Align::Left,
    );
}

fn radio(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, label: &str, disabled: bool) {
    let checked = ui.radio_selected("radios", id);
    let state = if disabled {
        if checked { 8 } else { 4 }
    } else if checked {
        if ui.is_pressed(id) { 7 } else if ui.is_hover(id) { 6 } else { 5 }
    } else if ui.is_pressed(id) {
        3
    } else if ui.is_hover(id) {
        2
    } else {
        1
    };
    let widget = if disabled {
        None
    } else {
        c.widget(id, Action::Radio { group: "radios".into() }, &format!("Button.RADIOBUTTON · {label}"))
    };
    c.draw_state("Button", 2, state, rect, widget);
    c.text(
        Rect::new(rect.right + 6, rect.top + 1, rect.right + 160, rect.bottom + 1),
        label,
        if disabled { DISABLED_TEXT } else { TEXT },
        12,
        false,
        Align::Left,
    );
}

fn checkbox(
    c: &mut Ctx,
    ui: &UiState,
    id: &str,
    rect: Rect,
    label: &str,
    _checked_default: bool,
    disabled: bool,
    tri: bool,
) {
    let checked = if tri {
        ui.tri_state(id) == 1
    } else {
        ui.is_checked(id)
    };
    let mixed = tri && ui.tri_state(id) == 2;
    let state = if disabled {
        if mixed { 12 } else if checked { 8 } else { 4 }
    } else if mixed {
        if ui.is_pressed(id) { 11 } else if ui.is_hover(id) { 10 } else { 9 }
    } else if checked {
        if ui.is_pressed(id) { 7 } else if ui.is_hover(id) { 6 } else { 5 }
    } else if ui.is_pressed(id) {
        3
    } else if ui.is_hover(id) {
        2
    } else {
        1
    };
    let action = if tri { Action::ToggleTri } else { Action::Toggle };
    let widget = if disabled {
        None
    } else {
        c.widget(id, action, &format!("Button.CHECKBOX · {label}"))
    };
    c.draw_state("Button", 3, state, rect, widget);
    c.text(
        Rect::new(rect.right + 6, rect.top + 1, rect.right + 160, rect.bottom + 1),
        label,
        if disabled { DISABLED_TEXT } else { TEXT },
        12,
        false,
        Align::Left,
    );
}

fn edit(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, text: &str, disabled: bool, password: bool, readonly: bool) {
    let focused = !disabled && !readonly && ui.edit_is_focused(id);
    let bg_state = if disabled { 3 } else if readonly { 5 } else if focused { 4 } else { 1 };
    let border_state = if disabled { 4 } else if focused { 3 } else { 1 };
    let base_bg = if disabled || readonly {
        sys_color(c.style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0))
    } else {
        sys_color(c.style, crate::render::scene::ids::WINDOW, Color::WHITE)
    };
    c.scene.canvas.fill_rect(rect, base_bg);
    c.draw_state("Edit", 3, bg_state, rect, None);
    let widget = if disabled {
        None
    } else {
        c.widget(id, Action::Focus, "Edit.EDITTEXT")
    };
    c.draw_state("Edit", 6, border_state, rect, widget);
    let display = if password { "••••••••" } else { text };
    let txt_col = if disabled {
        c.disabled_color()
    } else {
        c.text_color("Edit", 1, border_state)
    };
    c.text(
        Rect::new(rect.left + 6, rect.top + 5, rect.right - 6, rect.bottom - 3),
        display,
        txt_col,
        12,
        false,
        Align::Left,
    );
    if focused {
        let caret_x = rect.left + 8 + (display.chars().count() as i32 * 7).min(rect.width() - 14);
        c.scene.canvas.fill_rect(Rect::new(caret_x, rect.top + 5, caret_x + 1, rect.bottom - 5), txt_col);
    }
}

const COMBO_ITEMS: [&str; 3] = ["项目一", "项目二", "项目三"];

fn combo(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, editable: bool, disabled: bool) {
    c.combo_rects.insert(id.to_string(), rect);
    let arrow_hot = !disabled && ui.is_hover(&format!("{id}_arrow"));
    let arrow_pressed = !disabled && ui.is_pressed(&format!("{id}_arrow"));
    let arrow_state = if disabled { 4 } else if arrow_pressed { 3 } else if arrow_hot { 2 } else { 1 };

    if editable {
        let focus = !disabled && ui.edit_is_focused(id);
        let bg = if disabled {
            sys_color(c.style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0))
        } else {
            sys_color(c.style, crate::render::scene::ids::WINDOW, Color::WHITE)
        };
        c.scene.canvas.fill_rect(rect, bg);
        let edit_widget = if disabled { None } else { c.widget(id, Action::Focus, "ComboBox · 可编辑") };
        let cb_state = if disabled { 4 } else if focus { 3 } else if ui.is_hover(id) { 2 } else { 1 };
        if !c.draw_state("Combobox", 4, cb_state, rect, edit_widget.clone()) {
            c.draw_state("Edit", 6, if focus { 3 } else { 1 }, rect, edit_widget);
        }
        let arrow = Rect::new(rect.right - 20, rect.top + 1, rect.right - 1, rect.bottom - 1);
        let widget = if disabled {
            None
        } else {
            c.widget(&format!("{id}_arrow"), Action::ComboToggle, "Combobox.DROPDOWNBUTTONRIGHT")
        };
        if !c.draw_state("Combobox", 6, arrow_state, arrow, widget.clone()) {
            let drew = c.draw_state("Combobox", 1, arrow_state, arrow, widget);
            c.glyph_fallback("Combobox", 1, arrow_state, arrow, 1, drew);
        }
    } else {
        let state = if disabled { 4 } else if arrow_pressed { 3 } else if ui.is_hover(id) || arrow_hot { 2 } else { 1 };
        let widget = if disabled {
            None
        } else {
            c.widget(id, Action::ComboToggle, "ComboBox · 列表")
        };
        c.draw_state("Combobox", 5, state, rect, widget);
        let arrow = Rect::new(rect.right - 20, rect.top + 1, rect.right - 1, rect.bottom - 1);
        if !c.draw_state("Combobox", 6, arrow_state, arrow, None)
            && !c.scene.draw_glyph_only(c.style, "Combobox", 1, arrow_state, arrow)
        {
            chevron(c, arrow, 1, if disabled { DISABLED_TEXT } else { Color::rgb(0x44, 0x44, 0x44) });
        }
    }

    let value = ui.combo_value(id).min(COMBO_ITEMS.len() - 1);
    c.text(
        Rect::new(rect.left + 7, rect.top + 5, rect.right - 24, rect.bottom - 3),
        COMBO_ITEMS[value],
        if disabled { DISABLED_TEXT } else { TEXT },
        12,
        false,
        Align::Left,
    );
}

fn draw_combo_popup(c: &mut Ctx, ui: &UiState) {
    for id in ["combo_editable", "combo_list", "combo_simple"] {
        if !ui.combo_is_open(id) {
            continue;
        }
        let Some(base) = c.combo_rects.get(id).copied() else {
            continue;
        };
        let rect = Rect::new(base.left, base.bottom + 2, base.right, base.bottom + 2 + 24 * 3 + 4);
        c.occlude_texts(rect);
        for i in 1..=3 {
            c.scene.canvas.fill_rect_alpha(
                Rect::new(rect.left - i + 1, rect.top + 1, rect.right + i + 1, rect.bottom + i + 2),
                Color::rgb(0x00, 0x00, 0x00),
                (20 - i * 5).max(4) as u8,
            );
        }
        let popup_bg = sys_color(c.style, crate::render::scene::ids::WINDOW, Color::rgb(0xfa, 0xfa, 0xfa));
        c.scene.canvas.fill_rect(rect, popup_bg);
        c.draw("Menu", "POPUPBACKGROUND", "Common", rect, None);
        c.draw("Menu", "POPUPBORDERS", "Common", rect, None);
        for (i, item) in COMBO_ITEMS.iter().enumerate() {
            let item_rect = Rect::new(rect.left + 2, rect.top + 2 + i as i32 * 24, rect.right - 2, rect.top + 2 + i as i32 * 24 + 24);
            let hot = ui.is_hover(&format!("{id}_item_{i}"));
            let widget = c.widget(&format!("{id}_item_{i}"), Action::ComboSelect { index: i }, &format!("Combobox.DROPDOWNITEM · {item}"));
            c.draw_state("Combobox", 9, if hot { 2 } else { 1 }, item_rect, widget);
            c.text(
                Rect::new(item_rect.left + 8, item_rect.top + 4, item_rect.right - 4, item_rect.bottom - 2),
                *item,
                TEXT,
                12,
                false,
                Align::Left,
            );
        }
    }
}

fn spin_buttons(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let half = rect.height() / 2;
    let up = Rect::new(rect.left, rect.top, rect.right, rect.top + half);
    let down = Rect::new(rect.left, rect.top + half, rect.right, rect.bottom);
    let up_id = format!("{id}_up");
    let down_id = format!("{id}_down");
    let up_state = if ui.is_pressed(&up_id) { 3 } else if ui.is_hover(&up_id) { 2 } else { 1 };
    let down_state = if ui.is_pressed(&down_id) { 3 } else if ui.is_hover(&down_id) { 2 } else { 1 };
    let up_widget = c.widget(&up_id, Action::Spin { delta: 1 }, "Spin.UP");
    let down_widget = c.widget(&down_id, Action::Spin { delta: -1 }, "Spin.DOWN");
    let drew_up = c.draw_state("Spin", 1, up_state, up, up_widget);
    let drew_dn = c.draw_state("Spin", 2, down_state, down, down_widget);
    c.glyph_fallback("Spin", 1, up_state, up, 0, drew_up);
    c.glyph_fallback("Spin", 2, down_state, down, 1, drew_dn);
}

fn link(c: &mut Ctx, text: &str, rect: Rect) {
    c.text(rect, text, LINK, 12, false, Align::Left);
    let y = rect.bottom - 2;
    c.scene.canvas.fill_rect(Rect::new(rect.left, y, rect.left + text.len() as i32 * 7, y + 1), LINK);
}

fn progress(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, value: f32, state: i32, label: &str) {
    let _ = ui;
    let widget = c.widget(id, Action::Press, &format!("Progress.BAR · {label}"));
    c.draw_state("Progress", 1, 0, rect, widget);
    if state == 0 {
        // Marquee: Windows draws Progress.CHUNK (part 3) as a solid moving block,
        // with optional PULSEOVERLAY (part 7) shimmer on top.
        let inner_w = (rect.width() - 4).max(1);
        let block_w = ((inner_w as f32 * 0.52) as i32).clamp(24, inner_w);
        let offset = ((inner_w - block_w) as f32 * 0.42) as i32;
        let block = Rect::new(rect.left + 2 + offset, rect.top + 2, rect.left + 2 + offset + block_w, rect.bottom - 2);
        if !c.draw_state("Progress", 3, 0, block, None) {
            c.draw_state("Progress", 5, 1, block, None);
        }
        c.draw_state("Progress", 7, 0, block, None);
    } else {
        let width = ((rect.width() - 4) as f32 * value) as i32;
        c.draw_state("Progress", 5, state, Rect::new(rect.left + 2, rect.top + 2, rect.left + 2 + width, rect.bottom - 2), None);
    }
    c.text(
        Rect::new(rect.right + 6, rect.top + 1, rect.right + 52, rect.bottom - 2),
        label,
        MUTED,
        10,
        false,
        Align::Left,
    );
}

const LISTBOX_ITEMS: [&str; 5] = ["项目一", "项目二", "项目三", "项目四", "项目五"];

/// Windows selection colours. `.msstyles` stores these as 1×N flat colour
/// strips (the `ITEM` parts), which cannot be drawn as an image; they are used
/// as colours instead, and the strip itself stays inspectable via its region.
fn sys_color(style: &VisualStyle, prop_id: i32, fallback: Color) -> Color {
    match style.effective_prop_map("sysmetrics", 0, 0).get(&prop_id).map(|p| &p.value) {
        Some(PropValue::Color(c)) => *c,
        _ => fallback,
    }
}

fn blend_with_white(c: Color, weight: u32) -> Color {
    let inv = 255u32.saturating_sub(weight);
    Color::rgb(
        ((c.r as u32 * weight + 255 * inv) / 255) as u8,
        ((c.g as u32 * weight + 255 * inv) / 255) as u8,
        ((c.b as u32 * weight + 255 * inv) / 255) as u8,
    )
}

fn theme_select_colors(style: &VisualStyle) -> (Color, Color, Color) {
    let hi = sys_color(style, crate::render::scene::ids::HIGHLIGHT, Color::rgb(0x00, 0x78, 0xd7));
    (blend_with_white(hi, 64), blend_with_white(hi, 128), blend_with_white(hi, 34))
}

fn listbox(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let (select_bg, select_border, hot_bg) = theme_select_colors(c.style);
    c.scene.canvas.fill_rect(rect, sys_color(c.style, crate::render::scene::ids::WINDOW, Color::WHITE));
    c.draw_state("Listbox", 0, 0, rect, None);
    let selected = ui.list_selected(id);
    for (i, item) in LISTBOX_ITEMS.iter().enumerate() {
        let row = Rect::new(rect.left + 2, rect.top + 2 + i as i32 * 24, rect.right - 2, rect.top + 2 + i as i32 * 24 + 24);
        let hot = ui.is_hover(&format!("{id}_{i}"));
        let is_sel = selected == Some(i);
        let state = match (hot, is_sel) {
            (true, true) => 2,
            (false, true) => 3,
            (true, false) => 1,
            (false, false) => 0,
        };
        let widget = c.widget(&format!("{id}_{i}"), Action::ListSelect { index: i }, &format!("Listbox.ITEM · {item}"));
        let drew = if is_sel || hot {
            c.draw_state("Listbox", 5, state, row, widget.clone())
        } else {
            false
        };
        if !drew {
            if is_sel {
                c.scene.canvas.fill_rect(row, select_bg);
                c.scene.canvas.stroke_rect(row, select_border, 1);
            } else if hot {
                c.scene.canvas.fill_rect(row, hot_bg);
            }
            c.hit("Listbox", 5, state, row, widget);
        }
        let col = c.text_color("Listbox", 5, state);
        c.text(
            Rect::new(row.left + 6, row.top + 4, row.right - 4, row.bottom - 2),
            *item,
            col,
            12,
            false,
            Align::Left,
        );
    }
}

fn list_view(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let (select_bg, select_border, hot_bg) = theme_select_colors(c.style);
    c.scene.canvas.fill_rect(rect, sys_color(c.style, crate::render::scene::ids::WINDOW, Color::WHITE));
    c.draw_state("ListView", 0, 0, rect, None);
    let header_h = 26;
    let columns = [("名称", 0, 70), ("类型", 70, 48), ("大小", 118, 58)];
    let hdr_col = c.text_color("Header", 1, 1);
    for (name, x, w) in columns {
        let header = Rect::new(rect.left + x, rect.top, rect.left + x + w, rect.top + header_h);
        c.draw_state("Header", 1, 1, header, None);
        if x == 0 && c.style.class_by_name("Header").map(|cl| cl.parts.contains_key(&4)).unwrap_or(false) {
            let arrow = Rect::new(header.right - 10, header.top + 8, header.right - 2, header.top + 18);
            let drew_arrow = c.draw_state("Header", 4, 1, arrow, None);
            c.glyph_fallback("Header", 4, 1, arrow, 1, drew_arrow);
        }
        c.text(
            Rect::new(header.left + 6, header.top + 4, header.right - 4, header.bottom - 2),
            name,
            hdr_col,
            11,
            false,
            Align::Left,
        );
    }
    let lv_class = if c.style.class_by_name("Explorer::ListView").is_some() {
        "Explorer::ListView"
    } else if c.style.class_by_name("ItemsView::ListView").is_some() {
        "ItemsView::ListView"
    } else {
        "ListView"
    };
    let rows = [("文件一", "文本", "12 KB"), ("文件二", "图片", "240 KB"), ("文件三", "程序", "1.2 MB")];
    let selected = ui.list_selected(id);
    let muted = c.muted_color();
    for (i, row) in rows.iter().enumerate() {
        let (name, kind, size) = *row;
        let y = rect.top + header_h + i as i32 * 24;
        let row_rect = Rect::new(rect.left, y, rect.right, y + 24);
        let hot = ui.is_hover(&format!("{id}_{i}"));
        let is_sel = selected == Some(i);
        let state = match (hot, is_sel) {
            (true, true) => 6,
            (false, true) => 3,
            (true, false) => 2,
            (false, false) => 1,
        };
        let widget = c.widget(&format!("{id}_{i}"), Action::ListSelect { index: i }, &format!("{lv_class}.LISTITEM · {name}"));
        let drew = if is_sel || hot {
            c.draw_state(lv_class, 1, state, row_rect, widget.clone())
        } else {
            false
        };
        if !drew {
            if is_sel {
                c.scene.canvas.fill_rect(row_rect, select_bg);
                c.scene.canvas.stroke_rect(row_rect, select_border, 1);
            } else if hot {
                c.scene.canvas.fill_rect(row_rect, hot_bg);
            }
            c.hit(lv_class, 1, state, row_rect, widget);
        }
        let col = c.text_color(lv_class, 1, state);
        c.text(Rect::new(row_rect.left + 6, y + 4, row_rect.left + 66, y + 22), name, col, 11, false, Align::Left);
        c.text(Rect::new(row_rect.left + 74, y + 4, row_rect.left + 116, y + 22), kind, muted, 11, false, Align::Left);
        c.text(Rect::new(row_rect.left + 120, y + 4, row_rect.right - 5, y + 22), size, muted, 11, false, Align::Right);
    }
}

/// (node index, depth, label, has children)
const TREE_NODES: [(usize, i32, &str, bool); 5] = [
    (0, 0, "根节点一", true),
    (1, 1, "子项 1", false),
    (2, 1, "子项 2", true),
    (3, 2, "孙项 1", false),
    (4, 0, "根节点二", true),
];

fn tree_view(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let (select_bg, select_border, hot_bg) = theme_select_colors(c.style);
    c.scene.canvas.fill_rect(rect, sys_color(c.style, crate::render::scene::ids::WINDOW, Color::WHITE));
    c.draw_state("TreeView", 0, 0, rect, None);
    let tv_class = if c.style.class_by_name("Explorer::TreeView").is_some() {
        "Explorer::TreeView"
    } else {
        "TreeView"
    };
    let mut y = rect.top + 4;
    for (node, depth, label, has_children) in TREE_NODES {
        if depth > 0 && !ui.tree_is_expanded(0) {
            continue;
        }
        if depth > 1 && !ui.tree_is_expanded(2) {
            continue;
        }
        let row = Rect::new(rect.left + 2, y, rect.right - 2, y + 20);
        let selected = ui.tree_selected(&format!("{id}_{node}"));
        let hot = ui.is_hover(&format!("{id}_{node}"));
        let row_state = match (hot, selected) {
            (true, true) => 6,
            (false, true) => 3,
            (true, false) => 2,
            (false, false) => 1,
        };
        let widget = c.widget(&format!("{id}_{node}"), Action::TreeSelect { node }, &format!("{tv_class}.TREEITEM · {label}"));
        let drew = if selected || hot {
            c.draw_state(tv_class, 1, row_state, row, widget.clone())
        } else {
            false
        };
        if !drew {
            if selected {
                c.scene.canvas.fill_rect(row, select_bg);
                c.scene.canvas.stroke_rect(row, select_border, 1);
            } else if hot {
                c.scene.canvas.fill_rect(row, hot_bg);
            }
            c.hit(tv_class, 1, row_state, row, widget);
        }

        if has_children {
            let expanded = ui.tree_is_expanded(node);
            let glyph_id = format!("{id}_glyph_{node}");
            let glyph_rect = Rect::new(rect.left + 6 + depth * 16, y + 3, rect.left + 22 + depth * 16, y + 17);
            let glyph_hot = ui.is_hover(&glyph_id);
            let glyph_widget = c.widget(&glyph_id, Action::TreeExpand { node }, "TreeView.GLYPH");
            c.draw_state(tv_class, if glyph_hot { 4 } else { 2 }, if expanded { 2 } else { 1 }, glyph_rect, glyph_widget);
        }
        let col = c.text_color(tv_class, 1, row_state);
        c.text(
            Rect::new(rect.left + 24 + depth * 16, y + 3, rect.right - 4, y + 18),
            label,
            col,
            12,
            false,
            Align::Left,
        );
        y += 20;
    }
}

fn trackbar(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let value = ui.track_value(id);
    // Draw TrackBar.TRACK centered at a realistic 4px height.
    let track_h = 4.min(rect.height().max(1));
    let cy = rect.top + rect.height() / 2 - 2;
    let track_y = cy - track_h / 2;
    let track_rect = Rect::new(rect.left + 6, track_y, rect.right - 6, track_y + track_h);
    c.draw_state("TrackBar", 1, 1, track_rect, None);

    // Prefer THUMBBOTTOM (part 4, downward pentagon with ticks) like Windows Control Preview,
    // falling back to THUMB (part 3).
    let thumb_part = if c.scene.image_slice_size(c.style, "TrackBar", 4, 1).is_some() { 4 } else { 3 };
    let (tw, th) = c
        .scene
        .image_slice_size(c.style, "TrackBar", thumb_part, 1)
        .map(|(nw, nh)| (nw.clamp(9, 22), nh.clamp(14, 22)))
        .unwrap_or((11, 19));
    let pad = (tw / 2).max(8);
    let travel = (rect.width() - pad * 2).max(1);

    // Draw TICS (part 9) below the track.
    let tic_color = match c
        .style
        .effective_prop_map("TrackBar", 9, 1)
        .get(&crate::render::scene::ids::COLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(col)) => *col,
        _ => Color::rgb(0xc4, 0xc4, 0xc4),
    };
    let tic_top = cy + th / 2 + 2;
    for i in 0..=8 {
        let tx = rect.left + pad + (travel * i) / 8;
        c.scene.canvas.fill_rect(Rect::new(tx, tic_top, tx + 1, tic_top + 3), tic_color);
    }

    let x = rect.left + pad + (travel as f32 * value).round() as i32;
    let thumb = Rect::new(x - tw / 2, cy - th / 2, x - tw / 2 + tw, cy - th / 2 + th);
    let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
    let label = if thumb_part == 4 { "TrackBar.THUMBBOTTOM" } else { "TrackBar.THUMB" };
    let widget = c.widget(id, Action::TrackSet { left: rect.left + pad, travel }, label);
    c.draw_state("TrackBar", thumb_part, state, thumb, widget);
    c.text(
        Rect::new(rect.left, rect.bottom + 2, rect.right, rect.bottom + 18),
        format!("{}%", (value * 100.0).round() as i32),
        MUTED,
        11,
        false,
        Align::Center,
    );
}

fn scrollbar(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, horizontal: bool) {
    let arrow = if horizontal { rect.height().max(1) } else { rect.width().max(1) };
    let thumb_id = format!("{id}_thumb");

    if horizontal {
        let left = Rect::new(rect.left, rect.top, rect.left + arrow, rect.bottom);
        let right = Rect::new(rect.right - arrow, rect.top, rect.right, rect.bottom);
        let track = Rect::new(left.right, rect.top, right.left, rect.bottom);
        let track_len = track.width().max(1);
        let thumb_len = ((track_len as f32 * 0.30) as i32).clamp(arrow.min(track_len), track_len);
        let travel = (track_len - thumb_len).max(0);
        let value = ui.scroll_value(id);
        let thumb_x = track.left + (travel as f32 * value).round() as i32;
        let thumb = Rect::new(thumb_x, rect.top, thumb_x + thumb_len, rect.bottom);

        // Track halves: UPPERTRACKHORZ = left of the thumb, LOWERTRACKHORZ = right.
        let page_back = format!("{id}_page_up");
        let page_fwd = format!("{id}_page_down");
        // Paint continuous track underneath the thumb so rounded/padded pill thumbs never leave blank gaps.
        c.draw_track(4, 1, track, None, true);
        let back = Rect::new(track.left, track.top, thumb.left, track.bottom);
        let fwd = Rect::new(thumb.right, track.top, track.right, track.bottom);
        let back_widget = c.widget(&page_back, Action::ScrollPage { delta: -1 }, "ScrollBar.UPPERTRACKHORZ · 上一页");
        let fwd_widget = c.widget(&page_fwd, Action::ScrollPage { delta: 1 }, "ScrollBar.LOWERTRACKHORZ · 下一页");
        c.draw_track(5, track_state(ui, &page_back), back, back_widget, true);
        c.draw_track(4, track_state(ui, &page_fwd), fwd, fwd_widget, true);

        let t_state = if ui.is_pressed(&thumb_id) { 3 } else if ui.is_hover(&thumb_id) { 2 } else { 1 };
        let t_widget = c.widget(&thumb_id, Action::ScrollThumb { horizontal: true, travel }, "ScrollBar.THUMBBTNHORZ");
        c.draw_state_sizing("ScrollBar", 2, t_state, thumb, t_widget, 1);

        let a_widget = c.widget(&format!("{id}_line_up"), Action::ScrollLine { delta: -1 }, "ScrollBar.ARROWBTN · LEFT");
        draw_arrow(c, 9, left, a_widget, 2);
        let b_widget = c.widget(&format!("{id}_line_down"), Action::ScrollLine { delta: 1 }, "ScrollBar.ARROWBTN · RIGHT");
        draw_arrow(c, 13, right, b_widget, 3);
    } else {
        let top = Rect::new(rect.left, rect.top, rect.right, rect.top + arrow);
        let bottom = Rect::new(rect.left, rect.bottom - arrow, rect.right, rect.bottom);
        let track = Rect::new(rect.left, top.bottom, rect.right, bottom.top);
        let track_len = track.height().max(1);
        let thumb_len = ((track_len as f32 * 0.30) as i32).clamp(arrow.min(track_len), track_len);
        let travel = (track_len - thumb_len).max(0);
        let value = ui.scroll_value(id);
        let thumb_y = track.top + (travel as f32 * value).round() as i32;
        let thumb = Rect::new(rect.left, thumb_y, rect.right, thumb_y + thumb_len);

        // Track halves: UPPERTRACKVERT = above the thumb, LOWERTRACKVERT = below.
        let page_back = format!("{id}_page_up");
        let page_fwd = format!("{id}_page_down");
        // Paint continuous track underneath the thumb so rounded/padded pill thumbs never leave blank gaps.
        c.draw_track(6, 1, track, None, false);
        let back = Rect::new(track.left, track.top, track.right, thumb.top);
        let fwd = Rect::new(track.left, thumb.bottom, track.right, track.bottom);
        let back_widget = c.widget(&page_back, Action::ScrollPage { delta: -1 }, "ScrollBar.UPPERTRACKVERT · 上一页");
        let fwd_widget = c.widget(&page_fwd, Action::ScrollPage { delta: 1 }, "ScrollBar.LOWERTRACKVERT · 下一页");
        c.draw_track(7, track_state(ui, &page_back), back, back_widget, false);
        c.draw_track(6, track_state(ui, &page_fwd), fwd, fwd_widget, false);

        let t_state = if ui.is_pressed(&thumb_id) { 3 } else if ui.is_hover(&thumb_id) { 2 } else { 1 };
        let t_widget = c.widget(&thumb_id, Action::ScrollThumb { horizontal: false, travel }, "ScrollBar.THUMBBTNVERT");
        c.draw_state_sizing("ScrollBar", 3, t_state, thumb, t_widget, 1);

        let a_widget = c.widget(&format!("{id}_line_up"), Action::ScrollLine { delta: -1 }, "ScrollBar.ARROWBTN · UP");
        draw_arrow(c, 1, top, a_widget, 0);
        let b_widget = c.widget(&format!("{id}_line_down"), Action::ScrollLine { delta: 1 }, "ScrollBar.ARROWBTN · DOWN");
        draw_arrow(c, 5, bottom, b_widget, 1);
    }
}

fn track_state(ui: &UiState, id: &str) -> i32 {
    if ui.is_pressed(id) {
        3
    } else if ui.is_hover(id) {
        2
    } else {
        1
    }
}

/// Draws a scrollbar arrow button following `uxtheme.dll` (`TRANSPARENT` + `GLYPHTYPE`).
fn draw_arrow(c: &mut Ctx, base_state: i32, rect: Rect, widget: Option<Widget>, dir: i32) {
    let Some(widget) = widget else {
        return;
    };
    let state = if c.ui.is_pressed(&widget.id) {
        base_state + 2
    } else if c.ui.is_hover(&widget.id) {
        base_state + 1
    } else {
        base_state
    };
    let transparent = matches!(
        c.style
            .effective_prop_map("ScrollBar", 1, state)
            .get(&crate::render::scene::ids::TRANSPARENT)
            .map(|p| &p.value),
        Some(PropValue::Bool(true))
    );
    let drew = if transparent {
        c.draw_state_keyed("ScrollBar", 1, state, rect, Some(widget))
    } else {
        c.draw_state("ScrollBar", 1, state, rect, Some(widget))
    };
    c.glyph_fallback("ScrollBar", 1, state, rect, dir, drew);
}

impl Ctx<'_> {
    /// Authentic `uxtheme.dll` glyph resolution:
    /// - `GLYPHTYPE == 1` (`IMAGEGLYPH`): already drawn by `draw_image` / `draw_part_keyed`
    ///   from `GLYPHIMAGEFILE` or DPI `IMAGEFILE1..3`.
    /// - `GLYPHTYPE == 2` (`FONTGLYPH`): Windows renders a Marlett/Segoe font glyph in
    ///   `GLYPHTEXTCOLOR` / `TEXTCOLOR`; draw a vector chevron in that exact color.
    /// - Otherwise: only draw a fallback chevron if the theme drew nothing at all.
    fn glyph_fallback(&mut self, class: &str, part_id: i32, state_id: i32, rect: Rect, dir: i32, drew: bool) {
        let map = self.style.effective_prop_map(class, part_id, state_id);
        let glyph_type = match map.get(&crate::render::scene::ids::GLYPHTYPE).map(|p| &p.value) {
            Some(PropValue::Enum(v)) => *v,
            _ => 0,
        };
        if drew && glyph_type != 2 {
            return;
        }
        let color = match map
            .get(&crate::render::scene::ids::GLYPHTEXTCOLOR)
            .or_else(|| map.get(&crate::render::scene::ids::TEXTCOLOR))
            .map(|p| &p.value)
        {
            Some(PropValue::Color(c)) => *c,
            _ => sys_color(self.style, crate::render::scene::ids::BTNTEXT, Color::rgb(0x55, 0x55, 0x55)),
        };
        chevron(self, rect, dir, color);
    }
}
fn caption_glyph(c: &mut Ctx, kind: i32, rect: Rect, color: Color) {
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let size = (rect.width().min(rect.height()) / 4).clamp(3, 5);
    match kind {
        0 => line(c, cx - size, cy + 1, cx + size, cy + 1, color, 2),
        1 => {
            let box_rect = Rect::new(cx - size, cy - size, cx + size, cy + size);
            c.scene.canvas.stroke_rect(box_rect, color, 1);
        }
        _ => {
            line(c, cx - size, cy - size, cx + size, cy + size, color, 2);
            line(c, cx + size, cy - size, cx - size, cy + size, color, 2);
        }
    }
}
fn chevron(c: &mut Ctx, rect: Rect, dir: i32, color: Color) {
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let size = (rect.width().min(rect.height()) / 5).clamp(2, 4);
    // Symmetrical crisp 1px-stepped V-chevron (no lopsided 2x2 block offset)
    for i in 0..=size {
        let (p1, p2) = match dir {
            // Up
            0 => ((cx - i, cy - size / 2 + i), (cx + i, cy - size / 2 + i)),
            // Down
            1 => ((cx - i, cy + size / 2 - i), (cx + i, cy + size / 2 - i)),
            // Left
            2 => ((cx - size / 2 + i, cy - i), (cx - size / 2 + i, cy + i)),
            // Right
            _ => ((cx + size / 2 - i, cy - i), (cx + size / 2 - i, cy + i)),
        };
        c.scene.canvas.fill_rect(Rect::new(p1.0, p1.1, p1.0 + 1, p1.1 + 1), color);
        c.scene.canvas.fill_rect(Rect::new(p2.0, p2.1, p2.0 + 1, p2.1 + 1), color);
        // Subtle 1px vertical/horizontal reinforcement for crisp readability without asymmetry
        match dir {
            0 => {
                c.scene.canvas.fill_rect(Rect::new(p1.0, p1.1 + 1, p1.0 + 1, p1.1 + 2), color);
                c.scene.canvas.fill_rect(Rect::new(p2.0, p2.1 + 1, p2.0 + 1, p2.1 + 2), color);
            }
            1 => {
                c.scene.canvas.fill_rect(Rect::new(p1.0, p1.1 - 1, p1.0 + 1, p1.1), color);
                c.scene.canvas.fill_rect(Rect::new(p2.0, p2.1 - 1, p2.0 + 1, p2.1), color);
            }
            2 => {
                c.scene.canvas.fill_rect(Rect::new(p1.0 + 1, p1.1, p1.0 + 2, p1.1 + 1), color);
                c.scene.canvas.fill_rect(Rect::new(p2.0 + 1, p2.1, p2.0 + 2, p2.1 + 1), color);
            }
            _ => {
                c.scene.canvas.fill_rect(Rect::new(p1.0 - 1, p1.1, p1.0, p1.1 + 1), color);
                c.scene.canvas.fill_rect(Rect::new(p2.0 - 1, p2.1, p2.0, p2.1 + 1), color);
            }
        }
    }
}

fn line(c: &mut Ctx, x0: i32, y0: i32, x1: i32, y1: i32, color: Color, thickness: i32) {
    let (mut x, mut y) = (x0, y0);
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        c.scene
            .canvas
            .fill_rect(Rect::new(x, y, x + thickness, y + thickness), color);
        if x == x1 && y == y1 {
            break;
        }
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x += sx;
        }
        if doubled <= dx {
            error += dx;
            y += sy;
        }
    }
}
const TABS: [&str; 4] = ["按钮", "输入", "列表", "关于"];

/// Draws one Windows Tab item as a single nine-slice part (LEFTEDGE / ITEM / RIGHTEDGE),
/// matching native uxtheme Tab rendering with zero fake borders or accent bars.
fn tab_item(c: &mut Ctx, ui: &UiState, id: &str, index: usize, total: usize, rect: Rect, label: &str, top: bool) {
    let selected = ui.tab_index() == index;
    let hot = ui.is_hover(id);
    let state = if selected { 3 } else if hot { 2 } else { 1 };
    let state = c.ui.state_for(id, state);
    let part = if top {
        if index == 0 { 6 } else if index + 1 == total { 7 } else { 5 }
    } else if index == 0 {
        2
    } else if index + 1 == total {
        3
    } else {
        1
    };
    let fallback_part = if top { 5 } else { 1 };
    let draw_rect = if selected {
        Rect::new(rect.left - 1, rect.top - 2, rect.right + 1, rect.bottom + 1)
    } else {
        rect
    };
    let widget = c.widget(id, Action::Tab { index }, &format!("Tab.TOPTABITEM · {label}"));
    if !c.paint_sizing("Tab", part, state, draw_rect, 1) {
        c.paint_sizing("Tab", fallback_part, state, draw_rect, 1);
    }
    c.hit("Tab", part, state, draw_rect, widget);
    c.text(
        Rect::new(draw_rect.left + 4, draw_rect.top + 4, draw_rect.right - 4, draw_rect.bottom - 2),
        label,
        TEXT,
        12,
        false,
        Align::Center,
    );
}

fn tabs(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let tab_w = 84;
    let tab_h = 24;
    let pane = Rect::new(rect.left, rect.top + tab_h - 1, rect.right, rect.bottom);
    c.paint("Tab", 9, 0, pane);
    c.paint("Tab", 10, 0, pane);
    // Draw unselected tabs first, then the selected tab on top so it overlaps the pane border cleanly.
    let active = ui.tab_index();
    for (i, label) in TABS.iter().enumerate() {
        if i == active {
            continue;
        }
        let tab_rect = Rect::new(rect.left + i as i32 * tab_w, rect.top + 2, rect.left + (i as i32 + 1) * tab_w, rect.top + tab_h);
        tab_item(c, ui, &format!("{id}_{i}"), i, TABS.len(), tab_rect, label, true);
    }
    if let Some(label) = TABS.get(active) {
        let tab_rect = Rect::new(rect.left + active as i32 * tab_w, rect.top + 2, rect.left + (active as i32 + 1) * tab_w, rect.top + tab_h);
        tab_item(c, ui, &format!("{id}_{active}"), active, TABS.len(), tab_rect, label, true);
    }
    let text = match ui.tab_index() {
        0 => "按钮页：按压 / 悬停 / 禁用状态都来自 Button 类。",
        1 => "输入页：编辑框与组合框的边框、背景取自 Edit / ComboBox。",
        2 => "列表页：ListBox、ListView、TreeView 各自的 item 状态。",
        _ => "关于：控制预览用于检查当前 .msstyles 的控件外观。",
    };
    c.text(
        Rect::new(pane.left + 14, pane.top + 14, pane.right - 14, pane.bottom - 10),
        text,
        TEXT,
        12,
        false,
        Align::Left,
    );
}

// --- menu ------------------------------------------------------------------

fn draw_menu_bar(c: &mut Ctx, rect: Rect, ui: &UiState) {
    c.draw("Menu", "BARBACKGROUND", "ACTIVE", rect, None);
    let mut x = rect.left + 6;
    for (i, (title, _)) in MENUS.iter().enumerate() {
        let item = Rect::new(x, rect.top + 1, x + 58, rect.bottom - 1);
        let open = ui.menu_open() == Some(i);
        let state = if open { 3 } else if ui.is_hover(&format!("menu_{i}")) { 2 } else { 1 };
        let widget = c.widget(&format!("menu_{i}"), Action::MenuOpen { index: i }, &format!("Menu.BARITEM · {title}"));
        let drew = c.draw_state("Menu", 8, state, item, widget.clone());
        if !drew {
            if state == 3 || state == 2 {
                let hi = sys_color(
                    c.style,
                    crate::render::scene::ids::MENUHILIGHT,
                    sys_color(c.style, crate::render::scene::ids::HIGHLIGHT, Color::rgb(0x00, 0x78, 0xd7)),
                );
                c.scene.canvas.fill_rect(item, blend_with_white(hi, 64));
                c.scene.canvas.stroke_rect(item, blend_with_white(hi, 128), 1);
            }
            c.hit("Menu", 8, state, item, widget);
        }
        let menu_tc = match c
            .style
            .effective_prop_map("Menu", 8, state)
            .get(&crate::render::scene::ids::TEXTCOLOR)
            .map(|p| &p.value)
        {
            Some(PropValue::Color(col)) => *col,
            _ => sys_color(c.style, crate::render::scene::ids::MENUTEXT, TEXT),
        };
        c.text(
            Rect::new(item.left, item.top + 3, item.right, item.bottom - 2),
            *title,
            menu_tc,
            12,
            false,
            Align::Center,
        );
        x += 60;
    }
}

fn draw_menu_popup(c: &mut Ctx, ui: &UiState, menu: Rect) {
    let Some(open) = ui.menu_open() else {
        return;
    };
    let items = MENUS[open].1;
    let x = menu.left + 6 + open as i32 * 60 - 4;
    let height = items.len() as i32 * 24 + 8;
    let rect = Rect::new(x, menu.bottom, x + 180, menu.bottom + height);
    c.occlude_texts(rect);
    for i in 1..=3 {
        c.scene.canvas.fill_rect_alpha(
            Rect::new(rect.left - i + 1, rect.top + 1, rect.right + i + 1, rect.bottom + i + 2),
            Color::rgb(0x00, 0x00, 0x00),
            (20 - i * 5).max(4) as u8,
        );
    }
    let popup_bg = sys_color(c.style, crate::render::scene::ids::WINDOW, Color::rgb(0xfa, 0xfa, 0xfa));
    c.scene.canvas.fill_rect(rect, popup_bg);
    c.draw("Menu", "POPUPBACKGROUND", "Common", rect, None);
    c.draw("Menu", "POPUPBORDERS", "Common", rect, None);
    c.draw("Menu", "POPUPGUTTER", "Common", Rect::new(rect.left + 2, rect.top + 2, rect.left + 26, rect.bottom - 2), None);
    for (i, item) in items.iter().enumerate() {
        if *item == "---" {
            c.draw("Menu", "POPUPSEPARATOR", "Common", Rect::new(rect.left + 28, rect.top + 6 + i as i32 * 24, rect.right - 6, rect.top + 6 + i as i32 * 24 + 8), None);
            continue;
        }
        let item_top = rect.top + 4 + i as i32 * 24;
        let item_rect = Rect::new(rect.left + 28, item_top, rect.right - 4, item_top + 24);
        // 查看 menu: 工具栏 / 状态栏 are checkable items.
        if ui.menu_checked(open, i) {
            let background = Rect::new(rect.left + 4, item_top + 2, rect.left + 26, item_top + 22);
            c.draw_state("Menu", 12, 1, background, None);
            let mark = Rect::new(rect.left + 6, item_top + 4, rect.left + 24, item_top + 20);
            c.draw_state("Menu", 11, 1, mark, None);
        }
        let hot = ui.menu_hover() == Some(i);
        let widget = c.widget(&format!("menu_{open}_{i}"), Action::MenuItem { index: i }, &format!("Menu.POPUPITEM · {item}"));
        c.draw_state("Menu", 14, if hot { 2 } else { 1 }, item_rect, widget);
        c.text(
            Rect::new(item_rect.left + 8, item_rect.top + 4, item_rect.right - 8, item_rect.bottom - 2),
            *item,
            TEXT,
            12,
            false,
            Align::Left,
        );
    }
}

// --- window scene ----------------------------------------------------------

/// Composed desktop window. Kept close to the previous M1 scene, now with
/// interactive caption buttons, menu bar, buttons, tabs and scrollbar.
pub fn window_scene(style: &VisualStyle, ui: &UiState) -> Scene {
    window_scene_with_cache(
        style,
        ui,
        std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
    )
}

pub fn window_scene_with_cache(
    style: &VisualStyle,
    ui: &UiState,
    cache: crate::render::scene::ImageCache,
) -> Scene {
    let (cw, ch, win) = window_canvas_layout(ui, 760, 520);
    let mut c = Ctx::new_sized_with_cache(style, ui, cache, cw, ch);
    let client = window_chrome(&mut c, win, "预览窗口 — 主题元素", ui);

    let menu = Rect::new(client.left, client.top, client.right, client.top + 26);
    draw_menu_bar(&mut c, menu, ui);

    let content_left = client.left + 18;
    let content_right = client.right - 18;
    let toolbar = Rect::new(client.left, menu.bottom, client.right, menu.bottom + 36);
    c.draw("Toolbar", "Common Properties", "Common", toolbar, None);
    for i in 0..3 {
        let x = content_left + i * 40;
        let id = format!("toolbar_{i}");
        let state = if ui.is_pressed(&id) { 3 } else if ui.is_hover(&id) { 2 } else { 1 };
        let widget = c.widget(&id, Action::Press, "Toolbar.BUTTON");
        c.draw_state("Toolbar", 1, state, Rect::new(x, toolbar.top + 4, x + 34, toolbar.bottom - 4), widget);
    }
    toolbar_extra(&mut c, ui, content_left + 3 * 40 + 6, toolbar);

    let tab_y = toolbar.bottom + 10;
    for (i, label) in TABS.iter().enumerate() {
        let tab_rect = Rect::new(content_left + i as i32 * 96, tab_y, content_left + i as i32 * 96 + 92, tab_y + 26);
        tab_item(&mut c, ui, &format!("tab_{i}"), i, TABS.len(), tab_rect, label, true);
    }
    let body = Rect::new(content_left, tab_y + 26, content_right, win.bottom - 40);
    c.draw_state("Tab", 9, 0, body, None);
    c.draw_state("Tab", 10, 0, body, None);

    let states = ["NORMAL", "HOT", "PRESSED", "DISABLED"];
    let labels = ["确定", "悬停", "按下", "禁用"];
    for (i, _) in states.iter().enumerate() {
        let x = content_left + 12 + i as i32 * 120;
        let rect = Rect::new(x, body.top + 16, x + 108, body.top + 48);
        let id = format!("win_btn_{i}");
        let state = if i == 3 {
            4
        } else if ui.is_pressed(&id) {
            3
        } else if ui.is_hover(&id) {
            2
        } else {
            1
        };
        let widget = if i == 3 {
            None
        } else {
            c.widget(&id, Action::Press, &format!("Button.PUSHBUTTON · {}", labels[i]))
        };
        c.draw_state("Button", 1, state, rect, widget);
        c.text(
            Rect::new(rect.left + 4, rect.top + 7, rect.right - 4, rect.bottom - 3),
            labels[i],
            if i == 3 { DISABLED_TEXT } else { c.text_color("Button", 1, state) },
            13,
            i == 0,
            Align::Center,
        );
    }

    c.text(
        Rect::new(body.left + 12, body.bottom - 110, body.right - 12, body.bottom - 10),
        "点击按钮、菜单和选项卡；悬停看 HOT 状态；按 E 检查元素并预览它的全部样式。",
        MUTED,
        12,
        false,
        Align::Left,
    );

    draw_menu_popup(&mut c, ui, menu);
    c.scene
}

/// A label bound to a region (kept for callers that need a caption overlay).
pub fn label_for_region(scene: &mut Scene, region: &Region, text: impl Into<String>) {
    scene.label_for_region(region, text, TEXT, 12);
}


/// Desktop Start Menu + Taskbar composition for Windows 7, StartIsBack++ (Win10)
/// and StartAllBack (Win11) visual styles.
pub fn taskbar_scene(style: &VisualStyle, ui: &UiState) -> Scene {
    taskbar_scene_with_cache(
        style,
        ui,
        std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
    )
}

pub fn taskbar_scene_with_cache(
    style: &VisualStyle,
    ui: &UiState,
    cache: crate::render::scene::ImageCache,
) -> Scene {
    let w = 980;
    let h = 620;
    let bg = if ui.transparent_bg() {
        Color::rgba(0, 0, 0, 0)
    } else {
        Color::rgb(0x1f, 0x2a, 0x38)
    };
    let mut scene = Scene::with_cache(w, h, bg, cache);
    if !ui.transparent_bg() {
        scene.canvas.vertical_gradient(
            Rect::new(0, 0, w, h),
            Color::rgb(0x2b, 0x3b, 0x4e),
            Color::rgb(0x18, 0x22, 0x2e),
        );
    }
    let mut ctx = Ctx {
        style,
        ui,
        scene,
        labels: HashMap::new(),
        combo_rects: HashMap::new(),
    };

    let tb_class = if style.class_by_name("TaskBar2Composited::TaskBar").is_some() {
        "TaskBar2Composited::TaskBar"
    } else {
        "TaskBar2::TaskBar"
    };
    let sp_class = if style.class_by_name("StartPanelComposited::StartPanel").is_some() {
        "StartPanelComposited::StartPanel"
    } else {
        "StartPanel"
    };
    let clock_class = if style.class_by_name("TrayNotifyComposited::Clock").is_some() {
        "TrayNotifyComposited::Clock"
    } else {
        "TrayNotify::Clock"
    };

    let push_txt = |scene: &mut Scene, rect: Rect, text: &str, color: Color, size: i32, bold: bool, align: Align, class: &str, part: i32, state: i32| {
        scene.push_text(TextItem {
            rect,
            text: text.to_string(),
            color,
            size,
            bold,
            align,
            class: Some(class.to_string()),
            part: Some(part),
            state: Some(state),
        });
    };

    let tb_h = 48;
    let tb_rect = Rect::new(0, h - tb_h, w, h);

    // 1. Start Menu (open by default; clicking Start Orb toggles open/closed)
    let start_open = !ui.is_checked("shell_start_orb");
    if start_open {
        let menu_x = 18;
        let menu_w = 428;
        let menu_h = 496;
        let menu_y = tb_rect.top - menu_h - 6;
        let left_w = 258;
        let right_x = menu_x + left_w;
        let right_w = menu_w - left_w;

        for i in 1..=5 {
            ctx.scene.canvas.fill_rect_alpha(
                Rect::new(
                    menu_x - i,
                    menu_y - i + 2,
                    menu_x + menu_w + i,
                    menu_y + menu_h + i + 2,
                ),
                Color::rgb(0x00, 0x00, 0x00),
                (18 - i * 3).max(2) as u8,
            );
        }

        let openbox_h = 50;
        let more_h = 34;
        let prog_h = menu_h - openbox_h - more_h;

        let prog_rect = Rect::new(menu_x, menu_y, right_x, menu_y + prog_h);
        let prog_w = ctx.widget("shell_prog_list", Action::Press, "开始菜单 · 程序列表");
        if !ctx.scene.draw_widget(style, sp_class, 4, 1, prog_rect, prog_w.clone()) {
            ctx.scene.draw_widget(style, "StartPanel", 4, 1, prog_rect, prog_w);
        }

        let prog_text = ctx.text_color("StartPanel", 4, 1);
        let prog_hot_text = ctx.text_color("StartPanel", 4, 2);
        let apps = [
            ("File Explorer", Color::rgb(0x5b, 0xbd, 0xf2)),
            ("msstyles Studio", Color::rgb(0x38, 0xa4, 0xe8)),
            ("Web Browser", Color::rgb(0xf2, 0x88, 0xa8)),
            ("Settings", Color::rgb(0x7c, 0xc7, 0xf8)),
            ("Notepad", Color::rgb(0xf6, 0xcc, 0x6a)),
            ("Terminal", Color::rgb(0x4b, 0x6b, 0x8a)),
        ];
        for (idx, (label, badge)) in apps.iter().enumerate() {
            let iy = prog_rect.top + 14 + idx as i32 * 48;
            let item_rect = Rect::new(prog_rect.left + 12, iy, prog_rect.right - 12, iy + 40);
            let wid = format!("shell_app_{idx}");
            let is_hot = ui.hover() == Some(wid.as_str());
            let w_item = ctx.widget(&wid, Action::Press, label);
            let item_state = if is_hot { 2 } else { 1 };
            let drew_item = if is_hot {
                ctx.scene.draw_widget(style, "StartMenu::ListView", 1, item_state, item_rect, w_item.clone())
            } else {
                false
            };
            if !drew_item {
                if is_hot {
                    let hi = sys_color(style, crate::render::scene::ids::HIGHLIGHT, Color::rgb(0x00, 0x78, 0xd7));
                    ctx.scene.canvas.fill_rect_alpha(item_rect, hi, 44);
                }
                ctx.scene.push_region(style, "StartMenu::ListView", 1, item_state, item_rect, w_item);
            }
            let icon_r = Rect::new(item_rect.left + 8, item_rect.top + 8, item_rect.left + 32, item_rect.top + 32);
            ctx.scene.canvas.fill_round_rect(icon_r, 6, *badge);
            push_txt(
                &mut ctx.scene,
                Rect::new(icon_r.right + 12, item_rect.top, item_rect.right - 8, item_rect.bottom),
                label,
                if is_hot { prog_hot_text } else { prog_text },
                13,
                false,
                Align::Left,
                "StartPanel",
                4,
                if is_hot { 2 } else { 1 },
            );
        }

        let sep_rect = Rect::new(prog_rect.left + 14, prog_rect.bottom - 10, prog_rect.right - 14, prog_rect.bottom - 8);
        let sep_w = ctx.widget("shell_prog_sep", Action::Press, "程序列表分隔线");
        ctx.scene.draw_widget(style, "StartPanel", 5, 1, sep_rect, sep_w);

        let more_rect = Rect::new(menu_x, prog_rect.bottom, right_x, prog_rect.bottom + more_h);
        let more_state = if ui.hover() == Some("shell_more_prog") { 2 } else { 1 };
        let more_w = ctx.widget("shell_more_prog", Action::Press, "所有程序");
        if !ctx.scene.draw_widget(style, sp_class, 2, more_state, more_rect, more_w.clone()) {
            ctx.scene.draw_widget(style, "StartPanel", 2, more_state, more_rect, more_w);
        }
        push_txt(
            &mut ctx.scene,
            Rect::new(more_rect.left + 20, more_rect.top, more_rect.right - 12, more_rect.bottom),
            "▸  All Programs",
            prog_text,
            13,
            false,
            Align::Left,
            "StartPanel",
            2,
            more_state,
        );

        let open_rect = Rect::new(menu_x, more_rect.bottom, right_x, menu_y + menu_h);
        let open_w = ctx.widget("shell_openbox", Action::Press, "开始菜单 · 搜索栏");
        ctx.scene.draw_widget(style, "StartPanel", 15, 1, open_rect, open_w);
        let search_inner = Rect::new(open_rect.left + 14, open_rect.top + 10, open_rect.right - 14, open_rect.bottom - 10);
        if !ctx.scene.draw_widget(style, "SearchBox", 1, 1, search_inner, None) {
            let win_bg = sys_color(style, crate::render::scene::ids::WINDOW, Color::WHITE);
            let brd = sys_color(style, crate::render::scene::ids::BTNSHADOW, Color::rgb(0x99, 0x99, 0x99));
            ctx.scene.canvas.fill_rect(search_inner, win_bg);
            ctx.scene.canvas.stroke_rect(search_inner, brd, 1);
        }
        push_txt(
            &mut ctx.scene,
            Rect::new(search_inner.left + 10, search_inner.top, search_inner.right - 10, search_inner.bottom),
            "Search programs and files...",
            MUTED,
            12,
            false,
            Align::Left,
            "StartPanel",
            15,
            1,
        );

        let logoff_h = openbox_h;
        let place_rect = Rect::new(right_x, menu_y, menu_x + menu_w, menu_y + menu_h - logoff_h);
        let place_w = ctx.widget("shell_placelist", Action::Press, "开始菜单 · 右侧位置栏");
        if !ctx.scene.draw_widget(style, sp_class, 6, 1, place_rect, place_w.clone()) {
            ctx.scene.draw_widget(style, "StartPanel", 6, 1, place_rect, place_w);
        }

        let pic_size = 56;
        let pic_rect = Rect::new(
            right_x + (right_w - pic_size) / 2,
            menu_y + 14,
            right_x + (right_w + pic_size) / 2,
            menu_y + 14 + pic_size,
        );
        let pic_w = ctx.widget("shell_userpic", Action::Press, "用户头像框");
        ctx.scene.draw_widget(style, "StartPanel", 10, 1, pic_rect, pic_w);

        let place_text = ctx.text_color("StartPanel", 6, 1);
        let places = [
            "User",
            "Documents",
            "Pictures",
            "Music",
            "Computer",
            "Control Panel",
            "Settings",
        ];
        for (idx, label) in places.iter().enumerate() {
            let py = pic_rect.bottom + 14 + idx as i32 * 36;
            let row_rect = Rect::new(place_rect.left + 10, py, place_rect.right - 10, py + 30);
            let wid = format!("shell_place_{idx}");
            let is_hot = ui.hover() == Some(wid.as_str());
            if is_hot {
                ctx.scene.canvas.fill_rect_alpha(row_rect, Color::rgb(0xff, 0xff, 0xff), 60);
            }
            let w_place = ctx.widget(&wid, Action::Press, label);
            ctx.scene.push_region(style, "StartPanel", 6, if is_hot { 2 } else { 1 }, row_rect, w_place);
            push_txt(
                &mut ctx.scene,
                Rect::new(row_rect.left + 10, row_rect.top, row_rect.right - 8, row_rect.bottom),
                label,
                place_text,
                13,
                idx == 0,
                Align::Left,
                "StartPanel",
                6,
                if is_hot { 2 } else { 1 },
            );
            if idx == 3 {
                let psep = Rect::new(place_rect.left + 14, row_rect.bottom + 2, place_rect.right - 14, row_rect.bottom + 4);
                ctx.scene.draw_widget(style, "StartPanel", 7, 1, psep, None);
            }
        }

        let logoff_rect = Rect::new(right_x, place_rect.bottom, menu_x + menu_w, menu_y + menu_h);
        let logoff_w = ctx.widget("shell_logoff_bg", Action::Press, "关机区背景");
        ctx.scene.draw_widget(style, "StartPanel", 8, 1, logoff_rect, logoff_w);

        let sd_rect = Rect::new(logoff_rect.left + 14, logoff_rect.top + 11, logoff_rect.right - 38, logoff_rect.bottom - 11);
        let sd_state = if ui.hover() == Some("shell_shutdown") { 2 } else { 1 };
        let sd_w = ctx.widget("shell_shutdown", Action::Press, "关机按钮");
        ctx.scene.draw_widget(style, "StartPanel", 9, sd_state, sd_rect, sd_w);
        push_txt(&mut ctx.scene, sd_rect, "Shut down", place_text, 12, false, Align::Center, "StartPanel", 9, sd_state);

        let split_rect = Rect::new(sd_rect.right + 2, sd_rect.top, logoff_rect.right - 12, sd_rect.bottom);
        let split_state = if ui.hover() == Some("shell_shutdown_split") { 2 } else { 1 };
        let split_w = ctx.widget("shell_shutdown_split", Action::Press, "电源下拉按钮");
        ctx.scene.draw_widget(style, "StartPanel", 19, split_state, split_rect, split_w);
    }

    // 3. Bottom Taskbar
    let tb_w = ctx.widget("shell_taskbar_bg", Action::Press, "任务栏背景");
    if !ctx.scene.draw_widget(style, tb_class, 1, 1, tb_rect, tb_w.clone()) {
        ctx.scene.draw_widget(style, "TaskBar2::TaskBar", 1, 1, tb_rect, tb_w);
    }

    // Start Orb
    let orb_rect = Rect::new(8, tb_rect.top + 4, 48, tb_rect.bottom - 4);
    let orb_state = if ui.is_pressed("shell_start_orb") {
        3
    } else if ui.hover() == Some("shell_start_orb") {
        2
    } else {
        1
    };
    let orb_w = ctx.widget("shell_start_orb", Action::Toggle, "开始按钮 (TaskbarPearl)");
    let orb_icon_rect = Rect::new(orb_rect.left + 4, orb_rect.top + 4, orb_rect.right - 4, orb_rect.bottom - 4);
    if !ctx.scene.draw_widget(style, "TaskbarPearl", 1, orb_state, orb_icon_rect, orb_w.clone()) {
        let hi = sys_color(style, crate::render::scene::ids::HIGHLIGHT, Color::rgb(0x00, 0x78, 0xd7));
        if orb_state == 2 {
            ctx.scene.canvas.fill_rect_alpha(orb_rect, Color::WHITE, 55);
        } else if orb_state == 3 {
            ctx.scene.canvas.fill_rect_alpha(orb_rect, hi, 75);
        }
        ctx.scene.canvas.fill_round_rect(orb_icon_rect, 16, hi);
        ctx.scene.push_region(style, "TaskbarPearl", 1, orb_state, orb_rect, orb_w);
    }

    // Taskbar App Buttons
    let tb_text = ctx.text_color("TaskBand2", 5, 1);
    let items = [
        ("Explorer", 7, false, Color::rgb(0x5b, 0xbd, 0xf2)),
        ("msstyles Studio", 4, false, Color::rgb(0x38, 0xa4, 0xe8)),
        ("Browser", 2, false, Color::rgb(0xf2, 0x88, 0xa8)),
        ("Download 68%", 4, true, Color::rgb(0xf6, 0xcc, 0x6a)),
    ];
    let mut tx = 60;
    for (idx, (label, base_state, has_prog, dot_col)) in items.iter().enumerate() {
        let btn_rect = Rect::new(tx, tb_rect.top + 4, tx + 148, tb_rect.bottom - 4);
        let wid = format!("shell_task_{idx}");
        let state = if ui.is_pressed(&wid) {
            3
        } else if ui.hover() == Some(wid.as_str()) {
            if *base_state == 7 { 8 } else { 5 }
        } else {
            *base_state
        };
        let w_item = ctx.widget(&wid, Action::Press, label);
        ctx.scene.draw_widget(style, "TaskBand2", 5, state, btn_rect, w_item);
        if *has_prog {
            let pr = Rect::new(btn_rect.left + 4, btn_rect.bottom - 7, btn_rect.left + 102, btn_rect.bottom - 3);
            ctx.scene.draw_widget(style, "TaskBand2", 9, 1, pr, None);
        }
        let dot = Rect::new(btn_rect.left + 10, btn_rect.top + 12, btn_rect.left + 26, btn_rect.top + 28);
        ctx.scene.canvas.fill_round_rect(dot, 4, *dot_col);
        push_txt(
            &mut ctx.scene,
            Rect::new(dot.right + 8, btn_rect.top, btn_rect.right - 8, btn_rect.bottom),
            label,
            tb_text,
            12,
            *base_state == 7,
            Align::Left,
            "TaskBand2",
            5,
            state,
        );
        tx += 154;
    }

    // System Tray
    let show_w = 16;
    let tray_rect = Rect::new(w - 178, tb_rect.top, w - show_w, tb_rect.bottom);
    let tray_w = ctx.widget("shell_tray_bg", Action::Press, "系统托盘背景");
    ctx.scene.draw_widget(style, "TrayNotifyHoriz::TrayNotify", 1, 1, tray_rect, tray_w);

    let chev_rect = Rect::new(tray_rect.left + 6, tb_rect.top + 12, tray_rect.left + 28, tb_rect.bottom - 12);
    let chev_w = ctx.widget("shell_tray_chevron", Action::Press, "托盘展开箭头");
    ctx.scene.draw_widget(style, "TrayNotifyHoriz::Button", 1, 1, chev_rect, chev_w);

    let clock_rect = Rect::new(tray_rect.right - 88, tb_rect.top + 4, tray_rect.right - 8, tb_rect.bottom - 4);
    let clock_text = ctx.text_color("TrayNotify::Clock", 1, 1);
    let clock_w = ctx.widget("shell_clock", Action::Press, "任务栏时钟");
    ctx.scene.push_region(style, clock_class, 1, 1, clock_rect, clock_w);
    push_txt(
        &mut ctx.scene,
        Rect::new(clock_rect.left, clock_rect.top + 2, clock_rect.right, clock_rect.top + 20),
        "21:59",
        clock_text,
        12,
        true,
        Align::Center,
        clock_class,
        1,
        1,
    );
    push_txt(
        &mut ctx.scene,
        Rect::new(clock_rect.left, clock_rect.top + 20, clock_rect.right, clock_rect.bottom),
        "2026/12/11",
        clock_text,
        11,
        false,
        Align::Center,
        clock_class,
        1,
        1,
    );

    let sd_btn = Rect::new(w - show_w, tb_rect.top, w, tb_rect.bottom);
    let sd_btn_state = if ui.is_pressed("shell_show_desktop") {
        3
    } else if ui.hover() == Some("shell_show_desktop") {
        2
    } else {
        1
    };
    let sd_btn_w = ctx.widget("shell_show_desktop", Action::Press, "显示桌面按钮");
    ctx.scene.draw_widget(style, "ShowDesktop::Button", 0, sd_btn_state, sd_btn, sd_btn_w);

    ctx.scene
}


/// File Explorer preview scene showing Window frame, Ribbon/Menu bar,
/// Navigation buttons + Address Bar + Search Box, Left TreeView pane,
/// Main ItemsView/ListView + Header + Horizontal/Vertical Explorer::ScrollBar,
/// and Status Bar.
pub fn explorer_scene(style: &VisualStyle, ui: &UiState) -> Scene {
    explorer_scene_with_cache(
        style,
        ui,
        std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
    )
}

pub fn explorer_scene_with_cache(
    style: &VisualStyle,
    ui: &UiState,
    cache: crate::render::scene::ImageCache,
) -> Scene {
    let (cw, ch, win) = window_canvas_layout(ui, 880, 620);
    let mut ctx = Ctx::new_sized_with_cache(style, ui, cache, cw, ch);
    let client = window_chrome(&mut ctx, win, "Windows — File Explorer", ui);

    let push_txt = |scene: &mut Scene, rect: Rect, text: &str, color: Color, size: i32, bold: bool, align: Align, class: &str, part: i32, state: i32| {
        scene.push_text(TextItem {
            rect,
            text: text.to_string(),
            color,
            size,
            bold,
            align,
            class: Some(class.to_string()),
            part: Some(part),
            state: Some(state),
        });
    };

    // 1. Ribbon / Menu tab strip
    let ribbon_h = 30;
    let ribbon = Rect::new(client.left, client.top, client.right, client.top + ribbon_h);
    let menu_w = ctx.widget("exp_ribbon", Action::Press, "资源管理器菜单栏");
    ctx.scene.draw_widget(style, "Menu", 7, 1, ribbon, menu_w);
    let mut rx = ribbon.left + 8;
    for (idx, lbl) in ["File", "Home", "Share", "View"].iter().enumerate() {
        let tw = 56;
        let tr = Rect::new(rx, ribbon.top + 3, rx + tw, ribbon.bottom - 2);
        if idx == 0 {
            let wt = ctx.widget("exp_tab_0", Action::Press, lbl);
            let drew = ctx.scene.draw_widget(style, "Menu", 8, 3, tr, wt.clone());
            let file_tc = if drew {
                ctx.text_color("Menu", 8, 3)
            } else {
                let hi = sys_color(style, crate::render::scene::ids::HIGHLIGHT, Color::rgb(0x00, 0x78, 0xd7));
                ctx.scene.canvas.fill_rect(tr, hi);
                ctx.scene.push_region(style, "Menu", 8, 3, tr, wt);
                sys_color(style, crate::render::scene::ids::HIGHLIGHTTEXT, Color::WHITE)
            };
            push_txt(&mut ctx.scene, tr, lbl, file_tc, 12, true, Align::Center, "Menu", 8, 3);
        } else {
            let wid = format!("exp_tab_{idx}");
            let st = if ui.hover() == Some(wid.as_str()) { 2 } else { 1 };
            let wt = ctx.widget(&wid, Action::Press, lbl);
            ctx.scene.draw_widget(style, "Menu", 8, st, tr, wt);
            let tc = ctx.text_color("Menu", 8, st);
            push_txt(&mut ctx.scene, tr, lbl, tc, 12, false, Align::Center, "Menu", 8, st);
        }
        rx += tw + 4;
    }

    // 2. Navigation Bar + Address Bar + Search Box
    let nav_h = 38;
    let nav_bar = Rect::new(client.left, ribbon.bottom, client.right, ribbon.bottom + nav_h);
    let nav_bg = sys_color(style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf8, 0xfb, 0xff));
    ctx.scene.canvas.fill_rect(nav_bar, nav_bg);
    let nav_sep = sys_color(style, crate::render::scene::ids::BTNSHADOW, Color::rgb(0xd4, 0xd8, 0xe0));
    ctx.scene.canvas.fill_rect(Rect::new(nav_bar.left, nav_bar.bottom - 1, nav_bar.right, nav_bar.bottom), nav_sep);

    let back_r = Rect::new(nav_bar.left + 8, nav_bar.top + 6, nav_bar.left + 34, nav_bar.bottom - 6);
    let back_st = if ui.hover() == Some("exp_back") { 2 } else { 1 };
    let back_w = ctx.widget("exp_back", Action::Press, "后退按钮 (Navigation)");
    if !ctx.scene.draw_widget(style, "Navigation", 1, back_st, back_r, back_w.clone()) {
        ctx.scene.draw_widget(style, "Toolbar", 1, back_st, back_r, back_w);
    }

    let fwd_r = Rect::new(back_r.right + 4, nav_bar.top + 6, back_r.right + 30, nav_bar.bottom - 6);
    let fwd_st = if ui.hover() == Some("exp_fwd") { 2 } else { 4 };
    let fwd_w = ctx.widget("exp_fwd", Action::Press, "前进按钮 (Navigation)");
    if !ctx.scene.draw_widget(style, "Navigation", 2, fwd_st, fwd_r, fwd_w.clone()) {
        ctx.scene.draw_widget(style, "Toolbar", 1, fwd_st, fwd_r, fwd_w);
    }

    let up_r = Rect::new(fwd_r.right + 4, nav_bar.top + 6, fwd_r.right + 30, nav_bar.bottom - 6);
    let up_st = if ui.hover() == Some("exp_up") { 2 } else { 1 };
    let up_w = ctx.widget("exp_up", Action::Press, "向上按钮 (Navigation)");
    if !ctx.scene.draw_widget(style, "Navigation", 4, up_st, up_r, up_w.clone()) {
        ctx.scene.draw_widget(style, "Toolbar", 1, up_st, up_r, up_w);
    }

    let search_w = 210;
    let addr_r = Rect::new(up_r.right + 8, nav_bar.top + 5, nav_bar.right - search_w - 16, nav_bar.bottom - 5);
    let addr_w = ctx.widget("exp_addr", Action::Press, "地址栏 (AB::AddressBand)");
    if !ctx.scene.draw_widget(style, "AB::AddressBand", 1, 1, addr_r, addr_w.clone()) {
        ctx.scene.draw_widget(style, "Edit", 1, 1, addr_r, addr_w);
    }
    push_txt(&mut ctx.scene, Rect::new(addr_r.left + 12, addr_r.top, addr_r.right - 24, addr_r.bottom), "This PC  ▸  Local Disk (C:)  ▸  Windows", TEXT, 12, false, Align::Left, "AB::AddressBand", 1, 1);

    let search_r = Rect::new(addr_r.right + 8, nav_bar.top + 5, nav_bar.right - 8, nav_bar.bottom - 5);
    let search_w_widget = ctx.widget("exp_search", Action::Press, "搜索框 (SearchBox)");
    if !ctx.scene.draw_widget(style, "SearchBox", 1, 1, search_r, search_w_widget.clone()) {
        ctx.scene.draw_widget(style, "Edit", 1, 1, search_r, search_w_widget);
    }
    push_txt(&mut ctx.scene, Rect::new(search_r.left + 10, search_r.top, search_r.right - 10, search_r.bottom), "Search Windows", MUTED, 12, false, Align::Left, "SearchBox", 1, 1);

    // 3. Body: Left Navigation Tree + Right File List + ScrollBars
    let status_h = 26;
    let body = Rect::new(client.left, nav_bar.bottom, client.right, client.bottom - status_h);
    let tree_w = 200;
    let sb_w = 17;

    let tree_r = Rect::new(body.left, body.top, body.left + tree_w, body.bottom);
    let tv_class = if style.class_by_name("Explorer::TreeView").is_some() { "Explorer::TreeView" } else { "TreeView" };
    let tree_bg = ["ProperTree", tv_class, "TreeView"]
        .iter()
        .find_map(|cls| {
            let map = style.effective_prop_map(cls, if *cls == "ProperTree" { 2 } else { 0 }, 0);
            match map.get(&crate::render::scene::ids::FILLCOLOR).map(|p| &p.value) {
                Some(PropValue::Color(col)) => Some(*col),
                _ => None,
            }
        })
        .unwrap_or_else(|| sys_color(style, crate::render::scene::ids::WINDOW, Color::WHITE));
    ctx.scene.canvas.fill_rect(tree_r, tree_bg);
    ctx.scene.canvas.fill_rect(Rect::new(tree_r.right - 1, tree_r.top, tree_r.right, tree_r.bottom), nav_sep);
    let nav_items = [
        ("Quick access", false),
        ("  Desktop", false),
        ("  Downloads", false),
        ("  Documents", false),
        ("  Pictures", false),
        ("This PC", true),
        ("  Local Disk (C:)", false),
        ("Network", false),
    ];
    for (idx, (lbl, selected)) in nav_items.iter().enumerate() {
        let ry = tree_r.top + 10 + idx as i32 * 30;
        let row = Rect::new(tree_r.left + 6, ry, tree_r.right - 8, ry + 26);
        let wid = format!("exp_tree_{idx}");
        let state = if *selected { 3 } else if ui.hover() == Some(wid.as_str()) { 2 } else { 1 };
        let w_row = ctx.widget(&wid, Action::Press, lbl);
        if state != 1 {
            ctx.scene.draw_widget(style, tv_class, 1, state, row, w_row);
        } else {
            ctx.scene.push_region(style, tv_class, 1, 1, row, w_row);
        }
        push_txt(&mut ctx.scene, Rect::new(row.left + 12, row.top, row.right - 6, row.bottom), lbl, TEXT, 12, *selected, Align::Left, tv_class, 1, state);
    }

    let list_r = Rect::new(tree_r.right, body.top, body.right - sb_w, body.bottom - sb_w);
    let items_bg = match style
        .effective_prop_map("ItemsView", 0, 0)
        .get(&crate::render::scene::ids::FILLCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(col)) => *col,
        _ => sys_color(style, crate::render::scene::ids::WINDOW, Color::WHITE),
    };
    ctx.scene.canvas.fill_rect(list_r, items_bg);

    let hdr_h = 26;
    let hdr_class = if style.class_by_name("ItemsView::Header").is_some() { "ItemsView::Header" } else { "Header" };
    let cols = [("Name", 290), ("Date modified", 170), ("Type", 140), ("Size", 90)];
    let mut cx = list_r.left;
    for (idx, (col_lbl, cw)) in cols.iter().enumerate() {
        let cr = Rect::new(cx, list_r.top, (cx + cw).min(list_r.right), list_r.top + hdr_h);
        let wid = format!("exp_hdr_{idx}");
        let st = if ui.hover() == Some(wid.as_str()) { 2 } else { 1 };
        let wh = ctx.widget(&wid, Action::Press, col_lbl);
        ctx.scene.draw_widget(style, hdr_class, 1, st, cr, wh);
        push_txt(&mut ctx.scene, Rect::new(cr.left + 8, cr.top, cr.right - 6, cr.bottom), col_lbl, TEXT, 12, false, Align::Left, hdr_class, 1, st);
        cx += cw;
    }

    let lv_class = if style.class_by_name("ItemsView::ListView").is_some() {
        "ItemsView::ListView"
    } else if style.class_by_name("Explorer::ListView").is_some() {
        "Explorer::ListView"
    } else {
        "ListView"
    };
    let files = [
        ("Resources", "2026/12/12 12:19", "File folder", ""),
        ("System32", "2026/12/12 12:19", "File folder", ""),
        ("Themes", "2026/12/12 12:28", "File folder", ""),
        ("Web", "2025/10/11 22:26", "File folder", ""),
        ("explorer.exe", "2026/12/11 20:10", "Application", "5,124 KB"),
        ("notepad.exe", "2025/10/11 22:26", "Application", "360 KB"),
        ("win.ini", "2019/12/07 17:14", "Config", "1 KB"),
    ];
    for (idx, (fname, fdate, ftype, fsize)) in files.iter().enumerate() {
        let fy = list_r.top + hdr_h + 4 + idx as i32 * 28;
        let frow = Rect::new(list_r.left + 4, fy, list_r.right - 4, fy + 25);
        let wid = format!("exp_file_{idx}");
        let state = if idx == 2 { 3 } else if ui.hover() == Some(wid.as_str()) { 2 } else { 1 };
        let wf = ctx.widget(&wid, Action::Press, fname);
        if state != 1 {
            ctx.scene.draw_widget(style, lv_class, 1, state, frow, wf);
        } else {
            ctx.scene.push_region(style, lv_class, 1, 1, frow, wf);
        }
        let icon_col = if ftype.contains("folder") { Color::rgb(0xf6, 0xcc, 0x6a) } else { Color::rgb(0x5b, 0xbd, 0xf2) };
        ctx.scene.canvas.fill_round_rect(Rect::new(frow.left + 8, frow.top + 5, frow.left + 22, frow.top + 19), 3, icon_col);
        push_txt(&mut ctx.scene, Rect::new(frow.left + 28, frow.top, frow.left + 286, frow.bottom), fname, TEXT, 12, false, Align::Left, lv_class, 1, state);
        push_txt(&mut ctx.scene, Rect::new(frow.left + 294, frow.top, frow.left + 458, frow.bottom), fdate, MUTED, 11, false, Align::Left, lv_class, 1, state);
        push_txt(&mut ctx.scene, Rect::new(frow.left + 464, frow.top, frow.left + 596, frow.bottom), ftype, MUTED, 11, false, Align::Left, lv_class, 1, state);
        push_txt(&mut ctx.scene, Rect::new(frow.left + 602, frow.top, frow.right - 6, frow.bottom), fsize, MUTED, 11, false, Align::Right, lv_class, 1, state);
    }

    let sb_class = if style.class_by_name("Explorer::ScrollBar").and_then(|c| c.parts.get(&3)).is_some_and(|p| p.states.values().any(|st| !st.properties.is_empty())) { "Explorer::ScrollBar" } else { "ScrollBar" };
    let vsb = Rect::new(body.right - sb_w, body.top, body.right, body.bottom - sb_w);
    let vsb_up = Rect::new(vsb.left, vsb.top, vsb.right, vsb.top + sb_w);
    let vsb_dn = Rect::new(vsb.left, vsb.bottom - sb_w, vsb.right, vsb.bottom);
    let vsb_track = Rect::new(vsb.left, vsb_up.bottom, vsb.right, vsb_dn.top);
    let vsb_thumb = Rect::new(vsb.left, vsb_track.top + 48, vsb.right, vsb_track.top + 190);
    let w_vtr = ctx.widget("exp_vsb_track", Action::Press, "资源管理器垂直滚动条轨道");
    ctx.scene.draw_widget(style, sb_class, 6, 1, vsb_track, w_vtr);
    let w_vup = ctx.widget("exp_vsb_up", Action::Press, "垂直滚动条上箭头");
    ctx.scene.draw_widget(style, sb_class, 1, 1, vsb_up, w_vup);
    let w_vdn = ctx.widget("exp_vsb_dn", Action::Press, "垂直滚动条下箭头");
    ctx.scene.draw_widget(style, sb_class, 1, 5, vsb_dn, w_vdn);
    let vt_st = if ui.hover() == Some("exp_vsb_thumb") { 2 } else { 1 };
    let w_vth = ctx.widget("exp_vsb_thumb", Action::Press, "资源管理器垂直滚动条滑块");
    ctx.scene.draw_widget(style, sb_class, 3, vt_st, vsb_thumb, w_vth);

    let hsb = Rect::new(tree_r.right, body.bottom - sb_w, body.right - sb_w, body.bottom);
    let hsb_l = Rect::new(hsb.left, hsb.top, hsb.left + sb_w, hsb.bottom);
    let hsb_r = Rect::new(hsb.right - sb_w, hsb.top, hsb.right, hsb.bottom);
    let hsb_track = Rect::new(hsb_l.right, hsb.top, hsb_r.left, hsb.bottom);
    let hsb_thumb = Rect::new(hsb_track.left + 40, hsb.top, hsb_track.left + 240, hsb.bottom);
    let w_htr = ctx.widget("exp_hsb_track", Action::Press, "资源管理器水平滚动条轨道");
    ctx.scene.draw_widget(style, sb_class, 4, 1, hsb_track, w_htr);
    let w_hl = ctx.widget("exp_hsb_l", Action::Press, "水平滚动条左箭头");
    ctx.scene.draw_widget(style, sb_class, 1, 9, hsb_l, w_hl);
    let w_hr = ctx.widget("exp_hsb_r", Action::Press, "水平滚动条右箭头");
    ctx.scene.draw_widget(style, sb_class, 1, 13, hsb_r, w_hr);
    let ht_st = if ui.hover() == Some("exp_hsb_thumb") { 2 } else { 1 };
    let w_hth = ctx.widget("exp_hsb_thumb", Action::Press, "资源管理器水平滚动条滑块");
    ctx.scene.draw_widget(style, sb_class, 2, ht_st, hsb_thumb, w_hth);

    let status_r = Rect::new(client.left, body.bottom, client.right, client.bottom);
    let st_w = ctx.widget("exp_status", Action::Press, "状态栏 (Status)");
    if !ctx.scene.draw_widget(style, "Status", 0, 1, status_r, st_w.clone()) {
        let st_bg = sys_color(style, crate::render::scene::ids::BTNFACE, Color::rgb(0xf0, 0xf0, 0xf0));
        ctx.scene.canvas.fill_rect(status_r, st_bg);
        ctx.scene.push_region(style, "Status", 0, 1, status_r, st_w);
    }
    push_txt(&mut ctx.scene, Rect::new(status_r.left + 12, status_r.top, status_r.right - 12, status_r.bottom), "98 items   |   1 item selected", MUTED, 11, false, Align::Left, "Status", 0, 1);

    ctx.scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ui::UiState;

    fn style() -> Option<VisualStyle> {
        if let Ok(p) = std::env::var("STUDIO_TEST_THEME") {
            return Some(VisualStyle::from_file(std::path::Path::new(&p)).expect("STUDIO_TEST_THEME"));
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/aero-26100.msstyles");
        if path.exists() {
            Some(VisualStyle::from_file(&path).expect("fixture aero-26100"))
        } else {
            None
        }
    }

    fn widget_region(scene: &Scene, id: &str) -> Region {
        scene
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().map(|w| w.id == id).unwrap_or(false))
            .unwrap_or_else(|| panic!("no region for widget {id}"))
            .clone()
    }

    #[test]
    fn controls_scene_emits_every_control() {
        let Some(style) = style() else { return; };
        let ui = UiState::demo_defaults();
        let scene = controls_scene(&style, &ui);
        for id in [
            "btn_standard", "btn_disabled", "radio_unset", "radio_set", "chk_unchecked",
            "chk_tristate", "edit_normal", "combo_editable", "spin_up", "listbox_0",
            "listview_0", "treeview_0", "treeview_glyph_0", "trackbar", "scrollbar_v_thumb",
            "tabs_1", "menu_0", "cap_close", "toolbar_0",
        ] {
            let region = widget_region(&scene, id);
            assert!(region.rect.width() > 0 && region.rect.height() > 0, "{id}");
        }
    }

    #[test]
    fn clicking_checkbox_toggles_it() {
        let Some(style) = style() else { return; };
        let mut ui = UiState::demo_defaults();
        let scene = controls_scene(&style, &ui);
        let region = widget_region(&scene, "chk_unchecked");
        let x = region.rect.left + 4;
        let y = region.rect.top + 4;
        ui.on_down(Some(&region), x, y);
        ui.on_up(Some(&region), x, y);
        assert!(ui.is_checked("chk_unchecked"));
    }

    #[test]
    fn clicking_tab_switches_page() {
        let Some(style) = style() else { return; };
        let mut ui = UiState::demo_defaults();
        let scene = controls_scene(&style, &ui);
        let region = widget_region(&scene, "tabs_2");
        ui.on_down(Some(&region), region.rect.left + 4, region.rect.top + 4);
        ui.on_up(Some(&region), region.rect.left + 4, region.rect.top + 4);
        assert_eq!(ui.tab_index(), 2);
    }

    #[test]
    fn e_opens_inspector_for_hovered_widget() {
        let Some(style) = style() else { return; };
        let mut ui = UiState::demo_defaults();
        let scene = controls_scene(&style, &ui);
        let region = widget_region(&scene, "btn_standard");
        ui.on_move(Some(&region), region.rect.left + 4, region.rect.top + 4);
        assert!(ui.on_key("e"));
        assert_eq!(ui.inspecting(), Some("btn_standard"));
    }

    #[test]
    fn window_scene_still_builds() {
        let Some(style) = style() else { return; };
        let scene = window_scene(&style, &UiState::demo_defaults());
        assert!(scene.regions.len() > 20);
    }

    #[test]
    fn taskbar_scene_emits_start_menu_and_taskbar() {
        let Some(style) = style() else { return; };
        let scene = taskbar_scene(&style, &UiState::demo_defaults());
        for id in [
            "shell_taskbar_bg", "shell_start_orb", "shell_task_0", "shell_clock",
            "shell_show_desktop", "shell_prog_list", "shell_placelist", "shell_shutdown",
        ] {
            let region = widget_region(&scene, id);
            assert!(region.rect.width() > 0 && region.rect.height() > 0, "{id}");
        }
    }

    #[test]
    fn explorer_scene_emits_navigation_and_scrollbars() {
        let Some(style) = style() else { return; };
        let scene = explorer_scene(&style, &UiState::demo_defaults());
        for id in [
            "exp_back", "exp_addr", "exp_search", "exp_tree_5",
            "exp_hdr_0", "exp_file_2", "exp_vsb_thumb", "exp_hsb_thumb", "exp_status",
        ] {
            let region = widget_region(&scene, id);
            assert!(region.rect.width() > 0 && region.rect.height() > 0, "{id}");
        }
    }
}
