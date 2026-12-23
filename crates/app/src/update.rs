//! New versions: looking for one, and putting it in the place of this one when the user says so (ADR 0017). An update must be signed with our
//! key, or it is refused.

use crate::{review, Shared};
use serde::Serialize;
use std::sync::Mutex;
use sunlapse_review::version_name;
use tauri::{ipc::Channel, AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The version that was found last.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Newer {
    version: String,
    name: String,
    notes: String,
}

#[tauri::command]
pub async fn look_for_update(app: AppHandle, found: State<'_, Found>) -> Result<Option<Newer>, String> {
    let u = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let newer = u.as_ref().map(|u| Newer { version: u.version.clone(), name: version_name(&u.version), notes: u.body.clone().unwrap_or_default() });
    *found.0.lock().unwrap_or_else(|e| e.into_inner()) = u;
    Ok(newer)
}

/// Loads the version that was found, puts it in place and starts it. `progress` gets how much is loaded, from 0 to 1.
#[tauri::command]
pub async fn update(app: AppHandle, found: State<'_, Found>, r: State<'_, Shared>, progress: Channel<f64>) -> Result<(), String> {
    let u = found.0.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or("there is no new version")?;
    let free = |r: &Shared| if review(r).is_ok_and(|r| r.is_working()) { Err("Wait until the video is made".to_string()) } else { Ok(()) };
    free(&r)?;
    let mut have = 0;
    let part = |n: usize, all: Option<u64>| {
        have += n;
        if let Some(all) = all.filter(|a| *a > 0) {
            let _ = progress.send((have as f64 / all as f64).min(1.0));
        }
    };
    let new = u.download(part, || {}).await.map_err(|e| e.to_string())?;
    // a video could have been started meanwhile
    free(&r)?;
    // on Windows this ends the program, and the installer starts the new one
    u.install(new).map_err(|e| e.to_string())?;
    app.restart()
}
