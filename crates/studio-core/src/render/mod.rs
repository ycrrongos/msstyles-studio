//! Preview rendering: software canvas, image decoding, and the composed scenes
//! that the UI can hit-test.

pub mod canvas;
pub mod frame;
pub mod image;
pub mod scene;
pub mod scenes;
pub mod ui;

pub use canvas::Canvas;
pub use image::{decode_png, encode_png, Bitmap};
pub use scene::{Align, Region, Scene, TextItem};
pub use frame::{metrics as frame_metrics, FrameMetrics, ModernPreset};
pub use scenes::{controls_scene, explorer_scene, taskbar_scene, window_scene};
pub use ui::{Action, UiState, Widget};
