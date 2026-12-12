//! IMAGE and STREAM (atlas) resource listing, export and in-place replacement.
//!
//! Theme images and DWM atlases are PNGs with **premultiplied** alpha. The
//! browser and the editor work in straight alpha, so exporting un-premultiplies
//! (done by `decode_png`) and saving decodes strictly as straight alpha
//! (`decode_png_straight`) before re-premultiplying and writing back.

use std::path::Path;

use studio_pe::ResId;

use crate::color::Color;
use crate::render::image::{decode_png, decode_png_straight, encode_png, Bitmap};
use crate::resource::{self, ResourceName};
use crate::vista::VisualStyle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageMeta {
    pub id: i32,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    /// Resource kind: `"IMAGE"` or `"STREAM"`.
    pub kind: &'static str,
}

/// Lists every decodable `IMAGE` resource.
pub fn list_images(style: &VisualStyle) -> Vec<ImageMeta> {
    list_kind(style, "IMAGE")
}

/// Lists every decodable `STREAM` (DWM atlas) PNG resource.
pub fn list_streams(style: &VisualStyle) -> Vec<ImageMeta> {
    list_kind(style, "STREAM")
}

/// Lists every decodable `IMAGE` and `STREAM` PNG resource.
pub fn list_all_images(style: &VisualStyle) -> Vec<ImageMeta> {
    let mut out = list_kind(style, "STREAM");
    out.extend(list_kind(style, "IMAGE"));
    out
}

fn list_kind(style: &VisualStyle, kind: &'static str) -> Vec<ImageMeta> {
    let mut out = Vec::new();
    let kind_id = ResId::name(kind);
    for resource in style.resources.resources.iter() {
        if resource.kind == kind_id {
            let ResId::Id(id) = resource.name else {
                continue;
            };
            if let Ok(bitmap) = decode_png(&resource.data) {
                out.push(ImageMeta {
                    id: id as i32,
                    width: bitmap.width,
                    height: bitmap.height,
                    bytes: resource.data.len(),
                    kind,
                });
            }
        }
    }
    out.sort_by_key(|m| m.id);
    out
}

/// Straight-alpha PNG bytes for an `IMAGE` resource (for the editor / `<img>`).
pub fn image_png(style: &VisualStyle, id: i32) -> Option<Vec<u8>> {
    let data = style.image(id)?;
    let bitmap = decode_png(data).ok()?;
    encode_png(&bitmap).ok()
}

/// Straight-alpha PNG bytes for a `STREAM` (atlas) resource.
pub fn stream_png(style: &VisualStyle, id: i32) -> Option<Vec<u8>> {
    let data = style.stream(id)?;
    let bitmap = decode_png(data).ok()?;
    encode_png(&bitmap).ok()
}

/// Language id of an `IMAGE` resource, used when updating it.
pub fn image_language(style: &VisualStyle, id: i32) -> u16 {
    resource_language(style, "IMAGE", id)
}

/// Language id of a `STREAM` resource, used when updating it.
pub fn stream_language(style: &VisualStyle, id: i32) -> u16 {
    resource_language(style, "STREAM", id)
}

fn resource_language(style: &VisualStyle, kind: &str, id: i32) -> u16 {
    if id < 0 || id > u16::MAX as i32 {
        return 1033;
    }
    let kind_id = ResId::name(kind);
    style
        .resources
        .resources
        .iter()
        .find(|r| r.kind == kind_id && r.name == ResId::Id(id as u16))
        .map(|r| r.lang)
        .unwrap_or(1033)
}

/// Replaces `IMAGE #id` with `png` (straight alpha). A `.bak` copy of the
/// original is created once, next to the file.
pub fn save_image(path: &Path, id: i32, png: &[u8], lang: u16) -> Result<(), String> {
    save_resource_image(path, "IMAGE", id, png, lang)
}

/// Replaces `STREAM #id` (DWM atlas) with `png` (straight alpha).
pub fn save_stream(path: &Path, id: i32, png: &[u8], lang: u16) -> Result<(), String> {
    save_resource_image(path, "STREAM", id, png, lang)
}

/// Encodes straight-alpha PNG bytes into premultiplied-alpha PNG bytes ready
/// to be written into a `.msstyles` `IMAGE` or `STREAM` resource.
pub fn prepare_premultiplied_png(straight_png: &[u8]) -> Result<Vec<u8>, String> {
    let mut bitmap = decode_png_straight(straight_png).map_err(|e| e.to_string())?;
    premultiply(&mut bitmap);
    encode_png(&bitmap).map_err(|e| e.to_string())
}

fn save_resource_image(
    path: &Path,
    kind: &str,
    id: i32,
    png: &[u8],
    lang: u16,
) -> Result<(), String> {
    let ordinal = u16::try_from(id).map_err(|_| format!("无效的资源 ID：{id}（超出 0..65535）"))?;
    let encoded = prepare_premultiplied_png(png)?;
    resource::backup_once(path)?;
    resource::write(path, kind, ResourceName::Id(ordinal), lang, &encoded)
}

fn premultiply(bitmap: &mut Bitmap) {
    for pixel in &mut bitmap.pixels {
        if pixel.a == 0 {
            pixel.r = 0;
            pixel.g = 0;
            pixel.b = 0;
        } else if pixel.a < 255 {
            let a = pixel.a as u32;
            pixel.r = ((pixel.r as u32 * a + 127) / 255) as u8;
            pixel.g = ((pixel.g as u32 * a + 127) / 255) as u8;
            pixel.b = ((pixel.b as u32 * a + 127) / 255) as u8;
        }
    }
}

/// Fills a bitmap with a solid color (used by "solid fill" quick actions).
pub fn solid_bitmap(width: u32, height: u32, color: Color) -> Bitmap {
    Bitmap::new(width, height, color)
}

/// Collects all `(class, part, state)` usages and layout hints (`IMAGECOUNT`,
/// `IMAGELAYOUT`, `SIZINGMARGINS`) for an `IMAGE` or `STREAM` resource id.
pub fn image_usage_json(style: &VisualStyle, id: i32, kind: &str) -> String {
    use std::fmt::Write as _;
    use crate::vista::propstream::PropValue;
    use crate::web::json_str;

    let is_stream = kind.eq_ignore_ascii_case("STREAM");
    let mut refs = Vec::new();
    let mut image_count: Option<i32> = None;
    let mut vertical: Option<bool> = None;
    let mut margins: Option<[i32; 4]> = None;

    for class in &style.classes {
        for (&part_id, part) in &class.parts {
            for (&state_id, state) in &part.states {
                let matched = state.properties.iter().any(|&idx| {
                    let prop = &style.properties[idx];
                    if is_stream {
                        matches!(prop.value, PropValue::DiskStream(v) if v == id)
                    } else {
                        matches!(prop.value, PropValue::Image(v) if v == id)
                    }
                });
                if matched {
                    let eff = style.effective_prop_map(&class.name, part_id, state_id);
                    if image_count.is_none() {
                        if let Some(p) = eff.get(&2401) {
                            if let PropValue::Int(n) = p.value {
                                image_count = Some(n.max(1));
                            }
                        }
                    }
                    if vertical.is_none() {
                        if let Some(p) = eff.get(&4011) {
                            if let PropValue::Enum(v) = p.value {
                                vertical = Some(v == 0);
                            }
                        }
                    }
                    if margins.is_none() {
                        if let Some(p) = eff.get(&3601) {
                            if let PropValue::Margins(m) = p.value {
                                margins = Some([m.left, m.top, m.right, m.bottom]);
                            }
                        }
                    }
                    refs.push((class.name.clone(), part_id, part.name.clone(), state_id, state.name.clone()));
                }
            }
        }
    }

    let mut out = String::from("{");
    let _ = write!(
        out,
        "\"imageCount\":{},\"vertical\":{},",
        image_count.unwrap_or(1),
        vertical.unwrap_or(true)
    );
    if let Some([l, t, r, b]) = margins {
        let _ = write!(out, "\"margins\":[{l},{t},{r},{b}],");
    } else {
        out.push_str("\"margins\":null,");
    }
    out.push_str("\"refs\":[");
    for (i, (cls, pid, pname, sid, sname)) in refs.iter().take(32).enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"class\":{},\"part\":{},\"partName\":{},\"state\":{},\"stateName\":{}}}",
            json_str(cls),
            pid,
            json_str(pname),
            sid,
            json_str(sname)
        );
    }
    out.push_str("]}");
    out
}
