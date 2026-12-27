//! Whether the finished app works at all: the release workflow starts it once with `SUNLAPSE_TRY`, the name of a file (`scripts/try-app.sh`).
//! The answer goes into that file, because a program with a window has no output on Windows, and then the app ends.

use serde_json::Value;
use sunlapse_tools::{process, Config};
use tauri::{AppHandle, Manager};

/// Called with what the window got when it asked for the running work. It does so after it has shown the list of days, so its page, its
/// scripts and the way to Rust and back have worked by then.
pub fn tried(app: &AppHandle, answer: &Result<Value, String>) {
    let Some(file) = std::env::var_os("SUNLAPSE_TRY") else { return };
    let result = answer.as_ref().map_err(Clone::clone).and_then(|_| look(app));
    let (text, code) = match result {
        Ok(ffmpeg) => (format!("SunLapse {} shows its window, with {ffmpeg}\n", app.package_info().version), 0),
        Err(e) => (format!("{e}\n"), 1),
    };
    let written = std::fs::write(file, text);
    app.exit(if written.is_ok() { code } else { 1 });
}

/// The window must be on the screen, and the ffmpeg that is packed with the app must start.
fn look(app: &AppHandle) -> Result<String, String> {
    let window = app.get_webview_window("main").ok_or("there is no window")?;
    if !window.is_visible().map_err(|e| e.to_string())? {
        return Err("the window is not visible".into());
    }
    let ffmpeg = Config::own_ffmpeg().ok_or("there is no ffmpeg in the app")?;
    let out = process::command(&ffmpeg).arg("-version").output().map_err(|e| format!("{} does not start: {e}", ffmpeg.display()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    match text.lines().next() {
        Some(first) if out.status.success() => Ok(first.to_string()),
        _ => Err(format!("ffmpeg fails, {}: {}", out.status, String::from_utf8_lossy(&out.stderr))),
    }
}
