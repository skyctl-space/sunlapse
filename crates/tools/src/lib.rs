//! Running a session's stages. ffmpeg, and PixInsight for those who want it, are separate programs, started and watched here; nothing of them
//! is linked.

mod average;
pub mod config;
pub mod develop;
mod encoder;
pub mod export;
pub mod extras;
pub mod frame;
mod overlay;
pub mod page;
pub mod pictures;
pub mod pipeline;
pub mod pixinsight;
pub mod process;
pub mod recorded;
pub mod render;
pub mod state;
pub mod videos;

pub use config::Config;
pub use encoder::Encoding;
pub use pipeline::{Event, Pipeline};
pub use process::Stopped;
