//! What is measured on a day and laid over its pictures: the Earth for scale, rulers and marks (ADR 0030).
//!
//! Places are in units of the disc. As they are given and taken here, they are in the orientation of the aligned pictures, as one sees them. In
//! the session's file they are in that of the stack of a frame, which never changes: the aligned pictures of a day can turn as a whole, when
//! another frame comes first or a meridian flip is corrected.

use crate::canvas::Canvas;
use crate::folder::Sort;
use crate::session::{Frame, Session, Stage};
use crate::subject::Subject;
use disc_measure::{Body, Contents, Disc, Mark, North, Refusal, Scene, Time};
use serde::{Deserialize, Serialize};

/// Something above the edge holds for its own moment, and so does a place on the Sun when it is not known how it turns. In 10 minutes the
/// Sun turns by a tenth of a degree.
const NEAR: f64 = 600.0;

/// How fast the Sun turns as seen from the Earth, in degrees per hour, where most of what is seen on it is.
const SPIN: f64 = 0.545;

/// A measurement, and the frame that it was made on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Noted {
    #[serde(flatten)]
    pub mark: Mark,
    pub frame: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Laid {
    /// Without marks: those have a frame of their own.
    pub contents: Contents,
    pub marks: Vec<Noted>,
    pub north: Option<North>,
    /// The frame in whose orientation the contents and north are.
    pub frame: String,
}

impl Laid {
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty() && !self.shows_something()
    }

    fn shows_something(&self) -> bool {
        let c = &self.contents;
        c.earth.is_some() || c.heights.is_some() || c.grid.is_some() || c.scale || c.edge || c.north || c.time || c.cover
    }

    /// With every place turned by what `by` says for its frame.
    fn turned(&self, by: &dyn Fn(&str) -> f64) -> Laid {
        let one = |n: &Noted| Noted { mark: Mark { what: n.mark.what.turned(by(&n.frame)), ..n.mark.clone() }, frame: n.frame.clone() };
        let all = by(&self.frame);
        Laid {
            contents: self.contents.turned(all),
            marks: self.marks.iter().map(one).collect(),
            north: self.north.map(|n| n.turned(all)),
            frame: self.frame.clone(),
        }
    }
}

/// What to draw on the picture of one frame.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub scene: Scene,
    pub contents: Contents,
    /// For each mark in `contents`, its number in `Laid::marks`.
    pub which: Vec<usize>,
    /// The marks that are not in this picture, and why.
    pub away: Vec<(usize, Away)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    /// It belongs to another moment.
    Moment,
    /// The Sun has turned meanwhile, and without north nobody knows where to.
    NoNorth,
    Refused(Refusal),
}

impl std::fmt::Display for Away {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Away::Moment => f.write_str("it was measured on another picture, and what is above the edge changes"),
            Away::NoNorth => f.write_str("the Sun has turned since; to follow it there, set where north is"),
            Away::Refused(r) => r.fmt(f),
        }
    }
}

impl Session {
    /// What can be measured. Planets are too small and too soft for it.
    pub fn body(&self) -> Option<Body> {
        match self.subject {
            Subject::Sun => Some(Body::Sun),
            Subject::Moon => Some(Body::Moon),
            Subject::Planet => None,
        }
    }

    /// Whether the times of the frames are those of the world, and not numbers or those of a clock somewhere.
    pub fn knows_utc(&self) -> bool {
        self.pictures.as_ref().is_none_or(|p| p.by == Sort::Header)
    }

    /// By how much the stack of a frame is turned against its aligned picture.
    fn stack_turned(&self, f: &Frame) -> f64 {
        if self.turns() {
            sky_turned(f)
        } else {
            flipped(f)
        }
    }

    /// Notes what is laid over the pictures, with its places as they are in the aligned ones.
    pub fn lay_over(&mut self, l: Option<Laid>) {
        let l = l.filter(|l| !l.is_empty() || l.north.is_some());
        self.overlay = l.map(|l| l.turned(&|name| self.frame(name).map_or(0.0, |f| self.stack_turned(f))));
    }

    /// Whether the pictures of the finished video lie as those of the day do now, so that the same places mean the same in both.
    pub fn is_video_aligned(&self) -> bool {
        let same = |v: &crate::session::InVideo| self.wanted_with(Stage::Calibrate, &v.looks) == v.calibrate;
        self.in_video.as_ref().is_some_and(same) && self.is_current_for(Stage::Align)
    }

    /// What is laid over the pictures, with its places as they are in the aligned ones.
    pub fn laid(&self) -> Option<Laid> {
        Some(self.overlay.as_ref()?.turned(&|name| self.frame(name).map_or(0.0, |f| -self.stack_turned(f))))
    }

    fn frame(&self, name: &str) -> Option<&Frame> {
        self.frames.iter().find(|f| f.name == name)
    }

    /// The aligned picture of a frame, for measuring in it. `north` is as in the picture of the frame `of`.
    pub fn scene(&self, canvas: &Canvas, f: &Frame, north: Option<North>, of: &str) -> Option<Scene> {
        let disc = Disc { x: canvas.middle.0, y: canvas.middle.1, r: canvas.radius };
        let mut scene = Scene::new(self.body()?, disc);
        if self.knows_utc() {
            scene = scene.at(Time(f.time));
        }
        if let Some(n) = north {
            scene = scene.north(n.turned(self.between(of, f, Some(n))));
        }
        Some(scene)
    }

    /// How far the sky is turned in the aligned picture of a frame, against that of another one.
    fn between(&self, from: &str, to: &Frame, north: Option<North>) -> f64 {
        let Some(a) = self.frame(from) else { return 0.0 };
        let seen = if self.turns() { 0.0 } else { to.roll - a.roll };
        // when the Sun's axis leans towards us, a part of its turning looks like one of the field and was measured as such
        let lean = north.filter(|_| self.axis.is_some() && self.knows_utc()).map_or(0.0, |n| {
            let along = SPIN * (to.time - a.time) / 3600.0 * Body::Sun.sky(Time(a.time)).b0.to_radians().sin();
            if n.mirrored {
                -along
            } else {
                along
            }
        });
        seen + lean
    }

    /// `laid` has its places as they are in the aligned pictures: see `Session::laid`. What needs something that is not known is left out.
    pub fn drawn(&self, laid: &Laid, canvas: &Canvas, f: &Frame) -> Option<Drawn> {
        let scene = self.scene(canvas, f, laid.north, &laid.frame)?;
        let mut contents = Contents { marks: vec![], ..laid.contents.clone() };
        contents.time &= scene.sky.is_some();
        contents.north &= scene.north.is_some() && scene.sky.is_some();
        contents.grid = contents.grid.filter(|_| scene.north.is_some() && scene.sky.is_some());
        let (mut which, mut away) = (vec![], vec![]);
        for (i, n) in laid.marks.iter().enumerate() {
            match self.moved(n, laid, canvas, f) {
                Ok(m) => {
                    contents.marks.push(m);
                    which.push(i);
                }
                Err(e) => away.push((i, e)),
            }
        }
        Some(Drawn { scene, contents, which, away })
    }

    /// A mark as it is in the picture of a frame.
    fn moved(&self, n: &Noted, laid: &Laid, canvas: &Canvas, f: &Frame) -> Result<Mark, Away> {
        if n.frame == f.name {
            return Ok(n.mark.clone());
        }
        let own = self.frame(&n.frame).ok_or(Away::Moment)?;
        let turned = Mark { what: n.mark.what.turned(self.between(&n.frame, f, laid.north)), ..n.mark.clone() };
        // a number is no time
        let near = !self.is_numbered() && (own.time - f.time).abs() <= NEAR;
        if !n.mark.what.is_on_surface() {
            return if near { Ok(turned) } else { Err(Away::Moment) };
        }
        let there = self.scene(canvas, own, laid.north, &laid.frame).filter(|s| s.sky.is_some() && s.north.is_some());
        let Some(scene) = there else {
            // the Moon always shows the same side
            return if near || self.subject == Subject::Moon { Ok(turned) } else { Err(Away::NoNorth) };
        };
        let what = n.mark.what.follow(&scene, Time(f.time)).map_err(Away::Refused)?;
        // north has turned with the field, and is another angle in the other picture
        Ok(Mark { what: what.turned(self.between(&n.frame, f, laid.north)), ..n.mark.clone() })
    }

    /// Whether what is drawn is another picture for every frame.
    pub fn changes(&self, laid: &Laid) -> bool {
        let field = !self.turns() && crate::scan::span(&self.frames) > 0.0 && (laid.contents.north || laid.contents.grid.is_some());
        // the Earth shows the side that faces the Sun or the Moon at the time
        let earth = laid.contents.earth.is_some() && self.knows_utc();
        earth || !laid.marks.is_empty() || laid.contents.time || laid.contents.grid == Some(disc_measure::Grid::Surface) || field
    }
}

fn flipped(f: &Frame) -> f64 {
    if f.rotate {
        180.0
    } else {
        0.0
    }
}

fn sky_turned(f: &Frame) -> f64 {
    f.roll + flipped(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crop::Size;
    use crate::scan::{Derotate, Rules, Scan};
    use crate::session::{self, Quality, Verdict};
    use disc_measure::{At, EarthAt, What, WithMoon};
    use std::path::Path;

    /// Frames of 240 x 220 pixels, a quarter of an hour apart: where the disc is, how far the field has turned, and whether it is flipped.
    fn day(all: &[(f64, f64, f64, bool)], derotate: Derotate) -> Session {
        let frame = |(i, (x, y, roll, rotate)): (usize, &(f64, f64, f64, bool))| Frame {
            name: format!("f{i}"),
            clock: format!("10000{i}"),
            source: "none".into(),
            more: vec![],
            obs: String::new(),
            time: 1_798_110_000.0 + 900.0 * i as f64,
            size: Size { w: 240, h: 220 },
            quality: Quality::default(),
            disc: Some(session::Disc { x: *x, y: *y, r: 60.0, fitted: true }),
            segment: 0,
            rotate: *rotate,
            roll: *roll,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        };
        let scan = Scan { frames: all.iter().enumerate().map(frame).collect(), ..Scan::default() };
        let dir = Path::new("none");
        Session::new(dir, "2026-12-24", dir, dir, Rules { derotate, ..Rules::default() }, scan)
    }

    fn mark(what: What, frame: &str) -> Noted {
        Noted { mark: Mark { what, name: String::new() }, frame: frame.into() }
    }

    fn near(a: At, b: At, by: f64) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < by
    }

    /// Where the darkest place of a picture with a spot is, in units of its disc.
    fn spot(d: &[f32], w: usize, c: &Canvas) -> At {
        let (mut sum, mut at) = (0.0, [0.0; 2]);
        for (i, v) in d.iter().enumerate() {
            let p = [((i % w) as f64 - c.middle.0) / c.radius, ((i / w) as f64 - c.middle.1) / c.radius];
            let dark = if p[0].hypot(p[1]) < 0.85 { (1.0 - *v as f64).max(0.0) } else { 0.0 };
            sum += dark;
            at = [at[0] + dark * p[0], at[1] + dark * p[1]];
        }
        [at[0] / sum, at[1] / sum]
    }

    #[test]
    fn places_stay_on_what_they_mark_when_the_day_is_turned() {
        // a spot in each stack at the place that the turned field gives it; the third stack is upside down
        let all = [(110.0, 100.0, 0.0, false), (117.0, 108.0, 25.0, false), (104.0, 111.0, 70.0, true)];
        let mut s = day(&all, Derotate::On);
        let stack = |i: usize| {
            let (x, y, roll, rotate) = all[i];
            // `disc` is where it is in the stack as it was recorded
            let (sn, cs) = (roll + if rotate { 180.0 } else { 0.0 }).to_radians().sin_cos();
            let (sx, sy) = (x + 30.0 * cs, y + 30.0 * sn);
            let one = move |i: usize| {
                let p = ((i % 240) as f64, (i / 240) as f64);
                let edge = |r: f64, d: f64| 1.0 / (1.0 + ((d - r) / 1.0).exp());
                (edge(60.0, (p.0 - x).hypot(p.1 - y)) - 0.8 * edge(6.0, (p.0 - sx).hypot(p.1 - sy))) as f32
            };
            (0..240 * 220).map(one).collect::<Vec<f32>>()
        };
        // as `blink` prepares it: upside down stacks are turned by 180 degrees
        let prepared = |i: usize| {
            let mut d = stack(i);
            if all[i].3 {
                d.reverse();
            }
            d
        };
        let seen = |s: &Session, i: usize| {
            let c = Canvas::of(s).unwrap();
            let d = c.lay(s, &s.frames[i], 1, (240, 220, &prepared(i))).unwrap();
            spot(&d, c.size.w as usize, &c)
        };
        for i in 0..3 {
            assert!(near(seen(&s, i), [0.5, 0.0], 0.03), "{i}: {:?}", seen(&s, i));
        }
        let earth = Some(EarthAt { at: seen(&s, 2), moon: WithMoon::No });
        let marks = vec![mark(What::Place { at: seen(&s, 2) }, "f2")];
        s.lay_over(Some(Laid { contents: Contents { earth, ..Contents::default() }, marks, north: Some(North::default()), frame: "f2".into() }));
        // in the file it is at the place in the stack
        let (sn, cs) = 250f64.to_radians().sin_cos();
        assert!(near(s.overlay.as_ref().unwrap().contents.earth.unwrap().at, [0.5 * cs, 0.5 * sn], 0.03));
        let place = |s: &Session| {
            let l = s.laid().unwrap();
            let What::Place { at } = l.marks[0].mark.what else { unreachable!() };
            (l.contents.earth.unwrap().at, at, l.north.unwrap().angle)
        };
        assert!(near(place(&s).0, [0.5, 0.0], 0.03) && near(place(&s).1, [0.5, 0.0], 0.03) && (place(&s).2 + 180.0).rem_euclid(360.0) - 180.0 < 1e-9);
        // the field was measured again from another frame on, so that all pictures lie in another way: the marks follow
        s.frames.iter_mut().for_each(|f| f.roll -= 25.0);
        assert!(near(seen(&s, 2), place(&s).0, 0.04) && near(seen(&s, 2), place(&s).1, 0.04), "{:?} {:?}", seen(&s, 2), place(&s));
        assert!((place(&s).2 - 25.0).abs() < 1e-9 || (place(&s).2 - 25.0).abs() > 359.0, "{:?}", place(&s));
        // it is not turned back any more
        s.rules.derotate = Derotate::Off;
        assert!(near(seen(&s, 2), place(&s).0, 0.04), "{:?} {:?}", seen(&s, 2), place(&s));
        // and in the picture of another frame the same thing is elsewhere, apart from what the Sun turned by itself
        let c = Canvas::of(&s).unwrap();
        let d = s.drawn(&s.laid().unwrap(), &c, &s.frames[1]).unwrap();
        let What::Place { at } = d.contents.marks[0].what else { unreachable!() };
        assert!(near(seen(&s, 1), at, 0.05), "{:?} {at:?}", seen(&s, 1));
    }

    #[test]
    fn marks_follow_the_sun_or_stay_with_their_moment() {
        let mut s = day(&[(110.0, 100.0, 0.0, false); 40], Derotate::Off);
        let c = Canvas::of(&s).unwrap();
        let marks = vec![mark(What::Height { top: [0.0, -1.1] }, "f3"), mark(What::Place { at: [0.0, 0.1] }, "f3")];
        let mut l = Laid { marks, frame: "f3".into(), ..Laid::default() };
        l.contents.time = true;
        l.contents.north = true;
        let on = |s: &Session, l: &Laid, i: usize| s.drawn(l, &c, &s.frames[i]).unwrap();
        // without north everything belongs to its own moment, and nothing is drawn that needs it
        let d = on(&s, &l, 3);
        assert_eq!((d.which, d.contents.north, d.contents.time), (vec![0, 1], false, true));
        assert_eq!(on(&s, &l, 30).away, [(0, Away::Moment), (1, Away::NoNorth)]);
        l.north = Some(North::default());
        let d = on(&s, &l, 39);
        assert_eq!((&d.which[..], &d.away[..], d.contents.north), (&[1][..], &[(0, Away::Moment)][..], true));
        // 9 hours are about 5 degrees to the west
        let What::Place { at } = d.contents.marks[0].what else { unreachable!() };
        assert!((0.075..0.095).contains(&at[0]), "{at:?}");
        assert!(s.changes(&l));
        // the Moon keeps its face; heights stay with their moment
        s.subject = Subject::Moon;
        l.north = None;
        assert_eq!(on(&s, &l, 30).which, [1]);
        s.subject = Subject::Planet;
        assert!(s.drawn(&l, &c, &s.frames[0]).is_none());
    }

    #[test]
    fn it_is_saved_with_the_day_and_nothing_becomes_out_of_date() {
        let mut s = day(&[(110.0, 100.0, 0.0, false); 3], Derotate::Off);
        let before = s.wanted(crate::session::Stage::Finish);
        s.lay_over(Some(Laid { frame: "f0".into(), ..Laid::default() }));
        assert_eq!(s.overlay, None);
        let marks = vec![mark(What::Surface { from: [0.1, 0.2], to: [0.3, 0.2] }, "f1")];
        s.lay_over(Some(Laid { marks, frame: "f0".into(), ..Laid::default() }));
        let t = serde_json::to_string(&s).unwrap();
        assert!(t.contains(r#""marks":[{"kind":"surface","from":[0.1,0.2],"to":[0.3,0.2],"frame":"f1"}]"#), "{t}");
        assert_eq!(serde_json::from_str::<Session>(&t).unwrap().overlay, s.overlay);
        assert_eq!(s.wanted(crate::session::Stage::Finish), before);
        assert!(s.changes(&s.laid().unwrap()));
        s.lay_over(None);
        assert!(!serde_json::to_string(&s).unwrap().contains("overlay"));
    }
}
