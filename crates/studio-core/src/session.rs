//! A loaded style plus the interactive preview state. Shared by the Tauri
//! commands and the local HTTP server.

use std::fmt::Write as _;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::render::scene::ImageCache;
use crate::render::scenes::{controls_scene_with_cache, explorer_scene_with_cache, taskbar_scene_with_cache, window_scene_with_cache};
use crate::render::ui::UiState;
use crate::render::Scene;
use crate::web;
use crate::VisualStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    Window,
    Controls,
    Taskbar,
    Explorer,
}

impl SceneKind {
    pub fn from_name(name: &str) -> SceneKind {
        match name {
            "window" => SceneKind::Window,
            "taskbar" => SceneKind::Taskbar,
            "explorer" => SceneKind::Explorer,
            _ => SceneKind::Controls,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SceneKind::Window => "window",
            SceneKind::Controls => "controls",
            SceneKind::Taskbar => "taskbar",
            SceneKind::Explorer => "explorer",
        }
    }
}

pub struct Session {
    pub style: VisualStyle,
    pub path: String,
    pub kind: SceneKind,
    pub ui: UiState,
    scene: Scene,
    image_cache: ImageCache,
}

impl Session {
    pub fn new(style: VisualStyle, path: String) -> Session {
        let has_dwm = style.class_by_name("DWMWindow").is_some();
        let mut ui = UiState::demo_defaults();
        ui.set_transparent_bg(true);
        ui.set_frame(if has_dwm {
            crate::render::ui::FrameStyle::Modern
        } else {
            crate::render::ui::FrameStyle::Basic
        });
        let mut session = Session {
            style,
            path,
            kind: SceneKind::Controls,
            ui,
            scene: Scene::new(1, 1, crate::color::Color::BLACK),
            image_cache: Arc::new(Mutex::new(HashMap::new())),
        };
        session.rebuild();
        session
    }

    pub fn rebuild(&mut self) {
        self.scene = match self.kind {
            SceneKind::Window => window_scene_with_cache(&self.style, &self.ui, Arc::clone(&self.image_cache)),
            SceneKind::Controls => controls_scene_with_cache(&self.style, &self.ui, Arc::clone(&self.image_cache)),
            SceneKind::Taskbar => taskbar_scene_with_cache(&self.style, &self.ui, Arc::clone(&self.image_cache)),
            SceneKind::Explorer => explorer_scene_with_cache(&self.style, &self.ui, Arc::clone(&self.image_cache)),
        };
    }

    /// Renders an independent window instance (for multi-window desktop simulation)
    /// using the current frame style, preset, and shared image cache without
    /// mutating the primary interactive session state.
    pub fn render_detached(
        &self,
        kind: SceneKind,
        width: Option<i32>,
        height: Option<i32>,
        active: bool,
        maximized: bool,
    ) -> Scene {
        let mut ui = UiState::demo_defaults();
        ui.set_transparent_bg(true);
        ui.set_frame(self.ui.frame_style());
        ui.set_modern_preset(self.ui.modern_preset());
        ui.set_window_active(active);
        ui.set_window_maximized(maximized);
        if let (Some(w), Some(h)) = (width, height) {
            ui.set_window_size(Some((w.clamp(320, 2400), h.clamp(220, 1600))));
        }
        match kind {
            SceneKind::Window => window_scene_with_cache(&self.style, &ui, Arc::clone(&self.image_cache)),
            SceneKind::Controls => controls_scene_with_cache(&self.style, &ui, Arc::clone(&self.image_cache)),
            SceneKind::Taskbar => taskbar_scene_with_cache(&self.style, &ui, Arc::clone(&self.image_cache)),
            SceneKind::Explorer => explorer_scene_with_cache(&self.style, &ui, Arc::clone(&self.image_cache)),
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Re-reads the file after it was modified on disk, keeping the scene kind,
    /// frame style and interactive state.
    pub fn reload(&mut self) -> Result<(), String> {
        let style = VisualStyle::from_file(&self.path).map_err(|e| e.to_string())?;
        self.style = style;
        self.image_cache.lock().unwrap().clear();
        self.rebuild();
        Ok(())
    }

    /// Applies a batch of property edits to `VARIANT/NORMAL`, writes it back and
    /// reloads. Returns the state that was patched for each edit (the requested
    /// state, or `0` when the value was inherited from `Common`).
    pub fn save_properties(&mut self, edits: &[crate::edit::PropEdit]) -> Result<Vec<i32>, String> {
        let applied = crate::edit::apply(&self.style, edits)?;
        let lang = crate::edit::variant_language(&self.style);
        let path = std::path::PathBuf::from(&self.path);
        crate::resource::backup_once(&path)?;
        crate::resource::write(
            &path,
            "VARIANT",
            crate::resource::ResourceName::Named("NORMAL"),
            lang,
            &applied.data,
        )?;
        self.reload()?;
        Ok(applied.states)
    }

    /// Wrapper with the rendered preview and (when E is active) the inspector
    /// payload, so the UI can update both from one request.
    pub fn payload(&self) -> String {
        let preview = web::preview_json(&self.scene).unwrap_or_else(|e| format!("{{\"error\":{}}}", web::json_str(&e)));
        let inspect = self.inspect_json().unwrap_or_else(|| "null".to_string());
        format!(
            "{{\"preview\":{},\"inspect\":{},\"scene\":{},\"frame\":{},\"preset\":{},\"windowActive\":{},\"windowMaximized\":{},\"metrics\":{},\"widget\":{}}}",
            preview,
            inspect,
            web::json_str(self.kind.as_str()),
            web::json_str(self.ui.frame_style().as_str()),
            web::json_str(self.ui.modern_preset().as_str()),
            self.ui.window_active(),
            self.ui.window_maximized(),
            web::json_str(
                &crate::render::frame::metrics(&self.style, self.ui.modern_preset()).label
            ),
            web::json_str(self.ui.hover().unwrap_or(""))
        )
    }

    /// Inspector payload for the element under the cursor (opened with E).
    pub fn inspect_json(&self) -> Option<String> {
        let id = self.ui.inspecting()?;
        let region = self
            .scene
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().is_some_and(|w| w.id == id))?
            .clone();
        let part = self
            .style
            .class_by_name(&region.class)?
            .parts
            .get(&region.part)?
            .clone();
        let current = self.ui.forced_state().unwrap_or(region.state);

        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"widget\":{},\"class\":{},\"classHelp\":{},\"part\":{},\"partName\":{},\"state\":{},\"stateName\":{},\"states\":[",
            web::json_str(&region.widget.as_ref().map(|w| w.id.clone()).unwrap_or_default()),
            web::json_str(&region.class),
            web::json_str(crate::help::class_help(&region.class).unwrap_or("")),
            region.part,
            web::json_str(&region.part_name),
            current,
            web::json_str(
                part.states
                    .get(&current)
                    .map(|s| s.name.as_str())
                    .unwrap_or("")
            ),
        );
        let mut first = true;
        for state in part.states.values() {
            if !first {
                out.push(',');
            }
            first = false;
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":{},\"zh\":{},\"current\":{}}}",
                state.id,
                web::json_str(&state.name),
                web::json_str(crate::help::state_help(&state.name).unwrap_or("")),
                state.id == current
            );
        }
        out.push_str("],\"properties\":");
        out.push_str(&web::props_array(&self.style, &region.class, region.part, current));
        out.push('}');
        Some(out)
    }

    /// Applies a pointer / keyboard / state event and rebuilds when needed.
    pub fn event(
        &mut self,
        event: &str,
        x: i32,
        y: i32,
        key: &str,
        state: Option<i32>,
        scene: Option<&str>,
        value: Option<&str>,
        delta: Option<i32>,
    ) -> bool {
        let changed = match event {
            "move" => {
                let region = self.scene.region_at_cloned(x, y);
                self.ui.on_move(region.as_ref(), x, y)
            }
            "down" => {
                let region = self.scene.region_at_cloned(x, y);
                self.ui.on_down(region.as_ref(), x, y)
            }
            "up" => {
                let region = self.scene.region_at_cloned(x, y);
                self.ui.on_up(region.as_ref(), x, y)
            }
            "leave" => {
                let changed = self.ui.hover().is_some();
                self.ui.on_move(None, 0, 0);
                changed
            }
            "key" => self.ui.on_key(key),
            "state" => state.map(|s| self.ui.select_state(s)).unwrap_or(false),
            "scene" => {
                if let Some(name) = scene {
                    let kind = SceneKind::from_name(name);
                    if kind != self.kind {
                        self.kind = kind;
                        self.ui.close_inspect();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            "reset" => {
                self.ui.reset();
                true
            }
            "frame" => {
                let style = crate::render::ui::FrameStyle::from_name(value.unwrap_or("modern"));
                self.ui.set_frame(style)
            }
            "wheel" => {
                let region = self.scene.region_at_cloned(x, y);
                self.ui.on_wheel(region.as_ref(), delta.unwrap_or(0))
            }
            "repeat" => self.ui.repeat(),
            "preset" => {
                let preset = crate::render::frame::ModernPreset::from_name(value.unwrap_or("auto"));
                self.ui.set_modern_preset(preset)
            }
            "active" => {
                let active = matches!(value.unwrap_or("true"), "true" | "1" | "active");
                self.ui.set_window_active(active)
            }
            "maximized" => {
                let max = matches!(value.unwrap_or("false"), "true" | "1");
                self.ui.set_window_maximized(max)
            }
            "resize" => {
                let val = value.unwrap_or("");
                if val.is_empty() || val == "auto" {
                    self.ui.set_window_size(None)
                } else if let Some((ws, hs)) = val.split_once('x') {
                    if let (Ok(w), Ok(h)) = (ws.parse::<i32>(), hs.parse::<i32>()) {
                        self.ui.set_window_size(Some((w.clamp(320, 2400), h.clamp(220, 1600))))
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            "transparent" => {
                let tr = matches!(value.unwrap_or("true"), "true" | "1");
                self.ui.set_transparent_bg(tr)
            }
            _ => false,
        };
        if changed {
            self.rebuild();
        }
        changed
    }
}
