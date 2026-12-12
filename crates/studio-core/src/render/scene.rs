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
    pub const COLOR: i32 = 204;
    pub const HIGHLIGHT: i32 = 1614;
    pub const BTNFACE: i32 = 1616;
    pub const IMAGEFILE: i32 = 3001;
    pub const IMAGEFILE1: i32 = 3002;
    pub const IMAGEFILE2: i32 = 3003;
    pub const IMAGEFILE3: i32 = 3004;
    pub const IMAGEFILE4: i32 = 3005;
    pub const IMAGEFILE5: i32 = 3006;
    pub const GLYPHIMAGEFILE: i32 = 3008;
    pub const GLYPHTYPE: i32 = 4012;
    pub const IMAGESELECTTYPE: i32 = 4013;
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
    pub const MENU: i32 = 1605;
    pub const WINDOW: i32 = 1606;
    pub const MENUTEXT: i32 = 1608;
    pub const WINDOWTEXT: i32 = 1609;
    pub const HIGHLIGHTTEXT: i32 = 1615;
    pub const BTNSHADOW: i32 = 1617;
    pub const GRAYTEXT: i32 = 1618;
    pub const BTNTEXT: i32 = 1619;
    pub const MENUHILIGHT: i32 = 1630;
    pub const TRANSPARENTCOLOR: i32 = 3809;
    pub const GLYPHTEXTCOLOR: i32 = 3819;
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
    pub window_rect: Option<Rect>,
    pub caption_rect: Option<Rect>,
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
            window_rect: None,
            caption_rect: None,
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
        self.draw_widget_override(style, class_name, part_id, state_id, rect, widget, None)
    }

    /// Like [`Scene::draw_widget`], with an explicit `SIZINGTYPE` override. The
    /// scrollbar track/thumb parts omit `SIZINGTYPE` in Aero, but Windows still
    /// stretches them; glyph-like parts keep their natural size.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_widget_override(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
        sizing_override: Option<i32>,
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
                if self.draw_image_fill(style, &resolved, state_id, rect, alpha, &mut used, sizing_override) {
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

    /// Draws a widget but does not register a hit region. Used for decorative
    /// sub-parts (tab edges, tab pane) that should not show up as clickable or
    /// hoverable elements in the inspector.
    pub fn paint_widget(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
    ) -> bool {
        let before = self.regions.len();
        let drawn = self.draw_widget_override(style, class_name, part_id, state_id, rect, None, None);
        if self.regions.len() > before {
            self.regions.pop();
        }
        drawn
    }
    /// Draws a part with colour-key transparency. Themes mark scrollbar arrow
    /// images as `TRANSPARENT` but leave `TRANSPARENTCOLOR` empty; Windows then
    /// keys the slice's corner colour, which removes the white boxes around the
    /// glyphs that would otherwise cover the track.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_part_keyed(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
    ) -> bool {
        if rect.is_empty() {
            return false;
        }
        let Some(class) = style.class_by_name(class_name) else {
            return false;
        };
        if !class.parts.contains_key(&part_id) {
            return false;
        }
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let Some(image_id) = resolved
            .get(&ids::IMAGEFILE)
            .and_then(|p| image_id_of(p))
            .or_else(|| resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)))
        else {
            return false;
        };
        if !self.image_cache.lock().unwrap().contains_key(&image_id) {
            let Some(data) = style.image(image_id) else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.lock().unwrap().insert(image_id, bitmap);
        }
        let key_color = match resolved.get(&ids::TRANSPARENTCOLOR).map(|p| &p.value) {
            Some(PropValue::Color(color)) => Some(*color),
            _ => None,
        };
        let alpha = int_of(resolved.get(&ids::ALPHALEVEL)).unwrap_or(255).clamp(0, 255) as u8;
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        {
            let cache = self.image_cache.lock().unwrap();
            let Some(bitmap) = cache.get(&image_id) else {
                return false;
            };
            let slice = if count > 1 {
                let index = if state_id > 0 { (state_id - 1).min(count - 1) } else { 0 };
                if vertical {
                    let height = (bitmap.height as i32 / count).max(1);
                    Rect::new(0, height * index, bitmap.width as i32, height * (index + 1))
                } else {
                    let width = (bitmap.width as i32 / count).max(1);
                    Rect::new(width * index, 0, width * (index + 1), bitmap.height as i32)
                }
            } else {
                Rect::new(0, 0, bitmap.width as i32, bitmap.height as i32)
            };
            let key = key_color.unwrap_or_else(|| {
                bitmap.get(slice.left.max(0) as u32, slice.top.max(0) as u32)
            });
            let source = Rect::new(slice.left, slice.top, slice.right, slice.bottom);
            if key.a == 0 {
                // Already transparent at the key pixel: do not strip opaque black pixels.
                self.canvas.draw_bitmap_from(bitmap, source, rect, alpha, false);
            } else {
                let mut keyed = bitmap.clone();
                for pixel in &mut keyed.pixels {
                    if pixel.a > 0
                        && pixel.r == key.r
                        && pixel.g == key.g
                        && pixel.b == key.b
                    {
                        pixel.a = 0;
                    }
                }
                self.canvas.draw_bitmap_from(&keyed, source, rect, alpha, false);
            }
        }
        if enum_of(resolved.get(&ids::GLYPHTYPE)) == Some(1) {
            let glyph_id = resolved
                .get(&ids::GLYPHIMAGEFILE)
                .and_then(|p| image_id_of(p))
                .filter(|&id| style.image(id).is_some())
                .or_else(|| {
                    if resolved.contains_key(&ids::IMAGEFILE) {
                        [ids::IMAGEFILE1, ids::IMAGEFILE2, ids::IMAGEFILE3]
                            .iter()
                            .find_map(|k| {
                                resolved
                                    .get(k)
                                    .and_then(|p| image_id_of(p))
                                    .filter(|&id| id != image_id && style.image(id).is_some())
                            })
                    } else {
                        None
                    }
                });
            if let Some(gid) = glyph_id {
                self.draw_glyph_bitmap(style, &resolved, gid, state_id, rect, alpha);
            }
        }
        self.push_region(style, class_name, part_id, state_id, rect, widget);
        true
    }
    /// Draws an atlas part as a nine-slice piece (no hit region). Used to compose
    /// the DWM window frame from `DWMWindow` TOP/LEFT/RIGHT/BOTTOM parts, which
    /// themes use for thicker borders and alpha-rounded corners.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_atlas_nine(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        margins: Margins,
    ) -> bool {
        if rect.is_empty() {
            return false;
        }
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let area = match resolved.get(&ids::ATLASRECT).map(|p| &p.value) {
            Some(PropValue::Rect(area)) => *area,
            _ => return false,
        };
        let atlas_id = match resolved.get(&ids::ATLASIMAGE).map(|p| &p.value) {
            Some(PropValue::DiskStream(id)) => *id,
            _ => match resolved.get(&ids::IMAGEATLAS).map(|p| &p.value) {
                Some(PropValue::DiskStream(id)) => *id,
                _ => return false,
            },
        };
        let cache_key = -atlas_id;
        if !self.image_cache.lock().unwrap().contains_key(&cache_key) {
            let Some(data) = style.stream(atlas_id) else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.lock().unwrap().insert(cache_key, bitmap);
        }
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let horizontal = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 1;
        let idx = (state_id - 1).clamp(0, count - 1);
        let src = if count > 1 {
            if horizontal {
                let sw = (area.width() / count).max(1);
                Rect::new(area.left + idx * sw, area.top, area.left + (idx + 1) * sw, area.bottom)
            } else {
                let sh = (area.height() / count).max(1);
                Rect::new(area.left, area.top + idx * sh, area.right, area.top + (idx + 1) * sh)
            }
        } else {
            area
        };
        let alpha = int_of(resolved.get(&ids::ALPHALEVEL)).unwrap_or(255).clamp(0, 255) as u8;
        {
            let cache = self.image_cache.lock().unwrap();
            let Some(bitmap) = cache.get(&cache_key) else {
                return false;
            };
            self.canvas
                .draw_bitmap_nine(bitmap, src, rect, margins, alpha, false);
        }
        true
    }
    /// Returns the maximum alpha value in an atlas part's state slice (0 means
    /// completely transparent, e.g. borderless Win10 LEFT/RIGHT/BOTTOMFRAME).
    pub fn atlas_slice_max_alpha(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
    ) -> Option<u8> {
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let area = match resolved.get(&ids::ATLASRECT).map(|p| &p.value) {
            Some(PropValue::Rect(area)) => *area,
            _ => return None,
        };
        let atlas_id = match resolved.get(&ids::ATLASIMAGE).map(|p| &p.value) {
            Some(PropValue::DiskStream(id)) => *id,
            _ => match resolved.get(&ids::IMAGEATLAS).map(|p| &p.value) {
                Some(PropValue::DiskStream(id)) => *id,
                _ => return None,
            },
        };
        let cache_key = -atlas_id;
        if !self.image_cache.lock().unwrap().contains_key(&cache_key) {
            let data = style.stream(atlas_id)?;
            let bitmap = decode_png(data).ok()?;
            self.image_cache.lock().unwrap().insert(cache_key, bitmap);
        }
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let horizontal = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 1;
        let idx = (state_id - 1).clamp(0, count - 1);
        let src = if count > 1 {
            if horizontal {
                let sw = (area.width() / count).max(1);
                Rect::new(area.left + idx * sw, area.top, area.left + (idx + 1) * sw, area.bottom)
            } else {
                let sh = (area.height() / count).max(1);
                Rect::new(area.left, area.top + idx * sh, area.right, area.top + (idx + 1) * sh)
            }
        } else {
            area
        };
        let cache = self.image_cache.lock().unwrap();
        let bitmap = cache.get(&cache_key)?;
        let mut max_a = 0u8;
        for y in src.top.max(0)..src.bottom.min(bitmap.height as i32) {
            for x in src.left.max(0)..src.right.min(bitmap.width as i32) {
                let a = bitmap.get(x as u32, y as u32).a;
                if a > max_a {
                    max_a = a;
                    if max_a == 255 {
                        return Some(255);
                    }
                }
            }
        }
        Some(max_a)
    }

    /// Draws a widget with an explicit `SIZINGTYPE` override and no hit region.
    pub fn paint_widget_sizing(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        sizing: Option<i32>,
    ) -> bool {
        let before = self.regions.len();
        let drawn = self.draw_widget_override(style, class_name, part_id, state_id, rect, None, sizing);
        if self.regions.len() > before {
            self.regions.pop();
        }
        drawn
    }
    /// Natural size of the image slice used by a part/state (before any
    /// stretching). Used to size tab edges and caption buttons from the theme
    /// instead of hard-coded pixel values.
    pub fn image_slice_size(
        &self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
    ) -> Option<(i32, i32)> {
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let image_id = resolved
            .get(&ids::IMAGEFILE)
            .and_then(|p| image_id_of(p))
            .or_else(|| resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)))?;
        if !self.image_cache.lock().unwrap().contains_key(&image_id) {
            let data = style.image(image_id)?;
            let bitmap = decode_png(data).ok()?;
            self.image_cache.lock().unwrap().insert(image_id, bitmap);
        }
        let cache = self.image_cache.lock().unwrap();
        let bitmap = cache.get(&image_id)?;
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        let (width, height) = if count > 1 {
            if vertical {
                (bitmap.width as i32, bitmap.height as i32 / count)
            } else {
                (bitmap.width as i32 / count, bitmap.height as i32)
            }
        } else {
            (bitmap.width as i32, bitmap.height as i32)
        };
        (width > 0 && height > 0).then_some((width, height))
    }

    /// Contrast of the centre of a part's image slice. Borders are ignored, so
    /// a flat button background with a dark 1 px border still counts as "no
    /// glyph" and the renderer can draw a built-in chevron.
    pub fn image_slice_center_contrast(
        &self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
    ) -> Option<u8> {
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let image_id = resolved
            .get(&ids::IMAGEFILE)
            .and_then(|p| image_id_of(p))
            .or_else(|| resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)))?;
        if !self.image_cache.lock().unwrap().contains_key(&image_id) {
            let data = style.image(image_id)?;
            let bitmap = decode_png(data).ok()?;
            self.image_cache.lock().unwrap().insert(image_id, bitmap);
        }
        let cache = self.image_cache.lock().unwrap();
        let bitmap = cache.get(&image_id)?;
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        let (x0, y0, width, height) = if count > 1 {
            let index = if state_id > 0 { (state_id - 1).min(count - 1) } else { 0 };
            if vertical {
                let slice = bitmap.height as i32 / count;
                (0, slice * index, bitmap.width as i32, slice)
            } else {
                let slice = bitmap.width as i32 / count;
                (slice * index, 0, slice, bitmap.height as i32)
            }
        } else {
            (0, 0, bitmap.width as i32, bitmap.height as i32)
        };
        let inset_x = (width / 5).max(2);
        let inset_y = (height / 5).max(2);
        let mut min = 255u8;
        let mut max = 0u8;
        let mut seen = false;
        for y in y0 + inset_y..y0 + height - inset_y {
            for x in x0 + inset_x..x0 + width - inset_x {
                if x < 0 || y < 0 || x >= bitmap.width as i32 || y >= bitmap.height as i32 {
                    continue;
                }
                let pixel = bitmap.pixels[(y as u32 * bitmap.width + x as u32) as usize];
                if pixel.a < 8 {
                    continue;
                }
                let luminance =
                    ((pixel.r as u32 * 30 + pixel.g as u32 * 59 + pixel.b as u32 * 11) / 100) as u8;
                min = min.min(luminance);
                max = max.max(luminance);
                seen = true;
            }
        }
        seen.then_some(max.saturating_sub(min))
    }
    /// Draws a part with `SIZINGTYPE == TILE` (2) by repeating its state slice
    /// along the track axis while respecting `SIZINGMARGINS`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_image_tiled(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
        widget: Option<Widget>,
        horizontal: bool,
    ) -> bool {
        if rect.is_empty() {
            return false;
        }
        let Some(class) = style.class_by_name(class_name) else {
            return false;
        };
        if !class.parts.contains_key(&part_id) {
            return false;
        }
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        if enum_of(resolved.get(&ids::BGTYPE)).unwrap_or(2) != 0 {
            return false;
        }
        let Some(image_id) = resolved
            .get(&ids::IMAGEFILE)
            .and_then(|p| image_id_of(p))
            .or_else(|| resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)))
        else {
            return false;
        };
        if !self.image_cache.lock().unwrap().contains_key(&image_id) {
            let Some(data) = style.image(image_id) else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.lock().unwrap().insert(image_id, bitmap);
        }
        let alpha = int_of(resolved.get(&ids::ALPHALEVEL)).unwrap_or(255).clamp(0, 255) as u8;
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical_layout = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        let margins = margins_of(resolved.get(&ids::SIZINGMARGINS)).unwrap_or_default();

        {
            let cache = self.image_cache.lock().unwrap();
            let Some(bitmap) = cache.get(&image_id) else {
                return false;
            };
            let slice = if count > 1 {
                let index = if state_id > 0 { (state_id - 1).min(count - 1) } else { 0 };
                if vertical_layout {
                    let height = (bitmap.height as i32 / count).max(1);
                    Rect::new(0, height * index, bitmap.width as i32, height * (index + 1))
                } else {
                    let width = (bitmap.width as i32 / count).max(1);
                    Rect::new(width * index, 0, width * (index + 1), bitmap.height as i32)
                }
            } else {
                Rect::new(0, 0, bitmap.width as i32, bitmap.height as i32)
            };
            let area = slice;
            if horizontal {
                let tile_w = area.width().max(1);
                if tile_w <= 1 {
                    self.canvas
                        .draw_bitmap_nine(bitmap, slice, rect, margins, alpha, false);
                } else {
                    let mut x = rect.left;
                    while x < rect.right {
                        let width = (rect.right - x).min(tile_w);
                        let source_width = (area.width() * width / tile_w).max(1);
                        let src = Rect::new(area.left, area.top, area.left + source_width, area.bottom);
                        let dst = Rect::new(x, rect.top, x + width, rect.bottom);
                        self.canvas.draw_bitmap_from(bitmap, src, dst, alpha, false);
                        x += width;
                    }
                }
            } else {
                let tile_h = area.height().max(1);
                if tile_h <= 1 {
                    self.canvas
                        .draw_bitmap_nine(bitmap, slice, rect, margins, alpha, false);
                } else {
                    let mut y = rect.top;
                    while y < rect.bottom {
                        let height = (rect.bottom - y).min(tile_h);
                        let source_height = (area.height() * height / tile_h).max(1);
                        let src = Rect::new(area.left, area.top, area.right, area.top + source_height);
                        let dst = Rect::new(rect.left, y, rect.right, y + height);
                        self.canvas.draw_bitmap_from(bitmap, src, dst, alpha, false);
                        y += height;
                    }
                }
            }
        }
        self.push_region(style, class_name, part_id, state_id, rect, widget);
        true
    }
    /// Luminance statistics of the image slice used by a part/state. Used to
    /// tell whether a themed arrow image actually contains a glyph (MaoyuNing)
    /// or is a flat background that relies on a built-in Windows glyph (Aero).
    pub fn image_slice_stats(
        &self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
    ) -> Option<(u8, u8, u8)> {
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let image_id = resolved
            .get(&ids::IMAGEFILE)
            .and_then(|p| image_id_of(p))
            .or_else(|| resolved.get(&ids::IMAGEFILE1).and_then(|p| image_id_of(p)))?;
        if !self.image_cache.lock().unwrap().contains_key(&image_id) {
            let data = style.image(image_id)?;
            let bitmap = decode_png(data).ok()?;
            self.image_cache.lock().unwrap().insert(image_id, bitmap);
        }
        let cache = self.image_cache.lock().unwrap();
        let bitmap = cache.get(&image_id)?;
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        let (x0, y0, width, height) = if count > 1 {
            let index = if state_id > 0 { (state_id - 1).min(count - 1) } else { 0 };
            if vertical {
                let slice = bitmap.height as i32 / count;
                (0, slice * index, bitmap.width as i32, slice)
            } else {
                let slice = bitmap.width as i32 / count;
                (slice * index, 0, slice, bitmap.height as i32)
            }
        } else {
            (0, 0, bitmap.width as i32, bitmap.height as i32)
        };
        let mut min = 255u8;
        let mut max = 0u8;
        let mut sum = 0u64;
        let mut count = 0u64;
        for y in y0..y0 + height {
            for x in x0..x0 + width {
                if x < 0 || y < 0 || x >= bitmap.width as i32 || y >= bitmap.height as i32 {
                    continue;
                }
                let pixel = bitmap.pixels[(y as u32 * bitmap.width + x as u32) as usize];
                if pixel.a < 8 {
                    continue;
                }
                let luminance =
                    ((pixel.r as u32 * 30 + pixel.g as u32 * 59 + pixel.b as u32 * 11) / 100) as u8;
                min = min.min(luminance);
                max = max.max(luminance);
                sum += luminance as u64;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        Some((min, max, (sum / count) as u8))
    }
    fn draw_image_fill(
        &mut self,
        style: &VisualStyle,
        resolved: &BTreeMap<i32, &StyleProperty>,
        state_id: i32,
        rect: Rect,
        alpha: u8,
        used: &mut Vec<i32>,
        sizing_override: Option<i32>,
    ) -> bool {
        // Vista+/Win10 DWM parts live in a shared atlas: the part carries
        // ATLASRECT (where it sits) and IMAGEATLAS (which STREAM). Everything
        // else uses a standalone IMAGE resource.
        let atlas_rect = rect_of(resolved.get(&ids::ATLASRECT));
        let atlas_id = stream_of(resolved.get(&ids::ATLASIMAGE))
            .or_else(|| stream_of(resolved.get(&ids::IMAGEATLAS)));
        let image_id = resolve_existing_image_id(style, resolved);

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

        let margins = margins_of(resolved.get(&ids::SIZINGMARGINS)).unwrap_or_default();
        // Missing SIZINGTYPE + nine-slice margins means "stretch" in Windows.
        let fallback_dpi_glyph = cache_key >= 0
            && !resolved.contains_key(&ids::IMAGEFILE)
            && enum_of(resolved.get(&ids::GLYPHTYPE)) == Some(1);
        let sizing_type = if fallback_dpi_glyph {
            0
        } else {
            sizing_override
                .or_else(|| enum_of(resolved.get(&ids::SIZINGTYPE)))
                .unwrap_or_else(|| if margins.is_zero() { 0 } else { 1 })
        };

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
        drop(cache);

        // If the part declares an IMAGEGLYPH overlay (e.g. Combobox.DROPDOWNBUTTONRIGHT
        // has IMAGEFILE for the button background + IMAGEFILE1..7 for the DPI chevron),
        // draw the glyph centered at TRUESIZE on top of the background.
        if cache_key >= 0 && enum_of(resolved.get(&ids::GLYPHTYPE)) == Some(1) {
            let glyph_id = resolved
                .get(&ids::GLYPHIMAGEFILE)
                .and_then(|p| image_id_of(p))
                .filter(|&id| style.image(id).is_some())
                .or_else(|| {
                    if resolved.contains_key(&ids::IMAGEFILE) {
                        [ids::IMAGEFILE1, ids::IMAGEFILE2, ids::IMAGEFILE3]
                            .iter()
                            .find_map(|k| resolved.get(k).and_then(|p| image_id_of(p)).filter(|&id| id != cache_key && style.image(id).is_some()))
                    } else {
                        None
                    }
                });
            if let Some(gid) = glyph_id {
                self.draw_glyph_bitmap(style, resolved, gid, state_id, rect, alpha);
                used.push(ids::GLYPHIMAGEFILE);
            }
        }
        true
    }

    /// Draws only the glyph image (GLYPHIMAGEFILE or DPI IMAGEFILE1) of a part
    /// centered at natural TRUESIZE, without painting its background IMAGEFILE.
    pub fn draw_glyph_only(
        &mut self,
        style: &VisualStyle,
        class_name: &str,
        part_id: i32,
        state_id: i32,
        rect: Rect,
    ) -> bool {
        let resolved = style.effective_prop_map(class_name, part_id, state_id);
        let alpha = int_of(resolved.get(&ids::ALPHALEVEL)).unwrap_or(255).clamp(0, 255) as u8;
        let glyph_id = resolved
            .get(&ids::GLYPHIMAGEFILE)
            .and_then(|p| image_id_of(p))
            .filter(|&id| style.image(id).is_some())
            .or_else(|| {
                [ids::IMAGEFILE1, ids::IMAGEFILE2, ids::IMAGEFILE3]
                    .iter()
                    .find_map(|k| resolved.get(k).and_then(|p| image_id_of(p)).filter(|&id| style.image(id).is_some()))
            });
        let Some(gid) = glyph_id else {
            return false;
        };
        self.draw_glyph_bitmap(style, &resolved, gid, state_id, rect, alpha)
    }

    fn draw_glyph_bitmap(
        &mut self,
        style: &VisualStyle,
        resolved: &BTreeMap<i32, &StyleProperty>,
        glyph_id: i32,
        state_id: i32,
        rect: Rect,
        alpha: u8,
    ) -> bool {
        if !self.image_cache.lock().unwrap().contains_key(&glyph_id) {
            let Some(data) = style.image(glyph_id) else {
                return false;
            };
            let Ok(bitmap) = decode_png(data) else {
                return false;
            };
            self.image_cache.lock().unwrap().insert(glyph_id, bitmap);
        }
        let cache = self.image_cache.lock().unwrap();
        let Some(bitmap) = cache.get(&glyph_id) else {
            return false;
        };
        let count = int_of(resolved.get(&ids::IMAGECOUNT)).unwrap_or(1).max(1);
        let vertical = enum_of(resolved.get(&ids::IMAGELAYOUT)).unwrap_or(0) == 0;
        let src = if count > 1 {
            let index = if state_id > 0 { (state_id - 1).min(count - 1) } else { 0 };
            if vertical {
                let slice = (bitmap.height as i32 / count).max(1);
                Rect::new(0, slice * index, bitmap.width as i32, slice * (index + 1))
            } else {
                let slice = (bitmap.width as i32 / count).max(1);
                Rect::new(slice * index, 0, slice * (index + 1), bitmap.height as i32)
            }
        } else {
            Rect::new(0, 0, bitmap.width as i32, bitmap.height as i32)
        };
        let dst = Rect::new(
            rect.left + (rect.width() - src.width()) / 2,
            rect.top + (rect.height() - src.height()) / 2,
            rect.left + (rect.width() - src.width()) / 2 + src.width(),
            rect.top + (rect.height() - src.height()) / 2 + src.height(),
        );
        self.canvas.draw_bitmap_from(bitmap, src, dst, alpha, false);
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

fn resolve_existing_image_id(
    style: &VisualStyle,
    resolved: &BTreeMap<i32, &StyleProperty>,
) -> Option<i32> {
    for key in [
        ids::IMAGEFILE,
        ids::IMAGEFILE1,
        ids::IMAGEFILE2,
        ids::IMAGEFILE3,
        ids::IMAGEFILE4,
        ids::IMAGEFILE5,
    ] {
        if let Some(id) = resolved.get(&key).and_then(|p| image_id_of(p)) {
            if style.image(id).is_some() {
                return Some(id);
            }
        }
    }
    None
}
