//! Vista+ property stream (`VARIANT/NORMAL`) decoder.
//!
//! Every property is a 32-byte header followed by a type-specific payload that
//! is padded to an 8-byte boundary. The semantics (including the heuristic that
//! locates headers after padding and skips damaged regions) are ported from
//! `libmsstyle/PropertyStream.cs` + `StyleProperty.cs` (MIT, nptr/msstyleEditor)
//! so that counts and values match the reference implementation byte for byte.

use std::fmt;

use crate::color::{Color, Margins, Rect};

/// The fixed 32-byte property header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PropertyHeader {
    /// Property name id (`IDENTIFIER`).
    pub name_id: i32,
    /// Payload type (`IDENTIFIER`, 200..=400).
    pub type_id: i32,
    /// Index into `CMAP`.
    pub class_id: i32,
    pub part_id: i32,
    pub state_id: i32,
    /// If non-zero, the value lives in this field instead of the payload.
    pub short_flag: i32,
    /// Always zero on files seen so far.
    pub reserved: i32,
    /// Payload size in bytes, excluding padding.
    pub size_in_bytes: i32,
}

pub const HEADER_SIZE: usize = 32;

impl PropertyHeader {
    pub fn read(data: &[u8], at: usize) -> Option<PropertyHeader> {
        let bytes = data.get(at..at + HEADER_SIZE)?;
        let i32_at = |off: usize| i32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        Some(PropertyHeader {
            name_id: i32_at(0),
            type_id: i32_at(4),
            class_id: i32_at(8),
            part_id: i32_at(12),
            state_id: i32_at(16),
            short_flag: i32_at(20),
            reserved: i32_at(24),
            size_in_bytes: i32_at(28),
        })
    }

    /// The reference implementation's heuristic. Tuned for the ids that existed
    /// when it was written; see `docs/方案.md` §11.4 for the failure modes.
    pub fn is_valid(&self) -> bool {
        if !(0..=199).contains(&self.part_id) || !(0..=199).contains(&self.state_id) {
            return false;
        }
        if !(0..=500).contains(&self.class_id) {
            return false;
        }
        if self.type_id < 200 || self.type_id >= 401 {
            return false;
        }
        // A few color/font/image properties use the type id as name id; their
        // payloads are valid, so the reference keeps them.
        if self.name_id == 204 && self.type_id == 204 {
            return true;
        }
        if self.name_id == 210 && self.type_id == 210 {
            return true;
        }
        if self.name_id == 213 && self.type_id == 213 {
            return true;
        }
        if self.name_id == 214 && self.type_id == 214 {
            return true;
        }
        if self.name_id < 401 || self.name_id > 25000 {
            return false;
        }
        true
    }
}

/// A decoded property value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropValue {
    /// `ENUM`: index into the list returned by `Tables::enum_list_for`.
    Enum(i32),
    Int(i32),
    Bool(bool),
    Color(Color),
    Margins(Margins),
    /// `FILENAME` / `FILENAME_LITE`: image resource id.
    Image(i32),
    /// `SIZE` (width, height) and `POSITION` (x, y).
    Size(i32, i32),
    Position(i32, i32),
    /// `RECTTYPE` keeps the `RECT` LTRB order.
    Rect(Rect),
    /// `FONT`: id into the style string table.
    FontId(i32),
    /// `INTLIST`.
    IntList(Vec<i32>),
    /// `COLORLIST`.
    ColorList(Vec<Color>),
    /// `STRING`.
    Str(String),
    /// `DISKSTREAM`: atlas (STREAM) resource id.
    DiskStream(i32),
    /// Types we keep as opaque bytes.
    Raw(Vec<u8>),
}

impl PropValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            PropValue::Enum(_) => "enum",
            PropValue::Int(_) => "int",
            PropValue::Bool(_) => "bool",
            PropValue::Color(_) => "color",
            PropValue::Margins(_) => "margins",
            PropValue::Image(_) => "image",
            PropValue::Size(..) => "size",
            PropValue::Position(..) => "position",
            PropValue::Rect(_) => "rect",
            PropValue::FontId(_) => "font",
            PropValue::IntList(_) => "intlist",
            PropValue::ColorList(_) => "colorlist",
            PropValue::Str(_) => "string",
            PropValue::DiskStream(_) => "stream",
            PropValue::Raw(_) => "raw",
        }
    }

    /// Short human-readable form used by the CLI inspector.
    pub fn display(&self) -> String {
        match self {
            PropValue::Enum(v) | PropValue::Int(v) | PropValue::FontId(v) | PropValue::DiskStream(v) => {
                v.to_string()
            }
            PropValue::Image(v) => format!("#{v}"),
            PropValue::Bool(v) => if *v { "true" } else { "false" }.to_string(),
            PropValue::Color(c) => c.to_hex(),
            PropValue::Margins(m) => format!("{}, {}, {}, {}", m.left, m.top, m.right, m.bottom),
            PropValue::Size(w, h) | PropValue::Position(w, h) => format!("{w}, {h}"),
            PropValue::Rect(r) => format!("{}, {}, {}, {}", r.left, r.top, r.right, r.bottom),
            PropValue::IntList(values) => {
                let head: Vec<String> = values.iter().take(4).map(i32::to_string).collect();
                if values.len() > 4 {
                    format!("[{} ...+{}]", head.join(", "), values.len() - 4)
                } else {
                    format!("[{}]", head.join(", "))
                }
            }
            PropValue::ColorList(values) => {
                let head: Vec<String> = values.iter().take(4).map(|c| c.to_hex()).collect();
                if values.len() > 4 {
                    format!("[{} ...+{}]", head.join(", "), values.len() - 4)
                } else {
                    format!("[{}]", head.join(", "))
                }
            }
            PropValue::Str(s) => format!("\"{s}\""),
            PropValue::Raw(bytes) => format!("{} bytes", bytes.len()),
        }
    }
}

impl fmt::Display for PropValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleProperty {
    pub header: PropertyHeader,
    pub value: PropValue,
}

/// One step of the stream walk.
#[derive(Clone, Debug)]
pub enum Step {
    Property(StyleProperty),
    /// No valid header at the current offset; the walker moved on. Mirrors the
    /// reference implementation's `PropertyStreamUnknownBytesException` path.
    Skipped { at: usize, len: usize },
    /// The stream ended (fewer than 32 bytes left, or no valid header anywhere).
    End,
    /// Payload could not be decoded; the stream is abandoned from here on.
    Failed { at: usize, reason: String },
}

/// A property record located in the raw stream, with byte offsets.
#[derive(Clone, Debug)]
pub struct Record {
    pub header_at: usize,
    pub header: PropertyHeader,
    pub payload_at: usize,
    pub end: usize,
}

/// Walks the stream and keeps byte offsets, so the editor can patch values in
/// place without rebuilding the whole resource. Uses exactly the same resync
/// heuristic as [`next`].
pub fn records(data: &[u8]) -> Vec<Record> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    loop {
        let mut probe = cursor;
        let header = loop {
            match PropertyHeader::read(data, probe) {
                None => return out,
                Some(header) if header.is_valid() => break header,
                Some(_) => probe += 1,
            }
        };
        if probe - cursor > 4 {
            cursor = probe;
            continue;
        }
        match decode_payload(data, probe, &header) {
            Ok((_, next)) => {
                out.push(Record {
                    header_at: probe,
                    header,
                    payload_at: probe + HEADER_SIZE,
                    end: next,
                });
                cursor = next;
            }
            Err(_) => return out,
        }
    }
}
/// Advances one property or skip step. `cursor` is updated on every return.
pub fn next(data: &[u8], cursor: &mut usize) -> Step {
    let mut probe = *cursor;
    let header = loop {
        match PropertyHeader::read(data, probe) {
            None => return Step::End,
            Some(h) if h.is_valid() => break h,
            Some(_) => probe += 1,
        }
    };

    let gap = probe - *cursor;
    *cursor = probe;
    if gap > 4 {
        return Step::Skipped { at: probe, len: gap };
    }

    match decode_payload(data, probe, &header) {
        Ok((value, new_cursor)) => {
            *cursor = new_cursor;
            Step::Property(StyleProperty { header, value })
        }
        Err(reason) => {
            *cursor = data.len();
            Step::Failed { at: probe, reason }
        }
    }
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    data.get(at..at + 4)
        .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn take<'a>(data: &'a [u8], at: usize, len: usize) -> Option<&'a [u8]> {
    data.get(at..at.checked_add(len)?)
}

fn decode_payload(data: &[u8], header_at: usize, h: &PropertyHeader) -> Result<(PropValue, usize), String> {
    let mut cursor = header_at + HEADER_SIZE;
    let short = h.short_flag;
    let size = h.size_in_bytes.max(0) as usize;

    // `IDENTIFIER` values, spelled out so the match reads like the C# switch.
    match h.type_id {
        211 => {
            // INTLIST: a count followed by that many ints; `sizeInBytes` is only
            // used to tell "no list at all" from "empty list".
            let mut values = Vec::new();
            if size != 0 {
                let count = i32_at(data, cursor).ok_or("INTLIST count out of bounds")?;
                if count < 0 || count as usize > data.len() / 4 {
                    return Err(format!("INTLIST count {count} is implausible"));
                }
                cursor += 4;
                values.reserve(count as usize);
                for _ in 0..count {
                    values.push(i32_at(data, cursor).ok_or("INTLIST value out of bounds")?);
                    cursor += 4;
                }
            }
            Ok((PropValue::IntList(values), cursor))
        }
        240 => {
            // COLORLIST: `sizeInBytes / 4` colors, each COLORREF.
            let count = size / 4;
            if take(data, cursor, count * 4).is_none() {
                return Err("COLORLIST out of bounds".into());
            }
            let values = (0..count)
                .map(|i| Color::from_colorref(i32_at(data, cursor + i * 4).unwrap()))
                .collect();
            cursor += count * 4;
            Ok((PropValue::ColorList(values), cursor))
        }
        201 => {
            // STRING: UTF-16LE with trailing NUL.
            let units = size / 2;
            if take(data, cursor, units * 2).is_none() {
                return Err("STRING out of bounds".into());
            }
            let mut text = String::new();
            for i in 0..units.saturating_sub(1) {
                let unit = u16_at(data, cursor + i * 2).unwrap();
                text.push(char::from_u32(unit as u32).unwrap_or('\u{fffd}'));
            }
            cursor += units * 2;
            Ok((PropValue::Str(text), cursor))
        }
        206 | 243 => Ok((PropValue::Image(short), cursor)),
        213 => Ok((PropValue::DiskStream(short), cursor)),
        210 => Ok((PropValue::FontId(short), cursor)),
        202 | 207 => {
            // INT / SIZE: a single int32 (SIZE is one dimension here, not a pair).
            if short == 0 {
                let v = i32_at(data, cursor).ok_or("INT payload out of bounds")?;
                cursor += 8;
                Ok((PropValue::Int(v), cursor))
            } else {
                Ok((PropValue::Int(0), cursor))
            }
        }
        200 | 241 => {
            // ENUM / HIGHCONTRASTCOLORTYPE: 4 bytes + 4 padding.
            if short == 0 {
                let v = i32_at(data, cursor).ok_or("ENUM payload out of bounds")?;
                cursor += 8;
                Ok((PropValue::Enum(v), cursor))
            } else {
                Ok((PropValue::Enum(0), cursor))
            }
        }
        203 => {
            if short == 0 {
                let v = i32_at(data, cursor).ok_or("BOOL payload out of bounds")?;
                cursor += 8;
                Ok((PropValue::Bool(v != 0), cursor))
            } else {
                Ok((PropValue::Bool(false), cursor))
            }
        }
        204 => {
            if short == 0 {
                let v = i32_at(data, cursor).ok_or("COLOR payload out of bounds")?;
                cursor += 8;
                Ok((PropValue::Color(Color::from_colorref(v)), cursor))
            } else {
                Ok((PropValue::Color(Color::BLACK), cursor))
            }
        }
        208 => {
            if short == 0 {
                let x = i32_at(data, cursor).ok_or("POSITION out of bounds")?;
                let y = i32_at(data, cursor + 4).ok_or("POSITION out of bounds")?;
                cursor += 8;
                Ok((PropValue::Position(x, y), cursor))
            } else {
                Ok((PropValue::Position(0, 0), cursor))
            }
        }
        209 => {
            if short == 0 {
                let l = i32_at(data, cursor).ok_or("RECTTYPE out of bounds")?;
                let t = i32_at(data, cursor + 4).ok_or("RECTTYPE out of bounds")?;
                let r = i32_at(data, cursor + 8).ok_or("RECTTYPE out of bounds")?;
                let b = i32_at(data, cursor + 12).ok_or("RECTTYPE out of bounds")?;
                cursor += 16;
                Ok((PropValue::Rect(Rect::new(l, t, r, b)), cursor))
            } else {
                Ok((PropValue::Rect(Rect::default()), cursor))
            }
        }
        205 => {
            if short == 0 {
                // MARGINS is LRTB in uxtheme.h.
                let l = i32_at(data, cursor).ok_or("MARGINS out of bounds")?;
                let r = i32_at(data, cursor + 4).ok_or("MARGINS out of bounds")?;
                let t = i32_at(data, cursor + 8).ok_or("MARGINS out of bounds")?;
                let b = i32_at(data, cursor + 12).ok_or("MARGINS out of bounds")?;
                cursor += 16;
                Ok((PropValue::Margins(Margins::new(l, r, t, b)), cursor))
            } else {
                Ok((PropValue::Margins(Margins::default()), cursor))
            }
        }
        _ => {
            if short == 0 {
                let bytes = take(data, cursor, size)
                    .ok_or_else(|| format!("raw payload of {size} bytes out of bounds"))?;
                cursor += size;
                Ok((PropValue::Raw(bytes.to_vec()), cursor))
            } else {
                Ok((PropValue::Raw(Vec::new()), cursor))
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct ParsedStream {
    pub properties: Vec<StyleProperty>,
    /// Bytes skipped because no header was found inside a gap > 4.
    pub skipped_bytes: usize,
    pub skip_count: usize,
    pub errors: Vec<String>,
}

/// Walks the whole stream, mirroring `VisualStyle.LoadProperties`.
///
/// The caller decides which properties to keep (the reference drops properties
/// whose class id is not in `CMAP`); this function returns everything decodable.
pub fn parse_stream(data: &[u8]) -> ParsedStream {
    let mut out = ParsedStream::default();
    let mut cursor = 0usize;
    let mut guard = 0usize;
    while cursor + 4 < data.len() {
        guard += 1;
        if guard > data.len() + 16 {
            out.errors.push(format!("walk did not converge at offset {cursor}"));
            break;
        }
        let before = cursor;
        match next(data, &mut cursor) {
            Step::Property(p) => out.properties.push(p),
            Step::Skipped { at, len } => {
                out.skipped_bytes += len;
                out.skip_count += 1;
                if cursor == before {
                    out.errors.push(format!("no progress at offset {at}"));
                    break;
                }
            }
            Step::End => break,
            Step::Failed { at, reason } => {
                out.errors.push(format!("offset {at}: {reason}"));
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn reads_enum_golden_vector() {
        // From libmsstyleTests/PropertyStreamTests.cs::CanReadEnum (MIT).
        let data = [
            0xA1, 0x0F, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&data, &mut cursor) {
            Step::Property(p) => {
                assert_eq!(p.header.name_id, 4001);
                assert_eq!(p.header.type_id, 200);
                assert_eq!(p.header.class_id, 40);
                assert_eq!(p.header.size_in_bytes, 4);
                assert_eq!(p.value, PropValue::Enum(2));
                assert_eq!(cursor, 40);
            }
            other => panic!("unexpected step {other:?}"),
        }
    }

    #[test]
    fn reads_string_golden_vector() {
        // CanReadString: CSSNAME = "cpwebvw.css" (0x0579), class 5, size 0x18.
        let data = [
            0x79, 0x05, 0x00, 0x00, 0xC9, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00,
            0x63, 0x00, 0x70, 0x00, 0x77, 0x00, 0x65, 0x00, 0x62, 0x00, 0x76, 0x00, 0x77, 0x00, 0x2E, 0x00,
            0x63, 0x00, 0x73, 0x00, 0x73, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&data, &mut cursor) {
            Step::Property(p) => assert_eq!(p.value, PropValue::Str("cpwebvw.css".into())),
            other => panic!("unexpected step {other:?}"),
        }
    }

    #[test]
    fn reads_color_and_margins_and_filename() {
        // CanReadColor: TEXTCOLOR = RGB(51, 153, 255).
        let color = [
            0xDB, 0x0E, 0x00, 0x00, 0xCC, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00,
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
            0x33, 0x99, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&color, &mut cursor) {
            Step::Property(p) => assert_eq!(p.value, PropValue::Color(Color::rgb(0x33, 0x99, 0xff))),
            other => panic!("unexpected step {other:?}"),
        }

        // CanReadMargin: SIZINGMARGINS = (6, 5, 6, 5) -> LRTB (6, 6, 5, 5).
        let margins = [
            0x11, 0x0E, 0x00, 0x00, 0xCD, 0x00, 0x00, 0x00, 0x26, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
            0x06, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&margins, &mut cursor) {
            Step::Property(p) => assert_eq!(p.value, PropValue::Margins(Margins::new(6, 6, 5, 5))),
            other => panic!("unexpected step {other:?}"),
        }

        // CanReadFilename: IMAGEFILE1 -> image id 517, size 16 but no payload.
        let filename = [
            0xBA, 0x0B, 0x00, 0x00, 0xCE, 0x00, 0x00, 0x00, 0x26, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x05, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&filename, &mut cursor) {
            Step::Property(p) => {
                assert_eq!(p.header.name_id, 3002);
                assert_eq!(p.value, PropValue::Image(517));
                assert_eq!(cursor, 32);
            }
            other => panic!("unexpected step {other:?}"),
        }
    }

    #[test]
    fn intlist_golden_vector_roundtrip() {
        // CanReadIntList: TRANSITIONDURATIONS = [4, 0xAA], padded to 8 bytes.
        let data = [
            0x70, 0x17, 0x00, 0x00, 0xD3, 0x00, 0x00, 0x00, 0x2A, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x00, 0x00, 0x00,
            0x02, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0xAA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut cursor = 0;
        match next(&data, &mut cursor) {
            Step::Property(p) => {
                assert_eq!(p.value, PropValue::IntList(vec![4, 170]));
                // Reader stops at 44; the 4 padding bytes are absorbed by the
                // next scan (and would fail `is_valid`, so the walk is fine).
                assert_eq!(cursor, 44);
            }
            other => panic!("unexpected step {other:?}"),
        }
    }

    #[test]
    fn skips_garbage_and_resumes() {
        let mut data = vec![0u8; 8];
        data.extend_from_slice(&[0xFF; 64]); // invalid headers
        let start = 72;
        data.extend_from_slice(&[
            0xA1, 0x0F, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ]);
        let parsed = parse_stream(&data);
        assert_eq!(parsed.properties.len(), 1, "{parsed:?}");
        assert!(parsed.skipped_bytes >= 64);
        assert!(parsed.errors.is_empty(), "{parsed:?}");
        assert_eq!(parsed.properties[0].header.name_id, 4001);
        assert_eq!(start, 72);
    }

    #[test]
    fn stops_on_truncated_payload() {
        let data = [
            0xA1, 0x0F, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
            0x02,
        ];
        let mut cursor = 0;
        assert!(matches!(next(&data, &mut cursor), Step::Failed { .. }));
    }

    #[test]
    fn hex_helper_is_used() {
        // Keep the helper referenced so the test module reads consistently.
        assert_eq!(hex(&[0x0a, 0xff]), "0aff");
    }
}
