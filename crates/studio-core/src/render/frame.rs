//! Modern (DWM) frame metrics: presets for Windows 8/10/11 and an automatic
//! mode that reads authentic Win32/DWM metrics directly from the theme.
//!
//! Reads `CAPTIONBARHEIGHT` (1205), `PADDEDBORDERWIDTH` (1207),
//! `SIZINGBORDERWIDTH` (1201), and each `DWMWindow` caption button's
//! `ATLASRECT` / `IMAGECOUNT` / `IMAGELAYOUT` / `CONTENTMARGINS` without
//! theme-specific width overrides.

use crate::color::Margins;
use crate::platform::Platform;
use crate::vista::propstream::PropValue;
use crate::vista::VisualStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModernPreset {
    Auto,
    Win8,
    Win10,
    Win11,
}

impl ModernPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            ModernPreset::Auto => "auto",
            ModernPreset::Win8 => "win8",
            ModernPreset::Win10 => "win10",
            ModernPreset::Win11 => "win11",
        }
    }

    pub fn from_name(name: &str) -> ModernPreset {
        match name {
            "win8" => ModernPreset::Win8,
            "win10" => ModernPreset::Win10,
            "win11" => ModernPreset::Win11,
            _ => ModernPreset::Auto,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameMetrics {
    pub radius: i32,
    pub border: i32,
    pub caption_height: i32,
    pub button_w: i32,
    pub button_h: i32,
    pub shadow: bool,
    /// Human-readable summary for the UI.
    pub label: String,
}

pub fn metrics(style: &VisualStyle, preset: ModernPreset) -> FrameMetrics {
    let detected = detect(style);
    match preset {
        ModernPreset::Auto => FrameMetrics {
            label: format!("自动 · {}（圆角 {}）", detected_name(style.platform), detected.radius),
            ..detected
        },
        ModernPreset::Win8 => FrameMetrics {
            radius: 0,
            border: detected.border.max(1),
            caption_height: detected.caption_height,
            button_w: detected.button_w,
            button_h: detected.button_h,
            shadow: true,
            label: "Win8 预设".to_string(),
        },
        ModernPreset::Win10 => FrameMetrics {
            radius: 0,
            border: detected.border.max(1),
            caption_height: detected.caption_height,
            button_w: detected.button_w,
            button_h: detected.button_h,
            shadow: true,
            label: "Win10 预设".to_string(),
        },
        ModernPreset::Win11 => FrameMetrics {
            radius: 8,
            border: detected.border.max(1),
            caption_height: detected.caption_height.max(32),
            button_w: detected.button_w,
            button_h: detected.button_h,
            shadow: true,
            label: "Win11 预设".to_string(),
        },
    }
}

fn detected_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Win11 => "Win11",
        Platform::Win10 => "Win10",
        Platform::Win81 => "Win8.1",
        Platform::Win8 => "Win8",
        Platform::Win7 => "Win7",
        Platform::Vista => "Vista",
    }
}

/// Reads authentic Win32/DWM frame metrics from `sysmetrics` and `DWMWindow`.
fn detect(style: &VisualStyle) -> FrameMetrics {
    // Stock Win32 metrics: CAPTIONBARHEIGHT (1205), PADDEDBORDERWIDTH (1207),
    // SIZINGBORDERWIDTH (1201). On Win10/11 uDWM, total titlebar height is
    // CAPTIONBARHEIGHT + PADDEDBORDERWIDTH + 4 (e.g. 22 + 4 + 4 = 30px on Win10).
    let caption_metric = system_int(style, 1205).unwrap_or(22);
    let padded_border = system_int(style, 1207).unwrap_or(4).max(0);
    let border = system_int(style, 1201).unwrap_or(1).max(0);
    let base_caption = (caption_metric + padded_border + 4).max(24);
    let caption_height = if style.platform == Platform::Win11 {
        base_caption.max(32)
    } else {
        base_caption
    };

    // Logical caption button size directly from DWMWindow atlas slice minus CONTENTMARGINS.
    let (button_w, raw_button_h) =
        atlas_button_logical_size(style, 3).unwrap_or((46, caption_height));
    let button_h = raw_button_h.clamp(16, caption_height);
    let radius = if style.platform == Platform::Win11 { 8 } else { 0 };
    FrameMetrics {
        radius,
        border,
        caption_height,
        button_w,
        button_h,
        shadow: true,
        label: String::new(),
    }
}

fn system_int(style: &VisualStyle, name_id: i32) -> Option<i32> {
    style
        .properties
        .iter()
        .find(|p| p.header.name_id == name_id)
        .and_then(|p| match p.value {
            PropValue::Int(value) => Some(value),
            _ => None,
        })
}

/// Logical caption button size for a specific `DWMWindow` button part
/// (e.g. 3/4 Max/Restore, 5/6 Min, 7/8 Close): reads `ATLASRECT` (8002),
/// divides by `IMAGECOUNT` (2401) along `IMAGELAYOUT` (4011), and subtracts
/// `CONTENTMARGINS` (3602) outset — matching Windows `uDWM.dll` button layout.
pub fn atlas_button_logical_size(style: &VisualStyle, part_id: i32) -> Option<(i32, i32)> {
    let map = style.effective_prop_map("DWMWindow", part_id, 0);
    let rect = match map.get(&8002)?.value {
        PropValue::Rect(rect) => rect,
        _ => return None,
    };
    let count = match map.get(&2401).map(|p| &p.value) {
        Some(PropValue::Int(value)) if *value > 0 => *value,
        _ => 1,
    };
    let horizontal = matches!(
        map.get(&4011).map(|p| &p.value),
        Some(PropValue::Enum(1))
    );
    let (slice_w, slice_h) = if horizontal {
        (rect.width() / count, rect.height())
    } else {
        (rect.width(), rect.height() / count)
    };
    if slice_w <= 0 || slice_h <= 0 {
        return None;
    }
    let cm = match map.get(&3602).map(|p| &p.value) {
        Some(PropValue::Margins(m)) => *m,
        _ => Margins::default(),
    };
    let logical_w = (slice_w - cm.left - cm.right).max(16);
    let logical_h = (slice_h - cm.top - cm.bottom).max(16);
    Some((logical_w, logical_h))
}
