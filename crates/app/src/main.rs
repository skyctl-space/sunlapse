//! The window around `sunlapse-review`: it passes calls and pictures on, and opens the file dialog, the video and the programs to tune with (ADR 0010).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::path::Path;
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

/// Gives a file to the program that opens such files, or shows it in the file manager.
fn hand_over(file: &Path, show: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    match (show, cfg!(target_os = "macos")) {
        (true, true) => c.arg("-R").arg(file),
        (true, false) => c.arg(file.parent().unwrap_or(file)),
        (false, _) => c.arg(file),
    };
    let ok = c.status().map_err(|e| e.to_string())?.success();
    ok.then_some(()).ok_or_else(|| format!("{} could not be opened", file.display()))
}

#[tauri::command(async)]
fn open_video(r: State<Shared>, date: &str, full: bool) -> Result<(), String> {
    hand_over(&review(&r)?.video(date, full).map_err(|e| format!("{e:#}"))?, false)
}

/// Shows the video or a program's settings file in the Finder.
#[tauri::command(async)]
fn reveal(r: State<Shared>, date: &str, what: &str) -> Result<(), String> {
    let r = review(&r)?;
    let f = if what == "video" { r.video(date, false) } else { r.settings_file(date, what) };
    hand_over(&f.map_err(|e| format!("{e:#}"))?, true)
}

/// Opens a frame in ImPPG or PixInsight. One that is already running gets the frame. Returns whether it was running.
#[tauri::command(async)]
fn tune(r: State<Shared>, date: &str, frame: &str, program: &str) -> Result<bool, String> {
    let t = review(&r)?.to_tune(date, frame, program).map_err(|e| format!("{e:#}"))?;
    if !cfg!(target_os = "macos") {
        return std::process::Command::new(&t.program).arg(&t.picture).spawn().map(|_| false).map_err(|e| e.to_string());
    }
    // the settings go along only when the program starts: in one that is open, somebody may be changing them
    let running = std::process::Command::new("pgrep").arg("-f").arg(t.program.join("Contents/MacOS")).output();
    let running = running.is_ok_and(|o| o.status.success());
    let settings = t.settings.filter(|_| !running);
    let ok = std::process::Command::new("open").arg("-a").arg(&t.program).arg(&t.picture).args(settings).status().map_err(|e| e.to_string())?;
    ok.success().then_some(running).ok_or_else(|| format!("{} could not be opened", t.program.display()))
}

/// `frame://localhost/DATE/FRAME/PICTURE/SETTINGS[?thumb|full&contrast]`
fn picture(r: &Shared, q: &Request<Vec<u8>>) -> Result<Vec<u8>, String> {
    let path = q.uri().path().trim_matches('/').to_string();
    let [date, frame, show, key] = path.split('/').collect::<Vec<_>>()[..] else { return Err("which picture?".into()) };
    review(r)?.picture_at(date, frame, show, key, q.uri().query().unwrap_or("")).map_err(|e| format!("{e:#}"))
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
        .invoke_handler(tauri::generate_handler![call, choose_look, open_video, reveal, tune])
        .build(tauri::generate_context!())
        .expect("the window could not be opened")
        .run(|app, e| {
            // the programs that were started must not go on without a window that shows them
            if let (tauri::RunEvent::Exit, Some(Ok(r))) = (e, app.state::<Shared>().get()) {
                r.close();
            }
        });
}
