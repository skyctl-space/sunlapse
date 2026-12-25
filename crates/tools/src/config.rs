//! The settings file: where the data and the programs are.

use anyhow::{ensure, Context, Result};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use sunlapse_core::folder::{self, is_day, is_name};
use sunlapse_core::scan::{self, Rules};
use sunlapse_core::session::{Session, Video};
use sunlapse_core::space;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// SkyCtl's data folder (the one with `stacks/`). Without it, the connected drives are searched.
    pub source: Option<PathBuf>,
    /// More data folders, for instance with days that were copied from the recorder's drive.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub archives: Vec<PathBuf>,
    /// Where the sessions go, one folder per day (YYMMDD).
    pub sessions: Option<PathBuf>,
    pub allow_internal_disk: bool,
    pub ffmpeg: Option<PathBuf>,
    /// Only for those who let it color their frames.
    pub pixinsight: Option<PathBuf>,
    /// What a single picture is opened with. Without it, PixInsight or Siril, if they are there.
    pub editor: Option<PathBuf>,
    pub rules: Rules,
    pub video: Video,
    /// A program that version 0.1 needed. A settings file that names it is still good.
    #[serde(skip_serializing)]
    pub imppg: Option<IgnoredAny>,
}

/// What SkyCtl calls its data folder on a drive; the second is its earlier name.
const DATA: [&str; 2] = ["skyctl", "rustflare"];

#[cfg(target_os = "macos")]
mod usual {
    // a program opened from the Finder does not get the PATH of the shell
    pub const FFMPEG: &[&str] = &["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"];
    pub const PIXINSIGHT: &[&str] = &["/Applications/PixInsight/PixInsight.app"];
    pub const SIRIL: &[&str] = &["/Applications/Siril.app"];
}
#[cfg(windows)]
mod usual {
    pub const FFMPEG: &[&str] = &[];
    pub const PIXINSIGHT: &[&str] = &[r"C:\Program Files\PixInsight\bin\PixInsight.exe"];
    pub const SIRIL: &[&str] = &[r"C:\Program Files\Siril\bin\siril.exe"];
}
#[cfg(not(any(target_os = "macos", windows)))]
mod usual {
    pub const FFMPEG: &[&str] = &[];
    pub const PIXINSIGHT: &[&str] = &["/opt/PixInsight/bin/PixInsight"];
    pub const SIRIL: &[&str] = &["/usr/bin/siril"];
}

/// Folders, as the settings file has them.
pub fn list(folders: &[PathBuf]) -> toml_edit::Value {
    folders.iter().map(|p| p.to_string_lossy().to_string()).collect::<toml_edit::Array>().into()
}

/// The name of the settings' folder. An app that is only for trying something gets another one when it is built.
const FOLDER: &str = match option_env!("SUNLAPSE_FOLDER") {
    Some(f) => f,
    None => "sunlapse",
};

impl Config {
    pub fn path() -> PathBuf {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
        if let Some(p) = var("SUNLAPSE_CONFIG") {
            return p;
        }
        let folder = if cfg!(windows) { var("APPDATA") } else { var("XDG_CONFIG_HOME") };
        folder.unwrap_or_else(|| var("HOME").unwrap_or_default().join(".config")).join(FOLDER).join("config.toml")
    }

    pub fn load() -> Result<Config> {
        Config::load_from(&Config::path())
    }

    fn load_from(p: &Path) -> Result<Config> {
        match std::fs::read_to_string(p) {
            Ok(t) => toml::from_str(&t).with_context(|| format!("in {}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {}", p.display())),
        }
    }

    /// Changes one setting of a settings file, or removes it. The rest of the file, with its comments, stays as it is.
    pub fn change(file: &Path, key: &str, value: Option<toml_edit::Value>) -> Result<Config> {
        Config::load_from(file)?;
        let mut t: toml_edit::DocumentMut = std::fs::read_to_string(file).unwrap_or_default().parse()?;
        match value {
            Some(v) => t[key] = toml_edit::value(v),
            None => {
                t.remove(key);
            }
        }
        let text = t.to_string();
        let new: Config = toml::from_str(&text)?;
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).with_context(|| format!("cannot make the folder {}", d.display()))?;
        }
        let part = file.with_extension("part");
        std::fs::write(&part, text).and_then(|_| std::fs::rename(&part, file)).with_context(|| format!("cannot write {}", file.display()))?;
        Ok(new)
    }

    /// The data folders to look for stacks in: the one of the settings, or those of the connected drives; and then the archives.
    pub fn sources(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = match &self.source {
            Some(s) => vec![s.clone()],
            None => {
                let all = space::drives().into_iter().flat_map(|d| DATA.map(|n| d.join(n)));
                all.filter(|s| s.join("stacks").is_dir()).collect()
            }
        };
        let more: Vec<PathBuf> = self.archives.iter().filter(|a| !all.contains(a)).cloned().collect();
        all.extend(more);
        all
    }

    /// The data folder that a chosen folder stands for: itself, the one it is the `stacks` folder of, or the one on that drive.
    pub fn data_folder(chosen: &Path) -> Result<PathBuf> {
        let above = chosen.parent().filter(|_| chosen.file_name().is_some_and(|n| n == "stacks"));
        let all = std::iter::once(chosen.to_path_buf()).chain(above.map(Path::to_path_buf)).chain(DATA.map(|n| chosen.join(n)));
        all.into_iter()
            .find(|p| p.join("stacks").is_dir())
            .with_context(|| format!("{} has no folder \"stacks\" in it; choose the data folder that SkyCtl records to", chosen.display()))
    }

    /// The recorder's data folder for a day: the one of the settings, or the one on the connected drives with the most stacks of it.
    pub fn source_for(&self, date: &str) -> Result<PathBuf> {
        if let Some(s) = self.source.as_ref().filter(|s| self.archives.is_empty() || days_of(s).iter().any(|d| d.0 == date)) {
            space::check_mounted(s)?;
            return Ok(s.clone());
        }
        richest(self.sources(), date).with_context(|| {
            format!(
                "no connected drive has stacks of {date}; connect it, or name SkyCtl's data folder in the settings ({})",
                Config::path().display()
            )
        })
    }

    /// The days with solar stacks, and how many each has. For a day on two drives it is the larger number: that drive is the one used.
    pub fn recorded_days(&self) -> Vec<(String, usize)> {
        let mut days = BTreeMap::new();
        for s in self.sources() {
            for (d, n) in days_of(&s) {
                let most: &mut usize = days.entry(d).or_default();
                *most = n.max(*most);
            }
        }
        days.into_iter().collect()
    }

    /// The one of the settings, the one that came with the app, or an installed one.
    pub fn ffmpeg_program(&self) -> Option<PathBuf> {
        let own = Config::own_ffmpeg().filter(|_| self.ffmpeg.is_none());
        own.or_else(|| program(&self.ffmpeg, usual::FFMPEG, "ffmpeg"))
    }

    pub fn pixinsight_program(&self) -> Option<PathBuf> {
        program(&self.pixinsight, usual::PIXINSIGHT, "PixInsight")
    }

    /// The programs for single pictures that are there without being chosen.
    pub fn editors(&self) -> Vec<Editor> {
        let siril = program(&None, usual::SIRIL, if cfg!(target_os = "macos") { "Siril" } else { "siril" });
        [self.pixinsight_program(), siril].into_iter().flatten().map(Editor::of).collect()
    }

    /// The program that a single picture is opened with.
    pub fn editor(&self) -> Option<Editor> {
        match &self.editor {
            Some(p) => executable(p).map(|_| Editor::of(p.clone())),
            None => self.editors().into_iter().next(),
        }
    }

    /// The ffmpeg that was installed together with this program.
    pub fn own_ffmpeg() -> Option<PathBuf> {
        let beside = std::env::current_exe().ok()?.with_file_name(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
        beside.is_file().then_some(beside)
    }

    /// Opens a day's session. When its stacks are not where they were, but in another data folder that is known, it goes on with those.
    pub fn session(&self, dir: &Path) -> Result<Session> {
        let mut s = Session::load(dir)?;
        if s.pictures.is_none() && s.follow(&self.sources()) {
            let to = [s.source.clone()];
            s = Session::update(dir, |s| Ok(s.follow(&to)))?.0;
        }
        Ok(s)
    }

    /// The folder of a day's session. `date` is a day, or the name of one that comes from a folder of pictures.
    pub fn session_dir(&self, date: &str) -> Result<PathBuf> {
        let name = if is_day(date) { date.replace('-', "")[2..].to_string() } else { date.to_string() };
        ensure!(is_day(date) || is_name(date), "\"{date}\" cannot be the name of a day");
        Ok(self.root()?.join(name))
    }

    /// Where the stacks go that are made from videos.
    pub fn stacks_dir(&self) -> Result<PathBuf> {
        Ok(self.root()?.join("stacks"))
    }

    fn root(&self) -> Result<&PathBuf> {
        self.sessions.as_ref().with_context(|| {
            format!(
                "Where should the videos and their files go? Choose a folder in the settings, or write  sessions = \"...\"  in {}",
                Config::path().display()
            )
        })
    }

    /// The name of the day that a folder of pictures is: the one it has already, or a new one that is free.
    pub fn name_for(&self, pictures: &Path) -> Result<String> {
        folder::check(pictures)?;
        let root = self.root()?;
        space::check_mounted(root)?;
        let known = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| Session::exists(d));
        let mut known = known.filter_map(|d| Session::load(&d).ok()).filter(|s| s.pictures.is_some() && root.join(&s.date) == s.dir);
        if let Some(s) = known.find(|s| s.stacks == pictures) {
            return Ok(s.date);
        }
        let name = folder::name_of(pictures);
        let all = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}")));
        // the pictures may be in the folder of the sessions themselves
        all.into_iter().find(|n| !root.join(n).exists()).context("no name is free")
    }
}

/// A program that opens a picture, by its name and place. On a Mac it is the program as one sees it, not the file inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editor {
    pub name: String,
    pub program: PathBuf,
}

impl Editor {
    fn of(p: PathBuf) -> Editor {
        let program = p.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).unwrap_or(&p).to_path_buf();
        let name = program.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let known = ["PixInsight", "Siril"].into_iter().find(|k| k.eq_ignore_ascii_case(&name));
        Editor { name: known.map_or(name, String::from), program }
    }
}

fn richest(sources: Vec<PathBuf>, date: &str) -> Option<PathBuf> {
    let there = sources.into_iter().filter(|s| s.join("stacks").join(date).is_dir());
    let count = |s: &PathBuf| scan::find_target(s, date, None).map_or(0, |t| scan::stacks_in(&t).len());
    // of equal ones the first
    there.map(|s| (count(&s), s)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|x| x.1)
}

/// The days with solar stacks in a data folder, and how many each has.
pub fn days_of(source: &Path) -> Vec<(String, usize)> {
    let days = std::fs::read_dir(source.join("stacks")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string());
    days.filter(|d| is_day(d)).filter_map(|d| scan::find_target(source, &d, None).ok().map(|t| (d, scan::stacks_in(&t).len()))).collect()
}

/// Where the sessions go when nobody chose a folder: beside the films of the user.
pub fn usual_sessions() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)?;
    Some(home.join(if cfg!(target_os = "macos") { "Movies" } else { "Videos" }).join("SunLapse"))
}

/// The free bytes of the disk that a folder is on.
pub fn free(folder: &Path) -> Option<u64> {
    fs4::available_space(folder).ok()
}

/// The file to start for a program: on a Mac, a program is a folder with it inside.
pub fn executable(p: &Path) -> Option<PathBuf> {
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    let inside = p.join("Contents/MacOS");
    let own = p.file_stem().map(|n| inside.join(n)).filter(|f| f.is_file());
    own.or_else(|| std::fs::read_dir(&inside).ok()?.flatten().map(|e| e.path()).find(|f| f.is_file()))
}

/// A program: the one named in the settings, else the first that exists in the usual places, else on the PATH.
pub fn program(set: &Option<PathBuf>, usual: &[&str], on_path: &str) -> Option<PathBuf> {
    if let Some(p) = set {
        return executable(p);
    }
    let name = format!("{on_path}{}", std::env::consts::EXE_SUFFIX);
    usual
        .iter()
        .find_map(|p| executable(Path::new(p)))
        .or_else(|| std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&name)).find(|p| Path::is_file(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misspelled_setting_is_refused() {
        assert!(toml::from_str::<Config>("sesions = \"/x\"").is_err());
        let c: Config = toml::from_str("sessions = \"/x\"\nimppg = \"/of/version/0.1\"\n[rules]\norient = \"after\"\n").unwrap();
        assert_eq!(c.rules.orient, sunlapse_core::scan::Orient::After);
        assert_eq!(c.session_dir("2026-12-22").unwrap(), PathBuf::from("/x").join("261222"));
    }

    #[test]
    fn a_picture_is_opened_with_the_program_that_was_chosen() {
        let d = folder("editor");
        let app = d.join("My Editor.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/start"), "").unwrap();
        std::fs::write(d.join("siril"), "").unwrap();
        let with = |p: PathBuf| Config { editor: Some(p), ..Config::default() }.editor();
        let is = |name: &str, p: &Path| Some(Editor { name: name.into(), program: p.into() });
        assert_eq!(with(app.clone()), is("My Editor", &app));
        assert_eq!(with(d.join("siril")), is("Siril", &d.join("siril")));
        // one that is gone is not replaced by another behind one's back
        assert_eq!(with(d.join("gone")), None);
        // the PixInsight that was chosen for the color is offered, too
        let c = Config { pixinsight: Some(app.clone()), ..Config::default() };
        assert_eq!((c.editor(), c.editors().first().cloned()), (is("My Editor", &app), is("My Editor", &app)));
        std::fs::remove_dir_all(d).unwrap();
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sunlapse-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_setting_is_changed_and_the_rest_of_the_file_stays() {
        let d = folder("change");
        let f = d.join("new/config.toml");
        assert_eq!(Config::change(&f, "sessions", Some("/a".into())).unwrap().sessions, Some("/a".into()));
        std::fs::write(&f, "# mine\nsessions = \"/x\" # here\n\n[video]\nfps = 30.0\n").unwrap();
        let c = Config::change(&f, "ffmpeg", Some("/y".into())).unwrap();
        assert_eq!((c.ffmpeg, c.video.fps), (Some("/y".into()), 30.0));
        let c = Config::change(&f, "sessions", None).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(c.sessions.is_none() && text.contains("ffmpeg = \"/y\"") && text.contains("fps = 30.0"), "{text}");
        std::fs::write(&f, "sesions = \"/x\"\n").unwrap();
        assert!(Config::change(&f, "ffmpeg", None).is_err(), "a file with a mistake is not written over");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_archive_is_looked_at_besides_the_chosen_folder() {
        let d = folder("archive");
        for (name, day) in [("drive", "2026-12-24"), ("copy", "2026-12-22")] {
            let t = d.join(name).join("stacks").join(day).join("Sun");
            std::fs::create_dir_all(&t).unwrap();
            std::fs::write(t.join("stack_burst_100000_Sun_b1.fits"), "").unwrap();
        }
        let f = d.join("config.toml");
        Config::change(&f, "source", Some(d.join("drive").to_string_lossy().to_string().into())).unwrap();
        let c = Config::change(&f, "archives", Some(list(&[d.join("copy")]))).unwrap();
        assert_eq!(c.recorded_days(), [("2026-12-22".to_string(), 1), ("2026-12-24".to_string(), 1)]);
        assert_eq!((c.source_for("2026-12-24").unwrap(), c.source_for("2026-12-22").unwrap()), (d.join("drive"), d.join("copy")));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_day_on_two_drives_is_taken_from_the_one_with_more_stacks() {
        let d = folder("drives");
        let day = "2026-12-22";
        for (name, n) in [("a", 1), ("b", 3), ("c", 3)] {
            let t = d.join(name).join("stacks").join(day).join("Sun");
            std::fs::create_dir_all(&t).unwrap();
            (0..n).for_each(|i| std::fs::write(t.join(format!("stack_burst_10000{i}_Sun_b{i}.fits")), "").unwrap());
        }
        let all = || ["a", "b", "c"].map(|n| d.join(n)).to_vec();
        assert_eq!(days_of(&d.join("b")), [(day.to_string(), 3)]);
        assert_eq!(richest(all(), day), Some(d.join("b")));
        assert_eq!(richest(all(), "2026-12-23"), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_folder_of_pictures_gets_a_name_that_is_free() {
        let d = folder("names");
        let c = Config { sessions: Some(d.clone()), ..Config::default() };
        let pictures = d.join("2026-12-22/AS_P25");
        std::fs::create_dir_all(&pictures).unwrap();
        assert!(c.name_for(&pictures).is_err(), "nothing in it");
        ["a.tif", "b.tif"].iter().for_each(|n| std::fs::write(pictures.join(n), "").unwrap());
        assert_eq!(c.name_for(&pictures).unwrap(), "2026-12-22 AS_P25");
        std::fs::create_dir_all(d.join("2026-12-22 AS_P25")).unwrap();
        assert_eq!(c.name_for(&pictures).unwrap(), "2026-12-22 AS_P25 2");
        assert_eq!(c.session_dir("2026-12-22 AS_P25").unwrap(), d.join("2026-12-22 AS_P25"));
        assert!(c.session_dir("../x").is_err() && c.session_dir("261222").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_chosen_folder_is_understood() {
        let d = folder("chosen");
        let data = d.join("skyctl");
        std::fs::create_dir_all(data.join("stacks")).unwrap();
        for p in [&d, &data, &data.join("stacks")] {
            assert_eq!(Config::data_folder(p).unwrap(), data);
        }
        assert!(Config::data_folder(&data.join("elsewhere")).is_err());
        let app = d.join("Some.app/Contents/MacOS");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("Some"), "").unwrap();
        assert_eq!(executable(&d.join("Some.app")), Some(app.join("Some")));
        assert_eq!(executable(&d), None);
        std::fs::remove_dir_all(d).unwrap();
    }
}
