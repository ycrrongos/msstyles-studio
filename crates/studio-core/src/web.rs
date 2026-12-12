//! JSON payloads shared by the Tauri commands and the local HTTP preview server.
//!
//! Shapes are intentionally hand-written JSON strings: the UI has three fixed
//! endpoints and the core avoids a serde dependency.

use std::fmt::Write as _;
use std::path::Path;

use crate::render::{encode_png, Align, Scene};
use crate::tables::Tables;
use crate::vista::propstream::PropValue;
use crate::VisualStyle;

pub fn summary_json(path: &str, style: &VisualStyle) -> String {
    let s = &style.stats;
    format!(
        "{{\"path\":{},\"platform\":{},\"stats\":{{\"classes\":{},\"parts\":{},\"states\":{},\"properties\":{},\"colors\":{},\"uniqueImages\":{}}}}}",
        json_str(path),
        json_str(&style.platform.to_string()),
        s.classes,
        s.parts,
        s.states,
        s.properties,
        s.colors,
        s.unique_images
    )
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

/// `[{ "name": "...", "path": "..." }]`, system aero appended when present.
pub fn samples_json(fixtures_dir: &Path) -> String {
    let mut entries: Vec<(String, std::path::PathBuf)> = Vec::new();
    if let Ok(dir) = std::fs::read_dir(fixtures_dir) {
        let mut found: Vec<std::path::PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("msstyles")) {
                    return false;
                }
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                stem == "aero" || stem == "aerolite" || stem.starts_with("aero-") || stem.starts_with("aerolite-")
            })
            .collect();
        found.sort();
        for path in found {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "sample".into());
            entries.push((name, path));
        }
    }
    let system_aero = std::path::PathBuf::from(r"C:\Windows\Resources\Themes\aero\aero.msstyles");
    if system_aero.exists() && !entries.iter().any(|(_, p)| p == &system_aero) {
        entries.push(("系统 aero".into(), system_aero));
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

pub fn json_str(value: &str) -> String {    let mut out = String::with_capacity(value.len() + 2);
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

pub fn base64(data: &[u8]) -> String {    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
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

/// Renders live theme-accurate Taskbar, Start Orb, Task Buttons, and Start Menu
/// bitmaps as base64 PNG data URLs for the unified Windows desktop shell overlay.
pub fn shell_assets_json(style: &VisualStyle) -> String {
    use crate::color::{Color, Rect};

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

    let pick_color = |classes: &[&str], part: i32, state: i32, prop_id: i32, fallback: &str| -> String {
        for &cls in classes {
            let map = style.effective_prop_map(cls, part, state);
            if let Some(PropValue::Color(c)) = map.get(&prop_id).map(|p| &p.value) {
                return c.to_hex();
            }
        }
        fallback.to_string()
    };

    let tb_classes = &["TaskBar2Composited::TaskBar", "TaskBar2::TaskBar"];
    let sp_classes = &["StartPanelComposited::StartPanel", "StartPanel"];
    let clk_classes = &["TrayNotifyComposited::Clock", "TrayNotify::Clock"];

    let taskbar_bg = render_part(tb_classes, 1, 1, 980, 44);
    let orb_normal = render_part(&["TaskbarPearl"], 1, 1, 44, 44);
    let orb_hover = render_part(&["TaskbarPearl"], 1, 2, 44, 44);
    let orb_pressed = render_part(&["TaskbarPearl"], 1, 3, 44, 44);
    let btn_normal = render_part(&["TaskBand2"], 5, 1, 150, 36);
    let btn_hover = render_part(&["TaskBand2"], 5, 2, 150, 36);
    let btn_active = render_part(&["TaskBand2"], 5, 3, 150, 36);
    let start_left = render_part(sp_classes, 4, 1, 248, 360);
    let start_right = render_part(sp_classes, 6, 1, 168, 360);

    let accent = pick_color(&["sysmetrics"], 0, 0, crate::render::scene::ids::HIGHLIGHT, "#0078d7");
    let tb_text = pick_color(clk_classes, 1, 1, crate::render::scene::ids::TEXTCOLOR, "#ffffff");
    let sp_left_text = pick_color(sp_classes, 4, 1, crate::render::scene::ids::TEXTCOLOR, "#1c1c1c");
    let sp_right_text = pick_color(sp_classes, 6, 1, crate::render::scene::ids::TEXTCOLOR, "#1c1c1c");

    format!(
        "{{\"taskbarBg\":{},\"orbNormal\":{},\"orbHover\":{},\"orbPressed\":{},\"btnNormal\":{},\"btnHover\":{},\"btnActive\":{},\"startLeft\":{},\"startRight\":{},\"accentColor\":{},\"taskbarText\":{},\"startLeftText\":{},\"startRightText\":{}}}",
        json_str(&taskbar_bg),
        json_str(&orb_normal),
        json_str(&orb_hover),
        json_str(&orb_pressed),
        json_str(&btn_normal),
        json_str(&btn_hover),
        json_str(&btn_active),
        json_str(&start_left),
        json_str(&start_right),
        json_str(&accent),
        json_str(&tb_text),
        json_str(&sp_left_text),
        json_str(&sp_right_text),
    )
}
