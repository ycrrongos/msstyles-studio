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
    out.push_str("]}");
    Ok(out)
}

pub fn props_json(style: &VisualStyle, class: &str, part: i32, state_id: i32) -> String {
    format!(
        "{{\"properties\":{}}}",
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
        let _ = write!(
            out,
            "{{\"nameId\":{},\"name\":{},\"type\":{},\"value\":{},\"source\":{}}}",
            prop.header.name_id,
            json_str(&name),
            json_str(prop.value.type_name()),
            json_str(&value_display(&prop.value, prop.header.name_id, tables)),
            json_str(source.as_str()),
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
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("msstyles")))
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
