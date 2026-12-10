//! P0 preview scenes: a composed desktop window and a control gallery.
//!
//! Everything is drawn from the file under inspection — the scenes decide
//! *which* classes/parts/states to lay out and at what size, the colours and
//! images always come from the style. Parts that a theme does not define
//! simply draw nothing, but still get a (transparent) hit region so the
//! inspector can show "this element exists in the layout but has no visuals".

use crate::color::{Color, Rect};
use crate::render::scene::{Align, Region, Scene, TextItem};
use crate::vista::VisualStyle;

const WINDOW_W: i32 = 920;
const WINDOW_H: i32 = 640;

/// Builds the desktop-window preview.
pub fn window_scene(style: &VisualStyle) -> Scene {
    let mut scene = Scene::new(WINDOW_W, WINDOW_H, Color::rgb(0x1b, 0x1e, 0x21));
    scene
        .canvas
        .vertical_gradient(Rect::new(0, 0, WINDOW_W, WINDOW_H), Color::rgb(0x33, 0x38, 0x3d), Color::rgb(0x16, 0x18, 0x1b));

    let win = Rect::new(60, 48, 860, 588);
    let caption_h = 34;
    let frame = 9;

    // Client first so the frame and caption overdraw it.
    let client = Rect::new(win.left + frame, win.top + caption_h, win.right - frame, win.bottom - frame);
    scene.draw_named(style, "Window", "DIALOG", "Common", client);

    // Sides and bottom frame.
    scene.draw_named(style, "Window", "FRAMELEFT", "ACTIVE", Rect::new(win.left, win.top + caption_h, win.left + frame, win.bottom - frame));
    scene.draw_named(style, "Window", "FRAMERIGHT", "ACTIVE", Rect::new(win.right - frame, win.top + caption_h, win.right, win.bottom - frame));
    scene.draw_named(style, "Window", "FRAMEBOTTOM", "ACTIVE", Rect::new(win.left + frame, win.bottom - frame, win.right - frame, win.bottom));

    // Caption bar.
    let caption_rect = Rect::new(win.left, win.top, win.right, win.top + caption_h);
    scene.draw_named(style, "Window", "CAPTION", "ACTIVE", caption_rect);
    scene.push_text(TextItem {
        rect: Rect::new(caption_rect.left + 40, caption_rect.top + 6, caption_rect.right - 200, caption_rect.bottom - 4),
        text: "预览窗口 — 主题元素".into(),
        color: caption_text_color(style).unwrap_or(Color::BLACK),
        size: 14,
        bold: false,
        align: Align::Left,
        class: Some("Window".into()),
        part: Some(1),
        state: Some(1),
    });

    // Caption buttons: minimize, maximize, close.
    let button_w = 38;
    let button_h = caption_h - 8;
    let by = win.top + 4;
    let bx = win.right - frame - button_w * 3 - 6;
    scene.draw_named(style, "Window", "MINBUTTON", "NORMAL", Rect::new(bx, by, bx + button_w, by + button_h));
    scene.draw_named(style, "Window", "MAXBUTTON", "NORMAL", Rect::new(bx + button_w, by, bx + button_w * 2, by + button_h));
    scene.draw_named(style, "Window", "CLOSEBUTTON", "HOT", Rect::new(bx + button_w * 2, by, bx + button_w * 3, by + button_h));

    // Menu bar.
    let content_left = win.left + frame + 10;
    let content_right = win.right - frame - 10;
    let menu_y = win.top + caption_h;
    let menu_rect = Rect::new(win.left + frame, menu_y, win.right - frame, menu_y + 26);
    scene.draw_named(style, "Menu", "BARBACKGROUND", "ACTIVE", menu_rect);
    let menu_items = ["文件", "编辑", "查看", "帮助"];
    let menu_states = ["NORMAL", "HOT", "PUSHED", "NORMAL"];
    for (i, label) in menu_items.iter().enumerate() {
        let x = content_left + i as i32 * 62;
        let rect = Rect::new(x, menu_y + 2, x + 56, menu_y + 24);
        scene.draw_named(style, "Menu", "BARITEM", menu_states[i], rect);
        scene.push_text(TextItem {
            rect: Rect::new(rect.left + 6, rect.top + 3, rect.right - 4, rect.bottom - 2),
            text: (*label).into(),
            color: Color::rgb(0x20, 0x20, 0x20),
            size: 13,
            bold: false,
            align: Align::Left,
            class: Some("Menu".into()),
            part: Some(8),
            state: Some(i as i32 + 1),
        });
    }

    // Toolbar strip.
    let toolbar_y = menu_y + 26;
    let toolbar_rect = Rect::new(win.left + frame, toolbar_y, win.right - frame, toolbar_y + 36);
    scene.draw_named(style, "Toolbar", "Common Properties", "Common", toolbar_rect);
    for i in 0..3 {
        let x = content_left + i * 40;
        let state = ["NORMAL", "HOT", "PRESSED"][i as usize];
        scene.draw_named(style, "Toolbar", "BUTTON", state, Rect::new(x, toolbar_y + 4, x + 34, toolbar_y + 32));
    }

    // Tab strip.
    let tab_y = toolbar_y + 44;
    let tabs = [("常规", "SELECTED"), ("外观", "NORMAL"), ("高级", "HOT")];
    let mut tab_x = content_left;
    for (label, state) in tabs {
        let rect = Rect::new(tab_x, tab_y, tab_x + 92, tab_y + 26);
        scene.draw_named(style, "Tab", "TOPTABITEM", state, rect);
        scene.push_text(TextItem {
            rect: Rect::new(rect.left + 8, rect.top + 4, rect.right - 6, rect.bottom - 2),
            text: label.into(),
            color: Color::rgb(0x30, 0x30, 0x30),
            size: 13,
            bold: state == "SELECTED",
            align: Align::Center,
            class: Some("Tab".into()),
            part: Some(5),
            state: Some(match state { "SELECTED" => 3, "HOT" => 2, _ => 1 }),
        });
        tab_x += 96;
    }

    // Tab body.
    let body = Rect::new(content_left, tab_y + 26, content_right, win.bottom - frame - 40);
    scene.draw_named(style, "Tab", "PANE", "Common", body);
    scene.draw_named(style, "Tab", "BODY", "Common", body);

    // Buttons row (all four states side by side).
    let btn_y = tab_y + 60;
    let states = ["NORMAL", "HOT", "PRESSED", "DISABLED"];
    let labels = ["确定", "悬停", "按下", "禁用"];
    for (i, state) in states.iter().enumerate() {
        let x = content_left + 12 + i as i32 * 120;
        let rect = Rect::new(x, btn_y, x + 108, btn_y + 32);
        scene.draw_named(style, "Button", "PUSHBUTTON", state, rect);
        scene.push_text(TextItem {
            rect: Rect::new(rect.left + 4, rect.top + 7, rect.right - 4, rect.bottom - 3),
            text: labels[i].into(),
            color: if *state == "DISABLED" { Color::rgb(0x90, 0x90, 0x90) } else { Color::rgb(0x20, 0x20, 0x20) },
            size: 13,
            bold: *state == "NORMAL",
            align: Align::Center,
            class: Some("Button".into()),
            part: Some(1),
            state: Some(match *state { "NORMAL" => 1, "HOT" => 2, "PRESSED" => 3, _ => 4 }),
        });
    }

    // Checkbox / radio / group box.
    let check_y = btn_y + 48;
    scene.draw_named(style, "Button", "CHECKBOX", "CHECKEDNORMAL", Rect::new(content_left + 12, check_y, content_left + 32, check_y + 20));
    scene.push_text(TextItem {
        rect: Rect::new(content_left + 40, check_y, content_left + 140, check_y + 20),
        text: "已勾选".into(),
        color: Color::rgb(0x20, 0x20, 0x20),
        size: 13,
        bold: false,
        align: Align::Left,
        class: Some("Button".into()),
        part: Some(3),
        state: Some(5),
    });
    scene.draw_named(style, "Button", "RADIOBUTTON", "CHECKEDNORMAL", Rect::new(content_left + 170, check_y, content_left + 190, check_y + 20));
    scene.push_text(TextItem {
        rect: Rect::new(content_left + 198, check_y, content_left + 300, check_y + 20),
        text: "单选项".into(),
        color: Color::rgb(0x20, 0x20, 0x20),
        size: 13,
        bold: false,
        align: Align::Left,
        class: Some("Button".into()),
        part: Some(2),
        state: Some(5),
    });

    // Edit field with border.
    let edit_y = check_y + 34;
    let edit_rect = Rect::new(content_left + 12, edit_y, content_left + 320, edit_y + 30);
    scene.draw_named(style, "Edit", "BACKGROUND", "NORMAL", edit_rect);
    scene.draw_named(style, "Edit", "EDITBORDER_NOSCROLL", "NORMAL", edit_rect);
    scene.push_text(TextItem {
        rect: Rect::new(edit_rect.left + 8, edit_rect.top + 6, edit_rect.right - 8, edit_rect.bottom - 4),
        text: "在预览里点我，就能改这个部件的属性".into(),
        color: Color::rgb(0x20, 0x20, 0x20),
        size: 13,
        bold: false,
        align: Align::Left,
        class: Some("Edit".into()),
        part: Some(6),
        state: Some(1),
    });

    // Vertical scrollbar.
    let sb_x = content_right - 20;
    let sb_top = edit_y;
    let sb_bottom = body.bottom - 14;
    let sb_rect = Rect::new(sb_x, sb_top, sb_x + 17, sb_bottom);
    let track = Rect::new(sb_rect.left, sb_rect.top + 17, sb_rect.right, sb_rect.bottom - 17);
    scene.draw_named(style, "ScrollBar", "UPPERTRACKVERT", "NORMAL", track);
    scene.draw_named(style, "ScrollBar", "LOWERTRACKVERT", "NORMAL", track);
    scene.draw_named(style, "ScrollBar", "ARROWBTN", "UPNORMAL", Rect::new(sb_rect.left, sb_rect.top, sb_rect.right, sb_rect.top + 17));
    scene.draw_named(style, "ScrollBar", "ARROWBTN", "DOWNNORMAL", Rect::new(sb_rect.left, sb_rect.bottom - 17, sb_rect.right, sb_rect.bottom));
    scene.draw_named(style, "ScrollBar", "THUMBBTNVERT", "NORMAL", Rect::new(sb_rect.left, sb_top + 60, sb_rect.right, sb_top + 130));

    // Progress bar.
    let prog_y = edit_y + 48;
    let prog_rect = Rect::new(content_left + 12, prog_y, content_left + 320, prog_y + 16);
    scene.draw_named(style, "Progress", "BAR", "Common", prog_rect);
    scene.draw_named(style, "Progress", "FILL", "NORMAL", Rect::new(prog_rect.left + 2, prog_rect.top + 2, prog_rect.left + 200, prog_rect.bottom - 2));

    // List header + rows.
    let list_y = prog_y + 32;
    let header_rect = Rect::new(content_left + 12, list_y, content_left + 420, list_y + 26);
    scene.draw_named(style, "Header", "HEADERITEM", "NORMAL", header_rect);
    scene.push_text(TextItem {
        rect: Rect::new(header_rect.left + 8, header_rect.top + 4, header_rect.right - 8, header_rect.bottom - 2),
        text: "列标题".into(),
        color: Color::rgb(0x20, 0x20, 0x20),
        size: 12,
        bold: false,
        align: Align::Left,
        class: Some("Header".into()),
        part: Some(1),
        state: Some(1),
    });
    let row_rect = Rect::new(content_left + 12, list_y + 26, content_left + 420, list_y + 26 + 26);
    scene.draw_named(style, "ListView", "LISTITEM", "Common", row_rect);

    // Status bar.
    let status_rect = Rect::new(win.left + frame, win.bottom - frame - 28, win.right - frame, win.bottom - frame);
    scene.draw_named(style, "Status", "PANE", "Common", status_rect);
    scene.push_text(TextItem {
        rect: Rect::new(status_rect.left + 10, status_rect.top + 5, status_rect.right - 10, status_rect.bottom - 3),
        text: format!("平台 {} · {} 个类 · {} 条属性", style.platform, style.stats.classes, style.stats.properties),
        color: Color::rgb(0x30, 0x30, 0x30),
        size: 12,
        bold: false,
        align: Align::Left,
        class: Some("Status".into()),
        part: Some(1),
        state: Some(0),
    });

    scene
}

/// A gallery: every state of a curated set of parts, laid out in a grid. This
/// is where "draw all button states" becomes checkable at a glance.
pub fn controls_scene(style: &VisualStyle) -> Scene {
    let mut scene = Scene::new(920, 640, Color::rgb(0x1b, 0x1e, 0x21));
    scene
        .canvas
        .vertical_gradient(Rect::new(0, 0, 920, 640), Color::rgb(0x2c, 0x31, 0x36), Color::rgb(0x15, 0x17, 0x1a));

    // (class, part, state, tile width, tile height, label)
    let tiles: &[(&str, &str, &str, i32, i32, &str)] = &[
        ("Button", "PUSHBUTTON", "NORMAL", 120, 32, "按钮 NORMAL"),
        ("Button", "PUSHBUTTON", "HOT", 120, 32, "按钮 HOT"),
        ("Button", "PUSHBUTTON", "PRESSED", 120, 32, "按钮 PRESSED"),
        ("Button", "PUSHBUTTON", "DISABLED", 120, 32, "按钮 DISABLED"),
        ("Button", "PUSHBUTTON", "DEFAULTED", 120, 32, "按钮 DEFAULTED"),
        ("Button", "CHECKBOX", "UNCHECKEDNORMAL", 20, 20, "复选框"),
        ("Button", "CHECKBOX", "CHECKEDNORMAL", 20, 20, "复选框选中"),
        ("Button", "RADIOBUTTON", "UNCHECKEDNORMAL", 20, 20, "单选"),
        ("Button", "RADIOBUTTON", "CHECKEDNORMAL", 20, 20, "单选选中"),
        ("Edit", "EDITBORDER_NOSCROLL", "NORMAL", 180, 30, "输入框"),
        ("Edit", "BACKGROUND", "NORMAL", 180, 26, "输入框底色"),
        ("ScrollBar", "THUMBBTNVERT", "NORMAL", 16, 60, "滚动条滑块"),
        ("ScrollBar", "ARROWBTN", "UPNORMAL", 17, 17, "滚动箭头"),
        ("ScrollBar", "UPPERTRACKVERT", "NORMAL", 17, 80, "滚动轨道"),
        ("Tab", "TOPTABITEM", "SELECTED", 100, 28, "选项卡选中"),
        ("Tab", "TOPTABITEM", "HOT", 100, 28, "选项卡悬停"),
        ("Toolbar", "BUTTON", "HOT", 36, 32, "工具栏按钮"),
        ("Progress", "BAR", "Common", 180, 18, "进度条底"),
        ("Progress", "FILL", "NORMAL", 180, 18, "进度条填充"),
        ("Header", "HEADERITEM", "HOT", 150, 26, "列头"),
        ("Menu", "BARITEM", "HOT", 64, 26, "菜单项"),
        ("Menu", "POPUPITEM", "HOT", 180, 26, "弹出菜单项"),
        ("Menu", "POPUPBACKGROUND", "Common", 200, 120, "弹出菜单背景"),
        ("ComboBox", "DROPDOWNBUTTON", "NORMAL", 17, 24, "下拉按钮"),
        ("TrackBar", "THUMB", "NORMAL", 12, 24, "滑块"),
        ("Status", "PANE", "Common", 200, 26, "状态栏"),
    ];

    let margin = 20;
    let cell_w = 216;
    let cell_h = 96;
    let columns = 4;
    let mut row = 0;
    let mut col = 0;

    for (class, part, state, w, h, label) in tiles {
        let x = margin + col * cell_w;
        let y = margin + row * cell_h;
        // Tile background plate so transparent parts are visible.
        scene.canvas.fill_rect(
            Rect::new(x - 6, y - 6, x + cell_w - 12, y + cell_h - 22),
            Color::rgba(255, 255, 255, 10),
        );
        let rect = Rect::new(x, y + 18, x + *w, y + 18 + *h);
        scene.draw_named(style, class, part, state, rect);
        scene.push_text(TextItem {
            rect: Rect::new(x, y + cell_h - 26, x + cell_w - 20, y + cell_h - 8),
            text: format!("{class}.{part} · {state}"),
            color: Color::rgb(0xc8, 0xcc, 0xd0),
            size: 11,
            bold: false,
            align: Align::Left,
            class: Some((*class).into()),
            part: None,
            state: None,
        });
        let _ = label;

        col += 1;
        if col == columns {
            col = 0;
            row += 1;
        }
    }

    scene
}

fn caption_text_color(style: &VisualStyle) -> Option<Color> {
    let class = style.class_by_name("Window")?;
    let part = class.parts.get(&1)?;
    let state = part.states.get(&0)?;
    for index in &state.properties {
        let prop = &style.properties[*index];
        if prop.header.name_id == 3803 {
            if let crate::vista::propstream::PropValue::Color(c) = prop.value {
                return Some(c);
            }
        }
    }
    None
}

/// Sets `rect` on a region (used by tests to check layout invariants).
pub fn region_contains(region: &Region, x: i32, y: i32) -> bool {
    x >= region.rect.left && x < region.rect.right && y >= region.rect.top && y < region.rect.bottom
}
