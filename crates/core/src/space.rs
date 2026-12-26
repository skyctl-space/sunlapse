//! Where the big files go: never on the disk the system runs from, unless the user says so (ADR 0003).

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// The closest existing folder at or above `p`.
fn existing(p: &Path) -> Result<PathBuf> {
    p.ancestors().find(|a| a.exists()).map(Path::to_path_buf).with_context(|| format!("no such disk: {}", p.display()))
}

#[cfg(unix)]
fn device(p: &Path) -> Result<u64> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata(p)?.dev())
}

/// The drives that are connected now, besides folders that may be empty.
pub fn drives() -> Vec<PathBuf> {
    if cfg!(windows) {
        return (b'A'..=b'Z').map(|l| PathBuf::from(format!("{}:\\", l as char))).filter(|d| d.is_dir()).collect();
    }
    let inside =
        |p: &Path| -> Vec<PathBuf> { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
    let mut all: Vec<PathBuf> = if cfg!(target_os = "macos") {
        inside(Path::new("/Volumes"))
    } else {
        // the desktops mount a drive below the user's name
        let of_users = ["/media", "/run/media"].iter().flat_map(|p| inside(Path::new(p))).flat_map(|user| inside(&user));
        // by hand, one mounts it on a folder in /mnt or on /mnt itself
        of_users.chain(inside(Path::new("/media"))).chain(inside(Path::new("/mnt"))).chain([PathBuf::from("/mnt")]).collect()
    };
    all.sort();
    all
}

/// Whether `p` is (or would be) on the same disk as the home folder or the system.
#[cfg(windows)]
pub fn on_internal_disk(p: &Path) -> Result<bool> {
    let letter = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_uppercase());
    let own = |name: &str| std::env::var_os(name).and_then(|v| letter(Path::new(&v)));
    let d = letter(&existing(p)?);
    Ok(d == own("SystemDrive") || d == own("USERPROFILE"))
}

/// Whether `p` is (or would be) on the same disk as the home folder or the system.
#[cfg(unix)]
pub fn on_internal_disk(p: &Path) -> Result<bool> {
    let d = device(&existing(p)?)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    Ok(d == device(Path::new("/"))? || home.is_some_and(|h| device(&h).is_ok_and(|x| x == d)))
}

/// Moves files and folders to the Trash.
pub fn trash(files: &[PathBuf]) -> Result<()> {
    #[allow(unused_mut)]
    let mut t = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        t.set_delete_method(DeleteMethod::NsFileManager);
    }
    t.delete_all(files).context("could not move the files to the Trash")
}

/// The name of the drive that a path is on, if it is not mounted. Linux has it below `top`: /media/USER/NAME or /run/media/USER/NAME when the
/// desktop did it, and /media/NAME or /mnt/NAME when somebody did it by hand.
#[cfg(all(unix, not(target_os = "macos")))]
fn missing_below(top: &Path, p: &Path, user: Option<&std::ffi::OsStr>) -> Option<String> {
    let mut parts = p.strip_prefix(top).ok()?.components().map(|c| c.as_os_str());
    let first = parts.next()?;
    let at = top.join(first);
    let other_disk = |a: &Path| device(a).ok().zip(device(top).ok()).is_some_and(|(a, b)| a != b);
    // the folder of a user stays there without a drive, or goes with the last one
    let users = !top.ends_with("mnt") && if at.exists() { !other_disk(&at) } else { top.starts_with("/run") || user == Some(first) };
    let (drive, at) = match parts.next().filter(|_| users) {
        Some(second) => (second, at.join(second)),
        None => (first, at),
    };
    (!at.exists()).then(|| drive.to_string_lossy().to_string())
}

/// Fails when the drive of a path is not connected. On a Mac, creating the folder would silently put it on the internal disk.
pub fn check_mounted(p: &Path) -> Result<()> {
    if cfg!(windows) {
        let root = p.ancestors().last().filter(|r| !r.as_os_str().is_empty());
        if let Some(r) = root.filter(|r| !r.exists()) {
            bail!("the drive {} is not connected", r.display());
        }
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    for top in ["/run/media", "/media", "/mnt"] {
        if let Some(name) = missing_below(Path::new(top), p, std::env::var_os("USER").as_deref()) {
            bail!("the drive \"{name}\" is not connected");
        }
    }
    let mut parts = p.components().skip(1);
    if cfg!(target_os = "macos") && parts.next().is_some_and(|c| c.as_os_str() == "Volumes") {
        if let Some(name) = parts.next() {
            if !Path::new("/Volumes").join(name).exists() {
                bail!("the drive \"{}\" is not connected", name.as_os_str().to_string_lossy());
            }
        }
    }
    Ok(())
}

pub fn check_target(p: &Path, allow_internal: bool) -> Result<()> {
    check_mounted(p)?;
    if !allow_internal && on_internal_disk(p)? {
        bail!("{} is on the internal disk; choose a folder on an external one in the settings, or allow this one there", p.display());
    }
    Ok(())
}

/// Bytes used by the files of a folder (not its subfolders); 0 when there is none.
pub fn folder_size(p: &Path) -> u64 {
    std::fs::read_dir(p).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn a_missing_drive_is_named() {
        let e = check_target(Path::new("/Volumes/No Such Drive/Solar/260101"), false).unwrap_err().to_string();
        assert!(e.contains("No Such Drive"), "{e}");
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn a_missing_drive_is_named_on_linux() {
        let d = std::env::temp_dir().join(format!("sunlapse-drives-{}", std::process::id()));
        let (media, mnt) = (d.join("media"), d.join("mnt"));
        for f in ["media/astro/T7/sunlapse", "mnt/data"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
        }
        let gone = |top: &Path, p: &str| missing_below(top, &top.join(p), Some("astro".as_ref()));
        assert_eq!(gone(&media, "astro/T7/sunlapse/260101"), None);
        assert_eq!(gone(&media, "astro/Black Disk/sunlapse"), Some("Black Disk".into()));
        assert_eq!(gone(&media, "disk/sunlapse"), Some("disk".into()));
        assert_eq!(gone(&mnt, "data/not/there/yet"), None);
        assert_eq!(gone(&mnt, "disk/sunlapse"), Some("disk".into()));
        std::fs::remove_dir_all(d.join("media/astro")).unwrap();
        assert_eq!(gone(&media, "astro/T7/sunlapse"), Some("T7".into()));
        // a folder that is a disk of its own, whatever is in it
        assert_eq!(missing_below(Path::new("/"), Path::new("/proc/not/there"), None), None);
        let e = check_target(Path::new("/run/media/astro/No Such Drive/Solar/260101"), false).unwrap_err().to_string();
        assert!(e.contains("No Such Drive"), "{e}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_system_disk_is_refused_unless_allowed() {
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap());
        assert!(check_target(&home.join("not/there/yet"), false).is_err());
        assert!(check_target(&home, true).is_ok());
    }
}
