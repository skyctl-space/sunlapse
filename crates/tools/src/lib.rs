//! Running a session's stages. Only ffmpeg is a separate program, started and watched here; nothing of it is linked.

pub mod config;
pub mod develop;
pub mod export;
pub mod pipeline;
pub mod process;
pub mod render;

pub use config::Config;
pub use pipeline::{Event, Pipeline};
pub use process::Stopped;
