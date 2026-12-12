//! In-place property editing.
//!
//! The whole file has one `VARIANT/NORMAL` stream; every record starts with a
//! 32-byte header and carries its class/part/state. Fixed-size values (colors,
//! ints, bools, enums, margins, rects, sizes, positions, images, fonts,
//! streams) can be patched in place without moving bytes, so the stream layout
//! and all other records stay identical.
//!
//! Variable-length values (strings, lists, raw blobs) are rejected for now.

use studio_pe::ResId;

use crate::color::{Color, Margins, Rect};
use crate::vista::propstream::{self, PropValue, Record};
use crate::vista::VisualStyle;

#[derive(Clone, Debug)]
pub struct PropEdit {
    pub class: String,
    pub part: i32,
    pub state: i32,
    pub name_id: i32,
    pub value: PropValue,
}

/// Result of applying a batch: the new stream bytes and, for each edit, the
/// state that was actually patched (the requested state, or `Common` when the
/// value was inherited).
pub struct Applied {
    pub data: Vec<u8>,
    pub states: Vec<i32>,
}

pub fn variant_language(style: &VisualStyle) -> u16 {
    style
        .resources
        .resources
        .iter()
        .find(|r| r.kind == ResId::name("VARIANT") && r.name == ResId::name("NORMAL"))
        .map(|r| r.lang)
        .unwrap_or(1033)
}

pub fn apply(style: &VisualStyle, edits: &[PropEdit]) -> Result<Applied, String> {
    let variant = style
        .resources
        .resources
        .iter()
        .find(|r| r.kind == ResId::name("VARIANT") && r.name == ResId::name("NORMAL"))
        .ok_or("主题里没有 VARIANT/NORMAL 资源")?;
    let mut data = variant.data.clone();
    let records = propstream::records(&data);
    let mut states = Vec::with_capacity(edits.len());

    for edit in edits {
        let class = style
            .class_by_name(&edit.class)
            .ok_or_else(|| format!("找不到类 {}", edit.class))?;
        let class_id = class.id as i32;
        let (record, state) = find_record(&records, class_id, edit.part, edit.state, edit.name_id)
            .ok_or_else(|| {
                format!(
                    "{} 的 part {} / state {} 没有属性 {}（变长属性和缺失属性暂不支持）",
                    edit.class, edit.part, edit.state, edit.name_id
                )
            })?;
        patch(&mut data, record, &edit.value)?;
        states.push(state);
    }
    Ok(Applied { data, states })
}

fn find_record(
    records: &[Record],
    class_id: i32,
    part: i32,
    state: i32,
    name_id: i32,
) -> Option<(&Record, i32)> {
    let matches = |record: &&Record, wanted_part: i32, wanted_state: i32| {
        record.header.class_id == class_id
            && record.header.part_id == wanted_part
            && record.header.state_id == wanted_state
            && record.header.name_id == name_id
    };
    if let Some(record) = records.iter().rev().find(|r| matches(r, part, state)) {
        return Some((record, state));
    }
    if state != 0 {
        if let Some(record) = records.iter().rev().find(|r| matches(r, part, 0)) {
            return Some((record, 0));
        }
    }
    // Also fall back to class-level defaults `(class_id, 0, 0)`, matching
    // `effective_props()` / `PropSource::Class`.
    if part != 0 {
        if let Some(record) = records.iter().rev().find(|r| matches(r, 0, 0)) {
            return Some((record, 0));
        }
    }
    None
}

fn patch(data: &mut [u8], record: &Record, value: &PropValue) -> Result<(), String> {
    let encoded = encode(value)?;
    // Match `propstream.rs`: inline (short) values live in `header.short_flag`
    // at `header_at + 20` specifically for type IDs 206 (FILENAME), 243
    // (FILENAME_LITE), 213 (DISKSTREAM), and 210 (FONT).
    let is_inline_header_type = matches!(record.header.type_id, 206 | 243 | 213 | 210);
    if is_inline_header_type {
        if encoded.len() > 4 {
            return Err("这个属性是短格式（值在头部），但新值超过 4 字节".to_string());
        }
        let mut word = [0u8; 4];
        word[..encoded.len()].copy_from_slice(&encoded);
        write_i32(data, record.header_at + 20, i32::from_le_bytes(word))?;
        return Ok(());
    }
    let available = record.end.saturating_sub(record.payload_at);
    if encoded.len() > available {
        return Err(format!(
            "新值 {} 字节，原记录只有 {} 字节；变长属性暂不支持",
            encoded.len(),
            available
        ));
    }
    data[record.payload_at..record.payload_at + encoded.len()].copy_from_slice(&encoded);
    if record.header.size_in_bytes != encoded.len() as i32 {
        write_i32(data, record.header_at + 28, encoded.len() as i32)?;
    }
    Ok(())
}

fn encode(value: &PropValue) -> Result<Vec<u8>, String> {
    let int = |value: i32| value.to_le_bytes().to_vec();
    match value {
        PropValue::Enum(v)
        | PropValue::Int(v)
        | PropValue::FontId(v)
        | PropValue::Image(v)
        | PropValue::DiskStream(v) => Ok(int(*v)),
        PropValue::Bool(value) => Ok(int(if *value { 1 } else { 0 })),
        PropValue::Color(color) => Ok(int(color.to_colorref())),
        PropValue::Margins(Margins { left, right, top, bottom }) => {
            // Stored in the uxtheme order: left, right, top, bottom.
            Ok(ints(&[*left, *right, *top, *bottom]))
        }
        PropValue::Rect(Rect { left, top, right, bottom }) => {
            Ok(ints(&[*left, *top, *right, *bottom]))
        }
        PropValue::Position(x, y) => Ok(ints(&[*x, *y])),
        // `SIZE` is stored as a single dimension in this format.
        PropValue::Size(width, _) => Ok(int(*width)),
        PropValue::Str(_) | PropValue::IntList(_) | PropValue::ColorList(_) | PropValue::Raw(_) => {
            Err("变长属性（字符串/列表/原始字节）暂不支持编辑".to_string())
        }
    }
}

fn ints(values: &[i32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 4);
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

fn write_i32(data: &mut [u8], at: usize, value: i32) -> Result<(), String> {
    let slot = data.get_mut(at..at + 4).ok_or("写入位置越界")?;
    slot.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

/// Parses a hex color (`#RRGGBB` / `#AARRGGBB`) for the API.
pub fn color_from_hex(text: &str) -> Option<Color> {
    let hex = text.trim().trim_start_matches('#');
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Color::rgb(
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        )),
        8 => Some(Color::rgba(
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
            ((value >> 24) & 0xff) as u8,
        )),
        _ => None,
    }
}

/// Parses the batch payload used by `/api/props_save` and the Tauri command:
/// `{"edits":[{"class":"Button","part":1,"state":6,"nameId":4001,"type":"enum","value":2}]}`.
pub fn edits_from_json(text: &str) -> Result<Vec<PropEdit>, String> {
    use crate::json::Json;

    let root = crate::json::parse(text).map_err(|e| format!("JSON 解析失败：{e}"))?;
    let edits = root
        .get("edits")
        .and_then(Json::as_array)
        .ok_or("缺少 edits 数组")?;
    let mut out = Vec::with_capacity(edits.len());
    for entry in edits {
        let class = entry
            .get("class")
            .and_then(Json::as_str)
            .ok_or("edit.class 缺失")?
            .to_string();
        let number = |key: &str| {
            entry
                .get(key)
                .and_then(Json::as_i64)
                .ok_or_else(|| format!("edit.{key} 缺失"))
        };
        let name_id = number("nameId")? as i32;
        let kind = entry.get("type").and_then(Json::as_str).unwrap_or("");
        let raw = entry.get("value").ok_or("edit.value 缺失")?;
        let value = match kind {
            "enum" => PropValue::Enum(number("value")? as i32),
            "int" => PropValue::Int(number("value")? as i32),
            "font" => PropValue::FontId(number("value")? as i32),
            "image" => PropValue::Image(number("value")? as i32),
            "stream" => PropValue::DiskStream(number("value")? as i32),
            "bool" => PropValue::Bool(raw.as_bool().unwrap_or(false) || raw.as_i64().unwrap_or(0) != 0),
            "color" => {
                let text = raw.as_str().ok_or("颜色需要 #RRGGBB 字符串")?;
                PropValue::Color(color_from_hex(text).ok_or_else(|| format!("无法解析颜色 {text}"))?)
            }
            "margins" => {
                let values = raw.as_array().ok_or("margins 需要 [左, 上, 右, 下]")?;
                if values.len() != 4 {
                    return Err("margins 需要 4 个整数".to_string());
                }
                let n = |i: usize| values[i].as_i64().unwrap_or(0) as i32;
                // API order is visual left/top/right/bottom; fields keep the
                // raw uxtheme order left/right/top/bottom.
                PropValue::Margins(Margins { left: n(0), top: n(1), right: n(2), bottom: n(3) })
            }
            "rect" => {
                let values = raw.as_array().ok_or("rect 需要 [左, 上, 右, 下]")?;
                if values.len() != 4 {
                    return Err("rect 需要 4 个整数".to_string());
                }
                let n = |i: usize| values[i].as_i64().unwrap_or(0) as i32;
                PropValue::Rect(Rect { left: n(0), top: n(1), right: n(2), bottom: n(3) })
            }
            "size" => {
                let values = raw.as_array().ok_or("size 需要 [宽, 高]")?;
                let n = |i: usize| values.get(i).and_then(Json::as_i64).unwrap_or(0) as i32;
                PropValue::Size(n(0), n(1))
            }
            "position" => {
                let values = raw.as_array().ok_or("position 需要 [x, y]")?;
                let n = |i: usize| values.get(i).and_then(Json::as_i64).unwrap_or(0) as i32;
                PropValue::Position(n(0), n(1))
            }
            other => return Err(format!("不支持编辑的类型 {other}")),
        };
        out.push(PropEdit {
            class,
            part: number("part")? as i32,
            state: number("state")? as i32,
            name_id,
            value,
        });
    }
    Ok(out)
}
