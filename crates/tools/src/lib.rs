//! Running a session's stages. ImPPG, PixInsight and ffmpeg are separate programs, started and watched here; nothing of theirs is linked.

pub mod colour;
pub mod config;
pub mod imppg;
pub mod pipeline;
pub mod pixinsight;
pub mod process;
pub mod render;
pub mod settings;

pub use config::Config;
pub use pipeline::{Event, Pipeline};
pub use process::Stopped;
