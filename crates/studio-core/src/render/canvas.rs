//! A small software canvas (RGBA, straight alpha).
//!
//! The preview is composed in Rust and sent to the UI as one PNG plus hit
//! regions. Keeping rasterization in core means hit regions and pixels come
//! from the same code path — a right-click can never point at a different
//! element than the one under the cursor.

use crate::color::{Color, Margins, Rect};
use crate::render::image::{decode_png, Bitmap};

#[derive(Clone, Debug)]
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<Color>,
}

impl Canvas {
    pub fn new(width: i32, height: i32, fill: Color) -> Canvas {
        Canvas {
            width,
            height,
            pixels: vec![fill; (width.max(0) * height.max(0)) as usize],
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Color {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Color::TRANSPARENT;
        }
        self.pixels[(y * self.width + x) as usize]
    }

    fn put(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let index = (y * self.width + x) as usize;
        self.pixels[index] = Color::over(color, self.pixels[index]);
    }

    /// Fills `rect`, clipped to the canvas.
    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        if color.a == 0 {
            return;
        }
        let left = rect.left.max(0);
        let top = rect.top.max(0);
        let right = rect.right.min(self.width);
        let bottom = rect.bottom.min(self.height);
        if right <= left || bottom <= top {
            return;
        }
        if color.a == 255 {
            for y in top..bottom {
                let row = (y * self.width) as usize;
                for x in left..right {
                    self.pixels[row + x as usize] = color;
                }
            }
        } else {
            for y in top..bottom {
                for x in left..right {
                    self.put(x, y, color);
                }
            }
        }
    }

    /// Fills `rect` with `color` modulated by `alpha` (0..=255).
    pub fn fill_rect_alpha(&mut self, rect: Rect, color: Color, alpha: u8) {
        self.fill_rect(rect, modulate(color, alpha));
    }

    pub fn stroke_rect(&mut self, rect: Rect, color: Color, width: i32) {
        if width <= 0 {
            return;
        }
        self.fill_rect(Rect::new(rect.left, rect.top, rect.right, rect.top + width), color);
        self.fill_rect(Rect::new(rect.left, rect.bottom - width, rect.right, rect.bottom), color);
        self.fill_rect(Rect::new(rect.left, rect.top + width, rect.left + width, rect.bottom - width), color);
        self.fill_rect(Rect::new(rect.right - width, rect.top + width, rect.right, rect.bottom - width), color);
    }

    pub fn fill_round_rect(&mut self, rect: Rect, radius: i32, color: Color) {
        let radius = radius.max(0).min(rect.width().min(rect.height()) / 2);
        if radius == 0 {
            self.fill_rect(rect, color);
            return;
        }
        let r2 = (radius as i64) * (radius as i64);
        for y in rect.top..rect.bottom {
            let dy_top = radius - (y - rect.top) - 1;
            let dy_bottom = radius - (rect.bottom - 1 - y) - 1;
            let dy = if dy_top > 0 { dy_top } else if dy_bottom > 0 { dy_bottom } else { 0 };
            let inset = if dy > 0 {
                let remain = r2 - (dy as i64) * (dy as i64);
                radius - (remain as f64).sqrt() as i32
            } else {
                0
            };
            self.fill_rect(Rect::new(rect.left + inset, y, rect.right - inset, y + 1), color);
        }
    }

    pub fn vertical_gradient(&mut self, rect: Rect, top: Color, bottom: Color) {
        let height = rect.height();
        if height <= 0 {
            return;
        }
        for i in 0..height {
            let t = if height > 1 { i as f64 / (height - 1) as f64 } else { 0.0 };
            let color = Color {
                r: lerp_u8(top.r, bottom.r, t),
                g: lerp_u8(top.g, bottom.g, t),
                b: lerp_u8(top.b, bottom.b, t),
                a: lerp_u8(top.a, bottom.a, t),
            };
            self.fill_rect(Rect::new(rect.left, rect.top + i, rect.right, rect.top + i + 1), color);
        }
    }

    /// Draws `bitmap` scaled into `dst` (bilinear), modulated by `alpha`.
    pub fn draw_bitmap(&mut self, bitmap: &Bitmap, dst: Rect, alpha: u8) {
        if bitmap.width == 0 || bitmap.height == 0 || dst.is_empty() || alpha == 0 {
            return;
        }
        let left = dst.left.max(0);
        let top = dst.top.max(0);
        let right = dst.right.min(self.width);
        let bottom = dst.bottom.min(self.height);
        if right <= left || bottom <= top {
            return;
        }
        let sx = bitmap.width as f64 / dst.width() as f64;
        let sy = bitmap.height as f64 / dst.height() as f64;
        for y in top..bottom {
            let v = (y - dst.top) as f64 * sy;
            for x in left..right {
                let u = (x - dst.left) as f64 * sx;
                let color = bitmap.sample_bilinear(u, v);
                self.put(x, y, modulate(color, alpha));
            }
        }
    }

    /// Draws a sub-rectangle of `bitmap` into `dst`, optionally tiled.
    pub fn draw_bitmap_from(
        &mut self,
        bitmap: &Bitmap,
        src: Rect,
        dst: Rect,
        alpha: u8,
        tile: bool,
    ) {
        if src.is_empty() || dst.is_empty() || alpha == 0 {
            return;
        }
        let sw = src.width();
        let sh = src.height();
        if sw <= 0 || sh <= 0 {
            return;
        }

        if !tile {
            let left = dst.left.max(0);
            let top = dst.top.max(0);
            let right = dst.right.min(self.width);
            let bottom = dst.bottom.min(self.height);
            if right <= left || bottom <= top {
                return;
            }
            let min_x = src.left.max(0) as u32;
            let min_y = src.top.max(0) as u32;
            let max_x = (src.right - 1).max(src.left).max(0) as u32;
            let max_y = (src.bottom - 1).max(src.top).max(0) as u32;
            let fx = dst.width() as f64 / sw as f64;
            let fy = dst.height() as f64 / sh as f64;
            for y in top..bottom {
                let sy = src.top as f64 + (y - dst.top) as f64 / fy;
                for x in left..right {
                    let sx = src.left as f64 + (x - dst.left) as f64 / fx;
                    let color = bitmap.sample_bilinear_clamped(sx, sy, min_x, min_y, max_x, max_y);
                    self.put(x, y, modulate(color, alpha));
                }
            }
            return;
        }

        // Tiled: draw the source cell at its natural size, repeating, clipped.
        let left = dst.left;
        let top = dst.top;
        let right = dst.right.min(self.width);
        let bottom = dst.bottom.min(self.height);
        let mut y = top;
        while y < bottom {
            let mut x = left;
            while x < right {
                let cell = Rect::new(x, y, (x + sw).min(right), (y + sh).min(bottom));
                let src_clip = Rect::new(
                    src.left,
                    src.top,
                    src.left + (cell.right - cell.left),
                    src.top + (cell.bottom - cell.top),
                );
                self.draw_bitmap_from(bitmap, src_clip, cell, alpha, false);
                x += sw;
            }
            y += sh;
        }
    }

    /// Classic 9-slice draw: corners keep their size, edges stretch, center
    /// stretches (or tiles). Margins are shrunk proportionally when the target
    /// is smaller than their sum, which the reference renderer also guards
    /// against (`max(width - left - right, 1)`).
    pub fn draw_bitmap_nine(
        &mut self,
        bitmap: &Bitmap,
        src: Rect,
        dst: Rect,
        margins: Margins,
        alpha: u8,
        tile: bool,
    ) {
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let (mut l, mut r) = (margins.left.max(0), margins.right.max(0));
        let (mut t, mut b) = (margins.top.max(0), margins.bottom.max(0));
        let sw = src.width();
        let sh = src.height();
        if l + r > sw {
            l = sw * l / (l + r).max(1);
            r = sw - l;
        }
        if t + b > sh {
            t = sh * t / (t + b).max(1);
            b = sh - t;
        }
        let dw = dst.width();
        let dh = dst.height();
        let (mut dl, mut dr) = (l, r);
        let (mut dt, mut db) = (t, b);
        if dl + dr > dw {
            let scale = dw as f64 / (dl + dr) as f64;
            dl = (dl as f64 * scale) as i32;
            dr = dw - dl;
        }
        if dt + db > dh {
            let scale = dh as f64 / (dt + db) as f64;
            dt = (dt as f64 * scale) as i32;
            db = dh - dt;
        }

        let xs_src = [src.left, src.left + l, src.right - r, src.right];
        let ys_src = [src.top, src.top + t, src.bottom - b, src.bottom];
        let xs_dst = [dst.left, dst.left + dl, dst.right - dr, dst.right];
        let ys_dst = [dst.top, dst.top + dt, dst.bottom - db, dst.bottom];

        for row in 0..3 {
            for col in 0..3 {
                let s = Rect::new(xs_src[col], ys_src[row], xs_src[col + 1], ys_src[row + 1]);
                let d = Rect::new(xs_dst[col], ys_dst[row], xs_dst[col + 1], ys_dst[row + 1]);
                if s.is_empty() || d.is_empty() {
                    continue;
                }
                let is_center = row == 1 && col == 1;
                self.draw_bitmap_from(bitmap, s, d, alpha, tile && is_center);
            }
        }
    }

    /// Decodes a style image and draws it; returns false when the data is not
    /// a usable PNG (the caller then falls back to a fill color).
    pub fn draw_png(&mut self, data: &[u8], dst: Rect, alpha: u8) -> bool {
        match decode_png(data) {
            Ok(bitmap) => {
                self.draw_bitmap(&bitmap, dst, alpha);
                true
            }
            Err(_) => false,
        }
    }

    pub fn to_bitmap(&self) -> Bitmap {
        Bitmap {
            width: self.width.max(0) as u32,
            height: self.height.max(0) as u32,
            pixels: self.pixels.clone(),
        }
    }
}

fn modulate(color: Color, alpha: u8) -> Color {
    if alpha == 255 {
        return color;
    }
    Color {
        a: ((color.a as u32 * alpha as u32) / 255) as u8,
        ..color
    }
}

fn lerp_u8(a: u8, b: u8, t: f64) -> u8 {
    (a as f64 + (b as f64 - a as f64) * t).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_and_blend() {
        let mut c = Canvas::new(4, 4, Color::BLACK);
        c.fill_rect(Rect::new(1, 1, 3, 3), Color::rgb(255, 0, 0));
        assert_eq!(c.get(1, 1), Color::rgb(255, 0, 0));
        assert_eq!(c.get(0, 0), Color::BLACK);
        c.fill_rect(Rect::new(1, 1, 2, 2), Color::rgba(0, 0, 0, 128));
        let blended = c.get(1, 1);
        assert!((blended.r as i32 - 127).abs() <= 1, "{blended:?}");
    }

    #[test]
    fn nine_slice_keeps_corners() {
        // 3x3 bitmap with distinct corners; target 9x9 should keep 1px corners.
        let mut bmp = Bitmap::new(3, 3, Color::BLACK);
        bmp.set(0, 0, Color::rgb(255, 0, 0));
        bmp.set(2, 2, Color::rgb(0, 255, 0));
        let mut c = Canvas::new(20, 20, Color::TRANSPARENT);
        c.draw_bitmap_nine(
            &bmp,
            Rect::new(0, 0, 3, 3),
            Rect::new(0, 0, 9, 9),
            Margins::new(1, 1, 1, 1),
            255,
            false,
        );
        assert_eq!(c.get(0, 0), Color::rgb(255, 0, 0));
        assert_eq!(c.get(8, 8), Color::rgb(0, 255, 0));
    }
}
