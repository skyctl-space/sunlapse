//! The videos, with ffmpeg: 1080p H.264 for sharing and, if wanted, the full picture in HEVC.

use crate::process;
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

/// One line of ffmpeg's list of pictures; a quote in a name is closed, escaped and opened again.
fn list(files: &[PathBuf], fps: f64) -> String {
    let mut s = String::from("ffconcat version 1.0\n");
    for f in files {
        s += &format!("file '{}'\nduration {:.6}\n", f.display().to_string().replace('\'', "'\\''"), 1.0 / fps);
    }
    s
}

pub fn render(
    ffmpeg: &Path,
    files: &[PathBuf],
    fps: f64,
    small: &Path,
    full: Option<&Path>,
    stop: &AtomicBool,
    progress: &dyn Fn(f64),
) -> Result<()> {
    ensure!(!files.is_empty(), "there are no pictures to make a video of");
    ensure!((1.0..=240.0).contains(&fps), "{fps} pictures per second is not usable");
    let l = small.with_extension("ffconcat");
    std::fs::write(&l, list(files, fps))?;
    let part = |p: &Path| p.with_file_name(format!(".{}", p.file_name().unwrap_or_default().to_string_lossy()));
    let colours = "out_color_matrix=bt709:out_range=tv";
    let mut c = Command::new(ffmpeg);
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-progress", "pipe:1", "-f", "concat", "-safe", "0", "-i"]).arg(&l);
    let tags = ["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart", "-an"];
    let rate = format!("fps={fps}");
    c.args(["-map", "0:v", "-vf", &format!("{rate},scale=1920:1080:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos:{colours},pad=1920:1080:-1:-1,setsar=1,format=yuv420p")]);
    c.args(["-c:v", "libx264", "-preset", "slow", "-crf", "16"]).args(tags).arg(part(small));
    if let Some(f) = full {
        c.args(["-map", "0:v", "-vf", &format!("{rate},crop=trunc(iw/2)*2:trunc(ih/2)*2,scale=flags=lanczos:{colours},setsar=1,format=yuv420p10le")]);
        c.args(["-c:v", "libx265", "-preset", "medium", "-crf", "15", "-tag:v", "hvc1", "-x265-params", "log-level=error"]).args(tags).arg(part(f));
    }
    let r = process::run(&mut c, stop, |line| {
        if let Some(n) = line.strip_prefix("frame=").and_then(|v| v.trim().parse::<f64>().ok()) {
            progress((n / files.len() as f64).min(1.0));
        }
    });
    let _ = std::fs::remove_file(l);
    if r.is_err() {
        [Some(small), full].into_iter().flatten().for_each(|p| _ = std::fs::remove_file(part(p)));
    }
    r?;
    // only a finished video replaces the last one
    for p in [Some(small), full].into_iter().flatten() {
        std::fs::rename(part(p), p)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_quotes_are_escaped() {
        assert!(list(&["/a/it's.jpeg".into()], 25.0).contains("file '/a/it'\\''s.jpeg'\nduration 0.040000\n"));
    }
}
