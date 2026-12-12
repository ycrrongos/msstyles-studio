//! Core of msstyles-studio: read Vista+ visual styles, expose a
//! class/part/state/property model, and (later) render preview scenes.

pub mod color;
pub mod edit;
pub mod resource;
pub mod fs;
pub mod help;
pub mod images;
pub mod json;
pub mod package;
pub mod platform;
pub mod render;
pub mod session;
pub mod tables;
pub mod vista;
pub mod web;

pub use color::{Color, Margins, Rect};
pub use platform::Platform;
pub use session::{SceneKind, Session};
pub use tables::Tables;
pub use vista::{VistaError, VisualStyle};
