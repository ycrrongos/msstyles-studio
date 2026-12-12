//! Decoding of the `IMAGE` and `STREAM` resources.
//!
//! `.msstyles` stores images as PNG. Windows composites them as
//! **premultiplied** alpha (see `docs/方案.md` §11.4), while the renderer works
//! in straight alpha, so decoding un-premultiplies. Some vendor themes ship
//! straight alpha; those are detected per image (a straight-alpha image can
//! have a channel larger than alpha, a premultiplied one cannot).
//!
//! When importing straight-alpha PNGs from the browser or external editors,
//! use [`decode_png_straight`] so dark semi-transparent pixels are never
//! mistakenly un-premultiplied a second time.

use std::fmt;

use crate::color::Color;

#[derive(Debug)]
pub enum ImageError {
    Png(String),
    /// Color type / bit depth combination we cannot turn into 8-bit RGBA.
    Unsupported(String),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Png(e) => write!(f, "PNG 解码失败：{e}"),
            ImageError::Unsupported(e) => write!(f, "不支持的 PNG 格式：{e}"),
        }
    }
}

impl std::error::Error for ImageError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Color>,
}

impl Bitmap {
    pub fn new(width: u32, height: u32, fill: Color) -> Bitmap {
        Bitmap {
            width,
            height,
            pixels: vec![fill; (width * height) as usize],
        }
    }

    pub fn get(&self, x: u32, y: u32) -> Color {
        if x >= self.width || y >= self.height {
            return Color::TRANSPARENT;
        }
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: u32, y: u32, color: Color) {
        if x < self.width && y < self.height {
            self.pixels[(y * self.width + x) as usize] = color;
        }
    }

    /// Samples with premultiplied alpha-weighted bilinear filtering across the
    /// full bitmap; prevents dark halos around transparent edges.
    pub fn sample_bilinear(&self, u: f64, v: f64) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::TRANSPARENT;
        }
        self.sample_bilinear_clamped(u, v, 0, 0, self.width - 1, self.height - 1)
    }

    /// Samples with premultiplied alpha-weighted bilinear filtering, clamping
    /// sample taps strictly to `[min_x..=max_x, min_y..=max_y]` so sub-rects
    /// (sprite frames / atlas tiles) never bleed pixels from adjacent tiles.
    pub fn sample_bilinear_clamped(
        &self,
        u: f64,
        v: f64,
        min_x: u32,
        min_y: u32,
        max_x: u32,
        max_y: u32,
    ) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::TRANSPARENT;
        }
        let lo_x = min_x.min(self.width - 1);
        let hi_x = max_x.min(self.width - 1).max(lo_x);
        let lo_y = min_y.min(self.height - 1);
        let hi_y = max_y.min(self.height - 1).max(lo_y);

        let x = u.clamp(lo_x as f64, hi_x as f64);
        let y = v.clamp(lo_y as f64, hi_y as f64);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(hi_x);
        let y1 = (y0 + 1).min(hi_y);
        let fx = x - x0 as f64;
        let fy = y - y0 as f64;

        let p00 = self.get(x0, y0);
        let p10 = self.get(x1, y0);
        let p01 = self.get(x0, y1);
        let p11 = self.get(x1, y1);

        let w00 = (1.0 - fx) * (1.0 - fy);
        let w10 = fx * (1.0 - fy);
        let w01 = (1.0 - fx) * fy;
        let w11 = fx * fy;

        let a00 = p00.a as f64;
        let a10 = p10.a as f64;
        let a01 = p01.a as f64;
        let a11 = p11.a as f64;

        let a = w00 * a00 + w10 * a10 + w01 * a01 + w11 * a11;
        if a <= 0.5 {
            return Color::TRANSPARENT;
        }
        let r = (w00 * p00.r as f64 * a00
            + w10 * p10.r as f64 * a10
            + w01 * p01.r as f64 * a01
            + w11 * p11.r as f64 * a11)
            / a;
        let g = (w00 * p00.g as f64 * a00
            + w10 * p10.g as f64 * a10
            + w01 * p01.g as f64 * a01
            + w11 * p11.g as f64 * a11)
            / a;
        let b = (w00 * p00.b as f64 * a00
            + w10 * p10.b as f64 * a10
            + w01 * p01.b as f64 * a01
            + w11 * p11.b as f64 * a11)
            / a;

        Color {
            r: r.round().clamp(0.0, 255.0) as u8,
            g: g.round().clamp(0.0, 255.0) as u8,
            b: b.round().clamp(0.0, 255.0) as u8,
            a: a.round().clamp(0.0, 255.0) as u8,
        }
    }
}

/// Decodes a standard straight-alpha PNG from memory without applying any
/// premultiplied-alpha heuristic. Use this for user-supplied / browser PNGs.
pub fn decode_png_straight(data: &[u8]) -> Result<Bitmap, ImageError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| ImageError::Png(e.to_string()))?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| ImageError::Png("image dimensions overflow".into()))?;
    let mut buf = vec![0u8; buffer_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| ImageError::Png(e.to_string()))?;

    let width = info.width;
    let height = info.height;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        other => return Err(ImageError::Unsupported(format!("{other:?}"))),
    };
    let bytes = &buf[..info.buffer_size()];
    if bytes.len() < (width as usize * height as usize * channels) {
        return Err(ImageError::Png("decoded buffer is shorter than the image".into()));
    }

    let mut pixels = Vec::with_capacity((width as usize) * (height as usize));
    match channels {
        4 => {
            for chunk in bytes.chunks_exact(4) {
                pixels.push(Color::rgba(chunk[0], chunk[1], chunk[2], chunk[3]));
            }
        }
        3 => {
            for chunk in bytes.chunks_exact(3) {
                pixels.push(Color::rgb(chunk[0], chunk[1], chunk[2]));
            }
        }
        2 => {
            for chunk in bytes.chunks_exact(2) {
                pixels.push(Color::rgba(chunk[0], chunk[0], chunk[0], chunk[1]));
            }
        }
        1 => {
            for &value in bytes {
                pixels.push(Color::rgb(value, value, value));
            }
        }
        _ => unreachable!(),
    }

    Ok(Bitmap {
        width,
        height,
        pixels,
    })
}

/// Decodes a theme PNG resource from memory. The result is straight
/// (non-premultiplied) RGBA.
pub fn decode_png(data: &[u8]) -> Result<Bitmap, ImageError> {
    let mut bitmap = decode_png_straight(data)?;

    // A channel larger than alpha can only come from straight alpha; a
    // premultiplied image keeps every channel <= alpha.
    let looks_straight = bitmap
        .pixels
        .iter()
        .any(|p| p.a > 0 && (p.r > p.a || p.g > p.a || p.b > p.a));
    if looks_straight {
        return Ok(bitmap);
    }

    for p in &mut bitmap.pixels {
        if p.a == 0 {
            *p = Color::TRANSPARENT;
        } else if p.a < 255 {
            let a = p.a as u32;
            p.r = ((p.r as u32 * 255 + a / 2) / a).min(255) as u8;
            p.g = ((p.g as u32 * 255 + a / 2) / a).min(255) as u8;
            p.b = ((p.b as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    Ok(bitmap)
}

/// Encodes a bitmap as RGBA PNG (used by `studio preview` and tests).
pub fn encode_png(bitmap: &Bitmap) -> Result<Vec<u8>, ImageError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, bitmap.width, bitmap.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| ImageError::Png(e.to_string()))?;
        let mut data = Vec::with_capacity(bitmap.pixels.len() * 4);
        for p in &bitmap.pixels {
            data.extend_from_slice(&[p.r, p.g, p.b, p.a]);
        }
        writer
            .write_image_data(&data)
            .map_err(|e| ImageError::Png(e.to_string()))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_png() {
        let mut bmp = Bitmap::new(4, 3, Color::rgba(10, 20, 30, 128));
        bmp.set(1, 1, Color::rgb(255, 0, 0));
        let data = encode_png(&bmp).unwrap();
        let decoded = decode_png_straight(&data).unwrap();
        assert_eq!(decoded.width, 4);
        assert_eq!(decoded.height, 3);
        assert_eq!(decoded.get(1, 1), Color::rgb(255, 0, 0));
        assert_eq!(decoded.get(0, 0), Color::rgba(10, 20, 30, 128));
    }

    #[test]
    fn bilinear_interpolates_without_dark_halo() {
        let mut bmp = Bitmap::new(2, 1, Color::TRANSPARENT);
        bmp.set(1, 0, Color::WHITE);
        let mid = bmp.sample_bilinear(0.5, 0.0);
        // White blended with transparent must stay pure white at ~50% alpha,
        // never grey!
        assert_eq!(mid.r, 255);
        assert_eq!(mid.g, 255);
        assert_eq!(mid.b, 255);
        assert!((mid.a as i32 - 128).abs() <= 1, "{mid:?}");
    }

    #[test]
    fn bilinear_clamped_does_not_bleed_adjacent_frame() {
        let mut bmp = Bitmap::new(2, 1, Color::rgb(255, 0, 0));
        bmp.set(1, 0, Color::rgb(0, 0, 255));
        let edge = bmp.sample_bilinear_clamped(0.9, 0.0, 0, 0, 0, 0);
        assert_eq!(edge, Color::rgb(255, 0, 0));
    }
}
