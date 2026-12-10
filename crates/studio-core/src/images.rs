//! IMAGE resource listing, export and in-place replacement.
//!
//! Theme images are PNGs with **premultiplied** alpha. The browser and the
//! editor work in straight alpha, so exporting un-premultiplies (done by the
//! decoder) and saving re-premultiplies before writing the resource back.
//!
//! Writing uses the same route that was validated in M0: copy the original
//! file, then replace a single resource with `BeginUpdateResource` /
//! `UpdateResource` / `EndUpdateResource`. Untouched resources stay byte-for-byte
//! identical and the file remains loadable.

use std::path::Path;

use studio_pe::ResId;

use crate::color::Color;
use crate::render::image::{decode_png, encode_png, Bitmap};
use crate::vista::VisualStyle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageMeta {
    pub id: i32,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
}

/// Lists every decodable `IMAGE` resource.
pub fn list_images(style: &VisualStyle) -> Vec<ImageMeta> {
    let mut out = Vec::new();
    for resource in style.resources.resources.iter() {
        if resource.kind == ResId::name("IMAGE") {
            let ResId::Id(id) = resource.name else {
                continue;
            };
            if let Ok(bitmap) = decode_png(&resource.data) {
                out.push(ImageMeta {
                    id: id as i32,
                    width: bitmap.width,
                    height: bitmap.height,
                    bytes: resource.data.len(),
                });
            }
        }
    }
    out.sort_by_key(|m| m.id);
    out
}

/// Straight-alpha PNG bytes for the editor / `<img>` tags.
pub fn image_png(style: &VisualStyle, id: i32) -> Option<Vec<u8>> {
    let data = style.image(id)?;
    let bitmap = decode_png(data).ok()?;
    encode_png(&bitmap).ok()
}

/// Language id of an image resource, used when updating it.
pub fn image_language(style: &VisualStyle, id: i32) -> u16 {
    if id < 0 || id > u16::MAX as i32 {
        return 1033;
    }
    style
        .resources
        .resources
        .iter()
        .find(|r| r.kind == ResId::name("IMAGE") && r.name == ResId::Id(id as u16))
        .map(|r| r.lang)
        .unwrap_or(1033)
}

/// Replaces `IMAGE #id` with `png` (straight alpha). A `.bak` copy of the
/// original is created once, next to the file.
pub fn save_image(path: &Path, id: i32, png: &[u8], lang: u16) -> Result<(), String> {
    let mut bitmap = decode_png(png).map_err(|e| e.to_string())?;
    premultiply(&mut bitmap);
    let encoded = encode_png(&bitmap).map_err(|e| e.to_string())?;

    let backup = path.with_extension("msstyles.bak");
    if !backup.exists() {
        std::fs::copy(path, &backup).map_err(|e| format!("备份失败：{e}"))?;
    }
    update_image_resource(path, id as u16, lang, &encoded)
}

fn premultiply(bitmap: &mut Bitmap) {
    for pixel in &mut bitmap.pixels {
        if pixel.a < 255 {
            let a = pixel.a as u32;
            pixel.r = ((pixel.r as u32 * a) / 255) as u8;
            pixel.g = ((pixel.g as u32 * a) / 255) as u8;
            pixel.b = ((pixel.b as u32 * a) / 255) as u8;
        }
    }
}

/// Fills a bitmap with a solid color (used by "solid fill" quick actions).
pub fn solid_bitmap(width: u32, height: u32, color: Color) -> Bitmap {
    Bitmap::new(width, height, color)
}

#[cfg(windows)]
fn update_image_resource(path: &Path, id: u16, lang: u16, data: &[u8]) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn BeginUpdateResourceW(file_name: *const u16, delete_existing: i32) -> *mut core::ffi::c_void;
        fn UpdateResourceW(
            handle: *mut core::ffi::c_void,
            kind: *const u16,
            name: *const u16,
            language: u16,
            data: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
        fn EndUpdateResourceW(handle: *mut core::ffi::c_void, discard: i32) -> i32;
        fn GetLastError() -> u32;
    }

    let wide_path: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let kind: Vec<u16> = "IMAGE"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // MAKEINTRESOURCE(id): the pointer value is the ordinal itself.
    let name = id as usize as *const u16;

    unsafe {
        let handle = BeginUpdateResourceW(wide_path.as_ptr(), 0);
        if handle.is_null() {
            return Err(format!("无法打开文件进行写入（error {}）", GetLastError()));
        }
        let ok = UpdateResourceW(
            handle,
            kind.as_ptr(),
            name,
            lang,
            data.as_ptr() as *const core::ffi::c_void,
            data.len() as u32,
        );
        if ok == 0 {
            let code = GetLastError();
            EndUpdateResourceW(handle, 1);
            return Err(format!("UpdateResource 失败（error {code}）"));
        }
        if EndUpdateResourceW(handle, 0) == 0 {
            return Err(format!("写入文件失败（error {}）", GetLastError()));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn update_image_resource(_path: &Path, _id: u16, _lang: u16, _data: &[u8]) -> Result<(), String> {
    Err("写回主题目前只支持 Windows".to_string())
}
