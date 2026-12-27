//! A folder of pictures that SkyCtl did not make: which ones are used, in what order, and when they were taken (ADR 0018).

use crate::picture;
use anyhow::{bail, ensure, Result};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// What the order of the pictures comes from, the most reliable first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// The time in the header.
    Header,
    /// A time in the name.
    Clock,
    /// The name, with numbers counted as numbers.
    Name,
    /// The date of the file. Never taken by itself: copying the files or stacking them in another order changes it.
    File,
}

impl Sort {
    /// Whether it also tells when the pictures were taken. Without that they count as evenly spaced.
    pub fn has_times(self) -> bool {
        matches!(self, Sort::Header | Sort::Clock)
    }
}

/// How the pictures of a folder were put in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pictures {
    pub by: Sort,
    /// All that would be possible.
    pub can: Vec<Sort>,
    /// The day of the first picture, YYYY-MM-DD, when it is known.
    pub day: Option<String>,
}

const DAY: f64 = 86400.0;
/// Times are only believed when hardly any two pictures have the same one.
const DISTINCT: f64 = 0.9;

/// The day in the name of a folder on the way to a file, the nearest one: "2026-11-30/saturn" or "Saturn 2026-11-30".
pub fn day_in(p: &Path) -> Option<String> {
    let in_name = |name: &str| name.as_bytes().windows(10).filter_map(|w| std::str::from_utf8(w).ok()).find(|w| is_day(w)).map(String::from);
    p.ancestors().filter_map(|a| a.file_name()).find_map(|n| in_name(&n.to_string_lossy()))
}

pub fn is_day(d: &str) -> bool {
    // the check for a date takes " 2026-1-2" for one, too
    let shape = |(i, b): (usize, u8)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() };
    d.len() == 10 && d.bytes().enumerate().all(shape) && NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()
}

/// Whether this can be the name of a day that comes from a folder. It is also that of the session's own folder and of the videos.
pub fn is_name(n: &str) -> bool {
    let six = n.len() == 6 && n.bytes().all(|b| b.is_ascii_digit()); // SkyCtl's days have such folders
    !n.is_empty() && n.len() <= 200 && !six && !is_day(n) && !n.starts_with('.') && !n.ends_with(['.', ' ']) && !n.contains(is_bad)
}

fn is_bad(c: char) -> bool {
    c.is_control() || "/\\:*?\"<>|".contains(c)
}

/// So many characters of a folder's name are kept.
pub const LONGEST: usize = 60;

/// The name for the day of a folder: its own, with that of the folder above it when it says too little alone.
pub fn name_of(folder: &Path) -> String {
    let clean = |p: Option<&Path>| -> String {
        let n = p.and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        let n: String = n.chars().map(|c| if is_bad(c) { ' ' } else { c }).take(LONGEST).collect();
        n.trim_matches(['.', ' ']).to_string()
    };
    let (own, above) = (clean(Some(folder)), clean(folder.parent()));
    let low = own.to_lowercase();
    let usual = ["stacks", "stacked", "stack", "tif", "tiff", "fits", "fit", "png", "images", "pictures", "output", "aligned", "capture"];
    // AutoStakkert makes a folder such as AS_P25 beside every recording
    let vague = !is_name(&own) || usual.contains(&low.as_str()) || low.starts_with("as_") || date_in(&own).is_some_and(|_| own.len() <= 10);
    let name = if vague { format!("{above} {own}").trim().to_string() } else { own };
    if is_name(&name) {
        name
    } else {
        format!("{name} pictures").trim().to_string()
    }
}

/// The pictures of a folder, and what is left out with the reason. What is in folders inside it is not looked at.
pub fn list(dir: &Path) -> (Vec<PathBuf>, Vec<(String, String)>) {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let stem = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    // on some drives a Mac puts a hidden file "._name" beside every file
    all.retain(|p| picture::rank(p).is_some() && !name(p).starts_with('.') && p.is_file());
    all.sort_by_key(|p| (picture::rank(p), name(p)));
    let (mut out, mut left, mut seen) = (vec![], vec![], BTreeMap::new());
    let stems: HashSet<String> = all.iter().map(|p| stem(p)).collect();
    for p in all {
        let s = stem(&p);
        if s.strip_suffix("_conv").is_some_and(|plain| stems.contains(plain)) {
            left.push((name(&p), "sharpened already; the picture without \"_conv\" is used".to_string()));
        } else if let Some(first) = seen.get(&s) {
            left.push((name(&p), format!("the same name as {first}, which is used")));
        } else {
            seen.insert(s, name(&p));
            out.push(p);
        }
    }
    out.sort_by(|a, b| natural(&name(a), &name(b)));
    (out, left)
}

/// Whether a day can be made of this folder, with a sentence that tells why not.
pub fn check(dir: &Path) -> Result<()> {
    crate::space::check_mounted(dir)?;
    ensure!(dir.is_absolute() && dir.is_dir(), "there is no folder {}", dir.display());
    if let Some(s) = dir.ancestors().take(2).find(|d| crate::session::Session::exists(d)) {
        bail!("{} was made by SunLapse; choose the folder with the stacks", s.display());
    }
    let n = list(dir).0.len();
    if n == 0 && dir.join("stacks").is_dir() {
        bail!("{} is a data folder of SkyCtl; choose it in the settings, and its days are in the list", dir.display());
    }
    ensure!(n > 0, "there are no FITS, TIFF or PNG pictures in {} (folders inside it are not looked at)", dir.display());
    ensure!(n > 1, "a timelapse needs at least two pictures, and {} has only one", dir.display());
    Ok(())
}

/// Compares names as people do: `sun_2` is before `sun_10`.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a, b);
    loop {
        let (Some(c), Some(d)) = (x.chars().next(), y.chars().next()) else { return x.len().cmp(&y.len()).then_with(|| a.cmp(b)) };
        if c.is_ascii_digit() && d.is_ascii_digit() {
            let run = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            let ((m, p), (n, q)) = (x.split_at(run(x)), y.split_at(run(y)));
            let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
            match m.len().cmp(&n.len()).then_with(|| m.cmp(n)) {
                Ordering::Equal => (x, y) = (p, q),
                other => return other,
            }
        } else {
            match c.to_lowercase().cmp(d.to_lowercase()) {
                Ordering::Equal => (x, y) = (&x[c.len_utf8()..], &y[d.len_utf8()..]),
                other => return other,
            }
        }
    }
}

/// The time of the recording in a FITS header, in seconds since 1970.
pub fn header_time(cards: &[(String, String)]) -> Option<f64> {
    let card = |k: &str| cards.iter().find(|c| c.0 == k).map(|c| c.1.trim()).filter(|v| !v.is_empty());
    let read = |v: &str| {
        let v = v.trim_end_matches('Z').replace(' ', "T");
        NaiveDateTime::parse_from_str(&v, "%Y-%m-%dT%H:%M:%S%.f").ok()
    };
    let t = ["DATE-OBS", "DATE-AVG", "DATE-BEG"].iter().filter_map(|k| card(k)).find_map(read);
    // in older files the day and the time are apart
    let t = t.or_else(|| read(&format!("{}T{}", card("DATE-OBS")?, card("TIME-OBS").or_else(|| card("UT"))?)));
    t.map(seconds)
}

fn seconds(t: NaiveDateTime) -> f64 {
    t.and_utc().timestamp_millis() as f64 / 1000.0
}

/// Whether the times of all pictures can be used to put them in order.
pub fn usable(times: &[Option<f64>]) -> Option<Vec<f64>> {
    let all: Vec<f64> = times.iter().copied().collect::<Option<_>>()?;
    let different: HashSet<i64> = all.iter().map(|t| (t * 1000.0) as i64).collect();
    (all.len() > 1 && different.len() as f64 >= DISTINCT * all.len() as f64).then_some(all)
}

/// A number in a name: where it begins and its digits.
type Run<'a> = (usize, &'a str);

fn runs(name: &str) -> Vec<Run<'_>> {
    let (mut out, mut i) = (vec![], 0);
    while let Some(a) = name[i..].find(|c: char| c.is_ascii_digit()).map(|a| a + i) {
        let b = name[a..].find(|c: char| !c.is_ascii_digit()).map_or(name.len(), |b| a + b);
        out.push((a, &name[a..b]));
        i = b;
    }
    out
}

/// What is between a number and the next one.
fn between<'a>(name: &'a str, r: &[Run], i: usize) -> Option<&'a str> {
    Some(&name[r[i].0 + r[i].1.len()..r.get(i + 1)?.0])
}

/// One sign that people put between the parts of a date or a time.
fn is_sign(s: Option<&str>) -> bool {
    s.is_some_and(|s| ["-", "_", ".", ":", " "].contains(&s) || s == "h" || s == "m")
}

/// A day that begins with this number of the name, and the number after it.
fn date_at(name: &str, r: &[Run], i: usize) -> Option<(NaiveDate, usize)> {
    let ymd = |y: &str, m: &str, d: &str| {
        let y: i32 = y.parse().ok().filter(|y| (1990..2100).contains(y))?;
        NaiveDate::from_ymd_opt(y, m.parse().ok()?, d.parse().ok()?)
    };
    let two = |k: usize| r.get(k).is_some_and(|x| x.1.len() == 2) && is_sign(between(name, r, k - 1));
    match r[i].1 {
        s if s.len() == 8 => Some((ymd(&s[..4], &s[4..6], &s[6..])?, i + 1)),
        s if s.len() == 4 && two(i + 1) && two(i + 2) => Some((ymd(s, r[i + 1].1, r[i + 2].1)?, i + 3)),
        _ => None,
    }
}

fn date_in(name: &str) -> Option<NaiveDate> {
    let r = runs(name);
    (0..r.len()).find_map(|i| date_at(name, &r, i)).map(|d| d.0)
}

/// A time of day that begins with this number of the name: 145518, 14_55_18, and right after a date also 1455_3 (a tenth of a minute, as
/// WinJUPOS has it), 1455 and 14-55.
fn clock_at(name: &str, r: &[Run], i: usize, dated: bool) -> Option<f64> {
    let at = |h: &str, m: &str, s: f64| {
        let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
        (h < 24 && m < 60 && s < 60.0).then(|| (h * 3600 + m * 60) as f64 + s)
    };
    let next = |k: usize, len: usize| r.get(k).filter(|x| x.1.len() == len && is_sign(between(name, r, k - 1))).map(|x| x.1);
    let s = r.get(i)?.1;
    match s.len() {
        6 => at(&s[..2], &s[2..4], s[4..].parse().ok()?),
        4 if dated => {
            let (h, m) = s.split_at(2);
            let rest = next(i + 1, 1).map(|t| t.parse::<f64>().map(|t| t * 6.0)).or_else(|| next(i + 1, 2).map(str::parse));
            at(h, m, rest.transpose().ok()?.unwrap_or(0.0))
        }
        2 => match (next(i + 1, 2), next(i + 2, 2)) {
            (Some(m), Some(x)) => at(s, m, x.parse().ok()?),
            (Some(m), None) if dated => at(s, m, 0.0),
            _ => None,
        },
        _ => None,
    }
}

/// The times that the names of all pictures have, in seconds since 1970, and whether the day is known too. `folder` may tell the day.
pub fn times_in(names: &[&str], folder: &Path) -> Option<(Vec<f64>, bool)> {
    let whole = |n: &str| -> Option<f64> {
        let r = runs(n);
        let (d, k) = (0..r.len()).find_map(|i| date_at(n, &r, i))?;
        let gap = between(n, &r, k - 1)?;
        let near = gap.len() <= 3 && gap.chars().all(|c| " _-T".contains(c));
        clock_at(n, &r, k, true).filter(|_| near).map(|s| seconds(d.and_time(NaiveTime::MIN)) + s)
    };
    if let Some(t) = usable(&names.iter().map(|n| whole(n)).collect::<Vec<_>>()) {
        return Some((t, true));
    }
    // without the day beside it, a time is at the same place in every name, and differs from picture to picture
    let all: Vec<Vec<Run>> = names.iter().map(|n| runs(n)).collect();
    let most = all.iter().map(Vec::len).min()?;
    let mut t = (0..most).rev().find_map(|k| {
        let t = usable(&names.iter().zip(&all).map(|(n, r)| clock_at(n, r, k, false)).collect::<Vec<_>>())?;
        // 000001, 000002 … are numbers that look like times
        let number = |r: &Vec<Run>| r[k].1.parse::<f64>().unwrap_or(0.0);
        let (lo, hi) = all.iter().map(number).fold((f64::MAX, 0.0f64), |a, x| (a.0.min(x), a.1.max(x)));
        (all[0][k].1.len() < 6 || hi - lo >= 2.0 * names.len() as f64).then_some(t)
    })?;
    past_midnight(&mut t);
    let day = names.first().and_then(|n| date_in(n)).or_else(|| folder.ancestors().take(3).find_map(|p| date_in(&p.file_name()?.to_string_lossy())));
    let start = day.map_or(0.0, |d| seconds(d.and_time(NaiveTime::MIN)));
    t.iter_mut().for_each(|t| *t += start);
    Some((t, day.is_some()))
}

/// The few names that have no time while all others do, and with it keep the whole folder from being put in the order of its times: a
/// `preview.png` beside the stacks.
pub fn strays(names: &[&str], folder: &Path) -> Vec<usize> {
    let shape = |n: &str| -> String {
        let mut s: String = n.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        while s.contains("00") {
            s = s.replace("00", "0");
        }
        s
    };
    let timed = |keep: &dyn Fn(usize) -> bool| {
        let some: Vec<&str> = names.iter().enumerate().filter(|(i, _)| keep(*i)).map(|(_, n)| *n).collect();
        some.len() > 1 && times_in(&some, folder).is_some()
    };
    if names.len() < 10 || timed(&|_| true) {
        return vec![];
    }
    let shapes: Vec<String> = names.iter().map(|n| shape(n)).collect();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    shapes.iter().for_each(|s| *count.entry(s).or_default() += 1);
    let few = names.len().div_ceil(20);
    // those that look like nothing else in the folder
    let odd: Vec<usize> = (0..names.len()).filter(|i| count[shapes[*i].as_str()] <= few).collect();
    if !odd.is_empty() && odd.len() <= few && timed(&|i| !odd.contains(&i)) {
        odd
    } else {
        vec![]
    }
}

/// Times of day of one session: it begins after the longest pause, which may not be the one around midnight.
fn past_midnight(t: &mut [f64]) {
    let mut s = t.to_vec();
    s.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (s.first(), s.last()) else { return };
    let night = DAY - (last - first);
    let Some(w) = s.windows(2).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0]))).filter(|w| w[1] - w[0] > night) else { return };
    let end = w[0];
    t.iter_mut().filter(|t| **t <= end).for_each(|t| *t += DAY);
}

/// The time of day of these seconds, HHMMSS.
pub fn clock(time: f64) -> String {
    let s = time.rem_euclid(DAY) as u32;
    NaiveTime::from_num_seconds_from_midnight_opt(s.min(86399), 0).map_or(String::new(), |t| {
        let (h, m, s) = (t.hour(), t.minute(), t.second());
        format!("{h:02}{m:02}{s:02}")
    })
}

/// The same on this computer's clock, for seconds of the time in a header, which is UTC.
pub fn local_clock(time: f64) -> String {
    chrono::DateTime::from_timestamp(time as i64, 0).map_or(String::new(), |t| t.with_timezone(&chrono::Local).format("%H%M%S").to_string())
}

/// The day of these seconds, YYYY-MM-DD.
pub fn day(time: f64) -> Option<String> {
    chrono::DateTime::from_timestamp(time as i64, 0).map(|t| t.format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock times found in these names, and whether the day is known.
    fn found(names: &[&str], folder: &str) -> Option<(Vec<String>, bool)> {
        times_in(names, Path::new(folder)).map(|(t, d)| (t.iter().map(|t| clock(*t)).collect(), d))
    }

    #[test]
    fn a_folder_can_name_the_day() {
        let of = |p: &str| day_in(Path::new(p));
        assert_eq!(of("/drive/2026-11-30/saturn/take 4").as_deref(), Some("2026-11-30"));
        assert_eq!(of("/drive/2026-11-30/Saturn 2026-12-01 été").as_deref(), Some("2026-12-01"));
        assert_eq!(of("/drive/Jupiter 2026-12-24").as_deref(), Some("2026-12-24"));
        assert_eq!((of("/drive/2026-13-30/x"), of("/drive/20261130")), (None, None));
    }

    #[test]
    fn times_are_found_as_capture_programs_write_them() {
        for (names, day) in [
            (["2026-12-22-1455_3-Sun.tif", "2026-12-22-1500_0-Sun.tif"], true), // WinJUPOS, FireCapture
            (["2026-12-22-145518-Sun_l5_ap99", "2026-12-22-150000-Sun_l5_ap87"], true),
            (["2026-12-22T14:55:18", "2026-12-22T15:00:00"], true),
            (["20261222_145518_ha", "20261222_150000_ha"], true),
            (["Sun 2026-12-22 14-55-18", "Sun 2026-12-22 15-00-00"], true),
            (["14_55_18_lapl4_ap123", "15_00_00_lapl4_ap98"], false), // SharpCap and AutoStakkert
            (["Sun_145518_lapl4_ap612", "Sun_150000_lapl4_ap87"], false),
            (["stack_burst_145518_Sun-9-12_b103", "stack_burst_150000_Sun-9-12_b104"], false),
            (["Halpha_221226_145518", "Halpha_221226_150000"], false), // 221226 could be a time, but it is always the same
            (["26-12-22_14_55_18", "26-12-22_15_00_00"], false),
        ] {
            assert_eq!(found(&names, "/x/y"), Some((vec!["145518".into(), "150000".into()], day)), "{names:?}");
        }
        assert_eq!(found(&["14_55_18", "15_00_00"], "/x/2026-12-22/Capture/AS_P20").map(|f| f.1), Some(true));
    }

    #[test]
    fn numbers_are_not_taken_for_times() {
        for names in [
            vec!["sun_000001", "sun_000002", "sun_000003"],
            vec!["sun_1", "sun_2"],
            vec!["sun_145518_a", "sun_145518_b"],
            vec!["sun_145518", "moon"],
            vec!["sun_145518", "sun_150075"],
            vec!["2026-12-22 a", "2026-12-23 b"],
            vec!["a", "b"],
        ] {
            assert_eq!(found(&names, "/x"), None, "{names:?}");
        }
    }

    #[test]
    fn a_picture_without_a_time_does_not_take_it_from_the_others() {
        let own: Vec<String> = (0..30).map(|i| format!("Sun_14{:02}10_lapl4_ap{}", i, 90 + i)).collect();
        let mut names: Vec<&str> = own.iter().map(String::as_str).collect();
        let at = Path::new("/x");
        assert!(strays(&names, at).is_empty());
        names.insert(3, "preview");
        assert!(found(&names, "/x").is_none() && strays(&names, at) == [3]);
        // many of them are not an accident, and without times in the others nothing is gained
        names.extend(["a", "b", "c"]);
        assert!(strays(&names, at).is_empty());
        let plain: Vec<String> = (0..30).map(|i| format!("sun_{i}")).collect();
        let mut plain: Vec<&str> = plain.iter().map(String::as_str).collect();
        plain.push("preview");
        assert!(strays(&plain, at).is_empty());
    }

    #[test]
    fn a_session_can_go_past_midnight() {
        let (t, _) = times_in(&["23_50_00", "00_10_00", "00_20_00", "23_40_00"], Path::new("/x")).unwrap();
        assert!(t[3] < t[0] && t[0] < t[1] && t[1] < t[2], "{t:?}");
        assert_eq!(t[1] - t[0], 1200.0);
    }

    #[test]
    fn a_header_tells_the_time_in_several_ways() {
        let cards = |v: &[(&str, &str)]| v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
        let t = header_time(&cards(&[("DATE-OBS", "2026-12-22T14:55:18.5")])).unwrap();
        assert_eq!((clock(t), day(t)), ("145518".into(), Some("2026-12-22".into())));
        assert_eq!(header_time(&cards(&[("DATE-OBS", "2026-12-22 14:55:18.5Z")])), Some(t));
        assert_eq!(header_time(&cards(&[("DATE-OBS", "2026-12-22"), ("TIME-OBS", "14:55:18.5")])), Some(t));
        assert_eq!(header_time(&cards(&[("DATE-OBS", "2026-12-22")])), None);
        // all the same: that is not when they were recorded
        assert_eq!((usable(&[Some(1.0); 5]), usable(&[Some(1.0), None]), usable(&[Some(2.0), Some(1.0)])), (None, None, Some(vec![2.0, 1.0])));
    }

    #[test]
    fn numbers_in_names_are_counted() {
        let mut v = ["sun_10", "Sun_9", "sun_1", "sun_010b", "moon_3", "sun_2"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["moon_3", "sun_1", "sun_2", "Sun_9", "sun_10", "sun_010b"]);
    }

    #[test]
    fn a_folder_gets_a_name_that_says_something() {
        for (folder, name) in [
            ("/d/Sun in December", "Sun in December"),
            ("/d/2026-12-22/AS_P25", "2026-12-22 AS_P25"),
            ("/d/Sun/2026-12-22", "Sun 2026-12-22"),
            ("/d/Sun/261222", "Sun 261222"),
            ("/2026-12-22", "2026-12-22 pictures"),
            ("/d/Sun/a:b.", "a b"),
            ("/", "pictures"),
        ] {
            assert_eq!(name_of(Path::new(folder)), name, "{folder}");
            assert!(is_name(&name_of(Path::new(folder))));
        }
        for bad in ["", "..", "../x", "a/b", "a\\b", ".hidden", "261222", "2026-12-22", "a.", "c:"] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_picture_is_taken_once() {
        let d = std::env::temp_dir().join(format!("sunlapse-list-{}", std::process::id()));
        std::fs::create_dir_all(d.join("inside.tif")).unwrap();
        for n in ["s2.tif", "s10.tif", "s10_conv.tif", "s2.png", "s2.fits", "only_conv.png", "._s2.tif", "notes.txt"] {
            std::fs::write(d.join(n), "").unwrap();
        }
        let (all, left) = list(&d);
        let names: Vec<_> = all.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["only_conv.png", "s2.fits", "s10.tif"]);
        assert_eq!(left.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["s10_conv.tif", "s2.tif", "s2.png"]);
        assert!(check(&d).is_ok() && check(&d.join("inside.tif")).is_err() && check(&d.join("nowhere")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
