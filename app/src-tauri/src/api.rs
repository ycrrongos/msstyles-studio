//! Tauri commands: thin wrappers around `studio_core::web` payload builders.
//! Each command returns a JSON string; the frontend parses it.

use std::path::Path;
use std::sync::Mutex;

use studio_core::render::{controls_scene, window_scene};
use studio_core::web;
use studio_core::VisualStyle;
use tauri::State;

pub struct Loaded {
    /// Kept for the upcoming "save as" and recent-files features.
    #[allow(dead_code)]
    pub path: String,
    pub style: VisualStyle,
}

#[derive(Default)]
pub struct AppState {
    pub style: Mutex<Option<Loaded>>,
}

#[tauri::command]
pub fn open_style(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let style = VisualStyle::from_file(&path).map_err(|e| e.to_string())?;
    let summary = web::summary_json(&path, &style);
    *state.style.lock().map_err(|_| "状态锁失效")? = Some(Loaded { path, style });
    Ok(summary)
}

#[tauri::command]
pub fn preview(scene: String, state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_ref().ok_or("还没有打开主题")?;
    let scene = match scene.as_str() {
        "controls" => controls_scene(&loaded.style),
        _ => window_scene(&loaded.style),
    };
    web::preview_json(&scene)
}

#[tauri::command]
pub fn props(class: String, part: i32, state_id: i32, state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_ref().ok_or("还没有打开主题")?;
    Ok(web::props_json(&loaded.style, &class, part, state_id))
}

#[tauri::command]
pub fn samples() -> String {
    web::samples_json(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name)
    }

    fn load(name: &str) -> VisualStyle {
        let path = fixture(name);
        assert!(
            path.exists(),
            "缺少样本 {}（见 README 的 fixtures 表）",
            path.display()
        );
        VisualStyle::from_file(&path).expect("parse fixture")
    }

    #[test]
    fn summary_and_preview_payloads_are_well_formed() {
        let style = load("aero-26100.msstyles");
        let summary = web::summary_json("aero.msstyles", &style);
        assert!(summary.contains("\"platform\":\"Win11\""));
        assert!(summary.contains("\"properties\":9071"));

        let scene = window_scene(&style);
        let payload = web::preview_json(&scene).expect("preview payload");
        assert!(payload.starts_with("{\"width\":920"));
        assert!(payload.contains("\"png\":\"data:image/png;base64,iVBOR"));
        assert!(payload.matches("\"class\":").count() > 20, "regions missing");
        assert!(payload.contains("\"partName\":\"PUSHBUTTON\""));
    }

    #[test]
    fn props_payload_includes_value_and_source() {
        let style = load("aero-26100.msstyles");
        let json = web::props_json(&style, "Button", 1, 2);
        assert!(json.contains("\"name\":\"BGTYPE\""), "{json}");
        assert!(json.contains("\"value\":\"IMAGEFILE (0)\""), "{json}");
        assert!(json.contains("\"source\":\"part\""), "{json}");
    }
}
