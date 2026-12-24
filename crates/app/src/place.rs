//! On a Mac, SunLapse opened from its disk image cannot replace itself with a new version: nothing can be written there. So it does not
//! open there, and offers to copy itself to Applications (ADR 0017).

use semver::Version;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use sunlapse_review::version_name;
use tauri::utils::config::WindowConfig;
use tauri::{AppHandle, State, WebviewUrl};

/// The application that this program is in, when it is where nothing can be written: on the disk image, or in the hidden place from which
/// macOS runs an application that was downloaded and not moved yet.
pub fn stuck() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let app = program.ancestors().find(|a| a.extension().is_some_and(|e| e == "app"))?;
    read_only(app).then(|| app.to_path_buf())
}

/// Whether a file is on a disk that refuses every change.
fn read_only(p: &Path) -> bool {
    let Ok(p) = CString::new(p.as_os_str().as_bytes()) else { return false };
    let mut disk = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `p` ends with a zero and lives through the call, and `disk` is read only after the call has filled it
    unsafe { libc::statfs(p.as_ptr(), disk.as_mut_ptr()) == 0 && disk.assume_init().f_flags & libc::MNT_RDONLY as u32 != 0 }
}

/// Where the application comes from, for the window that asks.
pub struct Stuck(pub PathBuf);

impl Stuck {
    fn to(&self) -> PathBuf {
        Path::new("/Applications").join(self.0.file_name().unwrap_or_default())
    }
}

/// The window that opens in place of the usual one.
pub fn window(usual: &WindowConfig) -> WindowConfig {
    WindowConfig {
        label: "place".into(),
        url: WebviewUrl::App("place.html".into()),
        width: 520.0,
        height: 250.0,
        min_width: None,
        min_height: None,
        resizable: false,
        maximizable: false,
        center: true,
        ..usual.clone()
    }
}

/// The version in Applications, if it is not older than this one. Then nothing is copied.
fn there(app: &AppHandle, to: &Path) -> Option<Version> {
    version_of(to).filter(|v| *v >= app.package_info().version)
}

#[tauri::command(async)]
pub fn place_there(app: AppHandle, from: State<Stuck>) -> Option<String> {
    there(&app, &from.to()).map(|v| version_name(&v.to_string()))
}

/// Copies the application where that is needed, opens it there, and ends this one.
#[tauri::command(async)]
pub fn place_go(app: AppHandle, from: State<Stuck>) -> Result<(), String> {
    let to = from.to();
    if there(&app, &to).is_none() {
        copy(&from.0, &to)?;
    }
    open_after(std::process::id(), &to)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn place_quit(app: AppHandle) {
    app.exit(0);
}

/// The version of an application, if it is there.
fn version_of(app: &Path) -> Option<Version> {
    let o = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output();
    Version::parse(String::from_utf8_lossy(&o.ok().filter(|o| o.status.success())?.stdout).trim()).ok()
}

/// Puts a copy in place, and an older one there out of the way. If something goes wrong, the older one stays.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let beside = |what: &str| to.with_file_name(format!(".{}-{what}", to.file_name().unwrap_or_default().to_string_lossy()));
    let (new, old) = (beside("new"), beside("old"));
    let gone = |p: &Path| if p.exists() { std::fs::remove_dir_all(p) } else { Ok(()) };
    let run = |c: &mut Command| match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Err(e.to_string()),
    };
    let put = || -> Result<(), String> {
        gone(&new).and_then(|()| gone(&old)).map_err(|e| e.to_string())?;
        run(Command::new("/usr/bin/ditto").arg(from).arg(&new))?;
        // The user allowed this application to run already. With the mark of a download on it, macOS would run the copy from a hidden,
        // read-only place again. The Finder does the same when one drags it.
        run(Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(&new))?;
        let had = to.exists();
        if had {
            std::fs::rename(to, &old).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&new, to).map_err(|e| {
            if had {
                let _ = std::fs::rename(&old, to);
            }
            e.to_string()
        })
    };
    let r = put();
    let _ = gone(&new);
    if r.is_ok() {
        let _ = gone(&old);
    }
    r
}

/// Opens an application once this program has ended: before, macOS would only bring this one to the front.
fn open_after(program: u32, app: &Path) -> Result<(), String> {
    let wait = "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open \"$2\"";
    Command::new("/bin/sh").args(["-c", wait, "sh", &program.to_string()]).arg(app).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(at: &Path, version: &str) {
        std::fs::create_dir_all(at.join("Contents")).unwrap();
        let text = format!("<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>");
        std::fs::write(at.join("Contents/Info.plist"), text).unwrap();
    }

    #[test]
    fn a_copy_takes_the_place_of_an_older_one() {
        let d = std::env::temp_dir().join(format!("sunlapse-place-{}", std::process::id()));
        let (from, folder) = (d.join("image/SunLapse.app"), d.join("Applications"));
        let to = folder.join("SunLapse.app");
        bundle(&from, "1.0.0-beta.5");
        std::fs::create_dir_all(&folder).unwrap();
        Command::new("/usr/bin/xattr").args(["-w", "com.apple.quarantine", "0081;0;Safari;"]).arg(&from).status().unwrap();
        assert_eq!(version_of(&to), None);
        copy(&from, &to).unwrap();
        bundle(&to, "1.0.0-beta.4");
        std::fs::write(to.join("Contents/left"), "").unwrap();
        assert!(version_of(&to) < version_of(&from));
        copy(&from, &to).unwrap();
        assert_eq!(version_of(&to), Version::parse("1.0.0-beta.5").ok());
        assert!(!to.join("Contents/left").exists() && std::fs::read_dir(&folder).unwrap().count() == 1);
        let marks = Command::new("/usr/bin/xattr").arg(&to).output().unwrap();
        assert!(!String::from_utf8_lossy(&marks.stdout).contains("quarantine"));
        // what is there stays when there is nothing to copy
        assert!(copy(&d.join("nothing.app"), &to).is_err() && version_of(&to).is_some());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_a_disk_that_refuses_changes_is_read_only() {
        // the system's own disk is sealed
        assert!(read_only(Path::new("/System/Library")));
        assert!(!read_only(&std::env::temp_dir()) && !read_only(Path::new("/nowhere")) && !read_only(Path::new("/private/var/root")));
    }
}
