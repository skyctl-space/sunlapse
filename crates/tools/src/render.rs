//! The video of a day, with ffmpeg: every pixel of the finished pictures, in HEVC with 10 bits.

use crate::encoder::Encoding;
use crate::process;
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub(crate) const TAGS: [&str; 9] = ["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart", "-an"];

/// One line of ffmpeg's list of pictures; a quote in a name is closed, escaped and opened again.
pub(crate) fn list(files: &[PathBuf], fps: f64) -> String {
    let mut s = String::from("ffconcat version 1.0\n");
    for f in files {
        s += &format!("file '{}'\nduration {:.6}\n", f.display().to_string().replace('\'', "'\\''"), 1.0 / fps);
    }
    s
}

/// The name of a video while it is made.
pub(crate) fn part(p: &Path) -> PathBuf {
    p.with_file_name(format!(".{}", p.file_name().unwrap_or_default().to_string_lossy()))
}

/// Only a finished video replaces the last one.
pub(crate) fn put_in_place(made: Result<()>, to: &Path) -> Result<()> {
    let r = made.and_then(|_| Ok(std::fs::rename(part(to), to)?));
    if r.is_err() {
        let _ = std::fs::remove_file(part(to));
    }
    r
}

pub fn render(ffmpeg: &Path, files: &[PathBuf], fps: f64, how: Encoding, to: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    ensure!(!files.is_empty(), "there are no pictures to make a video of");
    ensure!((1.0..=240.0).contains(&fps), "{fps} pictures per second is not usable");
    let l = to.with_extension("ffconcat");
    std::fs::write(&l, list(files, fps))?;
    let r = how.with(|encoder| {
        let mut c = process::command(ffmpeg);
        c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-progress", "pipe:1", "-f", "concat", "-safe", "0", "-i"]).arg(&l);
        c.args([
            "-vf",
            &format!(
                "fps={fps},crop=trunc(iw/2)*2:trunc(ih/2)*2,scale=flags=lanczos:out_color_matrix=bt709:out_range=tv,setsar=1,format=yuv420p10le"
            ),
        ]);
        c.args(encoder.full()).args(TAGS).arg(part(to));
        process::run(&mut c, stop, |line| {
            if let Some(n) = line.strip_prefix("frame=").and_then(|v| v.trim().parse::<f64>().ok()) {
                progress((n / files.len() as f64).min(1.0));
            }
        })
    });
    let _ = std::fs::remove_file(l);
    put_in_place(r, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_quotes_are_escaped() {
        assert!(list(&["/a/it's.jpeg".into()], 25.0).contains("file '/a/it'\\''s.jpeg'\nduration 0.040000\n"));
    }
}
