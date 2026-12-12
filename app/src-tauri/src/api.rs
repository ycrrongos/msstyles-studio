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
pub fn fs_list(path: Option<String>) -> String {
    studio_core::fs::list_json(path.as_deref().unwrap_or(""))
}

#[tauri::command]
pub fn images(state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_ref().ok_or("还没有打开主题")?;
    let list = studio_core::images::list_all_images(&loaded.session.style);
    let mut json = String::from("{\"images\":[");
    for (i, meta) in list.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            "{{\"id\":{},\"kind\":{},\"width\":{},\"height\":{},\"bytes\":{}}}",
            meta.id,
            web::json_str(meta.kind),
            meta.width,
            meta.height,
            meta.bytes
        ));
    }
    json.push_str("]}");
    Ok(json)
}

#[tauri::command]
pub fn image(id: i32, kind: Option<String>, state: State<'_, AppState>) -> Result<String, String> {
    let is_stream = kind
        .as_deref()
        .map(|k| k.eq_ignore_ascii_case("STREAM"))
        .unwrap_or(false);
    let guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_ref().ok_or("还没有打开主题")?;
    let png = if is_stream {
        studio_core::images::stream_png(&loaded.session.style, id)
    } else {
        studio_core::images::image_png(&loaded.session.style, id)
    }
    .ok_or("没有这张图片")?;
    let bmp = studio_core::render::image::decode_png_straight(&png).map_err(|e| e.to_string())?;
    let kind_norm = if is_stream { "STREAM" } else { "IMAGE" };
    let usage = studio_core::images::image_usage_json(&loaded.session.style, id, kind_norm);
    Ok(format!(
        "{{\"id\":{},\"kind\":{},\"width\":{},\"height\":{},\"usage\":{},\"png\":\"data:image/png;base64,{}\"}}",
        id,
        web::json_str(kind_norm),
        bmp.width,
        bmp.height,
        usage,
        web::base64(&png)
    ))
}

#[tauri::command]
pub fn image_save(
    id: i32,
    png: String,
    kind: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let is_stream = kind
        .as_deref()
        .map(|k| k.eq_ignore_ascii_case("STREAM"))
        .unwrap_or(false);
    let base64 = png.split_once(',').map(|(_, b)| b).unwrap_or(&png);
    let bytes = web::base64_decode(base64)?;
    let mut guard = state.style.lock().map_err(|_| "状态锁失效")?;
    let loaded = guard.as_mut().ok_or("还没有打开主题")?;
    let path = std::path::PathBuf::from(&loaded.session.path);
    if is_stream {
        let lang = studio_core::images::stream_language(&loaded.session.style, id);
        studio_core::images::save_stream(&path, id, &bytes, lang)?;
    } else {
        let lang = studio_core::images::image_language(&loaded.session.style, id);
        studio_core::images::save_image(&path, id, &bytes, lang)?;
    }
    loaded.session.reload()?;
    let mut json = loaded.session.payload();
    json.insert_str(1, "\"saved\":true,");
    Ok(json)
}

#[tauri::command]
pub fn samples() -> String {
    web::samples_json(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures"))
}
