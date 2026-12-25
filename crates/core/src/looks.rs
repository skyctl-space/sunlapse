//! The adjustments of a session: sharpening and color. Each is kept as numbered versions, one file each, in the session's `looks` folder.
//! A version can be changed until a video is made with it; from then on a change begins a new one (ADR 0014).

use crate::session::{fingerprint, Session};
use crate::subject::Subject;
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use sunlapse_develop::{Color, Kind, Layer, Mask, Outside, Process, Read, Sharpening, Tone, Wavelets};

pub const FOLDER: &str = "looks";
pub const KINDS: [Kind; 2] = [Kind::Sharpening, Kind::Color];

pub fn name(k: Kind) -> &'static str {
    match k {
        Kind::Sharpening => "sharpening",
        Kind::Color => "color",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub number: u32,
    /// Relative to the session's folder. Ours are JSON; the files of ImPPG and PixInsight are kept as they came.
    pub file: String,
    /// The file it was read from, or empty when it was made in the window.
    pub from: String,
    /// When it was made or last changed, in seconds since 1970.
    pub loaded: i64,
    /// Which process icon of a PixInsight file.
    #[serde(default)]
    pub icon: Option<String>,
    /// No video was made with it yet, so it can still be changed.
    #[serde(default)]
    pub open: bool,
}

// The other names are those of version 0.1, and of the days before 0.2 was released.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// The file of the version in use, relative to the session's folder.
    #[serde(alias = "imppg")]
    pub sharpening: Option<String>,
    /// Without one it is the orange of version 0.1.
    #[serde(alias = "pixinsight", alias = "colour")]
    pub color: Option<String>,
    #[serde(alias = "pixinsight_icon", alias = "colour_icon")]
    pub color_icon: Option<String>,
    #[serde(alias = "imppg_versions")]
    pub sharpening_versions: Vec<Version>,
    #[serde(alias = "pixinsight_versions", alias = "colour_versions")]
    pub color_versions: Vec<Version>,
}

/// The settings a result was made with: only what decides how it looks.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Used {
    #[serde(alias = "imppg")]
    pub sharpening: Option<String>,
    #[serde(alias = "pixinsight", alias = "colour")]
    pub color: Option<String>,
    #[serde(alias = "pixinsight_icon", alias = "colour_icon")]
    pub color_icon: Option<String>,
}

impl Looks {
    pub fn used(&self) -> Used {
        Used { sharpening: self.sharpening.clone(), color: self.color.clone(), color_icon: self.color_icon.clone() }
    }

    pub fn versions(&self, k: Kind) -> &[Version] {
        match k {
            Kind::Sharpening => &self.sharpening_versions,
            Kind::Color => &self.color_versions,
        }
    }

    fn versions_mut(&mut self, k: Kind) -> &mut Vec<Version> {
        match k {
            Kind::Sharpening => &mut self.sharpening_versions,
            Kind::Color => &mut self.color_versions,
        }
    }

    /// The number of the version that `u` has; 0 for the orange of version 0.1, `None` when it is not one of the versions.
    pub fn number(&self, k: Kind, u: &Used) -> Option<u32> {
        let (file, icon) = match k {
            Kind::Sharpening => (&u.sharpening, &None),
            Kind::Color => (&u.color, &u.color_icon),
        };
        match file {
            None => (k == Kind::Color).then_some(0),
            Some(f) => self.versions(k).iter().find(|v| v.file == *f && v.icon == *icon).map(|v| v.number),
        }
    }

    fn current(&self, k: Kind) -> Option<&Version> {
        let n = self.number(k, &self.used())?;
        self.versions(k).iter().find(|v| v.number == n)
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

/// The adjustments that a day begins with when no earlier one has any. The usual ones are for a grey Sun in H-alpha, shown inverted.
pub fn usual(s: &Session) -> (Sharpening, Color) {
    let own = |sigma: f32, mask: f32| {
        let masks = vec![Mask { sigma: mask, amount: mask, adaptive: None }];
        (
            Sharpening { sigma, iterations: 30, masks, tone: Tone::default(), ..Sharpening::default() },
            Color { balance: s.balance.unwrap_or([1.0; 3]).map(|v| v as f32), ..Color::natural() },
        )
    };
    let (mut sharpening, color) = match s.subject {
        Subject::Sun if !s.colored => (Sharpening::default(), Color::default()),
        Subject::Sun | Subject::Moon => own(1.3, 1.2),
        Subject::Planet => {
            let (_, natural) = own(0.0, 0.0);
            let color = Color { sky: s.prepared_sky().unwrap_or_default(), saturation: if s.colored { 1.7 } else { 1.0 }, ..natural };
            // the wider a planet is in the picture, the wider are the details that the air has blurred
            let r = s.frames.iter().find_map(|f| f.disc).map_or(0.0, |d| d.r);
            let amounts: [f32; 6] = if r > 100.0 { [1.0, 1.6, 3.4, 3.0, 1.4, 1.0] } else { [1.3, 2.4, 2.4, 1.4, 1.0, 1.0] };
            let layers = amounts.iter().enumerate().map(|(j, amount)| Layer { amount: *amount, noise: if j < 2 { 1.0 } else { 0.0 } }).collect();
            let sharpening = Sharpening {
                denoise: 1.5,
                sigma: ((r / 35.0).clamp(1.3, 4.5) * 10.0).round() as f32 / 10.0,
                iterations: 20,
                prevent_ringing: false,
                wavelets: Some(Wavelets { layers, keep_edge: true }),
                masks: vec![],
                tone: Tone::default(),
                ..Sharpening::default()
            };
            (sharpening, color)
        }
    };
    // what the longer exposures show would stay in the dark
    if s.is_hdr() {
        match s.subject {
            Subject::Sun => sharpening.outside = Some(Outside::default()),
            _ => sharpening.dark = 100.0,
        }
    }
    (sharpening, color)
}

/// Either kind of settings, so that they can be handled alike.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // there is never more than one
pub enum Settings {
    Sharpening(Sharpening),
    Color(Color),
}

impl Settings {
    pub fn kind(&self) -> Kind {
        match self {
            Settings::Sharpening(_) => Kind::Sharpening,
            Settings::Color(_) => Kind::Color,
        }
    }

    fn check(&self) -> Result<()> {
        match self {
            Settings::Sharpening(s) => s.check(),
            Settings::Color(c) => c.check(),
        }
    }

    fn to_text(&self) -> String {
        match self {
            Settings::Sharpening(s) => s.to_text(),
            Settings::Color(c) => c.to_text(),
        }
    }

    fn process(&self) -> Option<&Process> {
        match self {
            Settings::Color(c) => c.pixinsight.as_ref(),
            Settings::Sharpening(_) => None,
        }
    }

    pub fn read(p: &Path, icon: Option<&str>) -> Result<Read<Settings>> {
        let bytes = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
        // a picture or another file that is no text has no adjustments either
        let text = String::from_utf8(bytes).unwrap_or_default();
        match sunlapse_develop::kind(&text) {
            Some(Kind::Sharpening) => Sharpening::read(p).map(|r| Read { settings: Settings::Sharpening(r.settings), left_out: r.left_out }),
            Some(Kind::Color) => Color::read(p, icon).map(|r| Read { settings: Settings::Color(r.settings), left_out: r.left_out }),
            None => bail!("{} has no adjustments: neither of SunLapse, nor settings of ImPPG", p.display()),
        }
    }
}

impl Session {
    /// A session made before settings had versions: what it uses becomes version 1.
    pub(crate) fn adopt_looks(&mut self) {
        for k in KINDS {
            let (file, icon) = match k {
                Kind::Sharpening => (self.looks.sharpening.clone(), None),
                Kind::Color => (self.looks.color.clone(), self.looks.color_icon.clone()),
            };
            let Some(old) = file.filter(|_| self.looks.versions(k).is_empty()) else { continue };
            let kept = format!("{FOLDER}/{}-1.{}", name(k), Path::new(&old).extension().unwrap_or_default().to_string_lossy());
            let (from, to) = (self.dir.join(&old), self.dir.join(&kept));
            let loaded = changed_at(if to.exists() { &to } else { &from }).unwrap_or(0);
            let copied = to.exists() || std::fs::create_dir_all(self.dir.join(FOLDER)).and_then(|_| std::fs::copy(&from, &to)).is_ok();
            let v = Version { number: 1, file: if copied { kept } else { old }, from: from.display().to_string(), loaded, icon, open: false };
            self.take(k, Some(&v));
            self.looks.versions_mut(k).push(v);
        }
    }

    fn take(&mut self, k: Kind, v: Option<&Version>) {
        let file = v.map(|v| v.file.clone());
        match k {
            Kind::Sharpening => self.looks.sharpening = file,
            Kind::Color => (self.looks.color, self.looks.color_icon) = (file, v.and_then(|v| v.icon.clone())),
        }
    }

    /// The settings of a version; 0 is the orange of version 0.1.
    pub fn version(&self, k: Kind, n: u32) -> Result<Read<Settings>> {
        if (k, n) == (Kind::Color, 0) {
            return Ok(Read { settings: Settings::Color(Color::of_version_0_1()), left_out: vec![] });
        }
        let v = self.looks.versions(k).iter().find(|v| v.number == n).with_context(|| format!("there is no {} {n}", name(k)))?;
        let r = Settings::read(&self.dir.join(&v.file), v.icon.as_deref())?;
        anyhow::ensure!(r.settings.kind() == k, "{} has settings of another kind", v.file);
        Ok(r)
    }

    /// The sharpening in use.
    pub fn sharpening(&self) -> Result<Read<Sharpening>> {
        let file = self.looks.sharpening.as_ref().context("the session has no settings for the sharpening")?;
        Sharpening::read(&self.dir.join(file))
    }

    /// The color in use.
    pub fn color(&self) -> Result<Read<Color>> {
        match &self.looks.color {
            Some(f) => Color::read(&self.dir.join(f), self.looks.color_icon.as_deref()),
            None => Ok(Read { settings: Color::of_version_0_1(), left_out: vec![] }),
        }
    }

    fn add(&mut self, k: Kind, extension: &str, bytes: &[u8], from: String, icon: Option<String>, open: bool) -> Result<u32> {
        let number = self.looks.versions(k).iter().map(|v| v.number).max().unwrap_or(0) + 1;
        let file = format!("{FOLDER}/{}-{number}.{extension}", name(k));
        std::fs::create_dir_all(self.dir.join(FOLDER))?;
        self.write_version(&file, bytes)?;
        let v = Version { number, file, from, loaded: now(), icon, open };
        self.take(k, Some(&v));
        self.looks.versions_mut(k).push(v);
        Ok(number)
    }

    fn write_version(&self, file: &str, bytes: &[u8]) -> Result<()> {
        let (to, part) = (self.dir.join(file), self.dir.join(format!("{file}.part")));
        std::fs::write(&part, bytes).and_then(|_| std::fs::rename(&part, &to)).with_context(|| format!("cannot write {}", to.display()))
    }

    /// Takes a settings file into use, as a new version unless one is the same. Returns its kind and number.
    pub fn load_look(&mut self, from: &Path, icon: Option<String>) -> Result<(Kind, u32)> {
        let settings = Settings::read(from, icon.as_deref())?.settings;
        let k = settings.kind();
        if let Some(p) = settings.process() {
            let (theirs, ours) = (from.with_file_name(&p.file), self.process_file(p));
            if !ours.is_file() {
                let bytes = std::fs::read(&theirs).with_context(|| {
                    format!("the color uses the process icon \"{}\" of PixInsight, and its file is not beside it: {}", p.icon, theirs.display())
                })?;
                self.keep_process(&bytes)?;
                ensure!(ours.is_file(), "{} is not the file that these settings were made with", theirs.display());
            }
        }
        let icon = icon.filter(|_| k == Kind::Color);
        let bytes = std::fs::read(from)?;
        let same = |v: &&Version| v.icon == icon && std::fs::read(self.dir.join(&v.file)).is_ok_and(|b| b == bytes);
        if let Some(n) = self.looks.versions(k).iter().rev().find(same).map(|v| v.number) {
            self.use_version(k, n)?;
            return Ok((k, n));
        }
        let extension = from.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let extension = if ["xml", "xpsm", "json"].contains(&extension.as_str()) { extension } else { "txt".into() };
        Ok((k, self.add(k, &extension, &bytes, from.display().to_string(), icon, false)?))
    }

    fn process_file(&self, p: &Process) -> PathBuf {
        self.dir.join(FOLDER).join(&p.file)
    }

    /// Keeps a file with process icons in the session, and returns its name there.
    fn keep_process(&self, bytes: &[u8]) -> Result<String> {
        let name = Process::name(&fingerprint([bytes]));
        std::fs::create_dir_all(self.dir.join(FOLDER))?;
        self.write_version(&format!("{FOLDER}/{name}"), bytes)?;
        Ok(name)
    }

    /// The process icon of PixInsight that the color in use has, and the file it is in.
    pub fn process(&self) -> Option<(Process, PathBuf)> {
        let p = self.color().ok()?.settings.pixinsight?;
        let f = self.process_file(&p);
        Some((p, f))
    }

    /// Lets a process icon of PixInsight color the frames, alone or after our color. Without a name it is the one that `icons` has first.
    pub fn use_process(&mut self, from: &Path, icon: Option<String>, alone: bool) -> Result<bool> {
        let bytes = std::fs::read(from).with_context(|| format!("cannot read {}", from.display()))?;
        let icons = sunlapse_develop::icons(&String::from_utf8_lossy(&bytes)).unwrap_or_default();
        let first = icons.first().with_context(|| {
            format!("{} has no process icons. In PixInsight, save them with Process > Process Icons > Save Process Icons", from.display())
        })?;
        let icon = icon.unwrap_or_else(|| first.clone());
        ensure!(icons.contains(&icon), "there is no icon \"{icon}\", only {}", icons.join(", "));
        let from = from.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut c = self.color()?.settings;
        c.pixinsight = Some(Process { file: self.keep_process(&bytes)?, icon, alone, from });
        self.adjust(&Settings::Color(c))
    }

    /// Takes changed settings into use. The version in use is changed if no video has it yet, otherwise a new one begins. Settings that
    /// another version has are that version again. Returns whether anything is different now.
    pub fn adjust(&mut self, new: &Settings) -> Result<bool> {
        new.check()?;
        if let Some(p) = new.process() {
            ensure!(self.process_file(p).is_file(), "the file with the process icon \"{}\" is gone; choose it again", p.icon);
        }
        let k = new.kind();
        let has = |s: &Session, n: u32| s.version(k, n).is_ok_and(|r| r.settings == *new);
        let current = self.looks.number(k, &self.looks.used());
        if current.is_some_and(|n| has(self, n)) {
            return Ok(false);
        }
        let open = self.looks.current(k).filter(|v| v.open).cloned();
        let others = self.looks.versions(k).iter().rev().map(|v| v.number).chain((k == Kind::Color).then_some(0));
        if let Some(n) = others.filter(|n| Some(*n) != current).find(|n| has(self, *n)) {
            if let Some(v) = open {
                self.looks.versions_mut(k).retain(|x| x.number != v.number);
                let _ = std::fs::remove_file(self.dir.join(v.file));
            }
            self.use_version(k, n)?;
            return Ok(true);
        }
        match open.filter(|v| v.file.ends_with(".json")) {
            Some(v) => {
                self.write_version(&v.file, new.to_text().as_bytes())?;
                self.looks.versions_mut(k).iter_mut().filter(|x| x.number == v.number).for_each(|x| x.loaded = now());
            }
            None => {
                self.add(k, "json", new.to_text().as_bytes(), String::new(), None, true)?;
            }
        }
        Ok(true)
    }

    /// Whether these are the adjustments that a used version has: for the list of earlier looks.
    pub fn numbers(&self, u: &Used) -> (Option<u32>, Option<u32>) {
        (self.looks.number(Kind::Sharpening, u), self.looks.number(Kind::Color, u))
    }

    /// Uses a version that is there; 0 is the orange of version 0.1.
    pub fn use_version(&mut self, k: Kind, n: u32) -> Result<()> {
        let v = match (k, n) {
            (Kind::Color, 0) => None,
            _ => Some(self.looks.versions(k).iter().find(|v| v.number == n).cloned().with_context(|| format!("there is no {} {n}", name(k)))?),
        };
        self.take(k, v.as_ref());
        Ok(())
    }

    /// These versions go into a video now and stay as they are.
    pub fn close_versions(&mut self, used: &Used) {
        for k in KINDS {
            let Some(n) = self.looks.number(k, used) else { continue };
            self.looks.versions_mut(k).iter_mut().filter(|v| v.number == n).for_each(|v| v.open = false);
        }
    }

    /// Where a version's settings are, for another session to begin with.
    pub fn look_file(&self, k: Kind) -> Option<(PathBuf, Option<String>)> {
        let v = self.looks.current(k)?;
        Some((self.dir.join(&v.file), v.icon.clone())).filter(|f| f.0.is_file())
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
        Session::new(&dir, "2026-01-01", Path::new("/src"), Path::new("/src/s"), Rules::default(), Scan::default())
    }

    fn sharp(sigma: f32) -> Settings {
        Settings::Sharpening(Sharpening { sigma, ..Sharpening::default() })
    }

    fn numbers(s: &Session, k: Kind) -> (Option<u32>, Vec<u32>) {
        (s.looks.number(k, &s.looks.used()), s.looks.versions(k).iter().map(|v| v.number).collect())
    }

    #[test]
    fn a_process_icon_goes_along_with_the_color() {
        let (mut s, mut other) = (session("process"), session("process-other"));
        let f = s.dir.join("mine.xpsm");
        std::fs::write(&f, ICONS).unwrap();
        s.adjust(&Settings::Color(Color::default())).unwrap();
        let plain = s.wanted(crate::session::Stage::Finish);
        assert!(s.use_process(&f, Some("three".into()), true).is_err() && s.use_process(Path::new("/etc/hosts"), None, true).is_err());
        assert!(s.use_process(&f, None, true).unwrap() && !s.use_process(&f, None, true).unwrap());
        let (p, kept) = s.process().unwrap();
        assert_eq!((p.icon.as_str(), p.from.as_str(), std::fs::read_to_string(kept).unwrap().as_str()), ("one", "mine.xpsm", ICONS));
        let first = s.wanted(crate::session::Stage::Finish);
        s.use_process(&f, Some("two".into()), true).unwrap();
        assert!(first != plain && first != s.wanted(crate::session::Stage::Finish));
        // another day that begins with this color gets the file too
        let (look, _) = s.look_file(Kind::Color).unwrap();
        other.load_look(&look, None).unwrap();
        assert_eq!((other.process().unwrap().0.icon.as_str(), other.process().unwrap().1.is_file()), ("two", true));
        // without its file it is refused with a reason, and so is a file that was changed
        std::fs::remove_dir_all(&other.dir).unwrap();
        let kept = s.process().unwrap().1;
        std::fs::write(&kept, "changed").unwrap();
        assert!(session("process-other").load_look(&look, None).is_err());
        std::fs::remove_file(&kept).unwrap();
        assert!(session("process-other").load_look(&look, None).unwrap_err().to_string().contains("two"));
        let gone = s.color().unwrap().settings;
        assert!(s.adjust(&Settings::Color(Color { red: gone.green.clone(), ..gone })).is_err());
        [s.dir, other.dir].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    }

    #[test]
    fn a_version_changes_until_a_video_has_it() {
        let mut s = session("adjust");
        assert!(s.adjust(&sharp(1.0)).unwrap() && s.adjust(&sharp(2.0)).unwrap() && !s.adjust(&sharp(2.0)).unwrap());
        assert_eq!(numbers(&s, Kind::Sharpening), (Some(1), vec![1]));
        assert_eq!(s.sharpening().unwrap().settings.sigma, 2.0);
        let used = s.looks.used();
        s.close_versions(&used);
        assert!(!s.adjust(&sharp(2.0)).unwrap() && s.adjust(&sharp(3.0)).unwrap() && s.adjust(&sharp(3.5)).unwrap());
        assert_eq!(numbers(&s, Kind::Sharpening), (Some(2), vec![1, 2]));
        assert_eq!(s.version(Kind::Sharpening, 1).unwrap().settings, sharp(2.0));
        // back at what the video has: that version again, and the one that was begun is not needed
        assert!(s.adjust(&sharp(2.0)).unwrap());
        assert_eq!(numbers(&s, Kind::Sharpening), (Some(1), vec![1]));
        assert!(!s.dir.join("looks/sharpening-2.json").exists());
        // looking at another version does not lose the one that is being made
        s.adjust(&sharp(4.0)).unwrap();
        s.use_version(Kind::Sharpening, 1).unwrap();
        s.use_version(Kind::Sharpening, 2).unwrap();
        s.adjust(&sharp(5.0)).unwrap();
        assert_eq!(numbers(&s, Kind::Sharpening), (Some(2), vec![1, 2]));
        s.use_version(Kind::Sharpening, 1).unwrap();
        assert!(s.adjust(&sharp(5.0)).unwrap());
        assert_eq!(numbers(&s, Kind::Sharpening), (Some(2), vec![1, 2]));
        s.adjust(&Settings::Color(Color::default())).unwrap();
        s.adjust(&Settings::Color(Color::of_version_0_1())).unwrap();
        assert_eq!(numbers(&s, Kind::Color), (Some(0), vec![]));
        assert!(s.adjust(&sharp(-1.0)).is_err() && s.use_version(Kind::Sharpening, 9).is_err() && s.use_version(Kind::Sharpening, 0).is_err());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    const ICONS: &str = r#"<xpsm><instance class="CurvesTransformation" id="a"/><icon id="one" instance="a"/><icon id="two" instance="a"/></xpsm>"#;

    #[test]
    fn files_of_other_programs_become_versions_as_they_are() {
        let mut s = session("files");
        assert_eq!(numbers(&s, Kind::Color).0, Some(0));
        let (xml, xpsm) = (s.dir.join("a.xml"), s.dir.join("b.xpsm"));
        std::fs::write(&xml, "<imppg><lucy-richardson sigma=\"1.5\" iterations=\"9\" deringing=\"true\"/></imppg>").unwrap();
        std::fs::write(&xpsm, ICONS).unwrap();
        assert_eq!(s.load_look(&xml, None).unwrap(), (Kind::Sharpening, 1));
        assert_eq!(s.load_look(&xpsm, None).unwrap(), (Kind::Color, 1));
        assert_eq!(s.load_look(&xpsm, Some("two".into())).unwrap(), (Kind::Color, 2));
        assert_eq!(s.load_look(&xpsm, None).unwrap(), (Kind::Color, 1));
        assert_eq!(s.looks.sharpening.as_deref(), Some("looks/sharpening-1.xml"));
        // a change makes one of ours and leaves the file alone
        s.adjust(&sharp(1.7)).unwrap();
        assert_eq!((numbers(&s, Kind::Sharpening).0, s.looks.sharpening.as_deref()), (Some(2), Some("looks/sharpening-2.json")));
        std::fs::write(&xml, "<html/>").unwrap();
        assert!(s.load_look(&xml, None).unwrap_err().to_string().contains("no adjustments"));
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_session_of_version_0_1_is_read() {
        let mut s = session("adopt");
        s.save().unwrap();
        std::fs::write(s.dir.join("imppg.xml"), "<imppg/>").unwrap();
        let file = s.dir.join(crate::session::FILE);
        let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        v["looks"] = serde_json::json!({ "imppg": "imppg.xml", "imppg_from": "a default", "pixinsight": "looks/pixinsight-1.xpsm", "pixinsight_icon": "one",
            "pixinsight_versions": [{ "number": 1, "file": "looks/pixinsight-1.xpsm", "from": "/x", "loaded": 5, "icon": "one" }] });
        v["finished_with"] = serde_json::json!("pixinsight");
        std::fs::write(&file, v.to_string()).unwrap();
        s = Session::load(&s.dir).unwrap();
        assert_eq!((s.looks.sharpening.as_deref(), numbers(&s, Kind::Sharpening)), (Some("looks/sharpening-1.xml"), (Some(1), vec![1])));
        assert_eq!((numbers(&s, Kind::Color), s.looks.color_versions[0].open), ((Some(1), vec![1]), false));
        // the spelling before 0.2 was released
        s.adjust(&Settings::Color(Color::default())).unwrap();
        s.save().unwrap();
        for f in [file, s.dir.join("looks/color-2.json")] {
            std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("\"color", "\"colour")).unwrap();
        }
        s = Session::load(&s.dir).unwrap();
        assert_eq!((numbers(&s, Kind::Color), s.color().unwrap().settings), ((Some(2), vec![1, 2]), Color::default()));
        std::fs::remove_dir_all(&s.dir).unwrap();
    }
}
