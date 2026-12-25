//! What SkyCtl recorded, as days that can be opened (ADR 0032). A date can have more than the Sun: a planet in the evening, the Moon, a second
//! camera. The Sun, with the camera that has the most stacks, is called like the date; everything else has a name with what it shows.

use crate::config::Config;
use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use sunlapse_core::folder::is_day;
use sunlapse_core::session::Session;
use sunlapse_core::{scan, space, subject};

/// Something else than the Sun is listed when it has at least so many stacks. A single one is a test.
const LEAST: usize = 2;

/// One thing that was recorded on a date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// The name of its session: that of the one it has, or the one it gets.
    pub day: String,
    pub date: String,
    /// What it shows, like "Sun" or "Jupiter".
    pub title: String,
    pub source: PathBuf,
    pub stacks: PathBuf,
    pub count: usize,
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

/// The date and the folder of stacks that are in some data folder. They are the same on every drive they are copied to.
fn place(stacks: &Path) -> Option<(String, String)> {
    let day = stacks.parent()?;
    let date = file_name(day);
    (is_day(&date) && day.parent()?.file_name()? == "stacks").then(|| (date, file_name(stacks)))
}

/// The camera in the name of a target's folder, like `sun_ha_ASI533MC-Pro_Lunt`: the first part that is not all small letters.
fn camera(folder: &str) -> Option<&str> {
    folder.split('_').skip(1).find(|p| p.chars().any(|c| !c.is_ascii_lowercase()))
}

/// The dates in a data folder with anything that can be opened.
pub fn dates(source: &Path) -> BTreeSet<String> {
    let days = std::fs::read_dir(source.join("stacks")).into_iter().flatten().flatten().map(|e| file_name(&e.path()));
    days.filter(|d| is_day(d) && !scan::targets(source, d).is_empty()).collect()
}

/// What is in these data folders, by date. `known` are the sessions there are.
fn find(sources: &[PathBuf], chosen: Option<&PathBuf>, known: &[Session]) -> Vec<Recorded> {
    // of the same stacks in two places, those in the chosen data folder, or else where there are more; of equal ones the first
    let mut all: BTreeMap<String, BTreeMap<String, (PathBuf, usize)>> = BTreeMap::new();
    for s in sources {
        for d in dates(s) {
            let day = all.entry(d.clone()).or_default();
            for (dir, n) in scan::targets(s, &d) {
                let there = day.entry(file_name(&dir)).or_insert_with(|| (s.clone(), n));
                if n > there.1 && Some(&there.0) != chosen {
                    *there = (s.clone(), n);
                }
            }
        }
    }
    let made: BTreeMap<(String, String), &str> = known.iter().filter_map(|s| Some((place(&s.stacks)?, s.date.as_str()))).collect();
    let mut used: HashSet<String> = known.iter().map(|s| s.date.clone()).collect();
    let mut out = vec![];
    for (date, targets) in all {
        let title = |folder: &str| subject::title_in(folder).unwrap_or_default();
        let main = targets.iter().filter(|t| title(t.0) == "Sun").max_by_key(|t| (t.1 .1, t.0)).map(|t| t.0.clone());
        for (folder, (source, count)) in &targets {
            let (title, is_main) = (title(folder), main.as_ref() == Some(folder));
            let has = made.get(&(date.clone(), folder.clone())).map(|d| d.to_string());
            if has.is_none() && !is_main && *count < LEAST {
                continue;
            }
            let day = has.unwrap_or_else(|| {
                let alone = targets.keys().filter(|t| subject::title_in(t).as_ref() == Some(&title)).count() == 1;
                let names = [
                    is_main.then(|| date.clone()),
                    alone.then(|| format!("{date} {title}")),
                    camera(folder).map(|c| format!("{date} {title} {c}")),
                    Some(format!("{date} {folder}")),
                ];
                let more = (2..).map(|n| format!("{date} {folder} {n}"));
                names.into_iter().flatten().chain(more).find(|n| !used.contains(n)).unwrap_or_default()
            });
            used.insert(day.clone());
            let stacks = source.join("stacks").join(&date).join(folder);
            out.push(Recorded { day, date: date.clone(), title, source: source.clone(), stacks, count: *count });
        }
    }
    out
}

impl Config {
    /// The sessions in their folder.
    pub fn made(&self) -> Result<Vec<Session>> {
        let Some(root) = &self.sessions else { return Ok(vec![]) };
        space::check_mounted(root)?;
        let all = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| Session::exists(d));
        Ok(all.filter_map(|d| Session::load(&d).ok()).filter(|s| self.session_dir(&s.date).is_ok_and(|d| d == s.dir)).collect())
    }

    /// Everything that was recorded, by date, and how its session is called. `made` are the sessions there are.
    pub fn recorded(&self, made: &[Session]) -> Vec<Recorded> {
        find(&self.sources(), self.source.as_ref(), made)
    }

    /// In this data folder, or in all that are known.
    fn recorded_in(&self, source: Option<&Path>) -> Result<Vec<Recorded>> {
        let made = self.made()?;
        if let Some(s) = source.or(self.source.as_deref()) {
            space::check_mounted(s)?;
        }
        Ok(source.map_or_else(|| self.recorded(&made), |s| find(&[s.to_path_buf()], None, &made)))
    }

    /// What a new session with this name is made of.
    pub fn recorded_as(&self, source: Option<&Path>, day: &str) -> Result<Recorded> {
        self.recorded_in(source)?.into_iter().find(|r| r.day == day).with_context(|| self.nothing_of(day))
    }

    /// The target of a date that has this in its folder's name, the one with the most stacks.
    pub fn recorded_target(&self, source: Option<&Path>, date: &str, target: &str) -> Result<Recorded> {
        let mut all = self.recorded_in(source)?;
        all.retain(|r| r.date == date && file_name(&r.stacks).to_lowercase().contains(&target.to_lowercase()));
        all.into_iter().max_by_key(|r| r.count).with_context(|| self.nothing_of(&format!("{date} with \"{target}\" in the name")))
    }

    fn nothing_of(&self, what: &str) -> String {
        let file = Config::path();
        format!("no connected drive has stacks of {what}; connect it, or name SkyCtl's data folder in the settings ({})", file.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN: &str = "sun_ha_Apollo-M_Lunt";
    const DAY: &str = "2026-12-24";

    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sunlapse-recorded-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn record(source: &Path, date: &str, folder: &str, n: usize) -> PathBuf {
        let t = source.join("stacks").join(date).join(folder);
        std::fs::create_dir_all(&t).unwrap();
        (0..n).for_each(|i| std::fs::write(t.join(format!("stack_burst_10000{i}_Sun_b{i}.fits")), "").unwrap());
        t
    }

    fn session(date: &str, stacks: &Path) -> Session {
        let found = scan::Scan::default();
        Session::new(Path::new("/x"), date, Path::new("/y"), stacks, scan::Rules::default(), found)
    }

    fn names(all: &[Recorded]) -> Vec<(&str, &str, usize)> {
        all.iter().map(|r| (r.day.as_str(), r.title.as_str(), r.count)).collect()
    }

    #[test]
    fn everything_that_was_recorded_on_a_date_is_a_day_of_its_own() {
        let d = root("all");
        record(&d, DAY, SUN, 5);
        record(&d, DAY, "jupiter_ASI533MC-Pro_C11", 3);
        record(&d, DAY, "moon_ASI533MC-Pro_C11", 1);
        record(&d, DAY, "other_ASI533MC-Pro_C11", 4);
        record(&d, "2026-12-23", "saturn_ASI533MC-Pro_C11", 2);
        record(&d, "2026-12-22", SUN, 1);
        record(&d, "2026-12-22", "sun_ha_ASI533MC-Pro_Lunt", 3);
        record(&d, "2026-12-22", "sun_ha_ASI2600MM-Pro_Lunt", 2);
        let all = find(std::slice::from_ref(&d), None, &[]);
        let want = [
            ("2026-12-22 Sun ASI2600MM-Pro", "Sun", 2),
            ("2026-12-22", "Sun", 3),
            ("2026-12-23 Saturn", "Saturn", 2),
            ("2026-12-24 Jupiter", "Jupiter", 3),
            (DAY, "Sun", 5),
        ];
        assert_eq!(names(&all), want);
        assert!(all.iter().all(|r| is_day(&r.day) || sunlapse_core::folder::is_name(&r.day)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_has_a_session_keeps_its_name() {
        let d = root("known");
        record(&d, DAY, SUN, 5);
        let jupiter = record(&d, DAY, "jupiter_ASI533MC-Pro_C11", 3);
        // made of the same stacks on another drive, as a folder of pictures
        let elsewhere = Path::new("/Volumes/other/stacks").join(DAY).join("jupiter_ASI533MC-Pro_C11");
        for stacks in [&jupiter, &elsewhere] {
            let all = find(std::slice::from_ref(&d), None, &[session("my transit", stacks)]);
            assert_eq!(names(&all), [("my transit", "Jupiter", 3), (DAY, "Sun", 5)]);
        }
        // the date was used for the planet before the Sun could be opened beside it
        let all = find(std::slice::from_ref(&d), None, &[session(DAY, &jupiter)]);
        assert_eq!(names(&all), [(DAY, "Jupiter", 3), ("2026-12-24 Sun", "Sun", 5)]);
        // a second camera got ahead of the one that was opened
        let sun = d.join("stacks").join(DAY).join(SUN);
        record(&d, DAY, "sun_ha_ASI533MC-Pro_Lunt", 9);
        let all = find(std::slice::from_ref(&d), None, &[session(DAY, &sun)]);
        assert_eq!(names(&all), [("2026-12-24 Jupiter", "Jupiter", 3), ("2026-12-24 Sun ASI533MC-Pro", "Sun", 9), (DAY, "Sun", 5)]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn of_the_same_stacks_on_two_drives_those_with_more_are_taken_unless_a_folder_was_chosen() {
        let d = root("drives");
        for (name, n) in [("a", 1), ("b", 3), ("c", 3)] {
            record(&d.join(name), DAY, SUN, n);
        }
        let all = ["a", "b", "c"].map(|n| d.join(n));
        assert_eq!(find(&all, None, &[])[0].source, d.join("b"));
        assert_eq!(find(&all, Some(&d.join("a")), &[])[0].source, d.join("a"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_archive_is_looked_at_besides_the_chosen_folder() {
        let d = root("archive");
        record(&d.join("drive"), DAY, SUN, 1);
        record(&d.join("copy"), "2026-12-22", SUN, 1);
        record(&d.join("drive"), DAY, "jupiter_ASI533MC-Pro_C11", 2);
        let c = Config { source: Some(d.join("drive")), archives: vec![d.join("copy")], sessions: Some(d.clone()), ..Config::default() };
        assert_eq!(c.recorded_as(None, "2026-12-22").unwrap().source, d.join("copy"));
        assert_eq!(c.recorded_as(None, "2026-12-24 Jupiter").unwrap().count, 2);
        assert!(c.recorded_as(None, "2026-12-24 Moon").is_err());
        assert_eq!(c.recorded_target(None, DAY, "Jup").unwrap().day, "2026-12-24 Jupiter");
        assert_eq!(c.recorded_target(None, DAY, "sun").unwrap().day, DAY);
        assert!(c.recorded_target(None, DAY, "mars").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
