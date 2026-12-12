//! Model Context Protocol (MCP) server for AI-assisted Windows `.msstyles`
//! theme inspection, editing, image replacement, batch recoloring, and preview
//! rendering. Communicates via newline-delimited JSON-RPC 2.0 over stdio.

use std::fmt::Write as _;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use studio_core::color::Color;
use studio_core::edit::{color_from_hex, PropEdit};
use studio_core::images;
use studio_core::json::{self, Json};
use studio_core::render::frame::ModernPreset;
use studio_core::render::image::{decode_png, encode_png, Bitmap};
use studio_core::render::ui::FrameStyle;
use studio_core::render::{controls_scene, explorer_scene, taskbar_scene, window_scene, UiState};
use studio_core::resource::{self, ResourceName};
use studio_core::vista::propstream::PropValue;
use studio_core::web::json_str;
use studio_core::VisualStyle;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_rpc(trimmed) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

fn handle_rpc(line: &str) -> Option<String> {
    let req = match json::parse(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(rpc_error("null", -32700, &format!("Parse error: {e}")));
        }
    };
    let method = req.get("method").and_then(Json::as_str).unwrap_or("");
    let id_raw = req.get("id").map(format_json_id);
    let params = req.get("params");

    // Notifications (no id) require no response.
    let id_json = id_raw?;

    match method {
        "initialize" => {
            let result = r#"{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"msstyles-studio-mcp","version":"0.1.0"}}"#;
            Some(rpc_ok(&id_json, result))
        }
        "ping" => Some(rpc_ok(&id_json, "{}")),
        "tools/list" => Some(rpc_ok(&id_json, &tools_list_json())),
        "tools/call" => {
            let name = params
                .and_then(|p| p.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            let outcome = dispatch_tool(name, args);
            match outcome {
                Ok(text) => Some(rpc_ok(
                    &id_json,
                    &format!(
                        "{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":false}}",
                        json_str(&text)
                    ),
                )),
                Err(err) => Some(rpc_ok(
                    &id_json,
                    &format!(
                        "{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":true}}",
                        json_str(&err)
                    ),
                )),
            }
        }
        _ => Some(rpc_error(&id_json, -32601, &format!("Method not found: {method}"))),
    }
}

fn format_json_id(v: &Json) -> String {
    if let Some(n) = v.as_i64() {
        n.to_string()
    } else if let Some(s) = v.as_str() {
        json_str(s)
    } else {
        "null".to_string()
    }
}

fn rpc_ok(id: &str, result: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
}

fn rpc_error(id: &str, code: i32, msg: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":{}}}}}",
        json_str(msg)
    )
}

fn arg_str<'a>(args: Option<&'a Json>, key: &str) -> Result<&'a str, String> {
    args.and_then(|a| a.get(key))
        .and_then(Json::as_str)
        .ok_or_else(|| format!("missing required string argument `{key}`"))
}

fn arg_opt_str<'a>(args: Option<&'a Json>, key: &str) -> Option<&'a str> {
    args.and_then(|a| a.get(key)).and_then(Json::as_str)
}

fn arg_i32(args: Option<&Json>, key: &str) -> Result<i32, String> {
    args.and_then(|a| a.get(key))
        .and_then(Json::as_i64)
        .map(|v| v as i32)
        .ok_or_else(|| format!("missing required integer argument `{key}`"))
}

fn arg_opt_i32(args: Option<&Json>, key: &str) -> Option<i32> {
    args.and_then(|a| a.get(key)).and_then(Json::as_i64).map(|v| v as i32)
}

fn arg_opt_f64(args: Option<&Json>, key: &str) -> Option<f64> {
    args.and_then(|a| a.get(key)).and_then(|v| match v {
        Json::Number(n) => Some(*n),
        _ => None,
    })
}

fn dispatch_tool(name: &str, args: Option<&Json>) -> Result<String, String> {
    match name {
        "inspect_theme" => tool_inspect_theme(args),
        "list_classes" => tool_list_classes(args),
        "get_part_properties" => tool_get_part_properties(args),
        "search_properties" => tool_search_properties(args),
        "edit_properties" => tool_edit_properties(args),
        "batch_recolor_theme" => tool_batch_recolor(args),
        "list_images" => tool_list_images(args),
        "inspect_image_usage" => tool_inspect_image_usage(args),
        "export_image" => tool_export_image(args),
        "replace_image" => tool_replace_image(args),
        "batch_tint_images" => tool_batch_tint_images(args),
        "render_preview" => tool_render_preview(args),
        "inspect_shell_style" => tool_inspect_shell_style(args),
        other => Err(format!("Unknown tool: {other}")),
    }
}

fn tool_inspect_theme(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let imgs = images::list_images(&style);
    let streams = images::list_streams(&style);
    Ok(format!(
        "{{\"path\":{},\"platform\":{},\"classes\":{},\"parts\":{},\"states\":{},\"properties\":{},\"imageCount\":{},\"streamCount\":{}}}",
        json_str(path),
        json_str(&style.platform.to_string()),
        style.stats.classes,
        style.stats.parts,
        style.stats.states,
        style.stats.properties,
        imgs.len(),
        streams.len()
    ))
}

fn tool_list_classes(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let filter = arg_opt_str(args, "filter").unwrap_or("").to_ascii_lowercase();
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let mut out = String::from("{\"classes\":[");
    let mut first = true;
    for cls in &style.classes {
        if !filter.is_empty() && !cls.name.to_ascii_lowercase().contains(&filter) {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        let _ = write!(
            out,
            "{{\"id\":{},\"name\":{},\"parts\":{}}}",
            cls.id,
            json_str(&cls.name),
            cls.parts.len()
        );
    }
    out.push_str("]}");
    Ok(out)
}

fn tool_get_part_properties(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let class = arg_str(args, "class")?;
    let part = arg_i32(args, "part")?;
    let state = arg_opt_i32(args, "state").unwrap_or(0);
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    Ok(studio_core::web::props_json(&style, class, part, state))
}

fn tool_search_properties(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let class_filter = arg_opt_str(args, "classFilter").unwrap_or("").to_ascii_lowercase();
    let type_filter = arg_opt_str(args, "type").unwrap_or("").to_ascii_lowercase();
    let limit = arg_opt_i32(args, "limit").unwrap_or(100).clamp(1, 500) as usize;

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let mut out = String::from("{\"matches\":[");
    let mut count = 0usize;

    'outer: for cls in &style.classes {
        if !class_filter.is_empty() && !cls.name.to_ascii_lowercase().contains(&class_filter) {
            continue;
        }
        for (&pid, part) in &cls.parts {
            for (&sid, st) in &part.states {
                for &idx in &st.properties {
                    let prop = &style.properties[idx];
                    let (kind, val_str) = match &prop.value {
                        PropValue::Color(c) => ("color", format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)),
                        PropValue::Image(id) => ("image", id.to_string()),
                        PropValue::DiskStream(id) => ("stream", id.to_string()),
                        PropValue::Margins(m) => ("margins", format!("[{},{},{},{}]", m.left, m.top, m.right, m.bottom)),
                        PropValue::Rect(r) => ("rect", format!("[{},{},{},{}]", r.left, r.top, r.right, r.bottom)),
                        PropValue::Int(n) => ("int", n.to_string()),
                        PropValue::Enum(n) => ("enum", n.to_string()),
                        PropValue::Bool(b) => ("bool", b.to_string()),
                        _ => continue,
                    };
                    if !type_filter.is_empty() && kind != type_filter {
                        continue;
                    }
                    if count > 0 {
                        out.push(',');
                    }
                    let _ = write!(
                        out,
                        "{{\"class\":{},\"part\":{},\"partName\":{},\"state\":{},\"stateName\":{},\"nameId\":{},\"type\":{},\"value\":{}}}",
                        json_str(&cls.name),
                        pid,
                        json_str(&part.name),
                        sid,
                        json_str(&st.name),
                        prop.header.name_id,
                        json_str(kind),
                        json_str(&val_str)
                    );
                    count += 1;
                    if count >= limit {
                        break 'outer;
                    }
                }
            }
        }
    }
    let _ = write!(out, "],\"count\":{count}}}");
    Ok(out)
}

fn tool_edit_properties(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let edits_val = args
        .and_then(|a| a.get("edits"))
        .ok_or("missing required array argument `edits`")?;
    let edits_json = format!("{{\"edits\":{}}}", serialize_json(edits_val));
    let edits = studio_core::edit::edits_from_json(&edits_json)?;

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let applied = studio_core::edit::apply(&style, &edits)?;
    let lang = studio_core::edit::variant_language(&style);
    let p = Path::new(path);
    resource::backup_once(p)?;
    resource::write(p, "VARIANT", ResourceName::Named("NORMAL"), lang, &applied.data)?;
    Ok(format!(
        "{{\"saved\":true,\"editedCount\":{},\"path\":{}}}",
        applied.states.len(),
        json_str(path)
    ))
}

fn tool_batch_recolor(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let class_filter = arg_opt_str(args, "classFilter").unwrap_or("").to_ascii_lowercase();
    let target_hex = arg_str(args, "targetColor")?;
    let target = color_from_hex(target_hex).ok_or_else(|| format!("invalid hex color {target_hex}"))?;
    let strength = arg_opt_f64(args, "strength").unwrap_or(0.6).clamp(0.0, 1.0);
    let prop_name_id = arg_opt_i32(args, "nameId");

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let mut edits = Vec::new();

    for cls in &style.classes {
        if !class_filter.is_empty() && !cls.name.to_ascii_lowercase().contains(&class_filter) {
            continue;
        }
        for (&pid, part) in &cls.parts {
            for (&sid, st) in &part.states {
                for &idx in &st.properties {
                    let prop = &style.properties[idx];
                    if let Some(wanted_id) = prop_name_id {
                        if prop.header.name_id != wanted_id {
                            continue;
                        }
                    }
                    if let PropValue::Color(c) = prop.value {
                        let blend = |a: u8, b: u8| -> u8 {
                            ((a as f64) * (1.0 - strength) + (b as f64) * strength)
                                .round()
                                .clamp(0.0, 255.0) as u8
                        };
                        let new_c = Color::rgb(blend(c.r, target.r), blend(c.g, target.g), blend(c.b, target.b));
                        edits.push(PropEdit {
                            class: cls.name.clone(),
                            part: pid,
                            state: sid,
                            name_id: prop.header.name_id,
                            value: PropValue::Color(new_c),
                        });
                    }
                }
            }
        }
    }

    if edits.is_empty() {
        return Ok(format!("{{\"saved\":false,\"editedCount\":0,\"note\":\"no matching color properties\"}}"));
    }

    let applied = studio_core::edit::apply(&style, &edits)?;
    let lang = studio_core::edit::variant_language(&style);
    let p = Path::new(path);
    resource::backup_once(p)?;
    resource::write(p, "VARIANT", ResourceName::Named("NORMAL"), lang, &applied.data)?;
    Ok(format!(
        "{{\"saved\":true,\"editedCount\":{},\"targetColor\":{}}}",
        applied.states.len(),
        json_str(target_hex)
    ))
}

fn tool_list_images(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let kind_filter = arg_opt_str(args, "kind").unwrap_or("ALL").to_ascii_uppercase();
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let list = match kind_filter.as_str() {
        "IMAGE" => images::list_images(&style),
        "STREAM" => images::list_streams(&style),
        _ => images::list_all_images(&style),
    };
    let mut out = String::from("{\"images\":[");
    for (i, m) in list.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"id\":{},\"kind\":{},\"width\":{},\"height\":{},\"bytes\":{}}}",
            m.id,
            json_str(m.kind),
            m.width,
            m.height,
            m.bytes
        );
    }
    let _ = write!(out, "],\"count\":{}}}", list.len());
    Ok(out)
}

fn tool_inspect_image_usage(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let id = arg_i32(args, "id")?;
    let kind = arg_opt_str(args, "kind").unwrap_or("IMAGE");
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    Ok(images::image_usage_json(&style, id, kind))
}

fn tool_export_image(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let id = arg_i32(args, "id")?;
    let kind = arg_opt_str(args, "kind").unwrap_or("IMAGE");
    let out_path = arg_str(args, "outputPath")?;

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let png = if kind.eq_ignore_ascii_case("STREAM") {
        images::stream_png(&style, id)
    } else {
        images::image_png(&style, id)
    }
    .ok_or_else(|| format!("Resource {kind} #{id} not found"))?;

    if let Some(parent) = Path::new(out_path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(out_path, &png).map_err(|e| format!("Failed to write {out_path}: {e}"))?;
    Ok(format!(
        "{{\"exported\":true,\"id\":{},\"kind\":{},\"outputPath\":{},\"bytes\":{}}}",
        id,
        json_str(kind),
        json_str(out_path),
        png.len()
    ))
}

fn tool_replace_image(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let id = arg_i32(args, "id")?;
    let kind = arg_opt_str(args, "kind").unwrap_or("IMAGE");
    let input_png = arg_str(args, "inputPngPath")?;

    let png_bytes =
        std::fs::read(input_png).map_err(|e| format!("Failed to read {input_png}: {e}"))?;
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let p = Path::new(path);
    if kind.eq_ignore_ascii_case("STREAM") {
        let lang = images::stream_language(&style, id);
        images::save_stream(p, id, &png_bytes, lang)?;
    } else {
        let lang = images::image_language(&style, id);
        images::save_image(p, id, &png_bytes, lang)?;
    }
    Ok(format!(
        "{{\"replaced\":true,\"id\":{},\"kind\":{},\"path\":{}}}",
        id,
        json_str(kind),
        json_str(path)
    ))
}

fn tool_batch_tint_images(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let tint_hex = arg_str(args, "tintColor")?;
    let tint = color_from_hex(tint_hex).ok_or_else(|| format!("invalid hex color {tint_hex}"))?;
    let strength = arg_opt_f64(args, "strength").unwrap_or(0.5).clamp(0.0, 1.0);
    let ids_arr = args
        .and_then(|a| a.get("ids"))
        .and_then(Json::as_array)
        .ok_or("missing required integer array `ids`")?;
    let kind = arg_opt_str(args, "kind").unwrap_or("IMAGE");
    let is_stream = kind.eq_ignore_ascii_case("STREAM");

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let mut prepared: Vec<(u16, u16, Vec<u8>)> = Vec::new();

    for entry in ids_arr {
        let Some(id_i64) = entry.as_i64() else { continue };
        let id = id_i64 as i32;
        let Ok(ordinal) = u16::try_from(id) else { continue };
        let raw = if is_stream { style.stream(id) } else { style.image(id) };
        let Some(raw_bytes) = raw else { continue };
        let Ok(mut bmp) = decode_png(raw_bytes) else { continue };
        for px in &mut bmp.pixels {
            if px.a == 0 {
                continue;
            }
            px.r = ((px.r as f64) * (1.0 - strength) + (tint.r as f64) * strength).round().clamp(0.0, 255.0) as u8;
            px.g = ((px.g as f64) * (1.0 - strength) + (tint.g as f64) * strength).round().clamp(0.0, 255.0) as u8;
            px.b = ((px.b as f64) * (1.0 - strength) + (tint.b as f64) * strength).round().clamp(0.0, 255.0) as u8;
        }
        let straight_png = encode_png(&bmp).map_err(|e| e.to_string())?;
        let premul_png = images::prepare_premultiplied_png(&straight_png)?;
        let lang = if is_stream {
            images::stream_language(&style, id)
        } else {
            images::image_language(&style, id)
        };
        prepared.push((ordinal, lang, premul_png));
    }

    if prepared.is_empty() {
        return Ok("{\"saved\":false,\"tintedCount\":0}".to_string());
    }

    let kind_norm = if is_stream { "STREAM" } else { "IMAGE" };
    let patches: Vec<resource::ResourcePatch<'_>> = prepared
        .iter()
        .map(|(ord, lang, data)| resource::ResourcePatch {
            kind: kind_norm,
            name: ResourceName::Id(*ord),
            lang: *lang,
            data: data.as_slice(),
        })
        .collect();
    let p = Path::new(path);
    resource::backup_once(p)?;
    resource::write_batch(p, &patches)?;
    Ok(format!(
        "{{\"saved\":true,\"tintedCount\":{},\"kind\":{},\"tintColor\":{}}}",
        prepared.len(),
        json_str(kind_norm),
        json_str(tint_hex)
    ))
}


fn tool_inspect_shell_style(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let targets: &[(&str, &str, i32)] = &[
        ("taskbarBg", "TaskBar2::TaskBar", 1),
        ("taskbarBgComposited", "TaskBar2Composited::TaskBar", 1),
        ("taskbarBgVert", "TaskBar2::TaskBar", 2),
        ("taskbarBgVertComposited", "TaskBar2Composited::TaskBar", 2),
        ("taskButton", "TaskBand2", 5),
        ("taskProgress", "TaskBand2", 9),
        ("startOrb", "TaskbarPearl", 1),
        ("startProgramList", "StartPanel", 4),
        ("startProgramListComposited", "StartPanelComposited::StartPanel", 4),
        ("startMorePrograms", "StartPanel", 2),
        ("startPlaceList", "StartPanel", 6),
        ("startPlaceListComposited", "StartPanelComposited::StartPanel", 6),
        ("startUserPicture", "StartPanel", 10),
        ("startSearchBox", "StartPanel", 15),
        ("startLogoff", "StartPanel", 8),
        ("startLogoffButton", "StartPanel", 9),
        ("startLogoffDropdown", "StartPanel", 19),
        ("trayNotifyBg", "TrayNotifyHoriz::TrayNotify", 1),
        ("trayClock", "TrayNotify::Clock", 1),
        ("showDesktop", "ShowDesktop::Button", 0),
    ];

    let mut out = String::from("{\"compatibleWith\":[\"Windows 7\",\"StartIsBack++ (Win10)\",\"StartAllBack (Win11)\"],\"parts\":[");
    let mut first = true;
    for (slot, class_name, part_id) in targets {
        let Some(cls) = style.class_by_name(class_name) else { continue; };
        let Some(part) = cls.parts.get(part_id) else { continue; };
        let mut props = Vec::new();
        for st_id in [0, 1] {
            if let Some(st) = part.states.get(&st_id) {
                for &idx in &st.properties { if let Some(pr) = style.properties.get(idx) { props.push(pr); } }
            }
        }
        let mut img_ids: Vec<i32> = Vec::new();
        let mut img_count: i32 = 1;
        let mut text_color = String::new();
        for p in &props {
            match p.header.name_id {
                3001..=3008 => {
                    if let studio_core::vista::propstream::PropValue::Image(id) | studio_core::vista::propstream::PropValue::Int(id) = p.value {
                        if !img_ids.contains(&id) { img_ids.push(id); }
                    }
                }
                2401 => {
                    if let studio_core::vista::propstream::PropValue::Int(c) = p.value {
                        img_count = c;
                    }
                }
                3803 => {
                    if let studio_core::vista::propstream::PropValue::Color(c) = p.value {
                        text_color = c.to_hex();
                    }
                }
                _ => {}
            }
        }
        if !first { out.push(','); }
        first = false;
        let ids_json = img_ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let _ = write!(
            out,
            "{{\"slot\":{},\"class\":{},\"part\":{},\"partName\":{},\"imageIds\":[{}],\"imageCount\":{},\"textColor\":{}}}",
            json_str(slot),
            json_str(class_name),
            part_id,
            json_str(&part.name),
            ids_json,
            img_count,
            json_str(&text_color)
        );
    }
    out.push_str("]}");
    Ok(out)
}

fn tool_render_preview(args: Option<&Json>) -> Result<String, String> {
    let path = arg_str(args, "path")?;
    let out_path = arg_str(args, "outputPath")?;
    let scene_name = arg_opt_str(args, "scene").unwrap_or("controls");
    let frame_name = arg_opt_str(args, "frame").unwrap_or("modern");
    let preset_name = arg_opt_str(args, "preset").unwrap_or("auto");

    let style = VisualStyle::from_file(path).map_err(|e| e.to_string())?;
    let mut ui = UiState::demo_defaults();
    ui.set_frame(FrameStyle::from_name(frame_name));
    ui.set_modern_preset(ModernPreset::from_name(preset_name));

    let scene = if scene_name.eq_ignore_ascii_case("window") {
        window_scene(&style, &ui)
    } else if scene_name.eq_ignore_ascii_case("taskbar") {
        taskbar_scene(&style, &ui)
    } else if scene_name.eq_ignore_ascii_case("explorer") {
        explorer_scene(&style, &ui)
    } else {
        controls_scene(&style, &ui)
    };
    let bmp = Bitmap {
        width: scene.canvas.width as u32,
        height: scene.canvas.height as u32,
        pixels: scene.canvas.pixels,
    };
    let png = encode_png(&bmp).map_err(|e| e.to_string())?;
    let out = PathBuf::from(out_path);
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(&out, &png).map_err(|e| format!("Failed to write {out_path}: {e}"))?;
    Ok(format!(
        "{{\"rendered\":true,\"outputPath\":{},\"width\":{},\"height\":{},\"bytes\":{}}}",
        json_str(out_path),
        bmp.width,
        bmp.height,
        png.len()
    ))
}

fn serialize_json(v: &Json) -> String {
    match v {
        Json::Null => "null".to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => {
            if n.fract() == 0.0 && *n >= i64::MIN as f64 && *n <= i64::MAX as f64 {
                (*n as i64).to_string()
            } else {
                n.to_string()
            }
        }
        Json::Str(s) => json_str(s),
        Json::Array(arr) => {
            let items: Vec<String> = arr.iter().map(serialize_json).collect();
            format!("[{}]", items.join(","))
        }
        Json::Object(map) => {
            let items: Vec<String> = map
                .iter()
                .map(|(k, val)| format!("{}:{}", json_str(k), serialize_json(val)))
                .collect();
            format!("{{{}}}", items.join(","))
        }
    }
}

fn tools_list_json() -> String {
    r#"{"tools":[
      {"name":"inspect_theme","description":"Inspect a Windows .msstyles file and return platform, class/part/state/property counts, and IMAGE/STREAM resource counts.","inputSchema":{"type":"object","properties":{"path":{"type":"string","description":"Absolute path to the .msstyles file"}},"required":["path"]}},
      {"name":"list_classes","description":"List visual style classes in a .msstyles file with optional substring filter.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"filter":{"type":"string","description":"Optional case-insensitive class name filter"}},"required":["path"]}},
      {"name":"get_part_properties","description":"Get all effective properties for a specific (class, part, state) including colors, margins, images, streams, and enums.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"class":{"type":"string"},"part":{"type":"integer"},"state":{"type":"integer","default":0}},"required":["path","class","part"]}},
      {"name":"search_properties","description":"Search properties across a .msstyles theme by class substring and/or property type (color, image, stream, margins, rect, int, enum, bool).","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"classFilter":{"type":"string"},"type":{"type":"string"},"limit":{"type":"integer","default":100}},"required":["path"]}},
      {"name":"edit_properties","description":"Batch edit fixed-size properties (color, int, bool, enum, margins, rect, image, stream) in VARIANT/NORMAL and save atomically back to the .msstyles file.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"edits":{"type":"array","items":{"type":"object","properties":{"class":{"type":"string"},"part":{"type":"integer"},"state":{"type":"integer"},"nameId":{"type":"integer"},"type":{"type":"string"},"value":{}},"required":["class","part","state","nameId","type","value"]}}},"required":["path","edits"]}},
      {"name":"batch_recolor_theme","description":"Bulk-blend color properties across matching classes toward a target hex color (#RRGGBB) to quickly harmonize a theme palette.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"targetColor":{"type":"string","description":"Target hex color, e.g. #7cc7f8"},"strength":{"type":"number","default":0.6,"description":"Blend factor 0.0..1.0"},"classFilter":{"type":"string"},"nameId":{"type":"integer","description":"Optional specific property nameId (e.g. 3803 for TEXTCOLOR)"}},"required":["path","targetColor"]}},
      {"name":"list_images","description":"List IMAGE and/or STREAM (DWM atlas) PNG resources in a .msstyles file with dimensions and byte sizes.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"kind":{"type":"string","enum":["ALL","IMAGE","STREAM"],"default":"ALL"}},"required":["path"]}},
      {"name":"inspect_image_usage","description":"Find all (class, part, state) entries using a given IMAGE or STREAM resource id, along with IMAGECOUNT, IMAGELAYOUT, and SIZINGMARGINS.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"id":{"type":"integer"},"kind":{"type":"string","enum":["IMAGE","STREAM"],"default":"IMAGE"}},"required":["path","id"]}},
      {"name":"export_image","description":"Export an IMAGE or STREAM (DWM atlas) resource as a straight-alpha PNG to disk for inspection or editing.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"id":{"type":"integer"},"kind":{"type":"string","enum":["IMAGE","STREAM"],"default":"IMAGE"},"outputPath":{"type":"string"}},"required":["path","id","outputPath"]}},
      {"name":"replace_image","description":"Replace an IMAGE or STREAM resource in a .msstyles file from a straight-alpha PNG file on disk (auto-premultiplies alpha and rebuilds PE .rsrc).","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"id":{"type":"integer"},"kind":{"type":"string","enum":["IMAGE","STREAM"],"default":"IMAGE"},"inputPngPath":{"type":"string"}},"required":["path","id","inputPngPath"]}},
      {"name":"batch_tint_images","description":"Batch-tint multiple IMAGE or STREAM resources toward a target hex color in a single atomic PE resource rebuild.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"ids":{"type":"array","items":{"type":"integer"}},"tintColor":{"type":"string"},"strength":{"type":"number","default":0.5},"kind":{"type":"string","enum":["IMAGE","STREAM"],"default":"IMAGE"}},"required":["path","ids","tintColor"]}},
      {"name":"inspect_shell_style","description":"Inspect Start Menu and Taskbar classes, image IDs, frame counts, and text colors for Windows 7, StartIsBack++ (Win10), and StartAllBack (Win11) styling.","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"description":"Absolute path to the .msstyles file"}},"required":["path"]}},
      {"name":"render_preview","description":"Render a live preview PNG of the .msstyles theme (controls, window, or taskbar Start Menu + Taskbar scene; modern or basic frame; auto/win10/win11/win8 preset).","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"outputPath":{"type":"string"},"scene":{"type":"string","enum":["controls","window","explorer","taskbar"],"default":"controls"},"frame":{"type":"string","enum":["modern","basic"],"default":"modern"},"preset":{"type":"string","enum":["auto","win10","win11","win8"],"default":"auto"}},"required":["path","outputPath"]}}
    ]}"#.lines().map(str::trim).collect::<Vec<_>>().join("")
}
