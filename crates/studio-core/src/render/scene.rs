//! Preview scene: a canvas plus the hit regions and text items produced while
//! drawing it.

use std::collections::BTreeMap;
use std::collections::HashMap;

use crate::color::{Color, Margins, Rect};
use crate::render::canvas::Canvas;
use crate::render::image::{decode_png, Bitmap};
use crate::tables::Tables;
use crate::vista::propstream::{PropValue, StyleProperty};
use crate::vista::VisualStyle;

/// Identifiers used by the P0 renderer (values from `VisualStyleDefinitions.cs`).
pub mod ids {
    pub const IMAGEFILE: i32 = 3001;
    pub const IMAGEFILE1: i32 = 3002;
    pub const SIZINGMARGINS: i32 = 3601;
    pub const CONTENTMARGINS: i32 = 3602;
    pub const BORDERCOLOR: i32 = 3801;
    pub const FILLCOLOR: i32 = 3802;
    pub const TEXTCOLOR: i32 = 3803;
    pub const BGTYPE: i32 = 4001;
    pub const SIZINGTYPE: i32 = 4004;
    pub const IMAGELAYOUT: i32 = 4011;
    pub const IMAGECOUNT: i32 = 2401;
    pub const ALPHALEVEL: i32 = 2402;
    pub const BORDERSIZE: i32 = 2403;
    pub const ROUNDCORNERWIDTH: i32 = 2404;
    pub const ROUNDCORNERHEIGHT: i32 = 2405;
    pub const TRANSPARENT: i32 = 2201;
    pub const BORDERONLY: i32 = 2203;
    pub const FONT: i32 = 210;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A clickable/hoverable rectangle produced while drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub rect: Rect,
    pub class: String,
    pub part: i32,
    pub part_name: String,
    pub state: i32,
    pub state_name: String,
    /// Property name ids that contributed pixels to this region.
    pub props: Vec<i32>,
}

/// Text the frontend draws on top of the canvas (the core has no font stack).
#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    pub rect: Rect,
    pub text: String,
    pub color: Color,
    pub size: i32,
    pub bold: bool,
    pub align: Align,
    /// Region this text belongs to, if any (so hovering text highlights the part).
    pub class: Option<String>,
    pub part: Option<i32>,
    pub state: Option<i32>,
}

#[derive(Debug)]
pub struct Scene {
    pub canvas: Canvas,
    pub regions: Vec<Region>,
    pub texts: Vec<TextItem>,
    image_cache: HashMap<i32, Bitmap>,
}

impl Scene {
    pub fn new(width: i32, height: i32, background: Color) -> Scene {
        Scene {
            canvas: Canvas::new(width, height, background),
            regions: Vec::new(),
            texts: Vec::new(),
            image_cache: HashMap::new(),
        }
    }

    /// Region under a point, last drawn first (topmost wins).
    pub fn region_at(&self, x: i32, y: i32) -> Option<&Region> {
        self.regions.iter().rev().find(|r| {
            x >= r.rect.left && x < r.rect.right && y >= r.rect.top && y < r.rect.bottom
        })
    }

    /// Resolves a part/state by names, so scenes read like the MSDN reference
    /// instead of magic numbers.
    pub fn draw_named(
        &mut self,
        style: &VisualStyle,
        class: &str,
        part_name: &str,
        state_name: &str,
        rect: Rect,
    ) -> bool {
        let Some(cls) = style.class_by_name(class) else {
            return false;
        };
        let Some(part) = cls.parts.values().find(|p| p.name == part_name) else {
            return false;
        };
        let state_id = part
            .states
            .values()
            .find(|s| s.name == state_name)
            .map(|s| s.id)
            .unwrap_or(0);
        self.draw_part(style, class, part.id, state_id, rect)
    }

    /// Draws one part/state into `rect` and records a hit region.
    pub fn draw_part(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
    ) -> bool {
        let Some(class) = style.class_by_name(class_name) else {
            return false;
        };
        let Some(part) = class.parts.get(&part_id) else {
            return false;
        };
        let state = part.states.get(&state_id).or_else(|| part.states.get(&0));

        let mut resolved: BTreeMap<i32, &StyleProperty> = BTreeMap::new();
        // Lowest priority first: class-wide part 0/state 0, then part state 0,
        // then the requested state.
        if let Some(common) = class.parts.get(&0).and_then(|p| p.states.get(&0)) {
            for index in &common.properties {
                let prop = &style.properties[*index];
                resolved.insert(prop.header.name_id, prop);
            }
        }
        if let Some(part_common) = part.states.get(&0) {
            for index in &part_common.properties {
                let prop = &style.properties[*index];
                resolved.insert(prop.header.name_id, prop);
            }
        }
        if let Some(state) = state {
            for index in &state.properties {
                let prop = &style.properties[*index];
                resolved.insert(prop.header.name_id, prop);
            }
        }

        let mut used = Vec::new();
        let bg_type = enum_of(resolved.get(&ids::BGTYPE)).unwrap_or(2);
        let alpha = int_of(resolved.get(&ids::ALPHALEVEL)).unwrap_or(255).clamp(0, 255) as u8;

        match bg_type {
            0 => {
                // Image fill.
                if self.draw_image_fill(style, &resolved, state_id, rect, alpha, &mut used) {
                    // drawn
                } else if let Some(color) = color_of(resolved.get(&ids::FILLCOLOR)) {
                    self.canvas.fill_rect_alpha(rect, color, alpha);
                    used.push(ids::FILLCOLOR);
                }
            }
            1 => {
                // Border fill.
                let fill = color_of(resolved.get(&ids::FILLCOLOR)).unwrap_or(Color::WHITE);
                let border = color_of(resolved.get(&ids::BORDERCOLOR)).unwrap_or(Color::BLACK);
                let border_size = int_of(resolved.get(&ids::BORDERSIZE)).unwrap_or(1).max(0);
                let radius = int_of(resolved.get(&ids::ROUNDCORNERWIDTH))
                    .unwrap_or(0)
                    .max(int_of(resolved.get(&ids::ROUNDCORNERHEIGHT)).unwrap_or(0));
                let border_only = bool_of(resolved.get(&ids::BORDERONLY)).unwrap_or(false);

                if !border_only {
                    if radius > 0 {
                        self.canvas.fill_round_rect(rect, radius, modulate(fill, alpha));
                    } else {
                        self.canvas.fill_rect_alpha(rect, fill, alpha);
                    }
                    used.push(ids::FILLCOLOR);
                }
                if border_size > 0 {
                    self.canvas
                        .stroke_rect(rect, modulate(border, alpha), border_size);
                    used.push(ids::BORDERCOLOR);
                    used.push(ids::BORDERSIZE);
                }
            }
            _ => {
                // NONE: nothing to draw, but the element still exists (and is
                // still selectable in the parts tree).
            }
        }

        used.sort_unstable();
        used.dedup();
        self.regions.push(Region {
            rect,
            class: class_name.to_string(),
            part: part_id,
            part_name: part.name.clone(),
            state: state_id,
            state_name: state.map(|s| s.name.clone()).unwrap_or_else(|| format!("State {state_id}")),
            props: used,
        });
        true
    }

    fn draw_image_fill(
        &mut self,
        style: &VisualStyle,
        resolved: &BTreeMap<i32, &StyleProperty>,
        state_id: i32,
        rect: Rect,
        alpha: u8,
        used: &mut Vec<i32>,
    ) -> bool {
        let image_id = match resolved.get(&ids::IMAGEFILE) {
            Some(p) => image_id_of(p),
            None => resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)),
        };
        let Some(image_id) = image_id else {
            return false;
        };
        used.push(ids::IMAGEFILE);

        if !self.image_cache.contains_key(&image_id) {
            let Some(data) = style.image(image_id) else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.insert(image_id, bitmap);
        }
        let bitmap = &self.image_cache[&image_id];

        let image_count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let layout_vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;

        let mut src = Rect::new(0, 0, bitmap.width as i32, bitmap.height as i32);
        if image_count > 1 {
            if layout_vertical {
                let slice = bitmap.height as i32 / image_count;
                let index = if state_id > 0 { (state_id - 1).min(image_count - 1) } else { 0 };
                src = Rect::new(0, slice * index, bitmap.width as i32, slice * (index + 1));
            } else {
                let slice = bitmap.width as i32 / image_count;
                let index = if state_id > 0 { (state_id - 1).min(image_count - 1) } else { 0 };
                src = Rect::new(slice * index, 0, slice * (index + 1), bitmap.height as i32);
            }
        }

        let sizing_type = enum_of(resolved.get(&ids::SIZINGTYPE)).unwrap_or(0);
        let margins = margins_of(resolved.get(&ids::SIZINGMARGINS)).unwrap_or_default();

        match sizing_type {
            0 => {
                // TRUESIZE: center the source slice without scaling.
                let dst = Rect::new(
                    rect.left + (rect.width() - src.width()) / 2,
                    rect.top + (rect.height() - src.height()) / 2,
                    rect.left + (rect.width() - src.width()) / 2 + src.width(),
                    rect.top + (rect.height() - src.height()) / 2 + src.height(),
                );
                self.canvas.draw_bitmap_from(bitmap, src, dst, alpha, false);
            }
            2 => {
                self.canvas.draw_bitmap_nine(bitmap, src, rect, margins, alpha, true);
            }
            _ => {
                if margins.is_zero() {
                    self.canvas.draw_bitmap_from(bitmap, src, rect, alpha, false);
                } else {
                    self.canvas.draw_bitmap_nine(bitmap, src, rect, margins, alpha, false);
                }
            }
        }
        true
    }

    pub fn push_text(&mut self, text: TextItem) {
        self.texts.push(text);
    }

    /// Convenience: a label bound to a region.
    pub fn label_for_region(&mut self, region: &Region, text: impl Into<String>, color: Color, size: i32) {
        self.texts.push(TextItem {
            rect: Rect::new(region.rect.left + 6, region.rect.top + 4, region.rect.right - 6, region.rect.bottom - 4),
            text: text.into(),
            color,
            size,
            bold: false,
            align: Align::Left,
            class: Some(region.class.clone()),
            part: Some(region.part),
            state: Some(region.state),
        });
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

fn enum_of(prop: Option<&&StyleProperty>) -> Option<i32> {
    match prop?.value {
        PropValue::Enum(v) => Some(v),
        _ => None,
    }
}

fn int_of(prop: Option<&&StyleProperty>) -> Option<i32> {
    match prop?.value {
        PropValue::Int(v) => Some(v),
        _ => None,
    }
}

fn bool_of(prop: Option<&&StyleProperty>) -> Option<bool> {
    match prop?.value {
        PropValue::Bool(v) => Some(v),
        _ => None,
    }
}

fn color_of(prop: Option<&&StyleProperty>) -> Option<Color> {
    match prop?.value {
        PropValue::Color(c) => Some(c),
        _ => None,
    }
}

fn margins_of(prop: Option<&&StyleProperty>) -> Option<Margins> {
    match prop?.value {
        PropValue::Margins(m) => Some(m),
        _ => None,
    }
}

fn image_id_of(prop: &StyleProperty) -> Option<i32> {
    match prop.value {
        PropValue::Image(id) => Some(id),
        _ => None,
    }
}

/// Human-readable description of a region for tooltips and the CLI.
pub fn describe_region(region: &Region, tables: &Tables) -> String {
    let state = if region.state_name.is_empty() {
        format!("state {}", region.state)
    } else {
        region.state_name.clone()
    };
    let _ = tables;
    format!("{}.{} ({})", region.class, region.part_name, state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_hit_test_prefers_topmost() {
        let mut scene = Scene::new(100, 100, Color::BLACK);
        scene.regions.push(Region {
            rect: Rect::new(0, 0, 50, 50),
            class: "A".into(),
            part: 1,
            part_name: "P".into(),
            state: 0,
            state_name: "S".into(),
            props: vec![],
        });
        scene.regions.push(Region {
            rect: Rect::new(10, 10, 20, 20),
            class: "B".into(),
            part: 2,
            part_name: "P".into(),
            state: 0,
            state_name: "S".into(),
            props: vec![],
        });
        assert_eq!(scene.region_at(15, 15).unwrap().class, "B");
        assert_eq!(scene.region_at(30, 30).unwrap().class, "A");
        assert!(scene.region_at(80, 80).is_none());
    }
}
