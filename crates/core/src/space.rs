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

/// Whether `p` is (or would be) on the same disk as the home folder or the system.
#[cfg(unix)]
pub fn on_internal_disk(p: &Path) -> Result<bool> {
    let d = device(&existing(p)?)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    Ok(d == device(Path::new("/"))? || home.is_some_and(|h| device(&h).is_ok_and(|x| x == d)))
}

/// Fails when a `/Volumes/<name>` path's drive is not mounted: creating the folder would silently put it on the internal disk.
pub fn check_mounted(p: &Path) -> Result<()> {
    let mut parts = p.components().skip(1);
    if parts.next().is_some_and(|c| c.as_os_str() == "Volumes") {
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
    #[cfg(unix)]
    if !allow_internal && on_internal_disk(p)? {
        bail!("{} is on the internal disk; choose a folder on an external one, or set allow_internal_disk = true in the settings", p.display());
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
    fn a_missing_drive_is_named() {
        let e = check_target(Path::new("/Volumes/No Such Drive/Solar/260101"), false).unwrap_err().to_string();
        assert!(e.contains("No Such Drive"), "{e}");
    }

    #[test]
    fn the_system_disk_is_refused_unless_allowed() {
        assert!(check_target(Path::new("/"), false).is_err());
        assert!(check_target(Path::new("/"), true).is_ok());
    }
}
