//! What is laid over a picture, as data: lines, circles, texts and globes in the pixels of the picture.
//!
//! An overlay is made for one picture of one size. For a part of it, or for a video of another size, it is made again from the same
//! `Contents` with `Scene::cut`, so that the texts keep their size and nothing falls out of the picture.

use crate::measure::{arc, ellipse, km, turned};
use crate::scene::{At, Refusal, Scene, Spot};
use crate::sky::{Body, EARTH_KM, MOON_AWAY_KM};
use crate::{draw, Value, What};
use serde::{Deserialize, Serialize};

/// Red, green, blue and how much it covers, 0 to 255.
pub type Color = [u8; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Middle,
    Right,
}

/// One thing in the picture. Lines and texts get a dark edge, so that they are seen on the bright disc and on the black sky.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Shape {
    Line {
        points: Vec<[f64; 2]>,
        closed: bool,
        color: Color,
        width: f64,
        fill: Option<Color>,
    },
    Circle {
        middle: [f64; 2],
        r: f64,
        color: Color,
        width: f64,
        fill: Option<Color>,
        /// Where the line leaves room for a text: a direction and how wide, in degrees clockwise from up.
        gap: Option<[f64; 2]>,
    },
    Text {
        /// The middle of the height of its capital letters.
        at: [f64; 2],
        text: String,
        /// The size of the font in pixels.
        size: f64,
        color: Color,
        align: Align,
        /// Degrees clockwise.
        turn: f64,
    },
    /// The Earth, with north up; `facing` is the latitude and longitude in its middle.
    Earth {
        middle: [f64; 2],
        r: f64,
        facing: (f64, f64),
    },
    Moon {
        middle: [f64; 2],
        r: f64,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Overlay {
    pub width: u32,
    pub height: u32,
    pub shapes: Vec<Shape>,
    /// The direction in which the numbers of the heights stand. With it in `Heights::numbers`, they stay there in the other pictures of a video.
    pub numbers: Option<f64>,
}

/// A measurement with a name of one's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    #[serde(flatten)]
    pub what: What,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WithMoon {
    #[default]
    No,
    /// Next to the Earth, only for its size.
    Beside,
    /// At its mean distance, in this direction: degrees clockwise from up.
    Away(f64),
}

/// The Earth at a place in the picture, in units of the disc.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EarthAt {
    pub at: At,
    #[serde(default)]
    pub moon: WithMoon,
}

/// Rulers for prominences: circles above the edge, and ticks along it, all the same distance apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heights {
    /// Between two circles. Without it, a round number that suits the picture.
    pub step_km: Option<f64>,
    /// The direction in which the numbers stand: degrees clockwise from up. Without it, one is chosen where there is room.
    pub numbers: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grid {
    /// Longitudes from the middle of the disc. It stands still while the Sun turns. On the Moon it is the same as the other one.
    Middle,
    /// The longitudes of Carrington, which turn with the Sun.
    Surface,
}

/// Everything that can be laid over a picture. Places are in units of the disc.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contents {
    pub earth: Option<EarthAt>,
    pub heights: Option<Heights>,
    pub scale: bool,
    pub edge: bool,
    pub grid: Option<Grid>,
    pub north: bool,
    pub time: bool,
    /// The disc in black, as if it was covered in the telescope.
    pub cover: bool,
    pub marks: Vec<Mark>,
    /// The size of texts and lines; 1 suits a picture that is looked at as a whole.
    pub size: f64,
    /// Not a part of what is laid over a picture, but how it is told to whoever looks at it: it is not kept.
    #[serde(skip)]
    pub words: Words,
}

/// The words in the picture. In place of these English ones there can be those of another language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    pub earth: String,
    pub moon: String,
    /// North, east, south and west, one letter for each.
    pub sides: [String; 4],
    /// An area on the Sun, with `{}` for the number: in millionths of the half that is seen, and in areas of the Earth's disc.
    pub millionths: String,
    pub earths: String,
    /// What stands before the decimals.
    pub point: String,
}

impl Default for Words {
    fn default() -> Words {
        Words {
            earth: "Earth".into(),
            moon: "Moon".into(),
            sides: ["N", "E", "S", "W"].map(String::from),
            millionths: "{} millionths".into(),
            earths: "{} Earths".into(),
            point: ".".into(),
        }
    }
}

impl Default for Contents {
    fn default() -> Contents {
        Contents {
            earth: None,
            heights: None,
            scale: false,
            edge: false,
            grid: None,
            north: false,
            time: false,
            cover: false,
            marks: vec![],
            size: 1.0,
            words: Words::default(),
        }
    }
}

const WHITE: Color = [255, 255, 255, 235];
const SOFT: Color = [255, 255, 255, 120];
const BLUE: Color = [125, 215, 255, 255];

/// The largest of 1, 2, 5, 10, 20 ... that is not above a number.
fn round_below(v: f64) -> f64 {
    let ten = 10f64.powf(v.log10().floor());
    [5.0, 2.0, 1.0].into_iter().map(|k| k * ten).find(|k| *k <= v * (1.0 + 1e-9)).unwrap_or(ten)
}

fn round_above(v: f64) -> f64 {
    let ten = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|k| k * ten).find(|k| *k >= v * (1.0 - 1e-9)).unwrap_or(10.0 * ten)
}

/// The direction as degrees clockwise from up, in units of the disc.
fn toward(angle: f64) -> At {
    let (s, c) = angle.to_radians().sin_cos();
    [s, -c]
}

/// A text that waits until all lines are drawn, to be put where it covers none of them.
struct Label {
    /// Beside one of these points, and how far from it.
    at: Vec<[f64; 2]>,
    away: f64,
    lines: Vec<String>,
    size: f64,
    color: Color,
}

struct Sheet<'a> {
    s: &'a Scene,
    words: &'a Words,
    size: [f64; 2],
    /// The size of the texts.
    text: f64,
    shapes: Vec<Shape>,
    /// Where there is already a text: left, top, right, bottom.
    taken: Vec<[f64; 4]>,
    labels: Vec<Label>,
    numbers: Option<f64>,
}

impl Contents {
    /// The same in a picture that is turned by some degrees clockwise.
    pub fn turned(&self, by: f64) -> Contents {
        let mut c = self.clone();
        if let Some(e) = &mut c.earth {
            e.at = turned(e.at, by);
            if let WithMoon::Away(d) = &mut e.moon {
                *d += by;
            }
        }
        if let Some(n) = c.heights.as_mut().and_then(|h| h.numbers.as_mut()) {
            *n += by;
        }
        c.marks.iter_mut().for_each(|m| m.what = m.what.turned(by));
        c
    }

    /// The overlay for a picture of this size, and what could not be drawn: the number of the measurement, and why.
    ///
    /// It fails when something was asked for that needs the time or the direction of north, and they are not known.
    pub fn overlay(&self, scene: &Scene, width: u32, height: u32) -> Result<(Overlay, Vec<(usize, Refusal)>), Refusal> {
        if !scene.is_sound() || width == 0 || height == 0 || !self.size.is_finite() {
            return Err(Refusal::NoNumber);
        }
        let size = [width as f64, height as f64];
        let text = (size[0].min(size[1]) * 0.024 * self.size.clamp(0.2, 10.0)).max(5.0);
        let mut o = Sheet { s: scene, words: &self.words, size, text, shapes: vec![], taken: vec![], labels: vec![], numbers: None };
        if self.cover {
            let black = Some([0, 0, 0, 255]);
            o.shapes.push(Shape::Circle { middle: [scene.disc.x, scene.disc.y], r: scene.disc.r, color: [0; 4], width: 0.0, fill: black, gap: None });
        }
        // the grid and the circles are made last, when it is known where there is room for their numbers, but lie under the rest
        let under = o.shapes.len();
        if self.edge {
            o.shapes.push(Shape::Circle {
                middle: [scene.disc.x, scene.disc.y],
                r: scene.disc.r,
                color: SOFT,
                width: o.thin(),
                fill: None,
                gap: None,
            });
        }
        if self.time {
            o.time()?;
        }
        if self.scale {
            o.scale();
        }
        if self.north {
            o.north()?;
        }
        let mut refused = vec![];
        for (i, m) in self.marks.iter().enumerate() {
            if let Err(e) = o.mark(m) {
                refused.push((i, e));
            }
        }
        if let Some(e) = &self.earth {
            o.earth(e)?;
        }
        for l in std::mem::take(&mut o.labels) {
            o.put(l);
        }
        let above = o.shapes.split_off(under);
        if let Some(g) = self.grid {
            o.grid(g)?;
        }
        if let Some(h) = &self.heights {
            o.heights(h)?;
        }
        o.shapes.extend(above);
        Ok((Overlay { width, height, shapes: o.shapes, numbers: o.numbers }, refused))
    }
}

impl Sheet<'_> {
    fn thin(&self) -> f64 {
        self.text * 0.055
    }

    fn line(&mut self, points: Vec<[f64; 2]>, color: Color, width: f64) {
        self.shapes.push(Shape::Line { points, closed: false, color, width, fill: None });
    }

    fn pictured(&self, p: &[At]) -> Vec<[f64; 2]> {
        p.iter().map(|p| self.s.to_picture(*p)).collect()
    }

    /// The box around a text that is not turned.
    fn space(&self, at: [f64; 2], text: &str, size: f64, align: Align) -> [f64; 4] {
        let w = draw::text_width(text, size);
        let left = match align {
            Align::Left => at[0],
            Align::Middle => at[0] - w / 2.0,
            Align::Right => at[0] - w,
        };
        [left, at[1] - 0.6 * size, left + w, at[1] + 0.6 * size]
    }

    /// How far a box is inside the picture and from the texts that are there; less than 0 when it is not.
    fn room(&self, b: [f64; 4]) -> f64 {
        let inside = b[0].min(b[1]).min(self.size[0] - b[2]).min(self.size[1] - b[3]);
        let apart = |t: &[f64; 4]| (t[0] - b[2]).max(b[0] - t[2]).max(t[1] - b[3]).max(b[1] - t[3]);
        self.taken.iter().map(apart).fold(inside, f64::min)
    }

    fn text(&mut self, at: [f64; 2], text: &str, size: f64, color: Color, align: Align) {
        self.taken.push(self.space(at, text, size, align));
        self.shapes.push(Shape::Text { at, text: text.into(), size, color, align, turn: 0.0 });
    }

    /// A line that no text should cover.
    fn keep_free(&mut self, points: &[[f64; 2]]) {
        let half = 0.12 * self.text;
        for w in points.windows(2) {
            let n = ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / (2.0 * half)).ceil().clamp(1.0, 1000.0);
            for k in 0..=n as usize {
                let t = k as f64 / n;
                let (x, y) = (w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t);
                self.taken.push([x - half, y - half, x + half, y + half]);
            }
        }
    }

    fn put(&mut self, mut l: Label) {
        // what lies outside the picture needs no label in it
        l.at.retain(|p| (0.0..=self.size[0]).contains(&p[0]) && (0.0..=self.size[1]).contains(&p[1]));
        if l.at.is_empty() {
            return;
        }
        let high = 1.25 * l.size;
        let tall = high * l.lines.len() as f64;
        let wide = l.lines.iter().map(|t| draw::text_width(t, l.size)).fold(0.0, f64::max);
        let enough = 0.15 * l.size;
        // not out of the picture, whatever is there
        let push = |low: f64, high: f64, all: f64| if low < enough { enough - low } else { (all - enough - high).min(0.0) };
        // all around the points, nearer places first
        let mut best = (f64::MIN, [0.0; 4], Align::Middle);
        'all: for far in [0.4, 1.2, 2.5] {
            let far = l.away + far * l.size;
            for at in &l.at {
                for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, -0.7), (-0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)] {
                    let left = at[0] + x * far + if x > 0.0 { 0.0 } else { -wide } * if x == 0.0 { 0.5 } else { 1.0 };
                    let top = at[1] + y * far - tall * (0.5 - 0.5 * f64::signum(y) * (y != 0.0) as u8 as f64);
                    let (dx, dy) = (push(left, left + wide, self.size[0]), push(top, top + tall, self.size[1]));
                    let b = [left + dx, top + dy, left + dx + wide, top + dy + tall];
                    let align = if x > 0.0 {
                        Align::Left
                    } else if x < 0.0 {
                        Align::Right
                    } else {
                        Align::Middle
                    };
                    let room = self.room(b);
                    if room > best.0 {
                        best = (room, b, align);
                    }
                    if room > 0.999 * enough {
                        break 'all;
                    }
                }
            }
        }
        let (_, b, align) = best;
        let x = match align {
            Align::Left => b[0],
            Align::Middle => (b[0] + b[2]) / 2.0,
            Align::Right => b[2],
        };
        for (i, t) in l.lines.iter().enumerate() {
            self.text([x, b[1] + (i as f64 + 0.5) * high], t, l.size, l.color, align);
        }
    }

    fn label(&mut self, at: Vec<[f64; 2]>, away: f64, lines: Vec<String>, small: bool) {
        let (size, color) = if small { (0.85 * self.text, WHITE) } else { (self.text, BLUE) };
        self.labels.push(Label { at, away, lines, size, color });
    }

    fn time(&mut self) -> Result<(), Refusal> {
        let sky = self.s.sky.ok_or(Refusal::NoTime)?;
        self.text([self.text, 1.3 * self.text], &sky.time.text(), self.text, WHITE, Align::Left);
        Ok(())
    }

    /// The scale bar, at the lower left.
    fn scale(&mut self) {
        let one = self.s.km_per_pixel();
        let long = round_below(0.25 * self.size[0] * one);
        let (x, y, w) = (self.text, self.size[1] - 1.2 * self.text, long / one);
        let tick = 0.3 * self.text;
        self.line(vec![[x, y - tick], [x, y], [x + w, y], [x + w, y - tick]], WHITE, 2.0 * self.thin());
        self.taken.push([x, y - tick, x + w, y + tick]);
        self.text([x + w / 2.0, y - 0.8 * self.text], &km(long, 1.0, self.words), self.text, WHITE, Align::Middle);
    }

    /// Two arrows at the upper right: to north and to east.
    fn north(&mut self) -> Result<(), Refusal> {
        let (n, w) = self.s.north.ok_or(Refusal::NoNorth)?.directions();
        let e = [-w[0], -w[1]];
        let long = 2.2 * self.text;
        let words = self.words;
        // the box around the arrows and their letters lies in the corner
        let whole = long + 1.5 * self.text;
        let ends = [[0.0, 0.0], n, e];
        let most = |k: usize, sign: f64| ends.iter().map(|p| sign * p[k]).fold(0.0, f64::max) * whole;
        let from = [self.size[0] - self.text - most(0, 1.0), self.text + most(1, -1.0)];
        for (d, name) in [n, e].into_iter().zip(&words.sides) {
            let to = [from[0] + d[0] * long, from[1] + d[1] * long];
            let side = [-d[1], d[0]];
            let barb = |k: f64| {
                let a = 0.4 * self.text;
                [to[0] - d[0] * a + side[0] * a * k * 0.6, to[1] - d[1] * a + side[1] * a * k * 0.6]
            };
            let (l, r) = (barb(-1.0), barb(1.0));
            self.line(vec![from, to], WHITE, 1.5 * self.thin());
            self.line(vec![l, to, r], WHITE, 1.5 * self.thin());
            let at = [to[0] + d[0] * 0.85 * self.text, to[1] + d[1] * 0.85 * self.text];
            self.text(at, name, self.text, WHITE, Align::Middle);
        }
        self.taken.push([from[0] - most(0, -1.0), from[1] - most(1, -1.0), from[0] + most(0, 1.0), from[1] + most(1, 1.0)]);
        Ok(())
    }

    fn earth(&mut self, e: &EarthAt) -> Result<(), Refusal> {
        if !(e.at[0].is_finite() && e.at[1].is_finite()) {
            return Err(Refusal::NoNumber);
        }
        let one = self.s.km_per_pixel();
        let middle = self.s.to_picture(e.at);
        let r = EARTH_KM / one;
        // the side that is turned to the Sun or the Moon; without a time the one with Africa and Europe
        let facing = self.s.sky.map_or((20.0, 10.0), |s| s.below);
        let moon = Body::Moon.radius_km() / one;
        let near = match e.moon {
            WithMoon::No => r,
            WithMoon::Beside => {
                let at = [middle[0] + r + 2.5 * moon, middle[1]];
                self.shapes.push(Shape::Moon { middle: at, r: moon });
                r + 3.5 * moon
            }
            WithMoon::Away(angle) => {
                let d = toward(angle);
                let far = MOON_AWAY_KM / one;
                let along = |t: f64| [middle[0] + d[0] * t, middle[1] + d[1] * t];
                let gap = 0.3 * self.text;
                let way = [along(r + gap), along(far - moon - gap)];
                self.keep_free(&way);
                self.line(way.to_vec(), SOFT, self.thin());
                self.shapes.push(Shape::Moon { middle: along(far), r: moon });
                self.label(vec![along(far)], moon, vec![self.words.moon.clone()], true);
                self.label([0.5, 0.4, 0.6].map(|t| along(far * t)).to_vec(), 0.0, vec![km(MOON_AWAY_KM, 1.0, self.words)], true);
                r
            }
        };
        self.shapes.push(Shape::Earth { middle, r, facing });
        self.taken.push([middle[0] - r, middle[1] - r, middle[0] + near, middle[1] + r]);
        self.label(vec![middle], near, vec![self.words.earth.clone()], true);
        Ok(())
    }

    fn heights(&mut self, h: &Heights) -> Result<(), Refusal> {
        let one = self.s.km_per_pixel();
        let step = h.step_km.unwrap_or_else(|| round_above(2.6 * self.text * one));
        if !(step.is_finite() && step / one > 2.0) {
            return Err(Refusal::NoNumber);
        }
        let d = self.s.disc;
        // up to the farthest corner, but not without end
        let corners = [[0.0, 0.0], [self.size[0], 0.0], [0.0, self.size[1]], self.size];
        let far = corners.iter().map(|c| (c[0] - d.x).hypot(c[1] - d.y)).fold(0.0, f64::max);
        let count = ((far - d.r) * one / step).floor().clamp(0.0, 8.0) as usize;
        let radius = |k: usize| d.r + k as f64 * step / one;
        // the ticks are as far apart along the edge as the circles are above it
        let apart = step / self.s.body.radius_km();
        let long = 0.35 * step / one;
        for i in 0..(2.0 * std::f64::consts::PI / apart).floor() as usize {
            let t = toward((i as f64 * apart).to_degrees());
            let at = |r: f64| [d.x + t[0] * r, d.y + t[1] * r];
            let inside = |p: [f64; 2]| p[0] > -long && p[1] > -long && p[0] < self.size[0] + long && p[1] < self.size[1] + long;
            if inside(at(d.r)) {
                self.line(vec![at(d.r), at(d.r + long)], WHITE, self.thin());
            }
        }
        // the numbers stand on the circles, all in one direction, where the most of them have room
        let size = 0.8 * self.text;
        let name = |k: usize| km(k as f64 * step, 1.0, self.words);
        let put = |angle: f64, k: usize| {
            let t = toward(angle);
            [d.x + t[0] * radius(k), d.y + t[1] * radius(k)]
        };
        // the box around a turned text
        let whole = |angle: f64, k: usize| {
            let (s, c) = angle.to_radians().sin_cos();
            let (w, h) = (draw::text_width(&name(k), size), 1.2 * size);
            let (bw, bh) = (w * c.abs() + h * s.abs(), w * s.abs() + h * c.abs());
            let p = put(angle, k);
            [p[0] - bw / 2.0, p[1] - bh / 2.0, p[0] + bw / 2.0, p[1] + bh / 2.0]
        };
        let angle = h.numbers.unwrap_or_else(|| {
            let score = |a: f64| {
                let rooms: Vec<f64> = (1..=count).map(|k| self.room(whole(a, k))).collect();
                let good = rooms.iter().filter(|r| **r > 0.5 * size).count();
                (good, rooms.iter().map(|r| r.clamp(0.0, 6.0 * size)).sum::<f64>())
            };
            let all = (0..120).map(|i| 3.0 * i as f64).map(|a| (score(a), a));
            all.max_by(|a, b| a.0 .0.cmp(&b.0 .0).then(a.0 .1.total_cmp(&b.0 .1))).map_or(0.0, |b| b.1)
        });
        self.numbers = Some(angle);
        // not upside down
        let turn = if (90.0..270.0).contains(&angle.rem_euclid(360.0)) { angle + 180.0 } else { angle };
        let free: Vec<bool> = (1..=count).map(|k| self.room(whole(angle, k)) > 0.0).collect();
        for (k, free) in (1..=count).zip(free) {
            let wide = draw::text_width(&name(k), size) + 0.6 * size;
            let gap = free.then(|| [angle, (wide / radius(k)).to_degrees()]);
            self.shapes.push(Shape::Circle { middle: [d.x, d.y], r: radius(k), color: SOFT, width: self.thin(), fill: None, gap });
            if free {
                self.shapes.push(Shape::Text { at: put(angle, k), text: name(k), size, color: WHITE, align: Align::Middle, turn });
            }
        }
        Ok(())
    }

    /// The parts of a line on the globe that are on the near side and not under a text.
    fn seen(&self, line: impl Iterator<Item = Spot>) -> Vec<Vec<[f64; 2]>> {
        let mut parts = vec![vec![]];
        for s in line {
            let p = self.s.drop(s).map(|p| self.s.to_picture(p));
            match p.filter(|p| !self.taken.iter().any(|t| p[0] > t[0] && p[0] < t[2] && p[1] > t[1] && p[1] < t[3])) {
                Some(p) => parts.last_mut().unwrap().push(p),
                None => parts.push(vec![]),
            }
        }
        parts.retain(|p| p.len() > 1);
        parts
    }

    fn grid(&mut self, g: Grid) -> Result<(), Refusal> {
        const STEP: i32 = 15;
        let sky = self.s.sky.ok_or(Refusal::NoTime)?;
        // from the middle of the disc to the longitude that is written
        let zero = if g == Grid::Surface || self.s.body == Body::Moon { sky.l0 } else { 0.0 };
        let first = (zero / STEP as f64).ceil() as i32 * STEP;
        let lons: Vec<f64> = (-6..=6).map(|k| (first + k * STEP) as f64 - zero).filter(|l| l.abs() < 90.0).collect();
        // latitudes are written along one column, longitudes along one row: where the most of them have room
        let size = 0.7 * self.text;
        let half = STEP as f64 / 2.0;
        let [north, east, south, west] = &self.words.sides;
        let lat_name = |v: i32| if v == 0 { "0°".into() } else { format!("{}{}°", if v < 0 { south } else { north }, v.abs()) };
        let lon_name = |l: f64| {
            let v = (l + zero).round() as i32;
            match (g, self.s.body) {
                (Grid::Surface, Body::Sun) => format!("{}°", v.rem_euclid(360)),
                // west on the Sun is towards the west of the sky, west on the Moon is the other way
                (_, body) if v != 0 => format!("{}{}°", if (v > 0) == (body == Body::Sun) { west } else { east }, v.abs()),
                _ => "0°".into(),
            }
        };
        let spot = |lat: f64, lon: f64| {
            let s = self.s.on_globe(lat, lon).ok().filter(|s| s[2] > 0.35)?;
            Some(self.s.to_picture(self.s.drop(s)?))
        };
        let lats: Vec<i32> = (-60..=60).step_by(STEP as usize).collect();
        let fits = |p: &Option<[f64; 2]>| p.is_some_and(|p| self.room([p[0] - 1.6 * size, p[1] - size, p[0] + 1.6 * size, p[1] + size]) > 0.0);
        let middle =
            |p: &[Option<[f64; 2]>]| -p.iter().flatten().map(|p| (p[0] - self.size[0] / 2.0).hypot(p[1] - self.size[1] / 2.0)).fold(1e9, f64::min);
        let best = |all: Vec<Vec<Option<[f64; 2]>>>| {
            let score = |c: &Vec<Option<[f64; 2]>>| (c.iter().filter(|p| fits(p)).count(), middle(c));
            all.into_iter().max_by(|a, b| {
                let (a, b) = (score(a), score(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
        };
        let column = best(lons.iter().map(|l| lats.iter().map(|a| spot(*a as f64, l + half)).collect()).collect());
        let row = best(lats.iter().map(|a| lons.iter().map(|l| spot(*a as f64 + half, *l)).collect()).collect());
        let names = lats.iter().map(|v| lat_name(*v)).zip(column.unwrap_or_default());
        let names: Vec<_> = names.chain(lons.iter().map(|l| lon_name(*l)).zip(row.unwrap_or_default())).filter(|(_, p)| fits(p)).collect();
        for (name, p) in names {
            self.text(p.unwrap(), &name, size, WHITE, Align::Middle);
        }
        for lat in (-75..=75).step_by(STEP as usize) {
            let line = (-180..=180).map(|k| self.s.on_globe(lat as f64, k as f64)).collect::<Result<Vec<_>, _>>()?;
            for p in self.seen(line.into_iter()) {
                self.line(p, if lat == 0 { WHITE } else { SOFT }, self.thin());
            }
        }
        for lon in (0..360 / STEP).map(|k| first as f64 - zero + (k * STEP) as f64) {
            let line = (-75..=75).map(|k| self.s.on_globe(k as f64, lon)).collect::<Result<Vec<_>, _>>()?;
            for p in self.seen(line.into_iter()) {
                self.line(p, SOFT, self.thin());
            }
        }
        Ok(())
    }

    fn mark(&mut self, m: &Mark) -> Result<(), Refusal> {
        let v = self.s.measure(&m.what)?;
        let mut label = v.label(self.s.body, self.words);
        if !m.name.is_empty() {
            label.insert(0, m.name.clone());
        }
        let width = 2.0 * self.thin();
        let s = *self.s;
        // the corners were measured, so they can be lifted
        let over = |a: At, b: At| -> Result<Vec<[f64; 2]>, Refusal> {
            Ok(arc(s.lift(a)?, s.lift(b)?).into_iter().filter_map(|p| s.drop(p)).map(|p| s.to_picture(p)).collect())
        };
        let some = |p: &[[f64; 2]]| [2, 3, 1, 4, 0].map(|k| p[(p.len() - 1) * k / 4]).to_vec();
        match &m.what {
            What::Straight { from, to } => {
                let p = self.pictured(&[*from, *to]);
                self.ends(&p, width);
                self.keep_free(&p);
                let at = [0.5, 0.35, 0.65].map(|t| [p[0][0] + (p[1][0] - p[0][0]) * t, p[0][1] + (p[1][1] - p[0][1]) * t]);
                self.line(p, BLUE, width);
                self.label(at.to_vec(), 0.2 * self.text, label, false);
            }
            What::Surface { from, to } => {
                let p = over(*from, *to)?;
                self.ends(&p, width);
                self.keep_free(&p);
                self.graduate(s.lift(*from)?, s.lift(*to)?, &v);
                self.label(some(&p), 0.2 * self.text, label, false);
                self.line(p, BLUE, width);
            }
            What::Path { points } => {
                let mut all = vec![];
                for w in points.windows(2) {
                    all.extend(over(w[0], w[1])?);
                }
                self.ends(&all, width);
                self.keep_free(&all);
                self.label(some(&all), 0.2 * self.text, label, false);
                self.line(all, BLUE, width);
            }
            What::Height { top } => {
                let r = top[0].hypot(top[1]);
                let p = self.pictured(&[[top[0] / r, top[1] / r], *top]);
                self.ends(&p, width);
                self.keep_free(&p);
                self.label(vec![p[1]], 0.2 * self.text, label, false);
                self.line(p, BLUE, width);
            }
            What::Area { .. } | What::Ellipse { .. } => {
                let outline = match &m.what {
                    What::Ellipse { middle, half, turn } => ellipse(*middle, *half, *turn)?,
                    What::Area { points } => points.clone(),
                    _ => vec![],
                };
                let points = self.pictured(&outline);
                let edge = |k: usize, sign: f64| points.iter().map(|p| sign * p[k]).fold(f64::MIN, f64::max);
                let (right, left, low, high) = (edge(0, 1.0), -edge(0, -1.0), edge(1, 1.0), -edge(1, -1.0));
                self.taken.push([left, high, right, low]);
                let (x, y) = ((left + right) / 2.0, (low + high) / 2.0);
                self.label(vec![[right, y], [left, y], [x, low], [x, high]], 0.0, label, false);
                self.shapes.push(Shape::Line { points, closed: true, color: BLUE, width, fill: Some([BLUE[0], BLUE[1], BLUE[2], 36]) });
            }
            What::Place { at } => {
                let p = s.to_picture(*at);
                let a = 0.45 * self.text;
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    self.line(vec![[p[0] + dx * 0.35 * a, p[1] + dy * 0.35 * a], [p[0] + dx * 1.4 * a, p[1] + dy * 1.4 * a]], BLUE, width);
                }
                self.taken.push([p[0] - 1.4 * a, p[1] - 1.4 * a, p[0] + 1.4 * a, p[1] + 1.4 * a]);
                self.label(vec![p], 1.4 * a, label, false);
            }
        }
        Ok(())
    }

    /// Short lines across both ends.
    fn ends(&mut self, p: &[[f64; 2]], width: f64) {
        let n = p.len();
        if n < 2 {
            return;
        }
        for (at, next) in [(p[0], p[1]), (p[n - 1], p[n - 2])] {
            self.tick(at, next, 0.3 * self.text, width);
        }
    }

    fn tick(&mut self, at: [f64; 2], next: [f64; 2], half: f64, width: f64) {
        let (dx, dy) = (next[0] - at[0], next[1] - at[1]);
        let long = dx.hypot(dy).max(1e-9);
        let side = [-dy / long * half, dx / long * half];
        self.line(vec![[at[0] - side[0], at[1] - side[1]], [at[0] + side[0], at[1] + side[1]]], BLUE, width);
    }

    /// Ticks at round distances along the surface: they come closer to each other towards the edge of the disc.
    fn graduate(&mut self, a: Spot, b: Spot, v: &Value) {
        let Value::Length { km: long, .. } = v else { return };
        let step = round_above(long / 10.0);
        let s = *self.s;
        let at = |t: f64| s.drop(crate::scene::along(a, b, t)).map(|p| s.to_picture(p));
        for k in 1.. {
            let t = k as f64 * step / long;
            if t >= 0.999 {
                break;
            }
            if let (Some(p), Some(q)) = (at(t), at(t + 0.001)) {
                self.tick(p, q, 0.18 * self.text, self.thin());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Disc, North, Time};

    fn sun() -> Scene {
        let s = Scene::new(Body::Sun, Disc { x: 1286.0, y: 1390.0, r: 1226.4 });
        s.at(Time::utc(2026, 12, 18, 15, 38, 4.0)).north(North { angle: -107.2, mirrored: true })
    }

    fn mark(what: What) -> Mark {
        Mark { what, name: String::new() }
    }

    fn everything() -> Contents {
        Contents {
            earth: Some(EarthAt { at: [-0.6, -0.98], moon: WithMoon::Away(80.0) }),
            heights: Some(Heights::default()),
            scale: true,
            edge: true,
            grid: Some(Grid::Surface),
            north: true,
            time: true,
            cover: true,
            marks: vec![
                mark(What::Place { at: [0.2, -0.4] }),
                mark(What::Surface { from: [-0.3, -0.6], to: [0.2, -0.4] }),
                mark(What::Height { top: [-0.84, -0.68] }),
                mark(What::Ellipse { middle: [0.0, -0.3], half: [0.05, 0.03], turn: 10.0 }),
                mark(What::Path { points: vec![[-0.5, -0.3], [-0.45, -0.2], [-0.3, -0.25]] }),
            ],
            ..Contents::default()
        }
    }

    fn texts(o: &Overlay) -> Vec<String> {
        o.shapes
            .iter()
            .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.replace(['\u{202f}', '\u{a0}'], " ")) } else { None })
            .collect()
    }

    #[test]
    fn the_earth_and_the_scale_bar_have_the_right_size() {
        let (o, _) = everything().overlay(&sun(), 1802, 1297).unwrap();
        let one = 695_700.0 / 1226.4;
        let earth = o.shapes.iter().find_map(|s| if let Shape::Earth { r, middle, .. } = s { Some((*r, *middle)) } else { None }).unwrap();
        assert!((earth.0 * one - 6371.0).abs() < 1e-6 && (earth.1[0] - (1286.0 - 0.6 * 1226.4)).abs() < 1e-9);
        let moon = o.shapes.iter().find_map(|s| if let Shape::Moon { middle, .. } = s { Some(*middle) } else { None }).unwrap();
        assert!(((moon[0] - earth.1[0]).hypot(moon[1] - earth.1[1]) * one - 384_400.0).abs() < 1e-6);
        let bar = o.shapes.iter().find_map(|s| match s {
            Shape::Line { points, .. } if points.len() == 4 && points[1][1] == points[2][1] => Some(points[2][0] - points[1][0]),
            _ => None,
        });
        assert!((bar.unwrap() * one - 200_000.0).abs() < 1e-6 && texts(&o).contains(&"200 000 km".into()));
    }

    #[test]
    fn a_part_of_the_picture_shows_the_same_places() {
        let c = Contents { earth: Some(EarthAt { at: [-0.6, -0.98], moon: WithMoon::No }), ..Contents::default() };
        let (o, _) = c.overlay(&sun().cut(300.0, 100.0, 2.0), 1000, 800).unwrap();
        let Shape::Earth { middle, r, .. } = o.shapes.last().filter(|s| matches!(s, Shape::Earth { .. })).or(o.shapes.first()).unwrap() else {
            panic!()
        };
        assert!((middle[0] - 2.0 * (1286.0 - 0.6 * 1226.4 - 300.0)).abs() < 1e-9 && (r - 2.0 * 6371.0 * 1226.4 / 695_700.0).abs() < 1e-9);
    }

    #[test]
    fn labels_stay_in_the_picture_and_apart() {
        for at in [[-1.04, -0.08], [0.4, -0.9], [0.41, -0.08], [-0.8, -0.08], [0.0, -0.5]] {
            let c = Contents {
                marks: vec![
                    mark(What::Straight { from: at, to: [at[0] - 0.01, at[1] - 0.01] }),
                    mark(What::Straight { from: at, to: [at[0], at[1] - 0.02] }),
                ],
                ..Contents::default()
            };
            let (o, refused) = c.overlay(&sun(), 1802, 1297).unwrap();
            assert!(refused.is_empty());
            let boxes: Vec<[f64; 4]> = o
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { at, text, size, align, .. } => {
                        let w = draw::text_width(text, *size);
                        let left = at[0] - w * [0.0, 0.5, 1.0][*align as usize];
                        Some([left, at[1] - size / 2.0, left + w, at[1] + size / 2.0])
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(boxes.len(), 2);
            assert!(boxes.iter().all(|b| b[0] >= 0.0 && b[1] >= 0.0 && b[2] <= 1802.0 && b[3] <= 1297.0), "{boxes:?}");
            let (a, b) = (boxes[0], boxes[1]);
            assert!(a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1], "{boxes:?}");
        }
    }

    #[test]
    fn what_is_outside_the_picture_has_no_label_in_it() {
        let c = Contents { marks: vec![mark(What::Straight { from: [-0.99, -0.02], to: [-0.99, 0.0] })], ..Contents::default() };
        assert!(texts(&c.overlay(&sun(), 1802, 1297).unwrap().0).is_empty());
    }

    #[test]
    fn it_says_what_is_missing_and_what_cannot_be_measured() {
        let all = everything();
        let s = sun();
        assert_eq!(all.overlay(&Scene { sky: None, ..s }, 100, 100).unwrap_err(), Refusal::NoTime);
        assert_eq!(all.overlay(&Scene { north: None, ..s }, 100, 100).unwrap_err(), Refusal::NoNorth);
        // rulers, the Earth and the scale need neither, as in LuSol
        let plain =
            Contents { grid: None, north: false, time: false, marks: vec![mark(What::Height { top: [0.2, 0.2] }), all.marks[0].clone()], ..all };
        let (o, refused) = plain.overlay(&Scene::new(Body::Sun, s.disc), 1802, 1297).unwrap();
        assert_eq!(refused, [(0, Refusal::OnDisc), (1, Refusal::NoTime)]);
        assert!(texts(&o).contains(&"50 000 km".into()) && texts(&o).contains(&"Earth".into()));
        assert_eq!(plain.overlay(&Scene::new(Body::Sun, Disc { r: f64::NAN, ..s.disc }), 100, 100).unwrap_err(), Refusal::NoNumber);
    }

    #[test]
    fn it_can_be_saved_and_old_files_can_be_read() {
        let c = everything();
        assert_eq!(serde_json::from_str::<Contents>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        assert_eq!(serde_json::from_str::<Contents>("{}").unwrap(), Contents::default());
        let (o, _) = c.overlay(&sun(), 1802, 1297).unwrap();
        assert_eq!(serde_json::from_str::<Overlay>(&serde_json::to_string(&o).unwrap()).unwrap().shapes.len(), o.shapes.len());
    }

    #[test]
    fn odd_pictures_are_no_problem() {
        let c = everything();
        for (disc, w, h) in [
            (Disc { x: 50.0, y: 50.0, r: 30.0 }, 100, 100),
            (Disc { x: -9000.0, y: 200.0, r: 9100.0 }, 400, 400),
            (Disc { x: 5000.0, y: 5000.0, r: 300.0 }, 640, 480),
            (Disc { x: 320.0, y: 240.0, r: 60_000.0 }, 640, 480),
            (Disc { x: 1.0, y: 1.0, r: 2.0 }, 1, 1),
        ] {
            for body in [Body::Sun, Body::Moon] {
                let s = Scene { body, sky: Some(body.sky(Time(1.8e9))), disc, ..sun() };
                // a ring every so many km is refused when it would be finer than the pixels
                if let Ok((o, _)) = c.overlay(&s, w, h) {
                    assert!(!o.svg().contains("NaN"));
                    assert!(o.rgba(1.0).is_some());
                }
            }
        }
    }

    #[test]
    fn steps_are_round() {
        assert_eq!([round_below(70_000.0), round_below(199.0), round_below(200.0), round_below(0.7)], [50_000.0, 100.0, 200.0, 0.5]);
        assert_eq!([round_above(41_000.0), round_above(51_000.0), round_above(100.0), round_above(0.3)], [50_000.0, 100_000.0, 100.0, 0.5]);
    }
}
