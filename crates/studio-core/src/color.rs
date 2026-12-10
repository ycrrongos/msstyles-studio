use std::fmt;

/// Straight (non-premultiplied) RGBA color.
///
/// `.msstyles` stores colors as `COLORREF` (0x00BBGGRR) and images as
/// premultiplied PNGs; the model always uses straight alpha and converts at the
/// codec boundary.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0, g: 0, b: 0, a: 0 };
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };
    pub const WHITE: Color = Color { r: 255, g: 255, b: 255, a: 255 };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    /// `COLORREF` is little-endian 0x00BBGGRR.
    pub fn from_colorref(value: i32) -> Self {
        let v = value as u32;
        Color {
            r: (v & 0xff) as u8,
            g: ((v >> 8) & 0xff) as u8,
            b: ((v >> 16) & 0xff) as u8,
            a: 255,
        }
    }

    pub fn to_colorref(self) -> i32 {
        (self.r as i32) | ((self.g as i32) << 8) | ((self.b as i32) << 16)
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Blend `src` over `dst` using straight alpha.
    pub fn over(src: Color, dst: Color) -> Color {
        if src.a == 255 {
            return src;
        }
        if src.a == 0 {
            return dst;
        }
        let sa = src.a as u32;
        let da = dst.a as u32;
        let out_a = sa + da * (255 - sa) / 255;
        if out_a == 0 {
            return Color::TRANSPARENT;
        }
        let blend = |s: u8, d: u8| -> u8 {
            let num = s as u32 * sa * 255 + d as u32 * da * (255 - sa);
            (num / (out_a * 255)) as u8
        };
        Color {
            r: blend(src.r, dst.r),
            g: blend(src.g, dst.g),
            b: blend(src.b, dst.b),
            a: out_a as u8,
        }
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// `MARGINS` as stored in the style (`uxtheme.h` order is left, right, top, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Margins {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl Margins {
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Margins { left, right, top, bottom }
    }

    pub fn is_zero(&self) -> bool {
        *self == Margins::default()
    }
}

/// A rectangle in window coordinates (left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Rect { left, top, right, bottom }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn inset(&self, margins: Margins) -> Rect {
        Rect {
            left: self.left + margins.left,
            top: self.top + margins.top,
            right: self.right - margins.right,
            bottom: self.bottom - margins.bottom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_roundtrip() {
        let c = Color::rgb(0x33, 0x99, 0xff);
        assert_eq!(c.to_colorref(), 0x00ff9933);
        assert_eq!(Color::from_colorref(0x00ff9933), c);
        assert_eq!(c.to_hex(), "#3399ff");
    }

    #[test]
    fn opaque_source_replaces_destination() {
        assert_eq!(Color::over(Color::rgb(1, 2, 3), Color::rgb(9, 9, 9)), Color::rgb(1, 2, 3));
    }

    #[test]
    fn half_transparent_white_over_black() {
        let out = Color::over(Color::rgba(255, 255, 255, 128), Color::BLACK);
        assert_eq!(out.a, 255);
        assert!((out.r as i32 - 128).abs() <= 1, "{out:?}");
    }
}
