//! Decoding of the `IMAGE` resources.
//!
//! `.msstyles` stores images as PNG. Windows composites them as
//! **premultiplied** alpha (see `docs/方案.md` §11.4), while the renderer works
//! in straight alpha, so decoding un-premultiplies. Some vendor themes ship
//! straight alpha; those are detected per image (a straight-alpha image can
//! have a channel larger than alpha, a premultiplied one cannot).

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

    /// Samples with bilinear filtering; used when an image is stretched.
    pub fn sample_bilinear(&self, u: f64, v: f64) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::TRANSPARENT;
        }
        let x = u.clamp(0.0, (self.width - 1) as f64);
        let y = v.clamp(0.0, (self.height - 1) as f64);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x0 as f64;
        let fy = y - y0 as f64;

        let p00 = self.get(x0, y0);
        let p10 = self.get(x1, y0);
        let p01 = self.get(x0, y1);
        let p11 = self.get(x1, y1);

        let lerp = |a: u8, b: u8, t: f64| a as f64 + (b as f64 - a as f64) * t;
        let top = Color {
            r: lerp(p00.r, p10.r, fx).round() as u8,
            g: lerp(p00.g, p10.g, fx).round() as u8,
            b: lerp(p00.b, p10.b, fx).round() as u8,
            a: lerp(p00.a, p10.a, fx).round() as u8,
        };
        let bottom = Color {
            r: lerp(p01.r, p11.r, fx).round() as u8,
            g: lerp(p01.g, p11.g, fx).round() as u8,
            b: lerp(p01.b, p11.b, fx).round() as u8,
            a: lerp(p01.a, p11.a, fx).round() as u8,
        };
        Color {
            r: lerp(top.r, bottom.r, fy).round() as u8,
            g: lerp(top.g, bottom.g, fy).round() as u8,
            b: lerp(top.b, bottom.b, fy).round() as u8,
            a: lerp(top.a, bottom.a, fy).round() as u8,
        }
    }
}

/// Decodes a PNG from memory. The result is straight (non-premultiplied) RGBA.
pub fn decode_png(data: &[u8]) -> Result<Bitmap, ImageError> {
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

    // First pass: straight RGBA.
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

    // A channel larger than alpha can only come from straight alpha; a
    // premultiplied image keeps every channel <= alpha.
    let looks_straight = pixels
        .iter()
        .any(|p| p.a > 0 && (p.r > p.a || p.g > p.a || p.b > p.a));
    if looks_straight {
        return Ok(Bitmap { width, height, pixels });
    }

    for p in &mut pixels {
        if p.a == 0 {
            *p = Color::TRANSPARENT;
        } else if p.a < 255 {
            let a = p.a as u32;
            p.r = (p.r as u32 * 255 / a).min(255) as u8;
            p.g = (p.g as u32 * 255 / a).min(255) as u8;
            p.b = (p.b as u32 * 255 / a).min(255) as u8;
        }
    }
    Ok(Bitmap { width, height, pixels })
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
        let decoded = decode_png(&data).unwrap();
        assert_eq!(decoded.width, 4);
        assert_eq!(decoded.height, 3);
        assert_eq!(decoded.get(1, 1), Color::rgb(255, 0, 0));
        assert_eq!(decoded.get(0, 0).a, 128);
    }

    #[test]
    fn bilinear_interpolates() {
        let mut bmp = Bitmap::new(2, 1, Color::BLACK);
        bmp.set(1, 0, Color::WHITE);
        let mid = bmp.sample_bilinear(0.5, 0.0);
        assert!((mid.r as i32 - 128).abs() <= 1, "{mid:?}");
    }
}
