//! The window around `sunlapse-review`: it passes calls and pictures on, and opens the file dialog and the video (ADR 0010).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::sync::{Arc, OnceLock};
use sunlapse_review::Review;
use sunlapse_tools::Config;
use tauri::http::{Request, Response};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

/// The review, or why there is none: a mistake in the settings is shown in the window. It is made at the first call and not before the
/// window opens, because macOS may stop the program there to ask whether it may read an external drive.
type Shared = Arc<OnceLock<Result<Review, String>>>;

fn review(r: &Shared) -> Result<&Review, String> {
    r.get_or_init(|| Config::load().map(Review::new).map_err(|e| format!("{e:#}"))).as_ref().map_err(Clone::clone)
}

#[tauri::command(async)]
fn call(r: State<Shared>, name: &str, args: Value) -> Result<Value, String> {
    review(&r)?.call(name, &args).map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
fn choose_look(app: tauri::AppHandle) -> Option<String> {
    let f = app.dialog().file().add_filter("ImPPG settings or PixInsight process icons", &["xml", "xpsm"]).blocking_pick_file()?;
    Some(f.into_path().ok()?.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn open_video(r: State<Shared>, date: &str) -> Result<(), String> {
    let v = review(&r)?.video(date).map_err(|e| format!("{e:#}"))?;
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener)
        .arg(&v)
        .status()
        .map_err(|e| e.to_string())
        .and_then(|s| s.success().then_some(()).ok_or_else(|| format!("{} could not be opened", v.display())))
}

/// Opens a frame in ImPPG or PixInsight. One that is already running gets the frame.
#[tauri::command(async)]
fn tune(r: State<Shared>, date: &str, frame: usize, program: &str) -> Result<(), String> {
    let (p, mut files) = review(&r)?.to_tune(date, frame, program).map_err(|e| format!("{e:#}"))?;
    let mut c = std::process::Command::new(if cfg!(target_os = "macos") { "open".as_ref() } else { p.as_path() });
    if cfg!(target_os = "macos") {
        // the settings go along only when ImPPG starts: in one that is open, somebody may be changing them
        let running = std::process::Command::new("pgrep").arg("-f").arg(p.join("Contents/MacOS")).output();
        if running.is_ok_and(|o| o.status.success()) {
            files.truncate(1);
        }
        c.arg("-a").arg(&p).args(&files);
        let ok = c.status().map_err(|e| e.to_string())?.success();
        return ok.then_some(()).ok_or_else(|| format!("{} could not be opened", p.display()));
    }
    c.arg(&files[0]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// `frame://localhost/DATE/FRAME/PICTURE[?contrast]`
fn picture(r: &Shared, q: &Request<Vec<u8>>) -> Result<Vec<u8>, String> {
    let path = q.uri().path().trim_matches('/').to_string();
    let [date, frame, show] = path.split('/').collect::<Vec<_>>()[..] else { return Err("which picture?".into()) };
    let frame = frame.parse().map_err(|_| "which frame?")?;
    review(r)?.picture(date, frame, show, q.uri().query() == Some("contrast")).map_err(|e| format!("{e:#}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared::default())
        .register_asynchronous_uri_scheme_protocol("frame", |c, q, answer| {
            let r = c.app_handle().state::<Shared>().inner().clone();
            // decoding takes a while; the window must not wait for it
            tauri::async_runtime::spawn_blocking(move || {
                let (code, kind, body) = match picture(&r, &q) {
                    Ok(b) => (200, "image/jpeg", b),
                    Err(e) => (404, "text/plain; charset=utf-8", e.into_bytes()),
                };
                let b = Response::builder().status(code).header("Content-Type", kind).header("Access-Control-Allow-Origin", "*");
                answer.respond(b.body(body).expect("a valid response"));
            });
        })
        .invoke_handler(tauri::generate_handler![call, choose_look, open_video, tune])
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
