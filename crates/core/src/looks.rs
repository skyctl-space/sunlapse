//! The settings of ImPPG and PixInsight that a session uses. Every settings file that was loaded is kept as a numbered version in the
//! session's `looks` folder. The user's own file is only watched: it is loaded when they say so (ADR 0011).

use crate::session::Session;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FOLDER: &str = "looks";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Imppg,
    PixInsight,
}

impl Program {
    pub fn parse(s: &str) -> Option<Program> {
        match s {
            "imppg" => Some(Program::Imppg),
            "pixinsight" => Some(Program::PixInsight),
            _ => None,
        }
    }

    fn file(self, n: u32) -> String {
        match self {
            Program::Imppg => format!("{FOLDER}/imppg-{n}.xml"),
            Program::PixInsight => format!("{FOLDER}/pixinsight-{n}.xpsm"),
        }
    }

    /// The name of the user's working copy in the session's folder.
    pub fn working_copy(self) -> &'static str {
        match self {
            Program::Imppg => "imppg.xml",
            Program::PixInsight => "look.xpsm",
        }
    }
}

/// Settings as they were when they were loaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub number: u32,
    /// Relative to the session's folder.
    pub file: String,
    pub from: String,
    /// Seconds since 1970.
    pub loaded: i64,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// The settings file of ImPPG in use, relative to the session's folder.
    pub imppg: Option<String>,
    /// The user's file that is watched, or where the settings came from.
    pub imppg_from: String,
    /// The PixInsight process icons (.xpsm) in use, and which icon to use when there are several. Without them, the built-in colour.
    pub pixinsight: Option<String>,
    pub pixinsight_icon: Option<String>,
    pub pixinsight_from: String,
    pub imppg_versions: Vec<Version>,
    pub pixinsight_versions: Vec<Version>,
}

/// The settings a result was made with: only what decides how it looks.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Used {
    pub imppg: Option<String>,
    pub pixinsight: Option<String>,
    pub pixinsight_icon: Option<String>,
}

impl Looks {
    pub fn used(&self) -> Used {
        Used { imppg: self.imppg.clone(), pixinsight: self.pixinsight.clone(), pixinsight_icon: self.pixinsight_icon.clone() }
    }

    pub fn versions(&self, p: Program) -> &[Version] {
        match p {
            Program::Imppg => &self.imppg_versions,
            Program::PixInsight => &self.pixinsight_versions,
        }
    }

    /// The number of the version that `u` has; 0 for the built-in colour, `None` when it is not one of the versions.
    pub fn number(&self, p: Program, u: &Used) -> Option<u32> {
        let (file, icon) = match p {
            Program::Imppg => (&u.imppg, &None),
            Program::PixInsight => (&u.pixinsight, &u.pixinsight_icon),
        };
        match file {
            None => (p == Program::PixInsight).then_some(0),
            Some(f) => self.versions(p).iter().find(|v| v.file == *f && v.icon == *icon).map(|v| v.number),
        }
    }
}

pub fn now() -> i64 {
    seconds(SystemTime::now())
}

pub fn seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn changed_at(p: &Path) -> Option<i64> {
    p.metadata().and_then(|m| m.modified()).ok().map(seconds)
}

impl Session {
    /// A session made before settings had versions: what it uses becomes version 1. The copy is made only once, so that a file saved
    /// over later is noticed as a change.
    pub(crate) fn adopt_looks(&mut self) {
        for p in [Program::Imppg, Program::PixInsight] {
            let l = &mut self.looks;
            let (file, from, icon) = match p {
                Program::Imppg => (l.imppg.clone(), l.imppg_from.clone(), None),
                Program::PixInsight => (l.pixinsight.clone(), l.pixinsight_from.clone(), l.pixinsight_icon.clone()),
            };
            let Some(file) = file.filter(|_| l.versions(p).is_empty()) else { continue };
            let (old, kept) = (self.dir.join(&file), p.file(1));
            let to = self.dir.join(&kept);
            let loaded = changed_at(if to.exists() { &to } else { &old }).unwrap_or(0);
            let copied = to.exists() || std::fs::create_dir_all(self.dir.join(FOLDER)).and_then(|_| std::fs::copy(&old, &to)).is_ok();
            let v = Version { number: 1, file: if copied { kept } else { file }, from, loaded, icon };
            self.put(p, v.clone());
            match p {
                Program::Imppg => self.looks.imppg = Some(v.file),
                Program::PixInsight => self.looks.pixinsight = Some(v.file),
            }
        }
    }

    fn put(&mut self, p: Program, v: Version) {
        match p {
            Program::Imppg => self.looks.imppg_versions.push(v),
            Program::PixInsight => self.looks.pixinsight_versions.push(v),
        }
    }

    /// The user's own settings file: the one they chose, or the session's working copy.
    pub fn watched(&self, p: Program) -> Option<PathBuf> {
        let from = PathBuf::from(match p {
            Program::Imppg => &self.looks.imppg_from,
            Program::PixInsight => &self.looks.pixinsight_from,
        });
        let own = self.dir.join(p.working_copy());
        [from, own].into_iter().find(|f| f.is_absolute() && f.is_file())
    }

    fn version_of(&self, p: Program, bytes: &[u8], icon: &Option<String>) -> Option<u32> {
        let same = |v: &&Version| v.icon == *icon && std::fs::read(self.dir.join(&v.file)).is_ok_and(|b| b == bytes);
        self.looks.versions(p).iter().rev().find(same).map(|v| v.number)
    }

    /// When the user's file was saved, if it holds settings that were never loaded.
    pub fn look_changed(&self, p: Program) -> Option<i64> {
        let f = self.watched(p)?;
        let bytes = std::fs::read(&f).ok()?;
        let known = self.looks.versions(p).iter().any(|v| std::fs::read(self.dir.join(&v.file)).is_ok_and(|b| b == bytes));
        (!known).then(|| changed_at(&f)).flatten()
    }

    /// Takes a settings file into use, as a new version unless one is the same. Returns its number.
    pub fn load_look(&mut self, p: Program, from: &Path, icon: Option<String>) -> Result<u32> {
        let bytes = std::fs::read(from).with_context(|| format!("cannot read {}", from.display()))?;
        let n = match self.version_of(p, &bytes, &icon) {
            Some(n) => n,
            None => {
                let n = self.looks.versions(p).iter().map(|v| v.number).max().unwrap_or(0) + 1;
                let file = p.file(n);
                std::fs::create_dir_all(self.dir.join(FOLDER))?;
                std::fs::write(self.dir.join(&file), &bytes).with_context(|| format!("cannot write {file}"))?;
                self.put(p, Version { number: n, file, from: from.display().to_string(), loaded: now(), icon });
                n
            }
        };
        match p {
            Program::Imppg => self.looks.imppg_from = from.display().to_string(),
            Program::PixInsight => self.looks.pixinsight_from = from.display().to_string(),
        }
        self.use_version(p, n)?;
        Ok(n)
    }

    /// Uses a version that was loaded before; 0 is the built-in colour.
    pub fn use_version(&mut self, p: Program, n: u32) -> Result<()> {
        let v = match (p, n) {
            (Program::PixInsight, 0) => None,
            _ => Some(self.looks.versions(p).iter().find(|v| v.number == n).cloned().with_context(|| format!("there are no settings {n}"))?),
        };
        match p {
            Program::Imppg => self.looks.imppg = v.map(|v| v.file),
            Program::PixInsight => {
                self.looks.pixinsight_icon = v.as_ref().and_then(|v| v.icon.clone());
                self.looks.pixinsight = v.map(|v| v.file);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Rules, Scan};

    fn session(name: &str) -> Session {
        let dir = std::env::temp_dir().join(format!("sunlapse-l-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Session::new(
            &dir,
            "2026-01-01",
            Path::new("/src"),
            Path::new("/src/s"),
            Rules::default(),
            Scan { frames: vec![], cuts: vec![], skipped: vec![] },
        )
    }

    #[test]
    fn every_change_that_is_loaded_becomes_a_version_and_the_old_ones_stay() {
        let mut s = session("versions");
        let mine = s.dir.join("mine.xml");
        std::fs::write(&mine, "one").unwrap();
        assert_eq!(s.load_look(Program::Imppg, &mine, None).unwrap(), 1);
        assert_eq!(s.look_changed(Program::Imppg), None);
        std::fs::write(&mine, "two").unwrap();
        // noticed, and not loaded by itself
        assert!(s.look_changed(Program::Imppg).is_some());
        assert_eq!(std::fs::read(s.dir.join(s.looks.imppg.clone().unwrap())).unwrap(), b"one");
        assert_eq!(s.load_look(Program::Imppg, &mine, None).unwrap(), 2);
        assert_eq!(s.load_look(Program::Imppg, &mine, None).unwrap(), 2);
        s.use_version(Program::Imppg, 1).unwrap();
        assert_eq!(s.looks.number(Program::Imppg, &s.looks.used()), Some(1));
        // the file still has version 2: going back is no change of the file
        assert_eq!(s.look_changed(Program::Imppg), None);
        assert!(s.use_version(Program::Imppg, 3).is_err() && s.use_version(Program::Imppg, 0).is_err());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn the_built_in_colour_is_number_0_and_an_icon_makes_a_version_of_its_own() {
        let mut s = session("icons");
        assert_eq!(s.looks.number(Program::PixInsight, &s.looks.used()), Some(0));
        let mine = s.dir.join("mine.xpsm");
        std::fs::write(&mine, "icons").unwrap();
        assert_eq!(s.load_look(Program::PixInsight, &mine, None).unwrap(), 1);
        assert_eq!(s.load_look(Program::PixInsight, &mine, Some("strong".into())).unwrap(), 2);
        assert_eq!(s.look_changed(Program::PixInsight), None);
        s.use_version(Program::PixInsight, 1).unwrap();
        assert_eq!(s.looks.pixinsight_icon, None);
        s.use_version(Program::PixInsight, 0).unwrap();
        assert_eq!(s.looks.pixinsight, None);
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_session_without_versions_gets_its_settings_as_the_first_one() {
        let mut s = session("adopt");
        std::fs::write(s.dir.join("imppg.xml"), "one").unwrap();
        (s.looks.imppg, s.looks.imppg_from) = (Some("imppg.xml".into()), "a neutral default".into());
        s.save().unwrap();
        let t = Session::load(&s.dir).unwrap();
        assert_eq!((t.looks.imppg.as_deref(), t.looks.imppg_versions.len()), (Some("looks/imppg-1.xml"), 1));
        // saved over before the session was: the first copy counts
        std::fs::write(s.dir.join("imppg.xml"), "two").unwrap();
        let t = Session::load(&s.dir).unwrap();
        assert_eq!(std::fs::read(t.dir.join("looks/imppg-1.xml")).unwrap(), b"one");
        assert!(t.look_changed(Program::Imppg).is_some());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }
}
