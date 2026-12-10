//! Tauri commands: thin wrappers around [`studio_core::Session`].
//! Each command returns a JSON string; the frontend parses it.

use std::path::Path;
use std::sync::Mutex;

use studio_core::web;
use studio_core::{Session, VisualStyle};
use tauri::State;

pub struct Loaded {
    #[allow(dead_code)]
    pub path: String,
    pub session: Session,
}

#[derive(Default)]
pub struct AppState {
    pub style: Mutex<Option<Loaded>>,
}

#[tauri::command]
pub fn open_style(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let style = VisualStyle::from_file(&path).map_err(|e| e.to_string())?;
    let summary = web::summary_json(&path, &style);
    let session = Session::new(style, path.clone());
    *state.style.lock().map_err(|_| "状态锁失效")? = Some(Loaded { path, session });
    Ok(summary)
}

#[tauri::command]
pub fn preview(scene: Option<String>, state: State<'_, AppState>) -> Result<String, String> {
    let mut guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_mut().ok_or("还没有打开主题")?;
    if let Some(scene) = scene {
        loaded.session.event("scene", 0, 0, "", None, Some(&scene), None, None);
    }
    Ok(loaded.session.payload())
}

#[tauri::command]
pub fn ui_event(
    event: String,
    x: Option<i32>,
    y: Option<i32>,
    key: Option<String>,
    state_id: Option<i32>,
    scene: Option<String>,
    value: Option<String>,
    delta: Option<i32>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let mut guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_mut().ok_or("还没有打开主题")?;
    let changed = loaded.session.event(
        &event,
        x.unwrap_or(-1),
        y.unwrap_or(-1),
        key.as_deref().unwrap_or(""),
        state_id,
        scene.as_deref(),
        value.as_deref(),
        delta,
    );
    let mut json = loaded.session.payload();
    json.insert_str(1, &format!("\"changed\":{changed},"));
    Ok(json)
}

#[tauri::command]
pub fn props(class: String, part: i32, state_id: i32, state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_ref().ok_or("还没有打开主题")?;
    Ok(web::props_json(&loaded.session.style, &class, part, state_id))
}

#[tauri::command]
pub fn props_save(edits: String, state: State<'_, AppState>) -> Result<String, String> {
    let edits = studio_core::edit::edits_from_json(&edits)?;
    let mut guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_mut().ok_or("还没有打开主题")?;
    let applied = loaded.session.save_properties(&edits)?;
    let list: Vec<String> = applied.iter().map(i32::to_string).collect();
    let mut json = loaded.session.payload();
    json.insert_str(1, &format!("\"saved\":true,\"applied\":[{}],", list.join(",")));
    Ok(json)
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

    fn session(name: &str) -> Session {
        let path = fixture(name);
        assert!(
            path.exists(),
            "缺少样本 {}（见 README 的 fixtures 表）",
            path.display()
        );
        let style = VisualStyle::from_file(&path).expect("parse fixture");
        Session::new(style, path.display().to_string())
    }

    #[test]
    fn payload_contains_preview_and_scene() {
        let session = session("aero-26100.msstyles");
        let payload = session.payload();
        assert!(payload.contains("\"preview\":{\"width\":980"), "{payload}");
        assert!(payload.contains("\"scene\":\"controls\""));
        assert!(payload.contains("\"png\":\"data:image/png;base64,iVBOR"));
    }

    #[test]
    fn ui_event_click_reports_change() {
        let mut session = session("aero-26100.msstyles");
        let region = session
            .scene()
            .regions
            .iter()
            .find(|r| r.widget.as_ref().is_some_and(|w| w.id == "chk_unchecked"))
            .expect("checkbox region")
            .clone();
        let x = region.rect.left + 4;
        let y = region.rect.top + 4;
        assert!(session.event("down", x, y, "", None, None, None, None));
        assert!(session.event("up", x, y, "", None, None, None, None));
        // Rebuild happened; the checkbox is now checked.
        let after = session
            .scene()
            .regions
            .iter()
            .find(|r| r.widget.as_ref().is_some_and(|w| w.id == "chk_unchecked"))
            .expect("checkbox region")
            .clone();
        assert_ne!(after.state, region.state);
    }
}
