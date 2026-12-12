//! JSON payloads shared by the Tauri commands and the local HTTP preview server.
//!
//! Shapes are intentionally hand-written JSON strings: the UI has fixed
//! endpoints and the core avoids a serde dependency.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::color::{Color, Rect};
use crate::render::{decode_png, encode_png, Align, Bitmap, Scene};
use crate::tables::Tables;
use crate::vista::propstream::PropValue;
use crate::VisualStyle;

pub fn summary_json(path: &str, style: &VisualStyle) -> String {
    let s = &style.stats;
    let mut out = String::with_capacity(16 * 1024);
    let _ = write!(
        out,
        "{{\"path\":{},\"platform\":{},\"stats\":{{\"classes\":{},\"parts\":{},\"states\":{},\"properties\":{},\"colors\":{},\"uniqueImages\":{}}},\"classes\":[",
        json_str(path),
        json_str(&style.platform.to_string()),
        s.classes,
        s.parts,
        s.states,
        s.properties,
        s.colors,
        s.unique_images
    );
    for (ci, class) in style.classes.iter().enumerate() {
        if ci > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"id\":{},\"name\":{},\"parts\":[",
            class.id,
            json_str(&class.name)
        );
        for (pi, part) in class.parts.values().enumerate() {
            if pi > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":{},\"states\":[",
                part.id,
                json_str(&part.name)
            );
            for (si, state) in part.states.values().enumerate() {
                if si > 0 {
                    out.push(',');
                }
                let _ = write!(
                    out,
                    "{{\"id\":{},\"name\":{},\"propCount\":{}}}",
                    state.id,
                    json_str(&state.name),
                    state.properties.len()
                );
            }
            out.push_str("]}");
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

pub fn preview_json(scene: &Scene) -> Result<String, String> {
    let bitmap = scene.canvas.to_bitmap();
    let png = encode_png(&bitmap).map_err(|e| e.to_string())?;
    let mut out = String::with_capacity(png.len() * 4 / 3 + 1024);
    let _ = write!(
        out,
        "{{\"width\":{},\"height\":{},\"png\":\"data:image/png;base64,{}\",",
        scene.canvas.width,
        scene.canvas.height,
        base64(&png)
    );

    out.push_str("\"regions\":[");
    for (i, region) in scene.regions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"class\":{},\"part\":{},\"partName\":{},\"state\":{},\"stateName\":{},\"widget\":{},\"propCount\":{}}}",
            region.rect.left,
            region.rect.top,
            region.rect.width(),
            region.rect.height(),
            json_str(&region.class),
            region.part,
            json_str(&region.part_name),
            region.state,
            json_str(&region.state_name),
            json_str(region.widget.as_ref().map(|w| w.id.as_str()).unwrap_or("")),
            region.props.len()
        );
    }
    out.push_str("],\"texts\":[");
    for (i, text) in scene.texts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let align = match text.align {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        };
        let _ = write!(
            out,
            "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"text\":{},\"color\":{},\"size\":{},\"bold\":{},\"align\":{}}}",
            text.rect.left,
            text.rect.top,
            text.rect.width(),
            text.rect.height(),
            json_str(&text.text),
            json_str(&text.color.to_hex()),
            text.size,
            text.bold,
            json_str(align)
        );
    }
    out.push_str("],\"windowRect\":");
    if let Some(r) = scene.window_rect {
        let _ = write!(out, "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", r.left, r.top, r.width(), r.height());
    } else {
        out.push_str("null");
    }
    out.push_str(",\"captionRect\":");
    if let Some(r) = scene.caption_rect {
        let _ = write!(out, "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", r.left, r.top, r.width(), r.height());
    } else {
        out.push_str("null");
    }
    out.push('}');
    Ok(out)
}

pub fn props_json(style: &VisualStyle, class: &str, part: i32, state_id: i32) -> String {
    format!(
        "{{\"classHelp\":{},\"properties\":{}}}",
        json_str(crate::help::class_help(class).unwrap_or("")),
        props_array(style, class, part, state_id)
    )
}

/// Just the array, so the inspector payload can embed it.
pub fn props_array(style: &VisualStyle, class: &str, part: i32, state_id: i32) -> String {
    let tables = Tables::load();
    let props = style.effective_props(class, part, state_id);
    let mut out = String::from("[");
    for (i, (prop, source)) in props.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let name = tables
            .property_name(prop.header.name_id)
            .map(str::to_string)
            .unwrap_or_else(|| format!("#{}", prop.header.name_id));
        let value_zh = match &prop.value {
            PropValue::Enum(v) => tables
                .enum_list_for(prop.header.name_id)
                .and_then(|list| list.iter().find(|e| e.value == *v))
                .and_then(|e| crate::help::enum_value_help(&e.name)),
            _ => None,
        };
        let raw = raw_json(&prop.value);
        let editable = matches!(
            prop.value,
            PropValue::Enum(_)
                | PropValue::Int(_)
                | PropValue::Bool(_)
                | PropValue::Color(_)
                | PropValue::Margins(_)
                | PropValue::Image(_)
                | PropValue::Size(..)
                | PropValue::Position(..)
                | PropValue::Rect(_)
                | PropValue::FontId(_)
                | PropValue::DiskStream(_)
        );
        let mut options = String::from("[]");
        if matches!(prop.value, PropValue::Enum(_)) {
            if let Some(list) = tables.enum_list_for(prop.header.name_id) {
                options = String::from("[");
                for (index, item) in list.iter().enumerate() {
                    if index > 0 {
                        options.push(',');
                    }
                    let _ = write!(
                        options,
                        "{{\"name\":{},\"value\":{}}}",
                        json_str(&item.name),
                        item.value
                    );
                }
                options.push(']');
            }
        }
        let _ = write!(
            out,
            "{{\"nameId\":{},\"name\":{},\"type\":{},\"typeZh\":{},\"value\":{},\"valueZh\":{},\"help\":{},\"source\":{},\"editable\":{},\"options\":{},\"raw\":{}}}",
            prop.header.name_id,
            json_str(&name),
            json_str(prop.value.type_name()),
            json_str(crate::help::type_help(prop.value.type_name())),
            json_str(&value_display(&prop.value, prop.header.name_id, tables)),
            json_opt(value_zh),
            json_str(crate::help::property_help(&name).unwrap_or("")),
            json_str(source.as_str()),
            editable,
            options,
            raw,
        );
    }
    out.push(']');
    out
}

/// Renders a live preview + referenced IMAGE / STREAM (atlas crop) resources
/// for any `(class, part, state_id)` so the Inspector and Classes Browser always
/// show the corresponding element image(s).
pub fn element_preview_json(style: &VisualStyle, class: &str, part: i32, state_id: i32) -> String {
    let tables = Tables::load();
    let eff = style.effective_prop_map(class, part, state_id);

    let atlas_rect = eff.get(&8002).and_then(|p| match p.value {
        PropValue::Rect(r) => Some(r),
        _ => None,
    });
    let image_count = eff
        .get(&2401)
        .and_then(|p| match p.value {
            PropValue::Int(n) if n > 0 => Some(n),
            _ => None,
        })
        .unwrap_or(1);

    let mut resources: Vec<(String, i32, String, u32, u32, String)> = Vec::new();
    let mut seen: Vec<(String, i32)> = Vec::new();

    // 1. Collect explicit IMAGE / STREAM properties on this element.
    for (prop, _src) in style.effective_props(class, part, state_id) {
        let prop_name = tables
            .property_name(prop.header.name_id)
            .map(str::to_string)
            .unwrap_or_else(|| format!("#{}", prop.header.name_id));
        match prop.value {
            PropValue::Image(id) if id > 0 => {
                if seen.iter().any(|(k, i)| k == "IMAGE" && *i == id) {
                    continue;
                }
                seen.push(("IMAGE".into(), id));
                if let Some(raw) = style.image(id) {
                    if let Ok(bmp) = decode_png(raw) {
                        if let Ok(png) = encode_png(&bmp) {
                            resources.push((
                                "IMAGE".into(),
                                id,
                                prop_name,
                                bmp.width,
                                bmp.height,
                                format!("data:image/png;base64,{}", base64(&png)),
                            ));
                        }
                    }
                }
            }
            PropValue::DiskStream(id) if id > 0 => {
                if seen.iter().any(|(k, i)| k == "STREAM" && *i == id) {
                    continue;
                }
                seen.push(("STREAM".into(), id));
                if let Some(raw) = style.stream(id) {
                    if let Ok(bmp) = decode_png(raw) {
                        let cropped = if let Some(r) = atlas_rect {
                            crop_bitmap(&bmp, r)
                        } else {
                            bmp
                        };
                        if let Ok(png) = encode_png(&cropped) {
                            resources.push((
                                "STREAM".into(),
                                id,
                                prop_name,
                                cropped.width,
                                cropped.height,
                                format!("data:image/png;base64,{}", base64(&png)),
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // 2. For DWMWindow parts that specify ATLASRECT without repeating IMAGEATLAS on the part,
    //    look up DWMWindow's class-level STREAM atlas and crop ATLASRECT.
    if let Some(r) = atlas_rect {
        if !seen.iter().any(|(k, _)| k == "STREAM") {
            let class_eff = style.effective_prop_map(class, 0, 0);
            let stream_id = class_eff
                .values()
                .find_map(|p| match p.value {
                    PropValue::DiskStream(id) if id > 0 => Some(id),
                    _ => None,
                })
                .or_else(|| {
                    crate::images::list_streams(style).first().map(|m| m.id)
                });
            if let Some(id) = stream_id {
                if let Some(raw) = style.stream(id) {
                    if let Ok(bmp) = decode_png(raw) {
                        let cropped = crop_bitmap(&bmp, r);
                        if let Ok(png) = encode_png(&cropped) {
                            resources.push((
                                "STREAM".into(),
                                id,
                                "IMAGEATLAS (ATLASRECT)".into(),
                                cropped.width,
                                cropped.height,
                                format!("data:image/png;base64,{}", base64(&png)),
                            ));
                        }
                    }
                }
            }
        }
    }

    // 3. Render a live widget preview (using paint_widget or atlas slice).
    let (rendered_png, rw, rh) = {
        let mut sc = Scene::new(180, 64, Color::rgba(0, 0, 0, 0));
        if sc.paint_widget(style, class, part, state_id.max(1), Rect::new(0, 0, 180, 64)) {
            let bmp = sc.canvas.to_bitmap();
            if let Ok(png) = encode_png(&bmp) {
                (format!("data:image/png;base64,{}", base64(&png)), bmp.width, bmp.height)
            } else {
                (String::new(), 0, 0)
            }
        } else if let Some((_, _, _, w, h, png)) = resources.first() {
            (png.clone(), *w, *h)
        } else {
            (String::new(), 0, 0)
        }
    };

    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        "{{\"class\":{},\"part\":{},\"state\":{},\"imageCount\":{},\"renderedPng\":{},\"width\":{},\"height\":{},\"resources\":[",
        json_str(class),
        part,
        state_id,
        image_count,
        json_str(&rendered_png),
        rw,
        rh
    );
    for (i, (kind, id, prop_name, w, h, png)) in resources.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"kind\":{},\"id\":{},\"propName\":{},\"width\":{},\"height\":{},\"png\":{}}}",
            json_str(kind),
            id,
            json_str(prop_name),
            w,
            h,
            json_str(png)
        );
    }
    out.push_str("]}");
    out
}

fn crop_bitmap(src: &Bitmap, rect: Rect) -> Bitmap {
    let x0 = rect.left.clamp(0, src.width as i32) as u32;
    let y0 = rect.top.clamp(0, src.height as i32) as u32;
    let x1 = rect.right.clamp(x0 as i32, src.width as i32) as u32;
    let y1 = rect.bottom.clamp(y0 as i32, src.height as i32) as u32;
    let w = (x1 - x0).max(1);
    let h = (y1 - y0).max(1);
    let mut out = Bitmap::new(w, h, Color::rgba(0, 0, 0, 0));
    for y in 0..h {
        let sy = y0 + y;
        if sy >= src.height {
            continue;
        }
        for x in 0..w {
            let sx = x0 + x;
            if sx >= src.width {
                continue;
            }
            out.pixels[(y * w + x) as usize] = src.pixels[(sy * src.width + sx) as usize];
        }
    }
    out
}

/// `[{ "name": "...", "path": "..." }]`, listing built-in Win10/Win11 themes first,
/// followed by other fixtures, local `themes/` entries, and system `aero.msstyles`.
pub fn samples_json(fixtures_dir: &Path) -> String {
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    let mut push_unique = |label: String, path: PathBuf| {
        if !entries.iter().any(|(_, p)| p == &path) {
            entries.push((label, path));
        }
    };

    // Priority built-in test themes: Win10 default first, then Win11 default.
    let win10 = fixtures_dir.join("aero-win10.msstyles");
    if win10.exists() {
        push_unique("Windows 10 默认主题 (aero-win10)".into(), win10);
    }
    let win11 = fixtures_dir.join("aero-win11.msstyles");
    if win11.exists() {
        push_unique("Windows 11 默认主题 (aero-win11)".into(), win11);
    }

    if let Ok(dir) = std::fs::read_dir(fixtures_dir) {
        let mut found: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("msstyles")))
            .collect();
        found.sort();
        for path in found {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "sample".into());
            push_unique(name, path);
        }
    }

    // Also discover themes in ./themes/<subdir>/*.msstyles (e.g. NekohaShizuku).
    let themes_dir = Path::new("themes");
    if let Ok(dir) = std::fs::read_dir(themes_dir) {
        let mut sub_ms: Vec<PathBuf> = Vec::new();
        for entry in dir.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("msstyles")) {
                sub_ms.push(p);
            } else if p.is_dir() {
                if let Ok(inner) = std::fs::read_dir(&p) {
                    for sub in inner.flatten() {
                        let sp = sub.path();
                        if sp.is_file() && sp.extension().is_some_and(|e| e.eq_ignore_ascii_case("msstyles")) {
                            sub_ms.push(sp);
                        }
                    }
                }
            }
        }
        sub_ms.sort();
        for path in sub_ms {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "theme".into());
            push_unique(format!("本地主题 ({name})"), path);
        }
    }

    let system_aero = PathBuf::from(r"C:\Windows\Resources\Themes\aero\aero.msstyles");
    if system_aero.exists() {
        push_unique("系统 aero".into(), system_aero);
    }

    let mut out = String::from("[");
    for (i, (name, path)) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":{},\"path\":{}}}",
            json_str(name),
            json_str(&path.to_string_lossy())
        );
    }
    out.push(']');
    out
}

/// Machine-readable value for the property editor inputs.
fn raw_json(value: &PropValue) -> String {
    match value {
        PropValue::Enum(v)
        | PropValue::Int(v)
        | PropValue::FontId(v)
        | PropValue::Image(v)
        | PropValue::DiskStream(v) => v.to_string(),
        PropValue::Bool(value) => (if *value { "true" } else { "false" }).to_string(),
        PropValue::Color(color) => format!("\"{}\"", color.to_hex()),
        // Visual order (left, top, right, bottom); the writer converts back to
        // the raw uxtheme order.
        PropValue::Margins(m) => format!("[{},{},{},{}]", m.left, m.top, m.right, m.bottom),
        PropValue::Rect(r) => format!("[{},{},{},{}]", r.left, r.top, r.right, r.bottom),
        PropValue::Size(w, h) | PropValue::Position(w, h) => format!("[{w},{h}]"),
        _ => "null".to_string(),
    }
}

fn value_display(value: &PropValue, name_id: i32, tables: &Tables) -> String {
    match value {
        PropValue::Enum(v) => match tables.enum_list_for(name_id) {
            Some(list) => list
                .iter()
                .find(|e| e.value == *v)
                .map(|e| format!("{} ({})", e.name, v))
                .unwrap_or_else(|| v.to_string()),
            None => v.to_string(),
        },
        other => other.display(),
    }
}

fn json_opt(value: Option<&str>) -> String {
    value.map(json_str).unwrap_or_else(|| "null".to_string())
}

pub fn json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Decodes standard base64 (padding optional). Used by the image editor POST.
pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\r' | b'\n' | b' ' | b'\t' => continue,
            other => return Err(format!("非法 base64 字符 0x{other:02x}")),
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

pub fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Renders live theme-accurate StartIsBack++ / StartAllBack Taskbar, Start Orb,
/// TaskBand2 buttons, Tray/Clock, Show Desktop, and two-column StartPanel bitmaps
/// as base64 PNG data URLs for the unified Windows desktop shell overlay.
pub fn shell_assets_json(style: &VisualStyle, theme_path: Option<&str>) -> String {
    let render_part = |classes: &[&str], part: i32, state: i32, w: i32, h: i32| -> String {
        for &cls in classes {
            if style.class_by_name(cls).is_none() {
                continue;
            }
            let mut sc = Scene::new(w, h, Color::rgba(0, 0, 0, 0));
            if sc.paint_widget(style, cls, part, state, Rect::new(0, 0, w, h)) {
                let bmp = sc.canvas.to_bitmap();
                if let Ok(png) = encode_png(&bmp) {
                    return format!("data:image/png;base64,{}", base64(&png));
                }
            }
        }
        String::new()
    };

    let render_first_of = |candidates: &[(&[&str], i32, i32)], w: i32, h: i32| -> String {
        for &(classes, part, state) in candidates {
            let s = render_part(classes, part, state, w, h);
            if !s.is_empty() {
                return s;
            }
        }
        String::new()
    };

    let pick_color = |classes: &[&str], part: i32, state: i32, prop_id: i32, fallback: &str| -> String {
        for &cls in classes {
            let map = style.effective_prop_map(cls, part, state);
            if let Some(PropValue::Color(c)) = map.get(&prop_id).map(|p| &p.value) {
                return c.to_hex();
            }
        }
        fallback.to_string()
    };

    // StartIsBack++ / StartAllBack authentic class precedence
    let tb_band = &["TaskBand2Composited::TaskBand2", "TaskBand2"];
    let tb_bar = &["TaskBar2Composited::TaskBar", "TaskBar2::TaskBar", "TaskBar"];
    let sp_classes = &["StartPanelComposited::StartPanel", "StartPanel"];
    let clk_classes = &["TrayNotifyComposited::Clock", "TrayNotify::Clock", "Clock"];
    let tray_classes = &["TrayNotifyHoriz::TrayNotify", "TrayNotify"];

    // 1. Taskbar Background (BARBOTTOM in TaskBand2 or BACKGROUNDBOTTOM/SIZINGBARBOTTOM in TaskBar2)
    let taskbar_bg = render_first_of(
        &[
            (tb_band, 2, 1),
            (tb_bar, 1, 1),
            (tb_bar, 5, 1),
        ],
        960,
        40,
    );

    // 2. Start Orb: check sibling StartAllBack_StartIsBack_Orbs/*.png first, then TaskbarPearl Part 1
    let mut orb_source = "fallback";
    let (mut orb_normal, mut orb_hover, mut orb_pressed) = (String::new(), String::new(), String::new());
    if let Some(tpath) = theme_path {
        if let Some((n, h, p)) = load_sibling_orb_strip(Path::new(tpath)) {
            orb_normal = n;
            orb_hover = h;
            orb_pressed = p;
            orb_source = "orb_file";
        }
    }
    if orb_normal.is_empty() {
        orb_normal = render_part(&["TaskbarPearl"], 1, 1, 44, 40);
        orb_hover = render_part(&["TaskbarPearl"], 1, 2, 44, 40);
        orb_pressed = render_part(&["TaskbarPearl"], 1, 3, 44, 40);
        if !orb_normal.is_empty() {
            orb_source = "msstyles";
        }
    }

    // 3. TaskBand2 Part 5 (TASKITEM) — supports both 5-state and 10-state StartIsBack themes
    let task_img_count = tb_band
        .iter()
        .find_map(|cls| {
            style
                .effective_prop_map(cls, 5, 1)
                .get(&2401)
                .and_then(|p| match p.value {
                    PropValue::Int(n) if n > 0 => Some(n),
                    _ => None,
                })
        })
        .unwrap_or(10);

    let btn_normal = render_part(tb_band, 5, 1, 160, 40);
    let btn_hover = render_part(tb_band, 5, 2, 160, 40);
    let btn_pressed = render_part(tb_band, 5, 3, 160, 40);
    let (btn_open, btn_open_hover, btn_active, btn_active_hover, btn_flash) = if task_img_count >= 7 {
        let open = render_part(tb_band, 5, 4, 160, 40);
        let open_h = render_part(tb_band, 5, 5, 160, 40);
        let act = render_part(tb_band, 5, 7, 160, 40);
        let act_h = render_part(tb_band, 5, 8, 160, 40);
        let fl = render_part(tb_band, 5, 10.min(task_img_count), 160, 40);
        (open, open_h, act, act_h, fl)
    } else {
        let open = render_part(tb_band, 5, 1, 160, 40);
        let open_h = btn_hover.clone();
        let act = render_part(tb_band, 5, 3.min(task_img_count), 160, 40);
        let act_h = render_part(tb_band, 5, 4.min(task_img_count), 160, 40);
        let fl = render_part(tb_band, 5, 5.min(task_img_count), 160, 40);
        (open, open_h, act, act_h, fl)
    };

    // 4. Tray, Clock & Show Desktop
    let tray_bg = render_part(tray_classes, 1, 1, 140, 40);
    let clock_normal = render_first_of(&[(clk_classes, 1, 1), (clk_classes, 0, 1)], 72, 40);
    let clock_hover = render_first_of(&[(clk_classes, 1, 2), (clk_classes, 0, 2)], 72, 40);
    let clock_pressed = render_first_of(&[(clk_classes, 1, 3), (clk_classes, 0, 3)], 72, 40);
    let show_desk_normal = render_part(&["TaskbarShowDesktop"], 1, 1, 12, 40);
    let show_desk_hover = render_part(&["TaskbarShowDesktop"], 1, 2, 12, 40);
    let show_desk_pressed = render_part(&["TaskbarShowDesktop"], 1, 3, 12, 40);

    // 5. StartIsBack++ StartPanel (Complete two-column anatomy)
    let sp_user_pane = render_part(sp_classes, 1, 1, 412, 56);
    let sp_user_pic = render_part(sp_classes, 10, 1, 64, 64);
    let sp_more_prog = render_part(sp_classes, 2, 1, 250, 34);
    let sp_more_arrow = render_part(sp_classes, 3, 1, 20, 20);
    let sp_more_arrow_hover = render_part(sp_classes, 3, 2, 20, 20);
    let sp_more_arrow_back = render_part(sp_classes, 17, 1, 20, 20);
    let sp_prog_list = render_part(sp_classes, 4, 1, 250, 330);
    let sp_prog_sep = render_part(sp_classes, 5, 1, 230, 6);
    let sp_place_list = render_part(sp_classes, 6, 1, 162, 330);
    let sp_place_sep = render_part(sp_classes, 7, 1, 142, 6);
    let sp_logoff = render_part(sp_classes, 8, 1, 162, 46);
    let sp_logoff_btn_n = render_part(sp_classes, 9, 1, 88, 24);
    let sp_logoff_btn_h = render_part(sp_classes, 9, 2, 88, 24);
    let sp_logoff_btn_p = render_part(sp_classes, 9, 3, 88, 24);
    let sp_logoff_split_n = render_part(sp_classes, 19, 1, 22, 24);
    let sp_logoff_split_h = render_part(sp_classes, 19, 2, 22, 24);
    let sp_logoff_split_p = render_part(sp_classes, 19, 3, 22, 24);
    let sp_open_box = render_part(sp_classes, 15, 1, 250, 44);
    let sp_item_hover = render_first_of(
        &[
            (&["StartMenu::MenuBand", "MenuBand"], 1, 2),
            (&["StartMenu::ListView", "ListView"], 1, 2),
            (&["Menu"], 14, 2),
        ],
        228,
        30,
    );

    // 6. Authentic theme text & accent colors
    let tid = crate::render::scene::ids::TEXTCOLOR;
    let accent = pick_color(&["sysmetrics"], 0, 0, crate::render::scene::ids::HIGHLIGHT, "#0078d7");
    let tb_text = pick_color(clk_classes, 1, 1, tid, "#ffffff");
    let task_btn_text = pick_color(tb_band, 5, 1, tid, &tb_text);
    let sp_user_text = pick_color(sp_classes, 1, 1, tid, "#ffffff");
    let sp_left_text = pick_color(sp_classes, 4, 1, tid, "#1c1c1c");
    let sp_right_text = pick_color(sp_classes, 6, 1, tid, "#1c1c1c");
    let sp_logoff_text = pick_color(sp_classes, 8, 1, tid, &sp_right_text);
    let sp_more_text = pick_color(sp_classes, 2, 1, tid, &sp_left_text);
    let sp_hover_text = pick_color(&["Menu"], 14, 2, tid, &sp_left_text);

    let has_start_panel = !sp_prog_list.is_empty() || !sp_place_list.is_empty();
    let has_task_band = !btn_normal.is_empty() || !taskbar_bg.is_empty();

    let mut out = String::with_capacity(64 * 1024);
    let _ = write!(
        out,
        "{{\
        \"platform\":{},\"hasStartPanel\":{},\"hasTaskBand\":{},\"taskImageCount\":{},\"orbSource\":{},\
        \"taskbarBg\":{},\"trayBg\":{},\
        \"orbNormal\":{},\"orbHover\":{},\"orbPressed\":{},\
        \"btnNormal\":{},\"btnHover\":{},\"btnPressed\":{},\"btnOpen\":{},\"btnOpenHover\":{},\"btnActive\":{},\"btnActiveHover\":{},\"btnFlash\":{},\
        \"clockNormal\":{},\"clockHover\":{},\"clockPressed\":{},\
        \"showDesktopNormal\":{},\"showDesktopHover\":{},\"showDesktopPressed\":{},\
        \"spUserPane\":{},\"spUserPicture\":{},\
        \"spMorePrograms\":{},\"spMoreArrow\":{},\"spMoreArrowHover\":{},\"spMoreArrowBack\":{},\
        \"startLeft\":{},\"spProgramSep\":{},\
        \"startRight\":{},\"spPlaceSep\":{},\
        \"spLogoff\":{},\"spLogoffBtnNormal\":{},\"spLogoffBtnHover\":{},\"spLogoffBtnPressed\":{},\
        \"spLogoffSplitNormal\":{},\"spLogoffSplitHover\":{},\"spLogoffSplitPressed\":{},\
        \"spOpenBox\":{},\"spItemHover\":{},\
        \"accentColor\":{},\"taskbarText\":{},\"taskBtnText\":{},\
        \"spUserText\":{},\"startLeftText\":{},\"startRightText\":{},\"spLogoffText\":{},\"spMoreText\":{},\"spHoverText\":{}\
        }}",
        json_str(&style.platform.to_string()),
        has_start_panel,
        has_task_band,
        task_img_count,
        json_str(orb_source),
        json_str(&taskbar_bg),
        json_str(&tray_bg),
        json_str(&orb_normal),
        json_str(&orb_hover),
        json_str(&orb_pressed),
        json_str(&btn_normal),
        json_str(&btn_hover),
        json_str(&btn_pressed),
        json_str(&btn_open),
        json_str(&btn_open_hover),
        json_str(&btn_active),
        json_str(&btn_active_hover),
        json_str(&btn_flash),
        json_str(&clock_normal),
        json_str(&clock_hover),
        json_str(&clock_pressed),
        json_str(&show_desk_normal),
        json_str(&show_desk_hover),
        json_str(&show_desk_pressed),
        json_str(&sp_user_pane),
        json_str(&sp_user_pic),
        json_str(&sp_more_prog),
        json_str(&sp_more_arrow),
        json_str(&sp_more_arrow_hover),
        json_str(&sp_more_arrow_back),
        json_str(&sp_prog_list),
        json_str(&sp_prog_sep),
        json_str(&sp_place_list),
        json_str(&sp_place_sep),
        json_str(&sp_logoff),
        json_str(&sp_logoff_btn_n),
        json_str(&sp_logoff_btn_h),
        json_str(&sp_logoff_btn_p),
        json_str(&sp_logoff_split_n),
        json_str(&sp_logoff_split_h),
        json_str(&sp_logoff_split_p),
        json_str(&sp_open_box),
        json_str(&sp_item_hover),
        json_str(&accent),
        json_str(&tb_text),
        json_str(&task_btn_text),
        json_str(&sp_user_text),
        json_str(&sp_left_text),
        json_str(&sp_right_text),
        json_str(&sp_logoff_text),
        json_str(&sp_more_text),
        json_str(&sp_hover_text),
    );
    out
}

/// Checks sibling StartIsBack++ / StartAllBack orb directories (e.g. `StartAllBack_StartIsBack_Orbs/`)
/// for a 3-state vertical PNG strip (Normal / Hover / Pressed) and slices it.
fn load_sibling_orb_strip(theme_path: &Path) -> Option<(String, String, String)> {
    let parent = theme_path.parent()?;
    let candidates = [
        parent.join("StartAllBack_StartIsBack_Orbs"),
        parent.join("Orbs"),
        parent.join("StartOrbs"),
        parent.parent().map(|p| p.join("StartAllBack_StartIsBack_Orbs")).unwrap_or_default(),
    ];
    for dir in candidates {
        if !dir.is_dir() {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut pngs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
            .collect();
        pngs.sort();
        for p in pngs {
            let Ok(bytes) = std::fs::read(&p) else { continue };
            let Ok(bmp) = crate::render::image::decode_png_straight(&bytes) else { continue };
            if bmp.height >= 3 && bmp.height >= bmp.width * 2 {
                let sh = (bmp.height / 3) as i32;
                let w = bmp.width as i32;
                let n = crop_bitmap(&bmp, Rect::new(0, 0, w, sh));
                let h = crop_bitmap(&bmp, Rect::new(0, sh, w, sh * 2));
                let pr = crop_bitmap(&bmp, Rect::new(0, sh * 2, w, sh * 3));
                if let (Ok(pn), Ok(ph), Ok(pp)) = (encode_png(&n), encode_png(&h), encode_png(&pr)) {
                    return Some((
                        format!("data:image/png;base64,{}", base64(&pn)),
                        format!("data:image/png;base64,{}", base64(&ph)),
                        format!("data:image/png;base64,{}", base64(&pp)),
                    ));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_known_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn json_str_escapes() {
        assert_eq!(json_str("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
    }
}

#[cfg(test)]
mod roundtrip_tests {
    use super::*;

    #[test]
    fn base64_roundtrips() {
        for data in [b"".as_slice(), b"f".as_slice(), b"foobar".as_slice(), &[0u8, 255, 128, 7]] {
            let encoded = base64(data);
            assert_eq!(base64_decode(&encoded).unwrap(), data);
        }
        assert!(base64_decode("!!!!").is_err());
    }
}
