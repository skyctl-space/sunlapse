//! The window around `sunlapse-review`: it passes calls and pictures on, and opens the file dialog and the video (ADR 0010).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod place;
mod tried;
mod update;
mod words;

use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, OnceLock};
use sunlapse_review::{to_open, Review};
use sunlapse_tools::{
    export::{Export, MARKS},
    pictures::Pictures,
    process::outside,
    Config,
};
use tauri::http::{Request, Response};
use tauri::{Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};

/// The pages that the window can open in the browser, and no others.
const PAGES: [(&str, &str); 9] = [
    ("project", "https://github.com/skyctl-space/sunlapse"),
    ("walkthrough", "https://skyctl.space/sunlapse/manual/first-timelapse.html"),
    ("guide", "https://skyctl.space/sunlapse/manual/"),
    ("install", "https://skyctl.space/sunlapse/manual/install.html"),
    ("issues", "https://github.com/skyctl-space/sunlapse/issues"),
    ("releases", "https://github.com/skyctl-space/sunlapse/releases"),
    ("sponsor", "https://github.com/sponsors/ddompe"),
    ("skyctl", "https://github.com/skyctl-space/skyctl"),
    ("imppg", "https://github.com/GreatAttractor/imppg"),
];

/// The review, or why there is none: a mistake in the settings is shown in the window. It is made at the first call and not before the
/// window opens, because macOS may stop the program there to ask whether it may read an external drive.
type Shared = Arc<OnceLock<Result<Review, String>>>;

fn review(r: &Shared) -> Result<&Review, String> {
    r.get_or_init(|| Config::load().map(Review::new).map_err(|e| format!("{e:#}"))).as_ref().map_err(Clone::clone)
}

#[tauri::command(async)]
fn call(app: tauri::AppHandle, r: State<Shared>, name: &str, args: Value) -> Result<Value, String> {
    let answer = review(&r).and_then(|r| r.call(name, &args).map_err(|e| format!("{e:#}")));
    if name == "work" || answer.is_err() {
        tried::tried(&app, &answer);
    }
    answer
}

/// An English text in the language of the window.
fn say(app: &tauri::AppHandle, english: &str) -> String {
    app.state::<words::Words>().of(english)
}

/// A window for choosing a file. On Linux it would begin with the files used last, which are none of ours, and without a folder that can be
/// chosen, so it begins at home.
fn dialog(app: &tauri::AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let d = app.dialog().file();
    match app.path().home_dir() {
        Ok(home) if cfg!(target_os = "linux") => d.set_directory(home),
        _ => d,
    }
}

#[tauri::command(async)]
fn choose_look(app: tauri::AppHandle) -> Option<String> {
    let f = dialog(&app).add_filter(say(&app, "Adjustments or ImPPG settings"), &["json", "xml", "xpsm"]).blocking_pick_file()?;
    Some(f.into_path().ok()?.to_string_lossy().to_string())
}

/// Lets the user choose a folder, or a program (on a Mac, an application).
#[tauri::command(async)]
fn choose_path(app: tauri::AppHandle, what: &str, title: &str) -> Option<String> {
    let d = dialog(&app).set_title(title);
    let f = match what {
        "folder" => d.blocking_pick_folder()?,
        "icons" => d.add_filter(say(&app, "Process icons"), &["xpsm"]).blocking_pick_file()?,
        _ if cfg!(target_os = "macos") => d.set_directory("/Applications").add_filter(say(&app, "Applications"), &["app"]).blocking_pick_file()?,
        _ if cfg!(windows) => d.add_filter(say(&app, "Programs"), &["exe"]).blocking_pick_file()?,
        _ => d.set_directory("/usr/bin").blocking_pick_file()?,
    };
    Some(f.into_path().ok()?.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn choose_logo(app: tauri::AppHandle) -> Option<String> {
    let ends = MARKS.map(|m| m.0);
    let f = dialog(&app).set_title(say(&app, "Choose a logo")).add_filter(say(&app, "Pictures"), &ends).blocking_pick_file()?;
    Some(f.into_path().ok()?.to_string_lossy().to_string())
}

/// Asks where an exported video goes. It begins in the folder used last, or in that of the day.
#[tauri::command(async)]
fn choose_export(app: tauri::AppHandle, r: State<Shared>, date: &str, how: Export, folder: Option<&str>) -> Result<Option<String>, String> {
    let (own, name) = review(&r)?.export_name(date, &how).map_err(|e| format!("{e:#}"))?;
    let folder = folder.map(Path::new).filter(|f| f.is_dir()).unwrap_or(&own);
    let text = |f: Option<tauri_plugin_dialog::FilePath>| f.and_then(|f| f.into_path().ok()).map(|f| f.to_string_lossy().to_string());
    if how.page.is_some() {
        let d = app.dialog().file().set_title(say(&app, "Choose where the folder with the web page goes")).set_directory(folder);
        return Ok(text(d.set_can_create_directories(true).blocking_pick_folder()));
    }
    let d = app.dialog().file().set_title(say(&app, "Save the copy")).set_directory(folder).set_file_name(name);
    let d = if how.gif.is_some() { d.add_filter("GIF", &["gif"]) } else { d.add_filter(say(&app, "Video"), &["mp4", "mov"]) };
    Ok(text(d.blocking_save_file()))
}

/// Asks where exported pictures go: for one frame its file, otherwise the folder in which a new one is made for them.
#[tauri::command(async)]
fn choose_pictures(
    app: tauri::AppHandle,
    r: State<Shared>,
    date: &str,
    how: Pictures,
    still: Option<&str>,
    folder: Option<&str>,
) -> Result<Option<String>, String> {
    let folder = folder.map(Path::new).filter(|f| f.is_dir());
    let d = dialog(&app);
    let f = if let Some(frame) = still {
        let (own, name) = review(&r)?.still_name(date, &how, frame).map_err(|e| format!("{e:#}"))?;
        let d = d.set_title(say(&app, "Export this frame")).set_directory(folder.unwrap_or(&own)).set_file_name(name);
        d.add_filter(how.kind(), how.ends()).blocking_save_file()
    } else {
        let d = d.set_title(say(&app, "Choose where the folder with the pictures goes")).set_can_create_directories(true);
        if let Some(f) = folder { d.set_directory(f) } else { d }.blocking_pick_folder()
    };
    Ok(f.and_then(|f| f.into_path().ok()).map(|f| f.to_string_lossy().to_string()))
}

/// Opens a frame in the user's own PixInsight, the one that runs already if there is one.
#[tauri::command(async)]
fn open_in_pixinsight(r: State<Shared>, date: &str, frame: &str, alone: bool) -> Result<(), String> {
    let (program, file) = review(&r)?.for_pixinsight(date, frame, alone).map_err(|e| format!("{e:#}"))?;
    open_with(&program, &file)
}

/// Opens the picture that was exported last in the program that the user chose for that.
#[tauri::command(async)]
fn exported_in_editor(r: State<Shared>) -> Result<(), String> {
    let (program, file) = review(&r)?.exported_for_editor().map_err(|e| format!("{e:#}"))?;
    open_with(&program, &file)
}

fn open_with(program: &Path, file: &Path) -> Result<(), String> {
    let failed = |why: String| format!("{} could not be opened: {why}", program.display());
    // on a Mac it is the bundle that is opened; Siril crashes when it is started with a file in another way
    if let (true, Some(app)) = (cfg!(target_os = "macos"), program.ancestors().find(|a| a.extension().is_some_and(|e| e == "app"))) {
        let o = Command::new("open").arg("-a").arg(app).arg(file).output().map_err(|e| failed(e.to_string()))?;
        return if o.status.success() { Ok(()) } else { Err(failed(String::from_utf8_lossy(&o.stderr).trim().into())) };
    }
    let mut c = Command::new(program);
    outside(&mut c);
    c.arg(file).spawn().map(|_| ()).map_err(|e| failed(e.to_string()))
}

/// Opens one of our pages in the browser.
#[tauri::command(async)]
fn open_page(page: &str) -> Result<(), String> {
    let p = PAGES.iter().find(|p| p.0 == page).ok_or("there is no such page")?;
    hand_over(Path::new(p.1), false)
}

/// Opens a map of the Sun of a day (YYYY-MM-DD) in the browser, to find north by it.
#[tauri::command(async)]
fn open_sun_map(day: &str) -> Result<(), String> {
    let number: String = day.split('-').collect();
    if day.len() != 10 || number.len() != 8 || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err("the day of these pictures is not known".into());
    }
    hand_over(Path::new(&format!("https://solarmonitor.org/?date={number}")), false)
}

/// Gives a file to the program that opens such files, or shows it in the file manager.
fn hand_over(file: &Path, show: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if show && show_in_file_manager(file).is_ok() {
        return Ok(());
    }
    let mut c = Command::new(if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    });
    match show {
        true if cfg!(target_os = "macos") => c.arg("-R").arg(file),
        #[cfg(windows)]
        true => std::os::windows::process::CommandExt::raw_arg(&mut c, format!("/select,\"{}\"", file.display())),
        #[cfg(not(windows))]
        true => c.arg(file.parent().unwrap_or(file)),
        false => c.arg(file),
    };
    outside(&mut c);
    let ok = c.status().map_err(|e| e.to_string())?.success();
    // the Explorer reports a failure whatever it did
    (ok || cfg!(windows)).then_some(()).ok_or_else(|| format!("{} could not be opened", file.display()))
}

/// Asks the file manager to show a file in its folder. Those of the usual desktops can; without one, the folder is opened instead.
#[cfg(target_os = "linux")]
fn show_in_file_manager(file: &Path) -> Result<(), gio::glib::Error> {
    use gio::prelude::{FileExt, ToVariant};
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let what = (vec![gio::File::for_path(file).uri().to_string()], "").to_variant();
    let (name, at) = ("org.freedesktop.FileManager1", "/org/freedesktop/FileManager1");
    let (flags, wait) = (gio::DBusCallFlags::NONE, 10_000);
    bus.call_sync(Some(name), at, name, "ShowItems", Some(&what), None, flags, wait, gio::Cancellable::NONE).map(|_| ())
}

#[tauri::command(async)]
fn open_video(r: State<Shared>, date: &str, exported: bool) -> Result<(), String> {
    let r = review(&r)?;
    hand_over(&to_open(if exported { r.exported() } else { r.video(date) }.map_err(|e| format!("{e:#}"))?), false)
}

/// Shows the video, what was exported last or the settings in use in the file manager.
#[tauri::command(async)]
fn reveal(r: State<Shared>, date: &str, what: &str) -> Result<(), String> {
    let r = review(&r)?;
    let f = match what {
        "video" => r.video(date),
        "exported" => r.exported(),
        _ => r.settings_file(date, what),
    };
    hand_over(&f.map_err(|e| format!("{e:#}"))?, true)
}

/// Shows a copy of the video, or the folder with its files, in the file manager.
#[tauri::command(async)]
fn reveal_extra(r: State<Shared>, date: &str, file: &str) -> Result<(), String> {
    hand_over(&review(&r)?.extra(date, file).map_err(|e| format!("{e:#}"))?, true)
}

/// Plays a copy of the video in the program that opens such files; a web page is for the browser.
#[tauri::command(async)]
fn open_extra(r: State<Shared>, date: &str, file: &str) -> Result<(), String> {
    hand_over(&to_open(review(&r)?.extra(date, file).map_err(|e| format!("{e:#}"))?), false)
}

/// `frame://localhost/DATE/FRAME/PICTURE/SETTINGS[?thumb|full&contrast]`, or `frame://localhost/logo?FILE`
fn picture(r: &Shared, q: &Request<Vec<u8>>) -> Result<(&'static str, Vec<u8>), String> {
    review(r)?.at(q.uri().path(), q.uri().query().unwrap_or("")).map_err(|e| format!("{e:#}"))
}

/// The usual menu of a Mac, with our own window about the program, the settings and the help in it.
#[cfg(target_os = "macos")]
fn menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, HELP_SUBMENU_ID};
    let m = Menu::default(app)?;
    let item = |id: &str, text: &str, key: Option<&str>| MenuItem::with_id(app, id, text, true, key);
    if let Some(own) = m.items()?.first().and_then(|i| i.as_submenu()) {
        own.remove_at(0)?;
        own.insert(&item("about", "About SunLapse", None)?, 0)?;
        own.insert(&item("update", "Check for Updates…", None)?, 1)?;
        own.insert(&PredefinedMenuItem::separator(app)?, 2)?;
        own.insert(&item("settings", "Settings…", Some("CmdOrCtrl+,"))?, 3)?;
    }
    if let Some(help) = m.get(HELP_SUBMENU_ID).as_ref().and_then(|i| i.as_submenu()) {
        help.append(&item("help", "Help and Keys", None)?)?;
        help.append(&item("walkthrough", "Your First Timelapse", None)?)?;
        help.append(&item("guide", "SunLapse Manual", None)?)?;
        help.append(&PredefinedMenuItem::separator(app)?)?;
        help.append(&item("project", "SunLapse on GitHub", None)?)?;
        help.append(&item("issues", "Report a Problem", None)?)?;
        help.append(&item("sponsor", "Sponsor SunLapse", None)?)?;
    }
    Ok(m)
}

fn main() {
    let app = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let app = app.menu(menu).on_menu_event(|app, e| {
        let id = e.id().as_ref();
        if let ("about" | "settings" | "help" | "update", Some(w)) = (id, app.get_webview_window("main")) {
            let _ = w.eval(format!("fromMenu('{id}')"));
        } else if PAGES.iter().any(|p| p.0 == id) {
            let _ = open_page(id);
        }
    });
    #[cfg_attr(not(target_os = "macos"), expect(unused_mut))]
    let mut context = tauri::generate_context!();
    #[cfg(target_os = "macos")]
    let app = match place::stuck() {
        Some(from) => {
            let windows = &mut context.config_mut().app.windows;
            *windows = windows.iter().map(place::window).collect();
            app.manage(place::Stuck(from))
        }
        None => app,
    };
    app.plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // the window opens again where it was, and as large
        .plugin(tauri_plugin_window_state::Builder::default().with_denylist(&["place"]).build())
        .manage(Shared::default())
        .manage(update::Found::default())
        .manage(words::Words::default())
        .register_asynchronous_uri_scheme_protocol("frame", |c, q, answer| {
            let r = c.app_handle().state::<Shared>().inner().clone();
            // decoding takes a while; the window must not wait for it
            tauri::async_runtime::spawn_blocking(move || {
                let (code, kind, body) = match picture(&r, &q) {
                    Ok((kind, b)) => (200, kind, b),
                    Err(e) => (404, "text/plain; charset=utf-8", e.into_bytes()),
                };
                let b = Response::builder().status(code).header("Content-Type", kind).header("Access-Control-Allow-Origin", "*");
                answer.respond(b.body(body).expect("a valid response"));
            });
        })
        .invoke_handler(tauri::generate_handler![
            call,
            choose_look,
            choose_path,
            choose_logo,
            choose_export,
            choose_pictures,
            exported_in_editor,
            open_in_pixinsight,
            open_page,
            open_sun_map,
            open_extra,
            open_video,
            reveal,
            reveal_extra,
            update::look_for_update,
            update::update,
            words::words,
            #[cfg(target_os = "macos")]
            place::place_there,
            #[cfg(target_os = "macos")]
            place::place_go,
            #[cfg(target_os = "macos")]
            place::place_quit
        ])
        .build(context)
        .expect("the window could not be opened")
        .run(|app, e| {
            // ffmpeg must not go on without a window that shows them
            if let (tauri::RunEvent::Exit, Some(Ok(r))) = (e, app.state::<Shared>().get()) {
                r.close();
            }
        });
}
