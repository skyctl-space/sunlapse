//! `sunlapse`: from a day of solar stacks to a timelapse. See docs/guide.md.

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Instant;
use sunlapse_core::folder::{is_day, is_name, Sort};
use sunlapse_core::looks;
use sunlapse_core::scan::{span, Derotate, Orient};
use sunlapse_core::session::{Frame, Session, Stage};
use sunlapse_core::space;
use sunlapse_core::subject::Subject;
use sunlapse_develop::{Color, Kind};
use sunlapse_tools::export::{Export, Mark, Page};
use sunlapse_tools::pictures::{self, Far, Pictures};
use sunlapse_tools::videos::{self, best, How, Score};
use sunlapse_tools::{state, Config, Event, Pipeline};

#[derive(Parser)]
#[command(version, about = "From a day of stacks of the Sun, the Moon or a planet to a timelapse, with one command")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Day {
    /// The day, YYYY-MM-DD, or the name of one that was made from a folder of pictures (default: today)
    date: Option<String>,
    /// The session's folder (default: YYMMDD in the sessions folder of the settings)
    #[arg(long)]
    session: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum ExportArg {
    /// A copy of the finished video
    Video,
    /// The same as a GIF, which plays by itself on web pages and in messages
    Gif,
    /// A folder with a web page: the video, and a line of the day to drag through it. It needs nothing else, on a disk or a web site
    Page,
    /// A new folder with a picture for each frame of the video, in order
    Pictures,
    /// One picture
    Still,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum StageOut {
    /// Linear: exposures put together, aligned, planets averaged, nothing else
    Aligned,
    /// Before the color
    Sharpened,
    /// With the color, as in the video
    Finished,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum FormatArg {
    Fits,
    Tiff,
}

#[derive(Clone, Copy, ValueEnum)]
enum DerotateArg {
    /// When the field was seen to turn
    Auto,
    /// Always, if a turn was measured
    On,
    /// Leave the pictures as recorded
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
enum SortArg {
    /// The time in the headers
    Header,
    /// A time in the names
    Clock,
    /// The names, with numbers counted as numbers
    Name,
    /// The dates of the files
    File,
}

impl From<SortArg> for Sort {
    fn from(s: SortArg) -> Sort {
        match s {
            SortArg::Header => Sort::Header,
            SortArg::Clock => Sort::Clock,
            SortArg::Name => Sort::Name,
            SortArg::File => Sort::File,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum SubjectArg {
    Sun,
    Moon,
    Planet,
}

impl From<SubjectArg> for Subject {
    fn from(s: SubjectArg) -> Subject {
        match s {
            SubjectArg::Sun => Subject::Sun,
            SubjectArg::Moon => Subject::Moon,
            SubjectArg::Planet => Subject::Planet,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum OrientArg {
    /// As before the meridian flip; later frames are turned
    Before,
    /// As after the flip; earlier frames are turned
    After,
    /// Turn nothing
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
enum StageArg {
    Blink,
    Align,
    Calibrate,
    Finish,
    Render,
}

impl From<StageArg> for Stage {
    fn from(s: StageArg) -> Stage {
        match s {
            StageArg::Blink => Stage::Blink,
            StageArg::Align => Stage::Align,
            StageArg::Calibrate => Stage::Calibrate,
            StageArg::Finish => Stage::Finish,
            StageArg::Render => Stage::Render,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Do everything that is not up to date, up to the video
    Run {
        #[command(flatten)]
        day: Day,
        /// A folder with FITS, TIFF or PNG pictures of any stacking program, instead of a day of SkyCtl's
        #[arg(long, conflicts_with_all = ["date", "source", "target"])]
        folder: Option<PathBuf>,
        /// What the order of these pictures comes from (default: the best that all of them have)
        #[arg(long)]
        sort: Option<SortArg>,
        /// The minutes between two pictures, when they do not tell their time
        #[arg(long)]
        minutes: Option<f64>,
        /// What the pictures show, when it is not guessed right from their names
        #[arg(long)]
        subject: Option<SubjectArg>,
        /// SkyCtl's data folder (default: the connected drive that has that day)
        #[arg(long)]
        source: Option<PathBuf>,
        /// A part of the target folder's name, when the day has several
        #[arg(long)]
        target: Option<String>,
        /// Which way up the day goes
        #[arg(long)]
        orient: Option<OrientArg>,
        /// Turn every frame from this local time on (HHMMSS) instead of looking for the flip
        #[arg(long)]
        rotate_after: Option<String>,
        /// Turn the pictures of an alt-azimuth mount back: when the field was seen to turn, always, or never
        #[arg(long)]
        derotate: Option<DerotateArg>,
        /// Whether red and blue are laid on green, which the air pulls apart (default: true)
        #[arg(long)]
        join_colors: Option<bool>,
        /// Whether the whole pictures are used, also when the Sun or the Moon is small in them (default: false, only the part around it)
        #[arg(long)]
        whole: Option<bool>,
        /// Average each picture of a planet with those up to so many minutes before and after it; 0 leaves them alone
        #[arg(long, value_name = "MINUTES")]
        average: Option<f64>,
        /// Do this stage and the later ones again, even if nothing changed
        #[arg(long)]
        from: Option<StageArg>,
        /// Frames per second of the video (default: 24)
        #[arg(long)]
        fps: Option<f64>,
    },
    /// Make stacks from a folder of videos (SER files), with the settings that suit them best; the videos are only read
    Stack {
        folder: PathBuf,
        /// The percentage of the frames to use, the sharpest first (default: found by trying it on a few videos)
        #[arg(long)]
        keep: Option<f64>,
        /// Align many small patches instead of the whole picture (default: found by trying it)
        #[arg(long)]
        patches: Option<bool>,
        /// Only try the settings and tell what is best
        #[arg(long = "try")]
        only_try: bool,
    },
    /// What was decided and what is out of date
    Status {
        #[command(flatten)]
        day: Day,
        /// Every frame, not only the discarded and marked ones
        #[arg(long)]
        all: bool,
    },
    /// Leave frames out: a time (134159), a range (134159-135100) or a number (b193)
    Discard {
        #[command(flatten)]
        day: Day,
        /// The frames to leave out
        #[arg(short, long = "frame", required = true, num_args = 1..)]
        frames: Vec<String>,
        /// Why, for the record
        #[arg(long, default_value = "")]
        reason: String,
    },
    /// Take discarded frames back
    Restore {
        #[command(flatten)]
        day: Day,
        /// The frames to take back
        #[arg(short, long = "frame", required = true, num_args = 1..)]
        frames: Vec<String>,
    },
    /// Use adjustments from a file, or tell which ones are in use
    Look {
        #[command(flatten)]
        day: Day,
        /// Adjustments saved by SunLapse (.json), settings of ImPPG (.xml), or process icons (.xpsm)
        #[arg(short, long)]
        file: Option<PathBuf>,
        /// The icon to use when a file has several
        #[arg(long)]
        icon: Option<String>,
        /// Color every frame in PixInsight, with a process icon of this file (.xpsm)
        #[arg(long, value_name = "FILE", conflicts_with = "file")]
        pixinsight: Option<PathBuf>,
        /// The process icon runs after our color, not instead of it
        #[arg(long, requires = "pixinsight")]
        after_color: bool,
        /// Color without PixInsight again
        #[arg(long, conflicts_with = "pixinsight")]
        no_pixinsight: bool,
        /// Use an earlier version of the sharpening
        #[arg(long)]
        sharpening: Option<u32>,
        /// Use an earlier version of the color
        #[arg(long)]
        color: Option<u32>,
    },
    /// Make a copy of the finished video in another size or speed, or write its pictures as files with their full depth
    Export {
        #[command(flatten)]
        day: Day,
        /// A copy of the video, also as a GIF or a web page, a folder with one picture for each of its frames, or the picture of one frame
        #[arg(long = "as", value_enum, default_value = "video", value_name = "WHAT")]
        what: ExportArg,
        /// The new file, or for pictures the new folder (default: next to the video). A copy of the video replaces what is there, pictures never do
        #[arg(long)]
        to: Option<PathBuf>,
        /// How far pictures are made (default: as the last time, in the window or here; at first sharpened)
        #[arg(long, value_enum)]
        stage: Option<StageOut>,
        /// FITS with 32 bits or TIFF with 16, for pictures before the color (default: as the last time; at first FITS). Finished ones are TIFF
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
        /// The frame for a still: its time, number or name (default: the sharpest)
        #[arg(long)]
        frame: Option<String>,
        /// Cut the pictures as a copy of the video with this size, zoom and center would be, without resizing (default: whole pictures)
        #[arg(long)]
        part: bool,
        /// The size of the video in pixels (default: 1920x1080; for a GIF 640 and for a web page 1280 on the longer side, in the shape
        /// of the picture)
        #[arg(long, value_parser = size)]
        size: Option<(u32, u32)>,
        /// The most megabytes that a GIF may have; it gets fewer colors, pictures and pixels to fit. 0 is any size
        #[arg(long, default_value_t = 10, value_name = "MB")]
        most: u32,
        /// The title of a web page (default: what was recorded, and the date)
        #[arg(long)]
        title: Option<String>,
        /// The time zone of the times on a web page: UTC, viewer for that of whoever looks at it, or a name like Europe/Madrid (default: as recorded)
        #[arg(long)]
        zone: Option<String>,
        /// 1 fills the frame with as much of the picture as possible, 2 with half of that; less than 1 leaves black bars
        #[arg(long, default_value_t = 1.0)]
        zoom: f64,
        /// The middle of the frame on the picture, from 0,0 (left, top) to 1,1
        #[arg(long, default_value = "0.5,0.5", value_parser = place)]
        center: (f64, f64),
        /// Frames per second, 1 to 60 (default: as in the full video)
        #[arg(long)]
        fps: Option<f64>,
        /// A PNG, JPEG or WebP picture to lay over the video, or over finished pictures
        #[arg(long)]
        logo: Option<PathBuf>,
        /// Where the logo goes, from 0,0 (left, top) to 1,1
        #[arg(long, default_value = "1,1", value_parser = place)]
        logo_at: (f64, f64),
        /// The width of the logo, as a part of the video's
        #[arg(long, default_value_t = 0.15)]
        logo_size: f64,
        #[arg(long, default_value_t = 1.0)]
        logo_opacity: f64,
    },
    /// Move files of finished stages to the Trash (default: all but the pictures of the video)
    Drop {
        #[command(flatten)]
        day: Day,
        /// Whose files to move
        #[arg(long, num_args = 1..)]
        stage: Vec<StageArg>,
        /// Only tell how much it would free
        #[arg(long)]
        dry_run: bool,
    },
}

/// What is written of the frames: what was asked for, and for the rest what was chosen the last time, here or in the window.
fn pictures_as(stage: Option<StageOut>, format: Option<FormatArg>, part: Option<Export>, mark: Option<Mark>) -> Result<Pictures> {
    let file = Config::path();
    let mut last = state::remember(&file, None)?["export"].as_object().cloned().unwrap_or_default();
    let far = match stage {
        Some(StageOut::Aligned) => Far::Aligned,
        Some(StageOut::Sharpened) => Far::Sharpened,
        Some(StageOut::Finished) => Far::Finished,
        // a logo goes only on these
        None if mark.is_some() => Far::Finished,
        None => last.get("stage").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
    };
    anyhow::ensure!(far != Far::Finished || format != Some(FormatArg::Fits), "finished pictures are TIFF; FITS is for --stage aligned or sharpened");
    let tiff = format.map_or_else(|| last.get("tiff").is_some_and(|v| v == true), |f| f == FormatArg::Tiff);
    let how = Pictures { stage: far, tiff, part, mark, ..Pictures::default() };
    how.check()?;
    if stage.is_some() || format.is_some() {
        last.insert("stage".into(), serde_json::json!(far));
        last.insert("tiff".into(), tiff.into());
        state::remember(&file, serde_json::json!({ "export": last }).as_object())?;
    }
    Ok(how)
}

/// The frame for a picture: the one that was asked for, or the sharpest of the video.
fn still<'a>(s: &'a Session, what: Option<&str>) -> Result<&'a Frame> {
    let there = pictures::frames(s);
    if let Some(w) = what {
        let found = s.find(w)?;
        anyhow::ensure!(found.len() == 1, "{} frames match \"{w}\"; a still is one", found.len());
        return Ok(&s.frames[found[0]]);
    }
    let sharpest = s.by_sharpness().into_iter().map(|i| &s.frames[i]).find(|f| there.iter().any(|t| t.name == f.name));
    sharpest.or(there.first().copied()).context("there is no video yet: the pictures are made as they are in it")
}

/// Ctrl+C ends the whole program, and the programs it started with it; what was finished by then is written down.
static NEVER: AtomicBool = AtomicBool::new(false);

fn main() {
    // `sunlapse status | head` closes the pipe early: that is no failure
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        if i.payload().downcast_ref::<String>().is_some_and(|m| m.contains("Broken pipe")) {
            std::process::exit(0);
        }
        usual(i)
    }));
    if let Err(e) = real_main() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn session_dir(c: &Config, d: &Day) -> Result<(String, PathBuf)> {
    let date = d.date.clone().unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    let wrong = || format!("\"{date}\" is not a day like 2026-12-22, and nothing was recorded or opened under this name");
    anyhow::ensure!(is_day(&date) || is_name(&date), wrong());
    let dir = d.session.clone().map_or_else(|| c.session_dir(&date), Ok)?;
    anyhow::ensure!(is_day(&date) || Session::exists(&dir) || c.recorded_as(None, &date).is_ok(), wrong());
    Ok((date, dir))
}

/// Two values with a sign between them.
fn two<T: std::str::FromStr>(s: &str, sign: char) -> Option<(T, T)> {
    let (a, b) = s.split_once(sign)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn size(s: &str) -> Result<(u32, u32), String> {
    two(s, 'x').ok_or_else(|| "a size is written like 1080x1920".into())
}

fn place(s: &str) -> Result<(f64, f64), String> {
    two(s, ',').ok_or_else(|| "a place is written like 0.5,0.5".into())
}

/// A name as it has to be typed.
fn typed(name: &str) -> String {
    if name.contains(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c)) {
        return format!("\"{name}\"");
    }
    name.into()
}

/// The file is looked at again later, from another folder.
fn absolute(p: &std::path::Path) -> Result<PathBuf> {
    p.canonicalize().with_context(|| format!("cannot read {}", p.display()))
}

fn gb(bytes: u64) -> String {
    if bytes < 1_000_000_000 {
        return format!("{:.0} MB", bytes as f64 / 1e6);
    }
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Prints events: one line that is rewritten on a terminal, a line per stage in a log.
struct Printer {
    live: bool,
    state: Mutex<(Option<(Stage, Instant)>, i32)>,
}

impl Printer {
    fn new() -> Printer {
        Printer { live: std::io::stdout().is_terminal(), state: Mutex::new((None, -1)) }
    }

    fn end(&self, st: &mut (Option<(Stage, Instant)>, i32)) {
        if let (Some((s, t)), _) = std::mem::replace(st, (None, -1)) {
            println!("{}{s:<10} done in {:.0} s", if self.live { "\r\x1b[K" } else { "" }, t.elapsed().as_secs_f64());
        }
    }

    fn event(&self, e: Event) {
        let mut st = self.state.lock().unwrap();
        match e {
            Event::Start(s, _) if st.0.is_some_and(|x| x.0 == s) => {}
            Event::Start(s, _) => {
                self.end(&mut st);
                *st = (Some((s, Instant::now())), -1);
            }
            Event::Progress(s, f) => {
                let p = (f * 100.0) as i32;
                if self.live && p > st.1 {
                    st.1 = p;
                    print!("\r\x1b[K{s:<10} {p:3} %");
                    let _ = std::io::stdout().flush();
                }
            }
            Event::Stacking(_, f) | Event::Extras(f) => {
                let p = (f * 100.0) as i32;
                if self.live && p != st.1 {
                    st.1 = p;
                    let what = if matches!(e, Event::Extras(_)) { "copies" } else { "stacking" };
                    print!("\r\x1b[K{what:<10} {p:3} %");
                    let _ = std::io::stdout().flush();
                }
            }
            Event::Note(n) => println!("{}  {n}", if self.live { "\r\x1b[K" } else { "" }),
        }
    }
}

/// Tells how far something is, in one line where that can be written over.
fn told() -> impl Fn(&str, f64) + Sync {
    let (live, last) = (std::io::stdout().is_terminal(), Mutex::new(String::new()));
    move |what, done| {
        let mut last = last.lock().unwrap();
        let line = format!("{what} {:3.0} %", done * 100.0);
        if live && *last != line {
            print!("\r\x1b[K{line}{}", if done >= 1.0 { "\n" } else { "" });
            let _ = std::io::stdout().flush();
        } else if !live && !last.starts_with(what) {
            println!("{what}");
        }
        *last = line;
    }
}

/// How to stack the videos of a folder: as asked, and for what was left open what does best on a few of them. With what was tried.
fn settings_for(folder: &std::path::Path, keep: Option<f64>, patches: Option<bool>) -> Result<(How, Vec<Score>)> {
    if let (Some(keep), Some(patches)) = (keep, patches) {
        return Ok((How { keep, patches }, vec![]));
    }
    let tried = videos::analyze(folder, None, &NEVER, &told())?;
    let mut all = tried.clone();
    if let Some(k) = keep {
        let near = |s: &Score| (s.how.keep / k).ln().abs();
        let least = all.iter().map(near).fold(f64::MAX, f64::min);
        all.retain(|s| near(s) <= least);
    }
    all.retain(|s| patches.is_none_or(|p| p == s.how.patches));
    let best = best(&all).context("nothing was tried")?;
    println!("{}what the stacks tell about the picture, against the best of these:", if std::io::stdout().is_terminal() { "\r\x1b[K" } else { "" });
    for s in &all {
        println!(
            "  {:<18} {:3.0} %{}",
            videos::name_of(s.how),
            s.score * 100.0,
            if s.how == best { "  <- taken: the fewest frames with at least three quarters of it" } else { "" }
        );
    }
    Ok((How { keep: keep.unwrap_or(best.keep), patches: best.patches }, tried))
}

fn real_main() -> Result<()> {
    let config = Config::load()?;
    let printer = Printer::new();
    let events = |e: Event| printer.event(e);
    let p = Pipeline { config: &config, events: &events, stop: &NEVER };
    match Cli::parse().command {
        Command::Run {
            day,
            folder,
            sort,
            minutes,
            subject,
            source,
            target,
            orient,
            rotate_after,
            derotate,
            join_colors,
            whole,
            average,
            from,
            fps,
        } => {
            let mut folder = folder.map(|f| absolute(&f)).transpose()?;
            if let Some(f) = folder.as_mut().filter(|f| videos::has_only_videos(f)) {
                // the second time with what was found or chosen the first time
                let (how, scores) = match videos::last_made(&config, f) {
                    Some((_, m)) => (m.how, m.scores),
                    None => settings_for(f, None, None)?,
                };
                *f = videos::stack(&config, f, how, &scores, &NEVER, &told())?;
            }
            let (date, dir) = match &folder {
                Some(f) => {
                    let name = config.name_for(f)?;
                    let dir = day.session.clone().map_or_else(|| config.session_dir(&name), Ok)?;
                    (name, dir)
                }
                None => {
                    let (date, dir) = session_dir(&config, &day)?;
                    match &target {
                        // each target of a day has a session of its own
                        Some(t) if day.session.is_none() && is_day(&date) => {
                            let name = config.recorded_target(source.as_deref(), &date, t)?.day;
                            let dir = config.session_dir(&name)?;
                            (name, dir)
                        }
                        _ => (date, dir),
                    }
                }
            };
            let mut with = config.clone();
            let orient = orient.map(|o| match o {
                OrientArg::Before => Orient::Before,
                OrientArg::After => Orient::After,
                OrientArg::Off => Orient::Off,
            });
            let change = |r: &mut sunlapse_core::scan::Rules| {
                let old = r.clone();
                if let Some(o) = orient {
                    (r.orient, r.rotate_after) = (o, None);
                }
                if rotate_after.is_some() {
                    r.rotate_after = rotate_after.clone();
                }
                r.sort = sort.map(Sort::from).or(r.sort);
                r.minutes = minutes.or(r.minutes);
                r.subject = subject.map(Subject::from).or(r.subject);
                *r != old
            };
            change(&mut with.rules);
            let fresh = !Session::exists(&dir);
            let first = Pipeline { config: &with, events: &events, stop: &NEVER };
            let mut s = match &folder {
                Some(f) => first.open_folder(&date, &dir, f)?,
                None => first.open(&date, &dir, source.as_deref(), target.as_deref())?,
            };
            if !fresh && change(&mut s.rules) {
                p.rescan(&mut s)?;
            }
            if let Some(d) = derotate {
                s.rules.derotate = match d {
                    DerotateArg::Auto => Derotate::Auto,
                    DerotateArg::On => Derotate::On,
                    DerotateArg::Off => Derotate::Off,
                };
            }
            if let Some(j) = join_colors {
                s.rules.join_colors = j;
            }
            if let Some(w) = whole {
                s.use_whole(w);
            }
            if let Some(m) = average {
                s.set_average(m)?;
            }
            if let Some(f) = fps {
                s.video.fps = f;
            }
            if let Some(f) = from {
                let f = Stage::from(f);
                Stage::ALL.into_iter().filter(|x| *x >= f).for_each(|x| s.forget(x));
            }
            s.save()?;
            let r = p.run(&mut s);
            printer.end(&mut printer.state.lock().unwrap());
            r?;
            report(&s, false);
        }
        Command::Stack { folder, keep, patches, only_try } => {
            let folder = absolute(&folder)?;
            let (how, scores) = settings_for(&folder, keep.map(|k| k / 100.0), patches)?;
            if !only_try {
                let out = videos::stack(&config, &folder, how, &scores, &NEVER, &told())?;
                println!("the stacks are in {}\nNext: sunlapse run --folder \"{0}\"", out.display());
            }
        }
        Command::Status { day, all } => report(&Session::load(&session_dir(&config, &day)?.1)?, all),
        Command::Discard { day, frames, reason } => {
            let mut s = Session::load(&session_dir(&config, &day)?.1)?;
            decide(&mut s, &frames, false, &reason)?;
        }
        Command::Restore { day, frames } => {
            let mut s = Session::load(&session_dir(&config, &day)?.1)?;
            decide(&mut s, &frames, true, "")?;
        }
        Command::Look { day, file, icon, pixinsight, after_color, no_pixinsight, sharpening, color } => {
            let mut s = Session::load(&session_dir(&config, &day)?.1)?;
            anyhow::ensure!(file.is_some() || pixinsight.is_some() || icon.is_none(), "--icon needs the file it is in: --pixinsight or --file");
            if let Some(f) = &file {
                s.load_look(&absolute(f)?, icon.clone())?;
            }
            sharpening.map(|n| s.use_version(Kind::Sharpening, n)).transpose()?;
            color.map(|n| s.use_version(Kind::Color, n)).transpose()?;
            if let Some(f) = &pixinsight {
                s.use_process(&absolute(f)?, icon, !after_color)?;
            }
            if no_pixinsight {
                s.adjust(&looks::Settings::Color(Color { pixinsight: None, ..s.color()?.settings }))?;
            }
            if file.is_some() || sharpening.is_some() || color.is_some() || pixinsight.is_some() || no_pixinsight {
                s.save()?;
            }
            look(&s);
            next(&s);
        }
        Command::Export {
            day,
            what,
            to,
            stage,
            format,
            frame,
            part,
            size,
            most,
            title,
            zone,
            zoom,
            center: (x, y),
            fps,
            logo,
            logo_at,
            logo_size,
            logo_opacity,
        } => {
            let s = Session::load(&session_dir(&config, &day)?.1)?;
            let mark = logo.map(|f| absolute(&f)).transpose()?.map(|file| Mark {
                file,
                size: logo_size,
                x: logo_at.0,
                y: logo_at.1,
                opacity: logo_opacity,
                ..Mark::default()
            });
            if s.first_stale().is_some() {
                println!("The latest changes are not in the video; this exports it as it is.");
            }
            let is_gif = |f: &PathBuf| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"));
            let gif = (what == ExportArg::Gif || what == ExportArg::Video && to.as_ref().is_some_and(is_gif)).then_some(most);
            anyhow::ensure!(gif.is_none() || to.as_ref().is_none_or(is_gif), "the name of a GIF ends with .gif");
            let is_page = what == ExportArg::Page;
            anyhow::ensure!(is_page || title.is_none() && zone.is_none(), "--title and --zone are for a web page: add --as page");
            anyhow::ensure!(
                zone.is_none() || s.knows_utc() && !s.is_numbered(),
                "this day does not know its times in UTC, so they can only be as recorded"
            );
            let (width, height) = match size {
                Some(z) => z,
                None if is_page => p.whole_shape(&s, 1280.0)?,
                None if gif.is_some() => p.whole_shape(&s, 640.0)?,
                None => (1920, 1080),
            };
            let page = is_page.then(|| Page { title: title.unwrap_or_default(), zone });
            let how = Export { width, height, zoom, x, y, fps, mark, overlay: false, gif, page };
            let (r, to) = if matches!(what, ExportArg::Video | ExportArg::Gif | ExportArg::Page) {
                let plain = stage.is_none() && format.is_none() && !part;
                anyhow::ensure!(plain, "--stage, --format and --part are for pictures: add --as pictures or --as still");
                anyhow::ensure!(frame.is_none(), "--frame is for one picture: add --as still");
                let to = to.unwrap_or_else(|| s.dir.join(format!("{}{}", how.name(&s.date), how.end())));
                (p.export(&s, &how, &to), to)
            } else {
                anyhow::ensure!(fps.is_none(), "--fps is for a video");
                anyhow::ensure!(frame.is_none() || what == ExportArg::Still, "--frame is for one picture: add --as still");
                let how = pictures_as(stage, format, part.then(|| how.clone()), how.mark.clone())?;
                let still = (what == ExportArg::Still).then(|| still(&s, frame.as_deref())).transpose()?;
                let end = if still.is_some() { format!(".{}", how.ends()[0]) } else { String::new() };
                let to = match to {
                    Some(t) => std::path::absolute(t)?,
                    None => pictures::free_place(&s.dir, &pictures::name(&s, how.stage, still), &end),
                };
                let n = if still.is_some() { 1 } else { pictures::frames(&s).len() };
                let kind = if how.is_tiff() { "TIFF, 16 bits" } else { "FITS, 32 bits" };
                println!("{n} {} picture{}, {kind}, about {}", how.stage, if n == 1 { "" } else { "s" }, gb(how.bytes(&s) * n as u64));
                (p.pictures(&s, &how, still.map(|f| f.name.as_str()), &to, false), to)
            };
            printer.end(&mut printer.state.lock().unwrap());
            r?;
            println!("{}", to.display());
        }
        Command::Drop { day, stage, dry_run } => {
            let mut s = Session::load(&session_dir(&config, &day)?.1)?;
            let stages: Vec<Stage> =
                if stage.is_empty() { vec![Stage::Blink, Stage::Align, Stage::Calibrate] } else { stage.into_iter().map(Stage::from).collect() };
            anyhow::ensure!(!stages.contains(&Stage::Render), "the videos are kept: move them to the Trash yourself if you do not want them");
            if dry_run {
                let files: Vec<_> = stages.iter().flat_map(|x| s.files(*x)).collect();
                println!("{} files, {}", files.len(), gb(files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()));
                return Ok(());
            }
            let (n, bytes) = s.drop_files(&stages)?;
            s.save()?;
            println!("{n} files, {}, moved to the Trash. The space is free once you empty it.", gb(bytes));
        }
    }
    Ok(())
}

fn decide(s: &mut Session, what: &[String], keep: bool, reason: &str) -> Result<()> {
    let mut i = vec![];
    for w in what {
        i.extend(s.find(w)?);
    }
    let n = s.decide(&i, keep, reason);
    s.save()?;
    println!("{n} frame(s) {}; {} of {} are kept", if keep { "restored" } else { "discarded" }, s.kept().count(), s.frames.len());
    let g = s.realign_gain();
    if !keep && g >= 0.01 {
        let (now, _) = s.crop();
        println!(
            "Aligning again would enlarge the picture by {:.0} % to about {} x {}: sunlapse run {} --from align",
            g * 100.0,
            now.w,
            now.h,
            typed(&s.date)
        );
    }
    next(s);
    Ok(())
}

fn next(s: &Session) {
    if let Some(st) = s.first_stale() {
        println!("Next: sunlapse run {} (starts at \"{st}\")", typed(&s.date));
    }
}

fn report(s: &Session, all: bool) {
    println!("\n{}  {}", s.date, s.dir.display());
    let color = if s.colored { ", in color" } else { "" };
    println!("{} of {} frames of {}{color} kept", s.kept().count(), s.frames.len(), s.subject.called());
    if let Some(p) = &s.pictures {
        println!(
            "pictures of {}, sorted by {}",
            s.stacks.display(),
            match p.by {
                Sort::Header => "the time in their headers",
                Sort::Clock => "the time in their names",
                Sort::Name => "their names; they have no times, so they are numbered",
                Sort::File => "the dates of the files; they are numbered",
            }
        );
    }
    let turned: Vec<_> = s.frames.iter().filter(|f| f.rotate).collect();
    if let (Some(a), Some(b)) = (turned.first(), turned.last()) {
        println!("{} frames turned by 180 degrees, {} to {}", turned.len(), a.clock, b.clock);
    }
    for c in &s.cuts {
        let what = match c.flip {
            Some(true) => "the mount flipped",
            Some(false) => "moved, no flip",
            None => "NOT CLEAR, taken as no flip: check this one",
        };
        println!("  {} to {}: {what} (match {:.2} as it is, {:.2} turned)", c.before, c.after, c.same, c.turned);
    }
    let field = span(&s.frames);
    if field > 0.0 {
        println!(
            "the field turned by {field:.1} degrees over the day{}",
            if s.turns() { ", which is taken back" } else { "; this is left as it is" }
        );
    }
    let (crop, _) = s.crop();
    println!("picture after alignment: about {} x {}", crop.w, crop.h);
    for f in &s.frames {
        let v = &f.verdict;
        if !v.keep {
            println!("  - {} {:<16} {}", f.clock, if v.by_user { "discarded by you" } else { "discarded" }, v.reason);
        } else if all || !matches!(f.quality.grade.as_str(), "good" | "") {
            println!("    {} {:<16} {}", f.clock, f.quality.grade, f.quality.reason);
        }
    }
    s.skipped.iter().for_each(|(f, why)| println!("  not used: {f}: {why}"));
    look(s);
    let used: Vec<String> = Stage::ALL
        .iter()
        .filter_map(|x| x.folder())
        .map(|d| (d, space::folder_size(&s.dir.join(d))))
        .filter(|x| x.1 > 0)
        .map(|(d, n)| format!("{d} {}", gb(n)))
        .collect();
    println!("on disk: {}", if used.is_empty() { "only the video".into() } else { used.join(", ") });
    match s.first_stale() {
        None => println!("video: {}", Pipeline::video(s).display()),
        Some(_) => next(s),
    }
}

/// The adjustments in use, and what could not be taken over from the file they came from.
fn look(s: &Session) {
    for k in looks::KINDS {
        let n = s.looks.number(k, &s.looks.used());
        let v = s.looks.versions(k).iter().find(|v| Some(v.number) == n);
        let from =
            v.map_or("the orange of version 0.1".into(), |v| if v.from.is_empty() { v.file.clone() } else { format!("{}, from {}", v.file, v.from) });
        println!("{} {}: {from}", looks::name(k), n.unwrap_or(0));
        let left_out = n.context("no version").and_then(|n| s.version(k, n)).map_or_else(|e| vec![format!("{e:#}")], |r| r.left_out);
        left_out.iter().for_each(|l| println!("  not taken over: {l}"));
    }
    if let Some((p, _)) = s.process() {
        println!("PixInsight: \"{}\" of {}, {}", p.icon, p.from, if p.alone { "instead of the color" } else { "after the color" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_consistent() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
