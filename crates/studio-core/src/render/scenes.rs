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

impl<'a> Ctx<'a> {
    fn new_with_cache(
        style: &'a VisualStyle,
        ui: &'a UiState,
        cache: crate::render::scene::ImageCache,
    ) -> Ctx<'a> {
        let mut scene = Scene::with_cache(CANVAS_W, CANVAS_H, Color::rgb(0x1b, 0x1e, 0x21), cache);
        scene.canvas.vertical_gradient(
            Rect::new(0, 0, CANVAS_W, CANVAS_H),
            Color::rgb(0x33, 0x38, 0x3d),
            Color::rgb(0x16, 0x18, 0x1b),
        );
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

    /// Draws a DWMWindow atlas part as a nine-slice frame piece, no hit region.
    fn paint_atlas(&mut self, part_id: i32, rect: Rect, margins: Margins) -> bool {
        self.scene
            .paint_atlas_nine(self.style, "DWMWindow", part_id, 1, rect, margins)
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
        horizontal: bool,
    ) -> bool {
        let state_id = match &widget {
            Some(widget) => self.ui.state_for(&widget.id, state_id),
            None => state_id,
        };
        if self.scene.draw_image_tiled(
            self.style,
            "ScrollBar",
            part_id,
            state_id,
            rect,
            widget.clone(),
            horizontal,
        ) {
            return true;
        }
        self.draw_state_sizing("ScrollBar", part_id, state_id, rect, widget, 1)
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

    /// Text colour a themed part uses for its caption, falling back to dark.
    fn text_color(&self, class: &str, part_id: i32, state_id: i32) -> Color {
        let map = self.style.effective_prop_map(class, part_id, state_id);
        match map.get(&crate::render::scene::ids::TEXTCOLOR).map(|p| &p.value) {
            Some(PropValue::Color(c)) => *c,
            _ => TEXT,
        }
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
    c.draw_state("Toolbar", 2, state, rect, widget);
    c.glyph_fallback("Toolbar", 2, state, rect, 1);
}
fn atlas_size(style: &VisualStyle, part: i32) -> Option<(i32, i32)> {
    match style
        .effective_prop_map("DWMWindow", part, 1)
        .get(&crate::render::scene::ids::ATLASRECT)
        .map(|p| &p.value)
    {
        Some(PropValue::Rect(area)) => Some((area.width(), area.height())),
        _ => None,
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
    c.scene.canvas.fill_rect(client, Color::rgb(0xf0, 0xf0, 0xf0));

    let active = true;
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
        let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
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
    let radius = metrics.radius.max(0);
    let caption_h = metrics.caption_height.max(24);
    let border_w = metrics.border.clamp(1, 6);
    let border = Color::rgb(0xc4, 0xc8, 0xcc);
    let surface = Color::rgb(0xff, 0xff, 0xff);

    if metrics.shadow {
        c.scene.canvas.fill_round_rect(
            Rect::new(win.left - 5, win.top - 3, win.right + 5, win.bottom + 9),
            radius + 5,
            Color::rgba(0x00, 0x00, 0x00, 36),
        );
    }
    c.scene.canvas.fill_round_rect(win, radius, border);
    let inner = win.inset(Margins::new(border_w, border_w, border_w, border_w));
    c.scene.canvas.fill_round_rect(inner, (radius - border_w).max(0), surface);

    let caption_bottom = inner.top + caption_h;
    let client = Rect::new(inner.left, caption_bottom, inner.right, inner.bottom);
    c.scene.canvas.fill_rect(client, Color::rgb(0xf0, 0xf0, 0xf0));

    let text_color = match c
        .style
        .effective_prop_map("DWMWindow", 46, 1)
        .get(&crate::render::scene::ids::TEXTCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(color)) => *color,
        _ => Color::rgb(0x1a, 0x1a, 0x1a),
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

    let glyphs = [
        ("cap_min", 23, "DWMWindow.BUTTONMINGLYPH96"),
        ("cap_max", 19, "DWMWindow.BUTTONMAXGLYPH96"),
        ("cap_close", 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
    ];
    let button_w = metrics.button_w;
    let button_h = metrics.button_h;
    let gap = 2;
    let button_top = inner.top + (caption_h - button_h) / 2;
    for (i, (id, glyph_part, label)) in glyphs.iter().enumerate() {
        let right = win.right - border_w - (2 - i as i32) * (button_w + gap);
        let rect = Rect::new(right - button_w, button_top, right, button_top + button_h);
        let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
        if state >= 2 {
            let bg = if state == 3 { Color::rgb(0xd6, 0xd6, 0xd6) } else { Color::rgb(0xe8, 0xe8, 0xe8) };
            c.scene.canvas.fill_round_rect(rect, 4, bg);
        }
        let widget = c.widget(id, Action::Press, label);
        c.draw_state("DWMWindow", *glyph_part, state, rect, widget);
    }

    client
}
fn modern_chrome_atlas(c: &mut Ctx, win: Rect, title: &str, ui: &UiState) -> Rect {
    let metrics = crate::render::frame::metrics(c.style, ui.modern_preset());
    let radius = metrics.radius.max(0);
    let caption_h = metrics.caption_height.max(24);
    let surface = Color::rgb(0xff, 0xff, 0xff);

    let frame_top = atlas_size(c.style, 46).map(|(_, h)| h).unwrap_or(0);
    let frame_bottom = atlas_size(c.style, 1).map(|(_, h)| h).unwrap_or(0);
    let frame_left = atlas_size(c.style, 31).map(|(w, _)| w).unwrap_or(0);
    let frame_right = atlas_size(c.style, 33).map(|(w, _)| w).unwrap_or(0);
    let side_left = frame_left.max(1);
    let side_right = frame_right.max(1);
    let side_bottom = frame_bottom.max(1);

    // Soft shadow behind the window (Windows 8+ DWM always draws one).
    if metrics.shadow {
        c.scene.canvas.fill_round_rect(
            Rect::new(win.left - 5, win.top - 3, win.right + 5, win.bottom + 9),
            radius + 5,
            Color::rgba(0x00, 0x00, 0x00, 36),
        );
    }

    // The theme's DWM frame atlas defines the border and any alpha-rounded
    // corners; only the interior below the top frame is filled so transparent
    // fake-rounded corners in FRAMETOP/FRAMEBOTTOM remain crisp.
    let caption_bottom = win.top + caption_h;
    let body_top = win.top + frame_top.min(caption_h);
    let body = Rect::new(win.left + side_left, body_top, win.right - side_right, win.bottom - side_bottom);
    if body_top < caption_bottom {
        c.scene.canvas.fill_rect(
            Rect::new(body.left, body_top, body.right, caption_bottom),
            surface,
        );
    }
    let client = Rect::new(body.left, caption_bottom, body.right, body.bottom);
    c.scene.canvas.fill_rect(client, Color::rgb(0xf0, 0xf0, 0xf0));

    let atlas_h_margins = |part_id: i32, fallback_x: i32| -> Margins {
        let max_side = atlas_size(c.style, part_id)
            .map(|(w, _)| ((w - 2) / 2).max(1))
            .unwrap_or(fallback_x);
        match c
            .style
            .effective_prop_map("DWMWindow", part_id, 1)
            .get(&crate::render::scene::ids::SIZINGMARGINS)
            .map(|p| &p.value)
        {
            Some(PropValue::Margins(m)) if m.left > 0 || m.right > 0 => {
                Margins::new(m.left.min(max_side), m.right.min(max_side), 0, 0)
            }
            _ => Margins::new(fallback_x.min(max_side), fallback_x.min(max_side), 0, 0),
        }
    };

    if frame_top > 0 {
        let m = atlas_h_margins(46, frame_top.clamp(2, 16));
        c.paint_atlas(
            46,
            Rect::new(win.left, win.top, win.right, win.top + frame_top),
            m,
        );
    }
    if frame_bottom > 0 {
        let m = atlas_h_margins(1, frame_bottom.clamp(2, 16));
        c.paint_atlas(
            1,
            Rect::new(win.left, win.bottom - frame_bottom, win.right, win.bottom),
            m,
        );
    }
    if frame_left > 0 {
        c.paint_atlas(
            31,
            Rect::new(win.left, win.top + frame_top, win.left + frame_left, win.bottom - frame_bottom),
            Margins::new(0, 0, 2, 2),
        );
    }
    if frame_right > 0 {
        c.paint_atlas(
            33,
            Rect::new(win.right - frame_right, win.top + frame_top, win.right, win.bottom - frame_bottom),
            Margins::new(0, 0, 2, 2),
        );
    }

    // Title text colour comes from DWMWindow.TOPFRAME(ACTIVE).
    let text_color = match c
        .style
        .effective_prop_map("DWMWindow", 46, 1)
        .get(&crate::render::scene::ids::TEXTCOLOR)
        .map(|p| &p.value)
    {
        Some(PropValue::Color(color)) => *color,
        _ => Color::rgb(0x1a, 0x1a, 0x1a),
    };
    let title_top = win.top + (caption_h - 20) / 2;
    c.text(
        Rect::new(body.left + 14, title_top, body.right - metrics.button_w * 3 - 40, title_top + 20),
        title,
        text_color,
        13,
        false,
        Align::Left,
    );

    let glyphs = [
        ("cap_min", 23, "DWMWindow.BUTTONMINGLYPH96"),
        ("cap_max", 19, "DWMWindow.BUTTONMAXGLYPH96"),
        ("cap_close", 11, "DWMWindow.BUTTONCLOSEGLYPH96"),
    ];
    let button_w = metrics.button_w;
    let button_h = metrics.button_h;
    let gap = 2;
    let button_top = win.top + (caption_h - button_h) / 2;
    for (i, (id, glyph_part, label)) in glyphs.iter().enumerate() {
        let right = win.right - side_right - (2 - i as i32) * (button_w + gap);
        let rect = Rect::new(right - button_w, button_top, right, button_top + button_h);
        let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
        if state >= 2 {
            let bg = if state == 3 { Color::rgb(0xd6, 0xd6, 0xd6) } else { Color::rgb(0xe8, 0xe8, 0xe8) };
            c.scene.canvas.fill_round_rect(rect, 4, bg);
        }
        let widget = c.widget(id, Action::Press, label);
        c.draw_state("DWMWindow", *glyph_part, state, rect, widget);
    }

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
    let mut c = Ctx::new_with_cache(style, ui, cache);
    let win = Rect::new(30, 20, 950, 780);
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
    push_button(&mut c, ui, "btn_default", Rect::new(col(0), label_y + 86, col(0) + 180, label_y + 114), "默认按钮", 1);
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
    edit(&mut c, ui, "edit_normal", Rect::new(col(3), label_y + 18, col(3) + 178, label_y + 44), "normal", false, false);
    edit(&mut c, ui, "edit_disabled", Rect::new(col(3), label_y + 50, col(3) + 178, label_y + 76), "disabled", true, false);
    edit(&mut c, ui, "edit_password", Rect::new(col(3), label_y + 82, col(3) + 178, label_y + 108), "••••••••", false, true);
    edit(&mut c, ui, "edit_readonly", Rect::new(col(3), label_y + 114, col(3) + 178, label_y + 140), "readonly", false, false);
    c.section(col(3), label_y + 148, "Combobox");
    combo(&mut c, ui, "combo_editable", Rect::new(col(3), label_y + 166, col(3) + 178, label_y + 192), true, false);
    combo(&mut c, ui, "combo_list", Rect::new(col(3), label_y + 198, col(3) + 178, label_y + 224), false, false);
    combo(&mut c, ui, "combo_simple", Rect::new(col(3), label_y + 230, col(3) + 178, label_y + 256), false, false);

    // Section: group box + spinner, link, progress bars, listbox, listview.
    let row2 = label_y + 270;
    c.draw("Button", "GROUPBOX", "NORMAL", Rect::new(col(0), row2, col(0) + 180, row2 + 78), None);
    c.text(Rect::new(col(0), row2, col(0) + 180, row2 + 16), "分组框", TEXT, 12, false, Align::Center);
    c.text(Rect::new(col(0) + 10, row2 + 24, col(0) + 70, row2 + 40), "Spinner:", TEXT, 12, false, Align::Left);
    let spin_rect = Rect::new(col(0) + 76, row2 + 22, col(0) + 158, row2 + 46);
    edit(&mut c, ui, "spin_edit", spin_rect, &ui.spin_value("spin").to_string(), false, false);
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
        8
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

fn edit(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, text: &str, disabled: bool, password: bool) {
    let focused = ui.edit_is_focused(id);
    let bg_state = if disabled { 3 } else if focused { 4 } else { 1 };
    let border_state = if disabled { 4 } else if focused { 3 } else { 1 };
    c.draw_state("Edit", 3, bg_state, rect, None);
    let widget = if disabled {
        None
    } else {
        c.widget(id, Action::Focus, "Edit.EDITTEXT")
    };
    c.draw_state("Edit", 6, border_state, rect, widget);
    let display = if password { "••••••••" } else { text };
    c.text(
        Rect::new(rect.left + 6, rect.top + 5, rect.right - 6, rect.bottom - 3),
        display,
        if disabled { DISABLED_TEXT } else { TEXT },
        12,
        false,
        Align::Left,
    );
    if focused {
        let caret_x = rect.left + 8 + (display.chars().count() as i32 * 7).min(rect.width() - 14);
        c.scene.canvas.fill_rect(Rect::new(caret_x, rect.top + 5, caret_x + 1, rect.bottom - 5), TEXT);
    }
}

const COMBO_ITEMS: [&str; 3] = ["项目一", "项目二", "项目三"];

fn combo(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect, editable: bool, disabled: bool) {
    c.combo_rects.insert(id.to_string(), rect);
    let arrow_hot = ui.is_hover(&format!("{id}_arrow"));
    let arrow_pressed = ui.is_pressed(&format!("{id}_arrow"));
    let arrow_state = if arrow_pressed { 3 } else if arrow_hot { 2 } else { 1 };

    if editable {
        let focus = ui.edit_is_focused(id);
        c.draw_state("Edit", 3, if focus { 4 } else { 1 }, rect, None);
        let edit_widget = c.widget(id, Action::Focus, "ComboBox · 可编辑");
        c.draw_state("Edit", 6, if focus { 3 } else { 1 }, rect, edit_widget);
    } else {
        let state = if disabled { 4 } else if arrow_pressed { 3 } else if ui.is_hover(id) { 2 } else { 1 };
        let widget = if disabled {
            None
        } else {
            c.widget(id, Action::ComboToggle, "ComboBox · 列表")
        };
        c.draw_state("Combobox", 5, state, rect, widget);
    }

    let arrow = Rect::new(rect.right - 20, rect.top + 2, rect.right - 2, rect.bottom - 2);
    if !disabled {
        let widget = c.widget(&format!("{id}_arrow"), Action::ComboToggle, "Combobox.DROPDOWNBUTTON");
        c.draw_state("Combobox", 1, arrow_state, arrow, widget);
        c.glyph_fallback("Combobox", 1, arrow_state, arrow, 1);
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
    c.draw_state("Spin", 1, up_state, up, up_widget);
    c.draw_state("Spin", 2, down_state, down, down_widget);
    c.glyph_fallback("Spin", 1, up_state, up, 0);
    c.glyph_fallback("Spin", 2, down_state, down, 1);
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
        // Marquee: moving overlay.
        let offset = ((rect.width() - 40) as f32 * 0.45) as i32;
        c.draw_state("Progress", 7, 0, Rect::new(rect.left + offset, rect.top + 2, rect.left + offset + 40, rect.bottom - 2), None);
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
const SELECT_BG: Color = Color::rgb(0xcc, 0xe8, 0xff);
const SELECT_BORDER: Color = Color::rgb(0x99, 0xd1, 0xff);
const HOT_BG: Color = Color::rgb(0xe5, 0xf3, 0xff);

fn listbox(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    c.draw_state("Listbox", 0, 0, rect, None);
    let selected = ui.list_selected(id);
    for (i, item) in LISTBOX_ITEMS.iter().enumerate() {
        let row = Rect::new(rect.left + 2, rect.top + 2 + i as i32 * 24, rect.right - 2, rect.top + 2 + i as i32 * 24 + 24);
        let hot = ui.is_hover(&format!("{id}_{i}"));
        let state = match (hot, selected == Some(i)) {
            (true, true) => 2,
            (false, true) => 3,
            (true, false) => 1,
            (false, false) => 0,
        };
        let widget = c.widget(&format!("{id}_{i}"), Action::ListSelect { index: i }, &format!("Listbox.ITEM · {item}"));
        if selected == Some(i) {
            c.scene.canvas.fill_rect(row, SELECT_BG);
            c.scene.canvas.stroke_rect(row, SELECT_BORDER, 1);
        } else if hot {
            c.scene.canvas.fill_rect(row, HOT_BG);
        }
        c.hit("Listbox", 5, state, row, widget);
        c.text(
            Rect::new(row.left + 6, row.top + 4, row.right - 4, row.bottom - 2),
            *item,
            TEXT,
            12,
            false,
            Align::Left,
        );
    }
}

fn list_view(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    c.draw_state("ListView", 0, 0, rect, None);
    let header_h = 26;
    let columns = [("名称", 0, 70), ("类型", 70, 48), ("大小", 118, 58)];
    for (name, x, w) in columns {
        let header = Rect::new(rect.left + x, rect.top, rect.left + x + w, rect.top + header_h);
        c.draw_state("Header", 1, 1, header, None);
        if x == 0 && c.style.class_by_name("Header").map(|cl| cl.parts.contains_key(&4)).unwrap_or(false) {
            let arrow = Rect::new(header.right - 10, header.top + 8, header.right - 2, header.top + 18);
            c.draw_state("Header", 4, 1, arrow, None);
            c.glyph_fallback("Header", 4, 1, arrow, 1);
        }
        c.text(
            Rect::new(header.left + 6, header.top + 4, header.right - 4, header.bottom - 2),
            name,
            TEXT,
            11,
            false,
            Align::Left,
        );
    }
    let rows = [("文件一", "文本", "12 KB"), ("文件二", "图片", "240 KB"), ("文件三", "程序", "1.2 MB")];
    let selected = ui.list_selected(id);
    for (i, row) in rows.iter().enumerate() {
        let (name, kind, size) = *row;
        let y = rect.top + header_h + i as i32 * 24;
        let row_rect = Rect::new(rect.left, y, rect.right, y + 24);
        let hot = ui.is_hover(&format!("{id}_{i}"));
        let state = match (hot, selected == Some(i)) {
            (true, true) => 6,
            (false, true) => 3,
            (true, false) => 2,
            (false, false) => 1,
        };
        let widget = c.widget(&format!("{id}_{i}"), Action::ListSelect { index: i }, &format!("ListView.LISTITEM · {name}"));
        if selected == Some(i) {
            c.scene.canvas.fill_rect(row_rect, SELECT_BG);
            c.scene.canvas.stroke_rect(row_rect, SELECT_BORDER, 1);
        } else if hot {
            c.scene.canvas.fill_rect(row_rect, HOT_BG);
        }
        c.hit("ListView", 1, state, row_rect, widget);
        c.text(Rect::new(row_rect.left + 6, y + 4, row_rect.left + 66, y + 22), name, TEXT, 11, false, Align::Left);
        c.text(Rect::new(row_rect.left + 74, y + 4, row_rect.left + 116, y + 22), kind, MUTED, 11, false, Align::Left);
        c.text(Rect::new(row_rect.left + 120, y + 4, row_rect.right - 5, y + 22), size, MUTED, 11, false, Align::Right);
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
    c.draw_state("TreeView", 0, 0, rect, None);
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
        let widget = c.widget(&format!("{id}_{node}"), Action::TreeSelect { node }, &format!("TreeView.TREEITEM · {label}"));
        if selected {
            c.scene.canvas.fill_rect(row, SELECT_BG);
            c.scene.canvas.stroke_rect(row, SELECT_BORDER, 1);
        } else if hot {
            c.scene.canvas.fill_rect(row, HOT_BG);
        }
        c.hit("TreeView", 1, row_state, row, widget);

        if has_children {
            let expanded = ui.tree_is_expanded(node);
            let glyph_id = format!("{id}_glyph_{node}");
            let glyph_rect = Rect::new(rect.left + 6 + depth * 16, y + 3, rect.left + 22 + depth * 16, y + 17);
            let glyph_hot = ui.is_hover(&glyph_id);
            let glyph_widget = c.widget(&glyph_id, Action::TreeExpand { node }, "TreeView.GLYPH");
            c.draw_state("TreeView", if glyph_hot { 4 } else { 2 }, if expanded { 2 } else { 1 }, glyph_rect, glyph_widget);
        }
        c.text(
            Rect::new(rect.left + 24 + depth * 16, y + 3, rect.right - 4, y + 18),
            label,
            TEXT,
            12,
            false,
            Align::Left,
        );
        y += 20;
    }
}

fn trackbar(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let value = ui.track_value(id);
    c.draw_state("TrackBar", 1, 1, rect, None);
    let x = rect.left + 8 + ((rect.width() - 16) as f32 * value) as i32;
    let thumb = Rect::new(x - 5, rect.top + 2, x + 6, rect.bottom - 2);
    let state = if ui.is_pressed(id) { 3 } else if ui.is_hover(id) { 2 } else { 1 };
    let travel = (rect.width() - 16).max(1);
    let widget = c.widget(id, Action::TrackSet { left: rect.left + 8, travel }, "TrackBar.THUMB");
    c.draw_state("TrackBar", 3, state, thumb, widget);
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

/// Draws an arrow button. Aero's image is a flat 17×17 background without the
/// chevron (Windows draws it with a built-in glyph), so when the slice has too
/// little contrast we draw the chevron ourselves.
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
    let stats = c
        .scene
        .image_slice_stats(c.style, "ScrollBar", 1, state);
    let flat = stats.map(|(min, max, _)| max.saturating_sub(min) < 40).unwrap_or(true);
    let transparent = matches!(
        c.style
            .effective_prop_map("ScrollBar", 1, state)
            .get(&crate::render::scene::ids::TRANSPARENT)
            .map(|p| &p.value),
        Some(PropValue::Bool(true))
    );
    if transparent {
        c.draw_state_keyed("ScrollBar", 1, state, rect, Some(widget));
    } else {
        c.draw_state("ScrollBar", 1, state, rect, Some(widget));
    }
    if flat {
        let average = stats.map(|(_, _, avg)| avg).unwrap_or(150);
        let color = if average > 140 {
            Color::rgb(0x55, 0x55, 0x55)
        } else {
            Color::rgb(0xe8, 0xe8, 0xe8)
        };
        chevron(c, rect, dir, color);
    }
}

impl Ctx<'_> {
    /// Some theme parts are only the button background; Windows draws the
    /// arrow/chevron glyph itself (combobox dropdown, spinner arrows). When the
    /// image slice has no contrasting glyph, draw one so the control is not an
    /// empty square.
    fn glyph_fallback(&mut self, class: &str, part_id: i32, state_id: i32, rect: Rect, dir: i32) {
        let contrast = self
            .scene
            .image_slice_center_contrast(self.style, class, part_id, state_id)
            .unwrap_or(0);
        if contrast >= 40 {
            return;
        }
        let average = self
            .scene
            .image_slice_stats(self.style, class, part_id, state_id)
            .map(|(_, _, avg)| avg)
            .unwrap_or(150);
        let color = if average > 140 {
            Color::rgb(0x55, 0x55, 0x55)
        } else {
            Color::rgb(0xe8, 0xe8, 0xe8)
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
    let size = (rect.width().min(rect.height()) / 6).clamp(2, 4);
    let (x0, y0, x1, y1, x2, y2) = match dir {
        0 => (cx - size, cy + size / 2, cx, cy - size / 2, cx + size, cy + size / 2),
        1 => (cx - size, cy - size / 2, cx, cy + size / 2, cx + size, cy - size / 2),
        2 => (cx + size / 2, cy - size, cx - size / 2, cy, cx + size / 2, cy + size),
        _ => (cx - size / 2, cy - size, cx + size / 2, cy, cx - size / 2, cy + size),
    };
    line(c, x0, y0, x1, y1, color, 2);
    line(c, x1, y1, x2, y2, color, 2);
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

/// Tabs are composed from the theme's three top-tab parts: left edge, middle
/// (stretched) and right edge. The edges keep their natural width; the middle
/// image is a vertical gradient strip, so stretching it horizontally is correct
/// (stretching the *edge* slices was what made the sides look wrong).
fn tab_item(c: &mut Ctx, ui: &UiState, id: &str, index: usize, rect: Rect, label: &str, top: bool) {
    let selected = ui.tab_index() == index;
    let hot = ui.is_hover(id);
    let state = if selected { 3 } else if hot { 2 } else { 1 };
    let (middle, left, right) = if top { (5, 6, 7) } else { (1, 2, 3) };
    let widget = c.widget(id, Action::Tab { index }, &format!("Tab.TOPTABITEM · {label}"));
    let state = c.ui.state_for(id, state);

    let body = if selected {
        Color::rgb(0xff, 0xff, 0xff)
    } else if hot {
        Color::rgb(0xe5, 0xf3, 0xff)
    } else {
        Color::rgb(0xeb, 0xeb, 0xeb)
    };
    c.scene.canvas.fill_rect(rect, body);

    let max_edge = (rect.width() / 3).max(3);
    let left_w = c
        .scene
        .image_slice_size(c.style, "Tab", left, state)
        .map(|(w, _)| w)
        .unwrap_or(6)
        .clamp(3, 12)
        .min(max_edge);
    let right_w = c
        .scene
        .image_slice_size(c.style, "Tab", right, state)
        .map(|(w, _)| w)
        .unwrap_or(6)
        .clamp(3, 12)
        .min(max_edge);
    let left_rect = Rect::new(rect.left, rect.top, rect.left + left_w, rect.bottom);
    let right_rect = Rect::new(rect.right - right_w, rect.top, rect.right, rect.bottom);
    let mid_rect = Rect::new(left_rect.right, rect.top, right_rect.left, rect.bottom);
    c.paint_sizing("Tab", left, state, left_rect, 1);
    if mid_rect.width() > 0 {
        c.paint_sizing("Tab", middle, state, mid_rect, 1);
    }
    c.paint_sizing("Tab", right, state, right_rect, 1);
    if selected {
        c.scene.canvas.fill_rect(
            Rect::new(rect.left + 2, rect.top, rect.right - 2, rect.top + 2),
            Color::rgb(0x4a, 0xa3, 0xff),
        );
    }
    // One hit region for the whole tab; the decorative parts are painted only.
    c.hit("Tab", 5, state, rect, widget);
    c.text(
        Rect::new(rect.left + 4, rect.top + 5, rect.right - 4, rect.bottom - 2),
        label,
        TEXT,
        12,
        selected,
        Align::Center,
    );
}

fn tabs(c: &mut Ctx, ui: &UiState, id: &str, rect: Rect) {
    let tab_w = 84;
    let tab_h = 26;
    for (i, label) in TABS.iter().enumerate() {
        let tab_rect = Rect::new(rect.left + i as i32 * (tab_w + 2), rect.top, rect.left + i as i32 * (tab_w + 2) + tab_w, rect.top + tab_h);
        tab_item(c, ui, &format!("{id}_{i}"), i, tab_rect, label, true);
    }
    let pane = Rect::new(rect.left, rect.top + tab_h, rect.right, rect.bottom);
    c.paint("Tab", 9, 0, pane);
    c.paint("Tab", 10, 0, pane);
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
        if state == 3 || state == 2 {
            c.scene.canvas.fill_rect(item, SELECT_BG);
            c.scene.canvas.stroke_rect(item, SELECT_BORDER, 1);
        }
        c.draw_state("Menu", 8, state, item, widget);
        c.text(
            Rect::new(item.left, item.top + 3, item.right, item.bottom - 2),
            *title,
            TEXT,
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
    let mut c = Ctx::new_with_cache(style, ui, cache);
    let win = Rect::new(60, 48, 860, 588);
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
        tab_item(&mut c, ui, &format!("tab_{i}"), i, tab_rect, label, true);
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
}
