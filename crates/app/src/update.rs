//! New versions: looking for one, and putting it in the place of this one when the user says so (ADR 0017). An update must be signed with our
//! key, or it is refused.

use crate::{review, Shared};
use serde::{Deserialize, Serialize};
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

/// All releases, with the test versions, which GitHub calls pre-releases. Drafts are only shown to those who make the releases.
const RELEASES: &str = "https://api.github.com/repos/skyctl-space/sunlapse/releases?per_page=20";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// Where the newest of the releases tells about itself.
fn newest(all: &[Release]) -> Option<&str> {
    let version = |r: &Release| semver::Version::parse(r.tag_name.trim_start_matches('v')).ok();
    let about = |r: &Release| r.assets.iter().position(|a| a.name == "latest.json");
    let good = all.iter().filter(|r| !r.draft).filter_map(|r| Some((version(r)?, &r.assets[about(r)?])));
    good.max_by(|a, b| a.0.cmp(&b.0)).map(|(_, a)| a.browser_download_url.as_str())
}

async fn releases() -> reqwest::Result<Vec<Release>> {
    // the updater takes the same before it asks (deprecated or not); this fails only when there is one already
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let ask = reqwest::Client::builder().user_agent("sunlapse").timeout(std::time::Duration::from_secs(20)).build()?;
    ask.get(RELEASES).header("Accept", "application/vnd.github+json").send().await?.error_for_status()?.json().await
}

/// Looks for a newer version, and with `tests` also among the test versions.
#[tauri::command]
pub async fn look_for_update(app: AppHandle, found: State<'_, Found>, tests: bool) -> Result<Option<Newer>, String> {
    let mut look = app.updater_builder();
    if tests {
        let all = releases().await.map_err(|e| e.to_string())?;
        if let Some(url) = newest(&all) {
            look = look.endpoints(vec![url.parse().map_err(|_| "the release has a strange address")?]).map_err(|e| e.to_string())?;
        }
    }
    let u = look.build().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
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
    sunlapse_tools::process::go_outside();
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "asks GitHub"]
    fn the_releases_on_github_can_be_read() {
        let all = tauri::async_runtime::block_on(releases()).unwrap();
        let url = newest(&all).unwrap();
        assert!(url.starts_with("https://github.com/skyctl-space/sunlapse/releases/download/v") && url.ends_with("/latest.json"), "{url}");
        println!("{url}");
    }

    #[test]
    fn a_test_version_is_found_by_its_number() {
        let all: Vec<Release> = serde_json::from_str(
            r#"[
            {"tag_name": "v1.0.0-beta.9", "draft": true, "assets": [{"name": "latest.json", "browser_download_url": "draft"}]},
            {"tag_name": "v1.0.0-beta.2", "prerelease": false, "assets": [{"name": "latest.json", "browser_download_url": "two"}]},
            {"tag_name": "v1.0.0-beta.10", "prerelease": true, "assets": [{"name": "a.dmg", "browser_download_url": "x"}, {"name": "latest.json", "browser_download_url": "ten"}]},
            {"tag_name": "v1.0.0-beta.11", "assets": []},
            {"tag_name": "trial", "assets": [{"name": "latest.json", "browser_download_url": "no"}]}]"#,
        )
        .unwrap();
        assert_eq!(newest(&all), Some("ten"));
        assert_eq!(newest(&[]), None);
    }
}
