//! What is being done in the background, and what there is to do.

use crate::lock;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Instant;
use sunlapse_core::session::{Session, Stage};
use sunlapse_tools::extras::Extras;
use sunlapse_tools::{videos, Event};

/// One piece of a run, as the window lists them: some have more than one stage.
#[derive(Clone, Debug)]
pub struct Todo {
    pub id: &'static str,
    /// None for what is done before and after the stages.
    pub stage: Option<Stage>,
    pub frames: usize,
    pub seconds: f64,
    /// 0 to 1.
    pub part: f64,
}

/// The steps that people see, in their order.
pub const STEPS: [&str; 6] = ["stack", "align", "sharpen", "color", "video", "more"];

fn step_of(stage: Stage) -> &'static str {
    match stage {
        Stage::Blink | Stage::Align => "align",
        Stage::Calibrate => "sharpen",
        Stage::Finish => "color",
        Stage::Render => "video",
    }
}

/// Everything that a run would do now.
pub fn ahead(s: &Session, extras: &Extras) -> Vec<Todo> {
    let (videos, seconds) = videos::to_stack(s);
    let stages = if videos.is_empty() { s.plan() } else { s.plan_from(Stage::Blink) };
    let mut all = vec![Todo { id: "stack", stage: None, frames: videos.len(), seconds, part: 0.0 }];
    all.extend(stages.iter().map(|p| Todo { id: step_of(p.stage), stage: Some(p.stage), frames: p.frames, seconds: p.seconds, part: 0.0 }));
    let (more, seconds) = extras.todo(s, all.len() > 1 || !videos.is_empty());
    all.push(Todo { id: "more", stage: None, frames: more, seconds, part: 0.0 });
    all.retain(|t| t.frames > 0);
    all
}

/// The parts of a plan that the window shows as one, by the step's name: frames, seconds, and the part done.
fn together(plan: &[Todo], id: &str) -> Option<(usize, f64, f64)> {
    let mine: Vec<&Todo> = plan.iter().filter(|t| t.id == id).collect();
    let seconds: f64 = mine.iter().map(|t| t.seconds).sum();
    let part = mine.iter().map(|t| t.part * t.seconds.max(1e-6)).sum::<f64>() / mine.iter().map(|t| t.seconds.max(1e-6)).sum::<f64>();
    Some((mine.iter().map(|t| t.frames).max()?, seconds, part))
}

/// The plan of a day for the window: every step that the day has, also those with nothing to do.
pub fn plan(s: &Session, extras: &Extras, first: bool) -> Value {
    let plan = ahead(s, extras);
    let has = |id: &str| match id {
        "stack" => videos::made(&s.stacks).is_some_and(|m| m.rough_first),
        "more" => !extras.copies.is_empty() || extras.files.is_some(),
        _ => true,
    };
    let steps: Vec<Value> = STEPS
        .into_iter()
        .filter(|id| has(id))
        .map(|id| {
            let of = if id == "more" { extras.copies.len() + extras.files.is_some() as usize } else { s.kept().count() };
            let (frames, seconds, _) = together(&plan, id).unwrap_or_default();
            json!({ "id": id, "todo": frames > 0, "frames": frames, "of": of, "seconds": seconds })
        })
        .collect();
    json!({ "first": first, "todo": !plan.is_empty(), "seconds": plan.iter().map(|t| t.seconds).sum::<f64>(), "steps": steps })
}

/// What a run is doing, for the window's progress line.
#[derive(Clone, Default)]
pub struct Work {
    pub running: bool,
    /// Only the stacks are read, so that the day can be adjusted; nothing is made of it yet.
    pub opening: bool,
    /// Something is only tried: one frame is colored in PixInsight, or a video is stacked, to see what comes out.
    pub trying: bool,
    /// It ends by itself when something else is asked for.
    pub yields: bool,
    /// The day has only videos, and this is done with them first.
    pub doing: Option<String>,
    /// The finished video is copied to this file, in another size.
    pub export: Option<PathBuf>,
    /// What is exported there: the "video", its "pictures" in a folder, or one as a "still".
    pub exports: &'static str,
    /// The last run was ended by the user.
    pub stopped: bool,
    pub date: String,
    pub stage: Option<Stage>,
    pub frames: usize,
    pub part: f64,
    pub since: Option<Instant>,
    pub plan: Vec<Todo>,
    /// Which one of the plan it is at.
    pub at: Option<usize>,
    /// The versions of the settings that this run uses; others may have been chosen since.
    pub looks: (Option<u32>, Option<u32>),
    pub notes: Vec<String>,
    pub error: Option<String>,
    /// Counts finished runs, so that the window knows when to load the session again.
    pub runs: u32,
}

impl Work {
    /// Seconds to the end: this step by its own speed as soon as that is known, the later ones by their usual speed.
    fn left(&self) -> Option<f64> {
        let gone = self.since?.elapsed().as_secs_f64();
        if self.export.is_some() || self.doing.is_some() {
            return (gone > 2.0 && self.part > 0.02).then_some(gone * (1.0 - self.part) / self.part);
        }
        let at = self.at?;
        let later = self.plan[at + 1..].iter().map(|p| p.seconds).sum::<f64>();
        let measured = gone > 8.0 && self.part > 0.01;
        Some(later + if measured { gone * (1.0 - self.part) / self.part } else { (self.plan[at].seconds - gone).max(0.0) })
    }

    pub fn json(&self) -> Value {
        let plan = STEPS.into_iter().filter_map(|id| {
            let (frames, seconds, part) = together(&self.plan, id)?;
            Some(json!({ "id": id, "frames": frames, "seconds": seconds, "part": part }))
        });
        json!({
            "running": self.running, "opening": self.opening, "trying": self.trying, "doing": self.doing, "export": self.export, "exports": self.exports, "stopped": self.stopped, "date": self.date, "stage": self.stage.map(|s| s.to_string()), "part": self.part,
            "frames": self.frames, "step": self.at.map(|n| n + 1), "steps": self.plan.len(), "plan": plan.collect::<Vec<_>>(), "left": self.left(), "looks": { "sharpening": self.looks.0, "color": self.looks.1 }, "notes": self.notes, "error": self.error, "runs": self.runs,
        })
    }

    /// It is at this one of the plan now, and this much of it is done.
    fn reach(&mut self, which: impl Fn(&Todo) -> bool, frames: Option<usize>, part: f64) {
        let at = self.plan.iter().position(which);
        if at != self.at || self.since.is_none() {
            (self.at, self.since) = (at, Some(Instant::now()));
        }
        self.part = part.clamp(0.0, 1.0);
        if let Some(n) = frames {
            self.frames = n;
        }
        if let Some(at) = at {
            self.plan[..at].iter_mut().for_each(|t| t.part = 1.0);
            self.plan[at].part = self.part;
        }
    }
}

/// Something long that goes on in the background, and how to end it.
#[derive(Default)]
pub struct Job {
    pub work: Mutex<Work>,
    pub stop: AtomicBool,
}

/// Writes down how far the work is.
pub fn events(work: &Mutex<Work>) -> impl Fn(Event) + Sync + '_ {
    move |e: Event| {
        let mut w = lock(work);
        // the first half of this stage reads the stacks of a new day, and the second half prepares them
        let part = |s: Stage, x: f64, opening: bool| match (s, opening) {
            (Stage::Blink, true) => 2.0 * x,
            (Stage::Blink, false) => 2.0 * x - 1.0,
            _ => x,
        };
        match e {
            Event::Start(s, n) => {
                w.stage = Some(s);
                w.reach(|t| t.stage == Some(s), Some(n), 0.0);
            }
            Event::Progress(s, x) => {
                w.stage = Some(s);
                let x = part(s, x, w.opening);
                w.reach(|t| t.stage == Some(s), None, x);
            }
            Event::Stacking(n, x) => w.reach(|t| t.id == "stack", Some(n), x),
            Event::Extras(x) => {
                w.stage = None;
                w.reach(|t| t.id == "more", None, x);
            }
            Event::Note(n) => w.notes.push(n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_counts_this_stage_and_the_later_ones() {
        let step = |id, stage, seconds| Todo { id, stage, frames: 10, seconds, part: 0.0 };
        let plan = vec![
            step("stack", None, 40.0),
            step("align", Some(Stage::Blink), 1.0),
            step("align", Some(Stage::Align), 3.0),
            step("sharpen", Some(Stage::Calibrate), 100.0),
            step("color", Some(Stage::Finish), 20.0),
            step("video", Some(Stage::Render), 5.0),
        ];
        let work = Mutex::new(Work { plan, running: true, ..Work::default() });
        assert_eq!(lock(&work).left(), None);
        let tell = events(&work);
        let parts = || lock(&work).json()["plan"].as_array().unwrap().iter().map(|p| p["part"].as_f64().unwrap()).collect::<Vec<_>>();
        tell(Event::Stacking(10, 0.25));
        assert_eq!((parts(), lock(&work).json()["frames"].clone()), (vec![0.25, 0.0, 0.0, 0.0, 0.0], json!(10)));
        // the half that reads the stacks is over long ago
        tell(Event::Start(Stage::Blink, 10));
        tell(Event::Progress(Stage::Blink, 0.75));
        assert_eq!(parts(), [1.0, 0.125, 0.0, 0.0, 0.0]);
        tell(Event::Start(Stage::Finish, 10));
        tell(Event::Progress(Stage::Finish, 0.5));
        assert_eq!(parts(), [1.0, 1.0, 1.0, 0.5, 0.0]);
        assert!((lock(&work).left().unwrap() - 25.0).abs() < 0.5);
        let now = lock(&work).json();
        assert_eq!((&now["step"], &now["steps"]), (&json!(5), &json!(6)));
    }
}
