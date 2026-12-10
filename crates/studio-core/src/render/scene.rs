//! Preview scene: a canvas plus the hit regions and text items produced while
//! drawing it.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::color::{Color, Margins, Rect};
use crate::render::canvas::Canvas;
use crate::render::image::{decode_png, Bitmap};
use crate::render::ui::Widget;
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
    /// `ATLASRECT` (8002): the part's rectangle inside the atlas image.
    pub const ATLASRECT: i32 = 8002;
    /// `ATLASIMAGE` / `IMAGEATLAS` (8000 / 213): id of the STREAM atlas.
    pub const ATLASIMAGE: i32 = 8000;
    pub const IMAGEATLAS: i32 = 213;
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
    /// Set when the region behaves like a Win32 control.
    pub widget: Option<Widget>,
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

/// Decoded style images, shared across re-renders of the same session.
pub type ImageCache = Arc<Mutex<HashMap<i32, Bitmap>>>;

#[derive(Debug)]
pub struct Scene {
    pub canvas: Canvas,
    pub regions: Vec<Region>,
    pub texts: Vec<TextItem>,
    image_cache: ImageCache,
}

impl Scene {
    pub fn new(width: i32, height: i32, background: Color) -> Scene {
        Self::with_cache(width, height, background, Arc::new(Mutex::new(HashMap::new())))
    }

    pub fn with_cache(width: i32, height: i32, background: Color, image_cache: ImageCache) -> Scene {
        Scene {
            canvas: Canvas::new(width, height, background),
            regions: Vec::new(),
            texts: Vec::new(),
            image_cache,
        }
    }

    /// Region under a point, last drawn first (topmost wins).
    pub fn region_at(&self, x: i32, y: i32) -> Option<&Region> {
        self.regions.iter().rev().find(|r| {
            x >= r.rect.left && x < r.rect.right && y >= r.rect.top && y < r.rect.bottom
        })
    }

    pub fn region_at_cloned(&self, x: i32, y: i32) -> Option<Region> {
        self.region_at(x, y).cloned()
    }

    /// Registers a hit region without painting the themed part. Used for
    /// controls whose themed part is a flat colour strip (list items, where
    /// Windows only uses the image as a selection colour).
    pub fn push_region(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        let Some(class) = style.class_by_name(class_name) else {
            return false;
        };
        let Some(part) = class.parts.get(&part_id) else {
            return false;
        };
        let state = part.states.get(&state_id).or_else(|| part.states.get(&0));
        self.regions.push(Region {
            rect,
            class: class_name.to_string(),
            part: part_id,
            part_name: part.name.clone(),
            state: state_id,
            state_name: state.map(|s| s.name.clone()).unwrap_or_else(|| format!("State {state_id}")),
            props: Vec::new(),
            widget,
        });
        true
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
        self.draw_widget(style, class, part.id, state_id, rect, None)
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
        self.draw_widget(style, class_name, part_id, state_id, rect, None)
    }

    /// Like [`Scene::draw_part`], and attaches a widget action to the region so
    /// the UI can forward clicks to [`crate::render::ui::UiState`].
    #[allow(clippy::too_many_arguments)]
    pub fn draw_widget(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        let Some(class) = style.class_by_name(class_name) else {
            return false;
        };
        let Some(part) = class.parts.get(&part_id) else {
            return false;
        };
        let state = part.states.get(&state_id).or_else(|| part.states.get(&0));
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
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
            widget,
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
        // Vista+/Win10 DWM parts live in a shared atlas: the part carries
        // ATLASRECT (where it sits) and IMAGEATLAS (which STREAM). Everything
        // else uses a standalone IMAGE resource.
        let atlas_rect = rect_of(resolved.get(&ids::ATLASRECT));
        let atlas_id = stream_of(resolved.get(&ids::ATLASIMAGE))
            .or_else(|| stream_of(resolved.get(&ids::IMAGEATLAS)));
        let image_id = match resolved.get(&ids::IMAGEFILE) {
            Some(p) => image_id_of(p),
            None => resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)),
        };

        let (cache_key, source) = match (atlas_rect, atlas_id) {
            (Some(area), Some(atlas)) => {
                used.push(ids::ATLASRECT);
                used.push(ids::IMAGEATLAS);
                // Stream bitmaps are cached under a negative key so they cannot
                // collide with IMAGE resource ids.
                (-atlas, area)
            }
            _ => {
                let Some(image_id) = image_id else {
                    return false;
                };
                used.push(ids::IMAGEFILE);
                (image_id, Rect::new(0, 0, 0, 0))
            }
        };

        if !self.image_cache.lock().unwrap().contains_key(&cache_key) {
            let data = if cache_key >= 0 {
                style.image(cache_key)
            } else {
                style.stream(-cache_key)
            };
            let Some(data) = data else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.lock().unwrap().insert(cache_key, bitmap);
        }
        let cache = self.image_cache.lock().unwrap();
        let Some(bitmap) = cache.get(&cache_key) else {
            return false;
        };

        let image_count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let layout_vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;

        // `source` is the atlas rectangle, or the whole image for IMAGEFILE.
        let mut area = if source.is_empty() {
            Rect::new(0, 0, bitmap.width as i32, bitmap.height as i32)
        } else {
            source
        };
        // Slice multi-state strips inside the area.
        if image_count > 1 {
            let index = if state_id > 0 { (state_id - 1).min(image_count - 1) } else { 0 };
            if layout_vertical {
                let slice = area.height() / image_count;
                area = Rect::new(area.left, area.top + slice * index, area.right, area.top + slice * (index + 1));
            } else {
                let slice = area.width() / image_count;
                area = Rect::new(area.left + slice * index, area.top, area.left + slice * (index + 1), area.bottom);
            }
        }
        let src = area;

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

fn stream_of(prop: Option<&&StyleProperty>) -> Option<i32> {
    match prop?.value {
        PropValue::DiskStream(id) => Some(id),
        _ => None,
    }
}

fn rect_of(prop: Option<&&StyleProperty>) -> Option<Rect> {
    match prop?.value {
        PropValue::Rect(rect) => Some(rect),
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
            widget: None,
        });
        scene.regions.push(Region {
            rect: Rect::new(10, 10, 20, 20),
            class: "B".into(),
            part: 2,
            part_name: "P".into(),
            state: 0,
            state_name: "S".into(),
            props: vec![],
            widget: None,
        });
        assert_eq!(scene.region_at(15, 15).unwrap().class, "B");
        assert_eq!(scene.region_at(30, 30).unwrap().class, "A");
        assert!(scene.region_at(80, 80).is_none());
    }
}
