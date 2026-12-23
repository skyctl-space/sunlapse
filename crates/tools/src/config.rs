//! The settings file: where the data and the programs are.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use sunlapse_core::scan::{self, Rules};
use sunlapse_core::session::Video;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// SkyCtl's data folder (the one with `stacks/`). Without it, the connected drives are searched.
    pub source: Option<PathBuf>,
    /// Where the sessions go, one folder per day (YYMMDD).
    pub sessions: Option<PathBuf>,
    pub allow_internal_disk: bool,
    pub imppg: Option<PathBuf>,
    pub pixinsight: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub rules: Rules,
    pub video: Video,
}

impl Config {
    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("SUNLAPSE_CONFIG") {
            return p.into();
        }
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("sunlapse/config.toml")
    }

    pub fn load() -> Result<Config> {
        let p = Config::path();
        match std::fs::read_to_string(&p) {
            Ok(t) => toml::from_str(&t).with_context(|| format!("in {}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {}", p.display())),
        }
    }

    /// The recorder's data folder: the one of the settings, or the drive that has stacks of that day.
    pub fn source_for(&self, date: &str) -> Result<PathBuf> {
        if let Some(s) = &self.source {
            return Ok(s.clone());
        }
        let drives = std::fs::read_dir("/Volumes").into_iter().flatten().flatten().map(|e| e.path());
        for d in drives {
            for name in ["skyctl", "rustflare"] {
                let s = d.join(name);
                if s.join("stacks").join(date).is_dir() {
                    return Ok(s);
                }
            }
        }
        bail!("no connected drive has stacks of {date}; name SkyCtl's data folder with --source or in {}", Config::path().display())
    }

    /// The days with solar stacks on the connected drives, and how many each has.
    pub fn recorded_days(&self) -> Vec<(String, usize)> {
        let sources: Vec<PathBuf> = match &self.source {
            Some(s) => vec![s.clone()],
            None => {
                let drives = std::fs::read_dir("/Volumes").into_iter().flatten().flatten().map(|e| e.path());
                drives.flat_map(|d| ["skyctl", "rustflare"].map(|n| d.join(n))).filter(|s| s.join("stacks").is_dir()).collect()
            }
        };
        let mut days = vec![];
        for s in sources {
            for e in std::fs::read_dir(s.join("stacks")).into_iter().flatten().flatten() {
                let d = e.file_name().to_string_lossy().to_string();
                let shape = d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
                if let Some(t) = shape.then(|| scan::find_target(&s, &d, None).ok()).flatten() {
                    days.push((d, scan::stacks_in(&t).len()));
                }
            }
        }
        days
    }

    pub fn imppg_program(&self) -> Option<PathBuf> {
        program(&self.imppg, &["/Applications/ImPPG.app/Contents/MacOS/ImPPG"], "imppg")
    }

    pub fn pixinsight_program(&self) -> Option<PathBuf> {
        program(&self.pixinsight, &["/Applications/PixInsight/PixInsight.app/Contents/MacOS/PixInsight"], "PixInsight")
    }

    pub fn session_dir(&self, date: &str) -> Result<PathBuf> {
        let root = self
            .sessions
            .as_ref()
            .with_context(|| format!("where should sessions go? Set  sessions = \"/Volumes/...\"  in {}", Config::path().display()))?;
        Ok(root.join(&date.replace('-', "")[2..]))
    }
}

/// A program: the one named in the settings, else the first that exists in the usual places, else on the PATH.
pub fn program(set: &Option<PathBuf>, usual: &[&str], on_path: &str) -> Option<PathBuf> {
    if let Some(p) = set {
        return p.is_file().then(|| p.clone());
    }
    usual
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .or_else(|| std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(on_path)).find(|p| Path::is_file(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misspelled_setting_is_refused() {
        assert!(toml::from_str::<Config>("sesions = \"/x\"").is_err());
        let c: Config = toml::from_str("sessions = \"/x\"\n[rules]\norient = \"after\"\n").unwrap();
        assert_eq!(c.rules.orient, sunlapse_core::scan::Orient::After);
        assert_eq!(c.session_dir("2026-12-22").unwrap(), PathBuf::from("/x/261222"));
    }
}
