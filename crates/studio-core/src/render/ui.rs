//! Interactive preview state: hover / press / toggle / tabs / scrollbars / menus.
//!
//! The preview is a raster image, so the widget state machine lives in core and
//! the UI only forwards pointer and key events. Rendering reads this state to
//! pick part states exactly like Windows does: hover → HOT, press → PRESSED,
//! checked → CHECKED*, disabled → *DISABLED, focus → FOCUSED.

use std::collections::{BTreeMap, BTreeSet};

use crate::render::frame::ModernPreset;
use crate::render::scene::Region;

/// Which window frame to compose.
///
/// Windows has two: the classic uxtheme frame (`Window` class, used by Basic
/// themes and non-composited windows) and the DWM-composited frame
/// (`DWMWindow` class, used by the modern Windows 10/11 frame with its atlas
/// parts and glyphs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStyle {
    Basic,
    Modern,
}

impl FrameStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            FrameStyle::Basic => "basic",
            FrameStyle::Modern => "modern",
        }
    }

    pub fn from_name(name: &str) -> FrameStyle {
        match name {
            "basic" => FrameStyle::Basic,
            _ => FrameStyle::Modern,
        }
    }
}

/// What a click on this region does, following the Win32 control semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Push button, caption button, toolbar button: visual press only.
    Press,
    /// Checkbox: toggles between unchecked/checked.
    Toggle,
    /// Tri-state checkbox: unchecked → checked → mixed → unchecked.
    ToggleTri,
    /// Radio button; `group` links the options.
    Radio { group: String },
    /// Tab control: selects the tab with this index.
    Tab { index: usize },
    /// Combo box: open/close the drop-down list.
    ComboToggle,
    /// Item in an open combo list.
    ComboSelect { index: usize },
    /// Listbox / listview row.
    ListSelect { index: usize },
    /// Treeview glyph: expand/collapse `node`.
    TreeExpand { node: usize },
    /// Treeview row: select it.
    TreeSelect { node: usize },
    /// Scrollbar arrow: scroll by one line.
    ScrollLine { delta: i32 },
    /// Scrollbar track (page area).
    ScrollPage { delta: i32 },
    /// Scrollbar thumb: start dragging. `travel` is the pixel distance the
    /// thumb can move, so dragging maps 1:1 to the scroll range.
    ScrollThumb { horizontal: bool, travel: i32 },
    /// Trackbar: set the value from the pointer position and drag.
    TrackSet { left: i32, travel: i32 },
    /// Edit control: take focus.
    Focus,
    /// Menu bar item: open the drop-down.
    MenuOpen { index: usize },
    /// Item of an open menu.
    MenuItem { index: usize },
    /// Up/down spinner button.
    Spin { delta: i32 },
}

/// A region that behaves like a control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widget {
    pub id: String,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    ScrollThumb { horizontal: bool, start_pointer: i32, start_value: f32, travel: i32 },
    TrackThumb { start_x: i32, start_value: f32, travel: i32 },
}

#[derive(Debug)]
pub struct UiState {
    hover: Option<String>,
    pressed: Option<String>,
    selected: Option<String>,
    checked: BTreeMap<String, bool>,
    tri: BTreeMap<String, u8>,
    radio: BTreeMap<String, String>,
    tab: usize,
    combo_open: Option<String>,
    combo_value: BTreeMap<String, usize>,
    list_selected: BTreeMap<String, usize>,
    tree_selected: Option<String>,
    tree_expanded: BTreeSet<usize>,
    scroll: BTreeMap<String, f32>,
    track: BTreeMap<String, f32>,
    spin: BTreeMap<String, i32>,
    edit_focus: Option<String>,
    frame: FrameStyle,
    modern_preset: ModernPreset,
    window_active: bool,
    window_maximized: bool,
    window_size: Option<(i32, i32)>,
    transparent_bg: bool,
    inspect: Option<String>,
    forced_state: Option<i32>,
    drag: Option<(String, Drag)>,
    menu_open: Option<usize>,
    menu_hover: Option<usize>,
    /// Checked state of checkable popup items, keyed by (menu, item).
    menu_checked: BTreeMap<(usize, usize), bool>,
    /// Action/scroll target of the currently pressed widget, for auto-repeat.
    pressed_action: Option<Action>,
    pressed_scroll: Option<(String, f32)>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            hover: None,
            pressed: None,
            selected: None,
            checked: BTreeMap::new(),
            tri: BTreeMap::new(),
            radio: BTreeMap::new(),
            tab: 0,
            combo_open: None,
            combo_value: BTreeMap::new(),
            list_selected: BTreeMap::new(),
            tree_selected: None,
            tree_expanded: BTreeSet::new(),
            scroll: BTreeMap::new(),
            track: BTreeMap::new(),
            spin: BTreeMap::new(),
            edit_focus: None,
            frame: FrameStyle::Basic,
            modern_preset: ModernPreset::Auto,
            window_active: true,
            window_maximized: false,
            window_size: None,
            transparent_bg: false,
            inspect: None,
            forced_state: None,
            drag: None,
            menu_open: None,
            menu_hover: None,
            menu_checked: BTreeMap::new(),
            pressed_action: None,
            pressed_scroll: None,
        }
    }
}

impl UiState {
    /// Defaults mirroring the reference Control Demo: one radio checked, one
    /// checkbox checked, tri-state boxes mixed, a tree node expanded, etc.
    pub fn demo_defaults() -> Self {
        let mut ui = UiState::default();
        ui.checked.insert("chk_checked".into(), true);
        ui.checked.insert("chk_checked_disabled".into(), true);
        ui.tri.insert("chk_tristate".into(), 2);
        ui.tri.insert("chk_tristate_disabled".into(), 2);
        ui.radio.insert("radios".into(), "radio_set".into());
        ui.tree_expanded.insert(0);
        ui.tree_expanded.insert(2);
        ui.combo_value.insert("combo_editable".into(), 0);
        ui.combo_value.insert("combo_list".into(), 0);
        ui.combo_value.insert("combo_simple".into(), 0);
        ui.list_selected.insert("listbox".into(), 1);
        ui.list_selected.insert("listview".into(), 0);
        ui.scroll.insert("scrollbar_v".into(), 0.35);
        ui.scroll.insert("scrollbar_h".into(), 0.35);
        ui.track.insert("trackbar".into(), 0.4);
        ui.menu_checked.insert((2, 0), true);
        ui.menu_checked.insert((2, 1), true);
        ui
    }

    pub fn hover(&self) -> Option<&str> {
        self.hover.as_deref()
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn inspecting(&self) -> Option<&str> {
        self.inspect.as_deref()
    }

    pub fn forced_state(&self) -> Option<i32> {
        self.forced_state
    }

    pub fn frame_style(&self) -> FrameStyle {
        self.frame
    }

    pub fn set_frame(&mut self, frame: FrameStyle) -> bool {
        if self.frame == frame {
            false
        } else {
            self.frame = frame;
            true
        }
    }

    pub fn modern_preset(&self) -> ModernPreset {
        self.modern_preset
    }

    pub fn set_modern_preset(&mut self, preset: ModernPreset) -> bool {
        if self.modern_preset == preset {
            false
        } else {
            self.modern_preset = preset;
            true
        }
    }

    pub fn window_active(&self) -> bool {
        self.window_active
    }

    pub fn set_window_active(&mut self, active: bool) -> bool {
        if self.window_active == active {
            false
        } else {
            self.window_active = active;
            true
        }
    }

    pub fn window_maximized(&self) -> bool {
        self.window_maximized
    }

    pub fn set_window_maximized(&mut self, maximized: bool) -> bool {
        if self.window_maximized == maximized {
            false
        } else {
            self.window_maximized = maximized;
            true
        }
    }

    pub fn window_size(&self) -> Option<(i32, i32)> {
        self.window_size
    }

    pub fn set_window_size(&mut self, size: Option<(i32, i32)>) -> bool {
        if self.window_size == size {
            false
        } else {
            self.window_size = size;
            true
        }
    }

    pub fn transparent_bg(&self) -> bool {
        self.transparent_bg
    }

    pub fn set_transparent_bg(&mut self, transparent: bool) -> bool {
        if self.transparent_bg == transparent {
            false
        } else {
            self.transparent_bg = transparent;
            true
        }
    }

    pub fn tab_index(&self) -> usize {
        self.tab
    }

    pub fn is_hover(&self, id: &str) -> bool {
        self.hover.as_deref() == Some(id)
    }

    pub fn is_pressed(&self, id: &str) -> bool {
        self.pressed.as_deref() == Some(id)
    }

    pub fn is_checked(&self, id: &str) -> bool {
        self.checked.get(id).copied().unwrap_or(false)
    }

    pub fn tri_state(&self, id: &str) -> u8 {
        self.tri.get(id).copied().unwrap_or(0)
    }

    pub fn radio_selected(&self, group: &str, id: &str) -> bool {
        self.radio.get(group).map(|v| v == id).unwrap_or(false)
    }

    pub fn combo_value(&self, id: &str) -> usize {
        self.combo_value.get(id).copied().unwrap_or(0)
    }

    pub fn combo_is_open(&self, id: &str) -> bool {
        self.combo_open.as_deref() == Some(id)
    }

    pub fn list_selected(&self, id: &str) -> Option<usize> {
        self.list_selected.get(id).copied()
    }

    pub fn tree_selected(&self, id: &str) -> bool {
        self.tree_selected.as_deref() == Some(id)
    }

    pub fn tree_is_expanded(&self, node: usize) -> bool {
        self.tree_expanded.contains(&node)
    }

    pub fn scroll_value(&self, id: &str) -> f32 {
        self.scroll.get(id).copied().unwrap_or(0.0)
    }

    pub fn track_value(&self, id: &str) -> f32 {
        self.track.get(id).copied().unwrap_or(0.4)
    }

    pub fn spin_value(&self, id: &str) -> i32 {
        self.spin.get(id).copied().unwrap_or(0)
    }

    pub fn edit_is_focused(&self, id: &str) -> bool {
        self.edit_focus.as_deref() == Some(id)
    }

    pub fn menu_open(&self) -> Option<usize> {
        self.menu_open
    }

    pub fn menu_hover(&self) -> Option<usize> {
        self.menu_hover
    }

    pub fn menu_checked(&self, menu: usize, item: usize) -> bool {
        *self.menu_checked.get(&(menu, item)).unwrap_or(&false)
    }

    /// State override while inspecting (lets the user preview every style of a
    /// part without changing the widget's interactive state).
    pub fn state_for(&self, id: &str, default_state: i32) -> i32 {
        if self.inspect.as_deref() == Some(id) {
            if let Some(forced) = self.forced_state {
                return forced;
            }
        }
        default_state
    }

    pub fn open_inspect(&mut self, widget: &str) -> bool {
        if self.inspect.as_deref() == Some(widget) {
            self.inspect = None;
            self.forced_state = None;
        } else {
            self.inspect = Some(widget.to_string());
            self.forced_state = None;
        }
        true
    }

    pub fn close_inspect(&mut self) -> bool {
        let had = self.inspect.is_some();
        self.inspect = None;
        self.forced_state = None;
        had
    }

    pub fn select_state(&mut self, state: i32) -> bool {
        if self.inspect.is_some() {
            self.forced_state = Some(state);
            true
        } else {
            false
        }
    }

    pub fn reset(&mut self) {
        let inspect = self.inspect.clone();
        let frame = self.frame;
        let preset = self.modern_preset;
        let active = self.window_active;
        let transparent = self.transparent_bg;
        *self = UiState::demo_defaults();
        self.inspect = inspect;
        self.frame = frame;
        self.modern_preset = preset;
        self.window_active = active;
        self.transparent_bg = transparent;
    }

    /// Pointer moved. Returns true when a redraw is needed.
    pub fn on_move(&mut self, region: Option<&Region>, x: i32, y: i32) -> bool {
        let id = region.and_then(|r| r.widget.as_ref()).map(|w| w.id.clone());
        let mut changed = id != self.hover;
        self.hover = id;

        if let Some((drag_id, drag)) = self.drag.clone() {
            match drag {
                Drag::ScrollThumb { horizontal, start_pointer, start_value, travel } => {
                    let pointer = if horizontal { x } else { y };
                    let value = (start_value + (pointer - start_pointer) as f32 / travel.max(1) as f32)
                        .clamp(0.0, 1.0);
                    self.scroll.insert(drag_id, value);
                    changed = true;
                }
                Drag::TrackThumb { start_x, start_value, travel } => {
                    let value = (start_value + (x - start_x) as f32 / travel.max(1) as f32)
                        .clamp(0.0, 1.0);
                    self.track.insert(drag_id, value);
                    changed = true;
                }
            }
        }

        if self.menu_open.is_some() {
            let hover_item = region.and_then(|r| match &r.widget {
                Some(w) => match w.action {
                    Action::MenuItem { index } => Some(index),
                    _ => None,
                },
                None => None,
            });
            if hover_item != self.menu_hover {
                self.menu_hover = hover_item;
                changed = true;
            }
            // Windows switches the open menu when hovering another menu bar item.
            if let Some(widget) = region.and_then(|r| r.widget.as_ref()) {
                if let Action::MenuOpen { index } = widget.action {
                    if self.menu_open != Some(index) {
                        self.menu_open = Some(index);
                        self.menu_hover = None;
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Pointer button released. Returns true when a redraw is needed.
    pub fn on_up(&mut self, region: Option<&Region>, x: i32, y: i32) -> bool {
        let released = self.pressed.take();
        self.drag = None;
        self.pressed_action = None;
        self.pressed_scroll = None;

        let Some(region) = region else {
            return released.is_some();
        };
        let Some(widget) = &region.widget else {
            return released.is_some();
        };
        // A click only fires when press and release hit the same widget, which
        // is what Win32 buttons do.
        if released.as_deref() != Some(widget.id.as_str()) {
            return released.is_some();
        }
        self.selected = Some(widget.id.clone());
        self.apply(&widget.action, region, x, y);
        true
    }

    /// Pointer button pressed.
    pub fn on_down(&mut self, region: Option<&Region>, x: i32, y: i32) -> bool {
        let Some(region) = region else {
            self.pressed = None;
            return true;
        };
        let Some(widget) = &region.widget else {
            self.pressed = None;
            return true;
        };
        self.pressed = Some(widget.id.clone());
        self.selected = Some(widget.id.clone());
        self.pressed_action = Some(widget.action.clone());
        self.pressed_scroll = match &widget.action {
            Action::ScrollLine { delta } => {
                Some((Self::scroll_target(&widget.id), *delta as f32 * 0.04))
            }
            Action::ScrollPage { delta } => {
                Some((Self::scroll_target(&widget.id), *delta as f32 * 0.2))
            }
            _ => None,
        };
        match &widget.action {
            Action::ScrollThumb { horizontal, travel } => {
                let target = Self::scroll_target(&widget.id);
                self.drag = Some((
                    target.clone(),
                    Drag::ScrollThumb {
                        horizontal: *horizontal,
                        start_pointer: if *horizontal { x } else { y },
                        start_value: self.scroll_value(&target),
                        travel: *travel,
                    },
                ));
            }
            Action::TrackSet { left, travel } => {
                self.set_track_from_left(&widget.id, *left, *travel, x);
                self.drag = Some((
                    widget.id.clone(),
                    Drag::TrackThumb {
                        start_x: x,
                        start_value: self.track_value(&widget.id),
                        travel: *travel,
                    },
                ));
            }
            _ => {}
        }
        true
    }

    /// The renderer keys scroll positions by the scrollbar base id, while widget ids
/// carry a `_line_*` / `_page_*` / `_thumb` suffix.
fn scroll_target(id: &str) -> String {
    for suffix in ["_line_up", "_line_down", "_page_up", "_page_down", "_thumb"] {
        if let Some(base) = id.strip_suffix(suffix) {
            return base.to_string();
        }
    }
    id.to_string()
}
    /// Auto-repeat while a scrollbar arrow/page button is held down.
    pub fn repeat(&mut self) -> bool {
        let Some((target, step)) = self.pressed_scroll.clone() else {
            return false;
        };
        let value = (self.scroll_value(&target) + step).clamp(0.0, 1.0);
        self.scroll.insert(target, value);
        true
    }

    /// Mouse wheel over a scrollbar scrolls it (one notch = 3 lines).
    pub fn on_wheel(&mut self, region: Option<&Region>, delta: i32) -> bool {
        let Some(widget) = region.and_then(|r| r.widget.as_ref()) else {
            return false;
        };
        if delta == 0 || !widget.id.starts_with("scrollbar") {
            return false;
        }
        let target = Self::scroll_target(&widget.id);
        let value = (self.scroll_value(&target) + delta as f32 * 0.10).clamp(0.0, 1.0);
        self.scroll.insert(target, value);
        true
    }
fn set_track_from_left(&mut self, id: &str, left: i32, travel: i32, x: i32) {
        let value = ((x - left) as f32 / travel.max(1) as f32).clamp(0.0, 1.0);
        self.track.insert(id.to_string(), value);
    }

    fn apply(&mut self, action: &Action, region: &Region, x: i32, _y: i32) {
        let widget_id = region.widget.as_ref().map(|w| w.id.clone()).unwrap_or_default();
        match action {
            Action::Press => {}
            Action::Toggle => {
                let value = !self.is_checked(&widget_id);
                self.checked.insert(widget_id, value);
            }
            Action::ToggleTri => {
                let next = match self.tri_state(&widget_id) {
                    0 => 1,
                    1 => 2,
                    _ => 0,
                };
                self.tri.insert(widget_id, next);
            }
            Action::Radio { group } => {
                self.radio.insert(group.clone(), widget_id);
            }
            Action::Tab { index } => self.tab = *index,
            Action::ComboToggle => {
                let base = widget_id.strip_suffix("_arrow").unwrap_or(&widget_id).to_string();
                self.combo_open = if self.combo_open.as_deref() == Some(base.as_str()) {
                    None
                } else {
                    Some(base)
                };
            }
            Action::ComboSelect { index } => {
                let base = widget_id
                    .rsplit_once("_item_")
                    .map(|(prefix, _)| prefix.to_string())
                    .unwrap_or(widget_id);
                self.combo_value.insert(base, *index);
                self.combo_open = None;
            }
            Action::ListSelect { index } => {
                let base = widget_id
                    .rsplit_once('_')
                    .filter(|(_, suffix)| !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()))
                    .map(|(prefix, _)| prefix.to_string())
                    .unwrap_or(widget_id);
                self.list_selected.insert(base, *index);
            }
            Action::TreeExpand { node } => {
                if !self.tree_expanded.remove(node) {
                    self.tree_expanded.insert(*node);
                }
            }
            Action::TreeSelect { .. } => {
                self.tree_selected = Some(widget_id);
            }
            Action::ScrollLine { delta } => {
                let target = Self::scroll_target(&widget_id);
                let value = (self.scroll_value(&target) + *delta as f32 * 0.04).clamp(0.0, 1.0);
                self.scroll.insert(target, value);
            }
            Action::ScrollPage { delta } => {
                let target = Self::scroll_target(&widget_id);
                let value = (self.scroll_value(&target) + *delta as f32 * 0.2).clamp(0.0, 1.0);
                self.scroll.insert(target, value);
            }
            Action::ScrollThumb { .. } => {}
            Action::TrackSet { left, travel } => {
                self.set_track_from_left(&widget_id, *left, *travel, x);
            }
            Action::Focus => {
                self.edit_focus = Some(widget_id);
            }
            Action::MenuOpen { index } => {
                self.menu_open = if self.menu_open == Some(*index) { None } else { Some(*index) };
                self.menu_hover = None;
            }
            Action::MenuItem { index } => {
                // 查看 menu: 工具栏 / 状态栏 are checkable toggles.
                if self.menu_open == Some(2) && *index < 2 {
                    let entry = self.menu_checked.entry((2, *index)).or_insert(true);
                    *entry = !*entry;
                }
                self.menu_open = None;
                self.menu_hover = None;
            }
            Action::Spin { delta } => {
                let base = widget_id
                    .strip_suffix("_up")
                    .or_else(|| widget_id.strip_suffix("_down"))
                    .unwrap_or(&widget_id)
                    .to_string();
                let value = (self.spin_value(&base) + delta).clamp(0, 100);
                self.spin.insert(base, value);
            }
        }
    }

    /// Keyboard: E toggles the inspector for the hovered/selected widget,
    /// Escape closes menus and the inspector.
    pub fn on_key(&mut self, key: &str) -> bool {
        match key {
            "e" | "E" => {
                if let Some(widget) = self.hover.clone().or_else(|| self.selected.clone()) {
                    return self.open_inspect(&widget);
                }
                false
            }
            "Escape" => {
                let mut changed = self.close_inspect();
                if self.menu_open.is_some() {
                    self.menu_open = None;
                    self.menu_hover = None;
                    changed = true;
                }
                changed
            }
            _ => false,
        }
    }
}
