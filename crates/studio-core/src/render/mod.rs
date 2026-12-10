//! Preview rendering: software canvas, image decoding, and the composed scenes
//! that the UI can hit-test.

pub mod canvas;
pub mod image;
pub mod scene;
pub mod scenes;

pub use canvas::Canvas;
pub use image::{decode_png, encode_png, Bitmap};
pub use scene::{Align, Region, Scene, TextItem};
pub use scenes::{controls_scene, window_scene};
