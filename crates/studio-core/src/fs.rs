//! Filesystem browsing for the VSCode-like explorer.
//!
//! Only reads directory listings; opening a `.msstyles` goes through the normal
//! `Session` path. Everything is absolute so the UI can show and copy real paths.

use std::path::{Path, PathBuf};

use crate::web::json_str;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    /// `.msstyles` (openable theme), or another theme-related file.
    pub kind: &'static str,
}

fn kind_of(path: &Path, is_dir: bool) -> &'static str {
    if is_dir {
        return "dir";
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("msstyles") => "msstyles",
        Some("theme") => "theme",
        Some("mui") => "mui",
        Some("dll") => "dll",
        Some("png") | Some("bmp") | Some("jpg") | Some("jpeg") => "image",
        Some("ini") | Some("txt") | Some("xml") => "text",
        _ => "file",
    }
}

pub fn roots() -> Vec<FsEntry> {
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        for letter in b'A'..=b'Z' {
            let path = format!("{}:\\", letter as char);
            if Path::new(&path).exists() {
                out.push(FsEntry {
                    name: path.clone(),
                    path,
                    is_dir: true,
                    size: 0,
                    kind: "dir",
                });
            }
        }
        return out;
    }
    #[cfg(not(windows))]
    {
        vec![FsEntry {
            name: "/".to_string(),
            path: "/".to_string(),
            is_dir: true,
            size: 0,
            kind: "dir",
        }]
    }
}

pub fn list(path: &str) -> Result<(String, Vec<FsEntry>), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Ok((String::new(), roots()));
    }
    let dir = PathBuf::from(trimmed);
    let canonical = dir.canonicalize().map_err(|e| format!("无法打开 {trimmed}：{e}"))?;
    let resolved = strip_verbatim(&canonical);
    let mut entries = Vec::new();
    let read = std::fs::read_dir(&canonical).map_err(|e| format!("无法读取 {}：{e}", resolved))?;
    for entry in read.flatten().take(4000) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        entries.push(FsEntry {
            // Build the display path from the already-cleaned directory so the
            // `\\?\` verbatim prefix never leaks into the UI.
            path: join_display(&resolved, &name),
            kind: kind_of(&path, is_dir),
            size: meta.len(),
            is_dir,
            name,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok((resolved, entries))
}

fn strip_verbatim(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    text.strip_prefix(r"\\?\").map(|s| s.to_string()).unwrap_or(text)
}

fn join_display(dir: &str, name: &str) -> String {
    if dir.ends_with('\\') || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}{}{name}", std::path::MAIN_SEPARATOR)
    }
}

/// JSON payload: `{ "path": "...", "entries": [...] }`.
pub fn list_json(path: &str) -> String {
    match list(path) {
        Ok((resolved, entries)) => {
            let mut out = String::from("{\"path\":");
            out.push_str(&json_str(&resolved));
            out.push_str(",\"entries\":[");
            for (i, entry) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"name\":{},\"path\":{},\"isDir\":{},\"size\":{},\"kind\":{}}}",
                    json_str(&entry.name),
                    json_str(&entry.path),
                    entry.is_dir,
                    entry.size,
                    json_str(entry.kind)
                ));
            }
            out.push_str("]}");
            out
        }
        Err(error) => format!("{{\"error\":{}}}", json_str(&error)),
    }
}

/// The folder of a file, used to sync the explorer when opening by path.
pub fn parent_of(path: &str) -> Option<String> {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
}
