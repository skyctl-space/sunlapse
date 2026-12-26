//! Copies of the video and its pictures as files, made in the same run as the video (ADR 0029). What is wanted is noted beside the session, with
//! what each was made from, so that only what is out of date is made again.

use crate::export::{Export, Kind};
use crate::pictures::{self, free_place, Pictures};
use crate::process::go_on;
use crate::{Event, Pipeline};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;
use sunlapse_core::session::{fingerprint, InVideo, Session, Stage};
use sunlapse_core::space;

pub const FILE: &str = "extras.json";
/// So many copies that were taken out are remembered.
const GONE: usize = 12;
/// Seconds for a frame, as measured on an M-series Mac: in a copy, as a file, and as one that PixInsight colors.
const PACE: [f64; 3] = [0.073, 0.17, 2.7];

/// A result in the folder of the day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Made {
    /// Its name there.
    pub file: String,
    /// The fingerprint of what it was made from.
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wanted<T> {
    pub how: T,
    pub made: Option<Made>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    pub copies: Vec<Wanted<Export>>,
    pub files: Option<Wanted<Pictures>>,
    /// Copies that were taken out and have a file, the latest last.
    pub gone: Vec<Wanted<Export>>,
    /// The files that were taken out last, if they were made.
    pub gone_files: Option<Wanted<Pictures>>,
    /// Seconds that a frame took the last time, in a copy and as a file.
    pub pace: [Option<f64>; 2],
}

/// What is laid over the pictures, for a result that shows it.
fn overlay_key(s: &Session, used: bool) -> Option<Vec<u8>> {
    s.overlay.as_ref().filter(|_| used).and_then(|o| serde_json::to_vec(o).ok())
}

fn copy_key(s: &Session, how: &Export) -> String {
    let (at, over) = (s.in_video.as_ref().map_or(0, |v| v.at).to_string(), overlay_key(s, how.overlay));
    fingerprint([serde_json::to_vec(how).unwrap_or_default().as_slice(), at.as_bytes()].into_iter().chain(over.as_deref()))
}

/// Whether a copy is where it was made: a file, or the folder of a web page with the page in it.
fn is_there(at: &Path, how: &Export) -> bool {
    if how.kind() == Kind::Page { at.join(crate::page::INDEX) } else { at.to_path_buf() }.is_file()
}

fn files_key(s: &Session, how: &Pictures) -> String {
    let v = s.in_video.clone().unwrap_or_default();
    // another speed of the video changes nothing in its pictures
    let frames = v.frames.into_iter().collect::<Vec<_>>().join(" ");
    let over = overlay_key(s, how.overlay);
    let parts = [serde_json::to_vec(how).unwrap_or_default(), v.calibrate.into_bytes(), v.finish.into_bytes(), frames.into_bytes()];
    fingerprint(parts.iter().chain(&over).map(Vec::as_slice))
}

impl Extras {
    pub fn load(dir: &Path) -> Extras {
        std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Changes what is noted. The run and the window both do.
    pub fn update<T>(dir: &Path, f: impl FnOnce(&mut Extras) -> T) -> Result<T> {
        static WRITING: Mutex<()> = Mutex::new(());
        let _turn = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = Extras::load(dir);
        let r = f(&mut e);
        let part = dir.join("extras.part");
        std::fs::write(&part, serde_json::to_vec_pretty(&e)?).with_context(|| format!("cannot write {}", part.display()))?;
        std::fs::rename(part, dir.join(FILE))?;
        Ok(r)
    }

    /// Notes what is wanted from now on. A copy that was only changed keeps its file, which is made again; the files of those that are taken out
    /// stay where they are and are nobody's.
    pub fn want(&mut self, copies: Vec<Export>, files: Option<Pictures>) {
        let mut old: Vec<Option<Wanted<Export>>> = std::mem::take(&mut self.copies).into_iter().map(Some).collect();
        let mut new: Vec<Wanted<Export>> = copies.into_iter().map(|how| Wanted { how, made: None }).collect();
        let mut take = |fits: &dyn Fn(&Export, &Export) -> bool, new: &mut Vec<Wanted<Export>>| {
            for n in new.iter_mut().filter(|n| n.made.is_none()) {
                let at = old.iter().position(|o| o.as_ref().is_some_and(|o| o.made.is_some() && fits(&o.how, &n.how)));
                n.made = at.and_then(|i| old[i].take()).and_then(|o| o.made);
            }
        };
        take(&|a, b| a == b, &mut new);
        // a GIF and a web page are named after the day only, so they keep their file in any size
        take(&|a, b| a.kind() == b.kind() && (b.kind() != Kind::Video || (a.width, a.height) == (b.width, b.height)), &mut new);
        self.copies = new;
        self.gone.extend(old.into_iter().flatten().filter(|o| o.made.is_some()));
        let many = self.gone.len().saturating_sub(GONE);
        self.gone.drain(..many);
        let old = self.files.take().filter(|f| f.made.is_some());
        self.files = match files {
            Some(how) => Some(Wanted { how, made: old.and_then(|f| f.made) }),
            None => {
                self.gone_files = old.or(self.gone_files.take());
                None
            }
        };
    }

    /// Gives a copy that is wanted again the file it had, and the files their folder, as long as nothing would be another picture in it. An older
    /// one stays nobody's.
    pub fn find_again(&mut self, s: &Session) {
        for c in self.copies.iter_mut().filter(|c| c.made.is_none()) {
            let key = copy_key(s, &c.how);
            let fits = |g: &Wanted<Export>| g.how == c.how && g.made.as_ref().is_some_and(|m| m.key == key && is_there(&s.dir.join(&m.file), &c.how));
            if let Some(i) = self.gone.iter().rposition(fits) {
                c.made = self.gone.remove(i).made;
            }
        }
        if let Some(f) = self.files.as_mut().filter(|f| f.made.is_none()) {
            let key = files_key(s, &f.how);
            let fits = |g: &Wanted<Pictures>| g.how == f.how && g.made.as_ref().is_some_and(|m| m.key == key && s.dir.join(&m.file).is_dir());
            if self.gone_files.as_ref().is_some_and(fits) {
                f.made = self.gone_files.take().and_then(|g| g.made);
            }
        }
    }

    pub fn copy_is_current(&self, s: &Session, n: usize) -> bool {
        let c = &self.copies[n];
        c.made.as_ref().is_some_and(|m| m.key == copy_key(s, &c.how) && is_there(&s.dir.join(&m.file), &c.how))
    }

    pub fn files_are_current(&self, s: &Session) -> bool {
        self.files.as_ref().is_some_and(|f| f.made.as_ref().is_some_and(|m| m.key == files_key(s, &f.how) && s.dir.join(&m.file).is_dir()))
    }

    /// Seconds for all frames in one copy, and in the files.
    pub fn seconds(&self, s: &Session) -> [f64; 2] {
        let n = s.kept().count() as f64;
        let slow = s.process().is_some() && self.files.as_ref().is_some_and(|f| f.how.stage == pictures::Far::Finished);
        [n * self.pace[0].unwrap_or(PACE[0]), n * if slow { PACE[2] } else { self.pace[1].unwrap_or(PACE[1]) }]
    }

    /// How many files or folders have to be made, and the seconds for them. After a `new` video these are all copies, and the files if a picture in
    /// it is another one.
    pub fn todo(&self, s: &Session, new: bool) -> (usize, f64) {
        let [copy, files] = self.seconds(s);
        let copies = (0..self.copies.len()).filter(|n| new || !self.copy_is_current(s, *n)).count();
        let same = |v: &InVideo| {
            let kept: BTreeSet<String> = s.kept().map(|f| f.name.clone()).collect();
            v.frames == kept && v.calibrate == s.wanted(Stage::Calibrate) && v.finish == s.wanted(Stage::Finish)
        };
        let others = new && !(s.in_video.as_ref().is_some_and(same) && s.is_current_for(Stage::Align));
        let more = self.files.is_some() && (others || !self.files_are_current(s));
        (copies + more as usize, copies as f64 * copy + if more { files } else { 0.0 })
    }
}

/// The place for a result: that of the one it replaces, or a name in the folder of the day that is free.
fn place(s: &Session, made: &Option<Made>, name: &str, end: &str) -> PathBuf {
    made.as_ref().map(|m| s.dir.join(&m.file)).filter(|p| p.exists()).unwrap_or_else(|| free_place(&s.dir, name, end))
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

impl Pipeline<'_> {
    /// Makes the copies and files that are wanted and out of date. `say` gets the part of them that is done.
    pub fn extras(&self, s: &Session, say: &(dyn Fn(f64) + Sync)) -> Result<()> {
        let all = Extras::load(&s.dir);
        let (count, whole) = all.todo(s, false);
        if count == 0 || s.in_video.is_none() {
            return Ok(());
        }
        let ([one, files], mut before, frames) = (all.seconds(s), 0.0, s.kept().count().max(1) as f64);
        for (n, c) in all.copies.iter().enumerate().filter(|(n, _)| !all.copy_is_current(s, *n)) {
            go_on(self.stop)?;
            let events = |e: Event| match e {
                Event::Progress(_, x) => say((before + x * one) / whole),
                e => (self.events)(e),
            };
            let t = Instant::now();
            // not one of another copy that is only made later
            let to = place(s, &c.made, &c.how.name(&s.date), c.how.end());
            Pipeline { config: self.config, events: &events, stop: self.stop }.export(s, &c.how, &to)?;
            let made = Made { file: name(&to), key: copy_key(s, &c.how) };
            Extras::update(&s.dir, |e| {
                // it may have been changed in the window meanwhile: then this is its file, and out of date
                let mine = e.copies.iter().position(|x| x.how == c.how).or(Some(n).filter(|n| *n < e.copies.len()));
                if let Some(x) = mine.map(|i| &mut e.copies[i]) {
                    x.made = Some(made);
                }
                // a GIF may take several tries, and a web page has another encoder, so they tell nothing about the others
                if c.how.kind() == Kind::Video {
                    e.pace[0] = Some(t.elapsed().as_secs_f64() / frames);
                }
            })?;
            before += one;
        }
        if let Some(f) = all.files.as_ref().filter(|_| !all.files_are_current(s)) {
            go_on(self.stop)?;
            let events = |e: Event| match e {
                Event::Progress(_, x) => say((before + x * files) / whole),
                e => (self.events)(e),
            };
            let (name_now, t) = (pictures::name(s, f.how.stage, None), Instant::now());
            let mut to = free_place(&s.dir, &name_now, "");
            Pipeline { config: self.config, events: &events, stop: self.stop }.pictures(s, &f.how, None, &to, false)?;
            // the old ones go only now, and to the Trash: somebody may have put something with them
            if let Some(old) = f.made.as_ref().map(|m| s.dir.join(&m.file)).filter(|d| d.is_dir()) {
                space::trash(&[old])?;
                let better = free_place(&s.dir, &name_now, "");
                if better.as_os_str().len() < to.as_os_str().len() && std::fs::rename(&to, &better).is_ok() {
                    to = better;
                }
            }
            let made = Made { file: name(&to), key: files_key(s, &f.how) };
            let slow = s.process().is_some();
            Extras::update(&s.dir, |e| {
                if let Some(x) = &mut e.files {
                    x.made = Some(made);
                }
                if !slow {
                    e.pace[1] = Some(t.elapsed().as_secs_f64() / frames);
                }
            })?;
        }
        say(1.0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Page;

    fn of(width: u32, zoom: f64) -> Export {
        Export { width, zoom, ..Export::default() }
    }

    fn made(file: &str) -> Option<Made> {
        Some(Made { file: file.into(), key: "k".into() })
    }

    #[test]
    fn a_changed_copy_keeps_its_file_and_a_new_one_gets_its_own() {
        let mut e = Extras::default();
        e.want(vec![of(1920, 1.0), of(1080, 1.0)], None);
        (e.copies[0].made, e.copies[1].made) = (made("a"), made("b"));
        let files = |e: &Extras| e.copies.iter().map(|c| c.made.as_ref().map(|m| m.file.clone())).collect::<Vec<_>>();
        // the first is taken out, the second is moved, and there is another one of its size
        e.want(vec![of(1080, 2.0), of(1080, 1.0), of(640, 1.0)], Some(Pictures::default()));
        assert_eq!(files(&e), [None, Some("b".into()), None]);
        e.want(vec![of(1080, 3.0), of(640, 1.0)], None);
        assert_eq!((files(&e), e.files.is_none()), (vec![Some("b".into()), None], true));
        // a GIF never gets the file of a video, nor the other way round; it keeps its own in any size
        let gif = |width| Export { gif: Some(10), ..of(width, 1.0) };
        e.want(vec![gif(1080)], None);
        assert_eq!(files(&e), [None]);
        e.copies[0].made = made("c");
        e.want(vec![of(1080, 1.0), gif(640)], None);
        assert_eq!(files(&e), [None, Some("c".into())]);
        // and so does a web page, also with another title
        let page = |width, title: &str| Export { page: Some(Page { title: title.into(), zone: None }), ..of(width, 1.0) };
        e.want(vec![page(1080, ""), gif(640)], None);
        assert_eq!(files(&e), [None, Some("c".into())]);
        e.copies[0].made = made("d");
        e.want(vec![gif(640), page(1280, "The Sun")], None);
        assert_eq!(files(&e), [Some("c".into()), Some("d".into())]);
    }

    #[test]
    fn a_web_page_is_there_only_with_the_page_in_its_folder() {
        let dir = std::env::temp_dir().join(format!("sunlapse-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = Export { page: Some(Page::default()), ..Export::default() };
        assert!(!is_there(&dir, &page) && !is_there(&dir, &Export::default()));
        std::fs::write(dir.join(crate::page::INDEX), "x").unwrap();
        assert!(is_there(&dir, &page) && !is_there(&dir, &Export::default()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_copy_that_was_taken_out_gets_its_file_back_while_it_fits() {
        let d = std::env::temp_dir().join(format!("sunlapse-gone-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut s = Session::new(&d, "2026-01-01", &d, &d, Default::default(), Default::default());
        s.in_video = Some(InVideo { at: 5, ..InVideo::default() });
        std::fs::write(d.join("a.mp4"), "").unwrap();
        let mut e = Extras::default();
        e.want(vec![of(1920, 1.0), of(1080, 1.0)], None);
        e.copies[0].made = Some(Made { file: "a.mp4".into(), key: copy_key(&s, &of(1920, 1.0)) });
        e.want(vec![of(1080, 1.0)], None);
        e.want(vec![of(1080, 1.0), of(1920, 2.0)], None);
        e.find_again(&s);
        // another part of the picture is another copy
        assert!(e.copies[1].made.is_none() && e.gone.len() == 1);
        e.want(vec![of(1080, 1.0), of(1920, 1.0)], None);
        e.find_again(&s);
        assert!(e.copy_is_current(&s, 1) && e.gone.is_empty());
        // there is a new video since: the file is the user's
        e.want(vec![], None);
        s.in_video.as_mut().unwrap().at = 6;
        e.want(vec![of(1920, 1.0)], None);
        e.find_again(&s);
        assert!(e.copies[0].made.is_none());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn files_that_were_taken_out_get_their_folder_back_while_it_fits() {
        let d = std::env::temp_dir().join(format!("sunlapse-files-{}", std::process::id()));
        std::fs::create_dir_all(d.join("files")).unwrap();
        let mut s = Session::new(&d, "2026-01-01", &d, &d, Default::default(), Default::default());
        s.in_video = Some(InVideo { at: 5, ..InVideo::default() });
        let (how, mut e) = (Pictures::default(), Extras::default());
        e.want(vec![], Some(how.clone()));
        e.files.as_mut().unwrap().made = Some(Made { file: "files".into(), key: files_key(&s, &how) });
        // off, then something else is changed, and on again
        e.want(vec![], None);
        e.want(vec![of(640, 1.0)], None);
        assert!(!e.files_are_current(&s));
        e.want(vec![], Some(how.clone()));
        e.find_again(&s);
        assert!(e.files_are_current(&s) && e.gone_files.is_none());
        // the video has other frames since
        e.want(vec![], None);
        s.in_video.as_mut().unwrap().frames.insert("x".into());
        e.want(vec![], Some(how));
        e.find_again(&s);
        assert!(e.files.unwrap().made.is_none());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_is_wanted_is_found_again_and_a_damaged_note_is_none() {
        let d = std::env::temp_dir().join(format!("sunlapse-extras-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Extras::update(&d, |e| e.want(vec![of(640, 1.0)], Some(Pictures::default()))).unwrap();
        let e = Extras::load(&d);
        assert_eq!((e.copies.len(), e.copies[0].how.width, e.files.is_some()), (1, 640, true));
        std::fs::write(d.join(FILE), "{").unwrap();
        assert_eq!(Extras::load(&d), Extras::default());
        std::fs::remove_dir_all(d).unwrap();
    }
}
