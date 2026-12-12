//! Modern (DWM) frame metrics: presets for Windows 8/10/11 and an automatic
//! mode that reads what it can from the theme itself.
//!
//! The theme gives us the caption height (`CAPTIONBARHEIGHT`), the sizing
//! border (`SIZINGBORDERWIDTH`) and the caption button size (DWMWindow atlas
//! rect / frame count). Rounded corners are a DWM preference on Windows 11 and
//! are not stored in msstyles, so the preset (or the detected platform) supplies
//! the radius.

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
            border: 1,
            caption_height: 30,
            button_w: 45,
            button_h: 29,
            shadow: true,
            label: "Win8 预设".to_string(),
        },
        ModernPreset::Win10 => FrameMetrics {
            radius: 0,
            border: 1,
            caption_height: 30,
            button_w: 46,
            button_h: 30,
            shadow: true,
            label: "Win10 预设".to_string(),
        },
        ModernPreset::Win11 => FrameMetrics {
            radius: 8,
            border: 1,
            caption_height: 32,
            button_w: 46,
            button_h: 30,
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

/// Reads what the theme exposes; falls back to Win11-ish values.
fn detect(style: &VisualStyle) -> FrameMetrics {
    let caption_metric = system_int(style, 1205).unwrap_or(22);
    let border = system_int(style, 1201).unwrap_or(1).clamp(0, 4);
    let min_cap = if style.platform == Platform::Win11 { 32 } else { 30 };
    let caption_height = (caption_metric + 8).max(min_cap);
    // DWM logical caption button width is 46px on Win10/11; the atlas slice
    // width includes CONTENTMARGINS outset (e.g. 46 + 1 + 2 = 49 for Close).
    let (atlas_w, _) = atlas_button(style).unwrap_or((46, caption_height));
    let button_w = if atlas_w >= 40 && atlas_w <= 54 { 46 } else { atlas_w.clamp(32, 60) };
    let radius = if style.platform == Platform::Win11 { 8 } else { 0 };
    FrameMetrics {
        radius,
        border,
        caption_height,
        button_w,
        button_h: caption_height,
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

/// Caption button size from `DWMWindow` part 3 (`BUTTONACTIVECAPTION`): the
/// atlas rect covers all `IMAGECOUNT` frames stacked vertically.
fn atlas_button(style: &VisualStyle) -> Option<(i32, i32)> {
    let map = style.effective_prop_map("DWMWindow", 3, 0);
    let rect = match map.get(&8002)?.value {
        PropValue::Rect(rect) => rect,
        _ => return None,
    };
    let count = match map.get(&2401)?.value {
        PropValue::Int(value) if value > 0 => value,
        _ => 1,
    };
    let height = rect.height() / count;
    if rect.width() <= 0 || height <= 0 {
        return None;
    }
    Some((rect.width(), height))
}
