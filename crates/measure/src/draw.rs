//! Makes an SVG or a transparent picture of an overlay. Both are drawn from the same outlines, the letters too, so they look the same and
//! need no font on the computer.

use crate::earth;
use crate::overlay::{Align, Color, Overlay, Shape};
use std::fmt::Write;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PathSegment, Pixmap, Point, Rect, Stroke, Transform};

/// Inter by the Inter Project Authors, SIL Open Font License 1.1 (data/font-license.txt); only the Latin letters.
static FONT: &[u8] = include_bytes!("../data/font.ttf");

const DARK: [u8; 3] = [0, 0, 0];

#[derive(Clone)]
enum Fill {
    Plain(Color),
    /// From the middle to the edge of a circle.
    Round {
        middle: [f64; 2],
        r: f64,
        stops: Vec<(f64, Color)>,
    },
}

/// The line is under the filling.
struct Piece {
    path: Path,
    fill: Option<Fill>,
    even_odd: bool,
    line: Option<(Color, f64)>,
}

fn face() -> ttf_parser::Face<'static> {
    ttf_parser::Face::parse(FONT, 0).expect("the font is part of the program")
}

/// The letter for a character, or the box for one that the font does not have.
fn letter(f: &ttf_parser::Face, c: char) -> ttf_parser::GlyphId {
    f.glyph_index(c).unwrap_or_default()
}

pub(crate) fn text_width(text: &str, size: f64) -> f64 {
    let f = face();
    let all: f64 = text.chars().map(|c| f.glyph_hor_advance(letter(&f, c)).unwrap_or(0) as f64).sum();
    all * size / f.units_per_em() as f64
}

struct Letters {
    to: PathBuilder,
    /// Where the letter begins on the line, the size of a unit, and the direction of the line.
    x: f64,
    y: f64,
    unit: f64,
    at: [f64; 2],
    turn: (f64, f64),
}

impl Letters {
    fn put(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (self.x + x as f64 * self.unit, self.y - y as f64 * self.unit);
        let (s, c) = self.turn;
        ((self.at[0] + x * c - y * s) as f32, (self.at[1] + x * s + y * c) as f32)
    }
}

impl ttf_parser::OutlineBuilder for Letters {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.put(x, y);
        self.to.move_to(p.0, p.1);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.put(x, y);
        self.to.line_to(p.0, p.1);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, p) = (self.put(x1, y1), self.put(x, y));
        self.to.quad_to(a.0, a.1, p.0, p.1);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, p) = (self.put(x1, y1), self.put(x2, y2), self.put(x, y));
        self.to.cubic_to(a.0, a.1, b.0, b.1, p.0, p.1);
    }
    fn close(&mut self) {
        self.to.close();
    }
}

fn letters(at: [f64; 2], text: &str, size: f64, align: Align, turn: f64) -> Option<Path> {
    let f = face();
    let unit = size / f.units_per_em() as f64;
    let wide = text_width(text, size);
    let x = match align {
        Align::Left => 0.0,
        Align::Middle => -wide / 2.0,
        Align::Right => -wide,
    };
    let y = f.capital_height().unwrap_or(1400) as f64 * unit / 2.0;
    let mut l = Letters { to: PathBuilder::new(), x, y, unit, at, turn: turn.to_radians().sin_cos() };
    for c in text.chars() {
        let g = letter(&f, c);
        f.outline_glyph(g, &mut l);
        l.x += f.glyph_hor_advance(g).unwrap_or(0) as f64 * unit;
    }
    l.to.finish()
}

fn lines(rings: &[Vec<[f64; 2]>], closed: bool) -> Option<Path> {
    let mut b = PathBuilder::new();
    for r in rings {
        for (i, p) in r.iter().enumerate() {
            match i {
                0 => b.move_to(p[0] as f32, p[1] as f32),
                _ => b.line_to(p[0] as f32, p[1] as f32),
            }
        }
        if closed {
            b.close();
        }
    }
    b.finish()
}

fn circle(m: [f64; 2], r: f64) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_ltrb((m[0] - r) as f32, (m[1] - r) as f32, (m[0] + r) as f32, (m[1] + r) as f32)?)
}

/// A circle that is open for `gap[1]` degrees around the direction `gap[0]`.
fn open_circle(m: [f64; 2], r: f64, gap: [f64; 2]) -> Option<Path> {
    let (from, all) = ((gap[0] + gap[1] / 2.0 - 90.0).to_radians(), (360.0 - gap[1].clamp(0.0, 359.0)).to_radians());
    let n = (all / 0.4).ceil();
    let step = all / n;
    // the usual curve for a part of a circle; it is off by less than a millionth of the radius
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |a: f64, side: f64| {
        let (s, c) = a.sin_cos();
        ((m[0] + r * (c - side * k * s)) as f32, (m[1] + r * (s + side * k * c)) as f32)
    };
    let mut b = PathBuilder::new();
    let p = at(from, 0.0);
    b.move_to(p.0, p.1);
    for i in 0..n as usize {
        let (a, z) = (from + step * i as f64, from + step * (i + 1) as f64);
        let (p, q, to) = (at(a, 1.0), at(z, -1.0), at(z, 0.0));
        b.cubic_to(p.0, p.1, q.0, q.1, to.0, to.1);
    }
    b.finish()
}

/// A line with its dark edge.
fn edged(o: &mut Vec<Piece>, path: Path, color: Color, width: f64) {
    let dark = [DARK[0], DARK[1], DARK[2], (color[3] as f64 * 0.55) as u8];
    let around = width + 2.0 * (0.6 * width).max(0.7);
    o.push(Piece { path: path.clone(), fill: None, even_odd: false, line: Some((dark, around)) });
    o.push(Piece { path, fill: None, even_odd: false, line: Some((color, width)) });
}

fn pieces(shape: &Shape, o: &mut Vec<Piece>) {
    let plain = |path: Path, fill: Fill, even_odd: bool| Piece { path, fill: Some(fill), even_odd, line: None };
    let filled_and_edged = |o: &mut Vec<Piece>, path: Option<Path>, color: Color, width: f64, fill: Option<Color>| {
        let Some(path) = path else { return };
        o.extend(fill.map(|f| plain(path.clone(), Fill::Plain(f), true)));
        if width > 0.0 && color[3] > 0 {
            edged(o, path, color, width);
        }
    };
    match shape {
        Shape::Line { points, closed, color, width, fill } => {
            filled_and_edged(o, lines(std::slice::from_ref(points), *closed), *color, *width, *fill)
        }
        Shape::Circle { middle, r, color, width, fill, gap } => {
            let path = gap.map_or_else(|| circle(*middle, *r), |g| open_circle(*middle, *r, g));
            filled_and_edged(o, path, *color, *width, *fill)
        }
        Shape::Text { at, text, size, color, align, turn } => {
            let Some(path) = letters(*at, text, *size, *align, *turn) else { return };
            let dark = [DARK[0], DARK[1], DARK[2], (color[3] as f64 * 0.6) as u8];
            o.push(Piece { path, fill: Some(Fill::Plain(*color)), even_odd: false, line: Some((dark, 0.2 * size)) });
        }
        Shape::Earth { middle, r, facing } => {
            let Some(path) = circle(*middle, *r) else { return };
            let round = |stops: Vec<(f64, Color)>| Fill::Round { middle: *middle, r: *r, stops };
            o.push(plain(path.clone(), round(vec![(0.0, [30, 88, 160, 255]), (0.8, [22, 68, 134, 255]), (1.0, [40, 100, 170, 255])]), false));
            for (kind, color) in earth::COLORS {
                let mut rings = earth::seen(kind, *facing, 0.35 / r.max(1.0));
                // a little inside, so that nothing comes out at the edge
                rings.iter_mut().flatten().for_each(|p| *p = [middle[0] + p[0] * r * 0.996, middle[1] + p[1] * r * 0.996]);
                o.extend(lines(&rings, true).map(|p| plain(p, Fill::Plain(color), true)));
            }
            // the air at the edge, and a little shade
            let air = vec![(0.0, [255, 255, 255, 26]), (0.55, [160, 200, 240, 14]), (0.86, [70, 120, 190, 60]), (1.0, [150, 205, 255, 215])];
            o.push(plain(path, round(air), false));
        }
        Shape::Moon { middle, r } => {
            let Some(path) = circle(*middle, *r) else { return };
            let stops = vec![(0.0, [190, 190, 186, 255]), (0.8, [160, 160, 156, 255]), (1.0, [120, 120, 118, 255])];
            o.push(plain(path, Fill::Round { middle: *middle, r: *r, stops }, false));
        }
    }
}

/// A picture with transparency: red, green, blue and alpha, not multiplied with it, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Overlay {
    fn pieces(&self) -> Vec<Piece> {
        let mut o = vec![];
        self.shapes.iter().for_each(|s| pieces(s, &mut o));
        o
    }

    /// It has the coordinates of the picture and grows with it.
    pub fn svg(&self) -> String {
        let (w, h) = (self.width, self.height);
        let mut o = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">"#);
        let mut rounds = 0;
        for s in &self.shapes {
            let mut all = vec![];
            pieces(s, &mut all);
            if let Shape::Text { text, .. } = s {
                let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
                let _ = write!(o, r#"<g role="img" aria-label="{text}">"#);
            }
            for p in &all {
                let mut paint = String::from(r#" fill="none""#);
                match &p.fill {
                    Some(Fill::Plain(c)) => paint = svg_color("fill", *c),
                    Some(Fill::Round { middle, r, stops }) => {
                        rounds += 1;
                        let (x, y) = (middle[0], middle[1]);
                        let _ = write!(o, r#"<radialGradient id="g{rounds}" gradientUnits="userSpaceOnUse" cx="{x:.2}" cy="{y:.2}" r="{r:.2}">"#);
                        for (at, c) in stops {
                            let _ =
                                write!(o, r#"<stop offset="{at}"{}/>"#, svg_color("stop-color", *c).replace("stop-color-opacity", "stop-opacity"));
                        }
                        o += "</radialGradient>";
                        paint = format!(r#" fill="url(#g{rounds})""#);
                    }
                    None => {}
                }
                if p.even_odd {
                    paint += r#" fill-rule="evenodd""#;
                }
                if let Some((c, w)) = p.line {
                    let _ = write!(
                        paint,
                        r#"{} stroke-width="{w:.2}" stroke-linecap="round" stroke-linejoin="round" paint-order="stroke""#,
                        svg_color("stroke", c)
                    );
                }
                let _ = write!(o, r#"<path d="{}"{paint}/>"#, svg_path(&p.path));
            }
            if matches!(s, Shape::Text { .. }) {
                o += "</g>";
            }
        }
        o + "</svg>"
    }

    /// `times` larger than the picture that it was made for. It is drawn at that size, not resized. `None` for an impossible size.
    pub fn rgba(&self, times: f64) -> Option<Rgba> {
        let of = |v: u32| (v as f64 * times).round().clamp(0.0, 32768.0) as u32;
        let mut to = Pixmap::new(of(self.width), of(self.height))?;
        let t = times as f32;
        let place = Transform::from_scale(t, t);
        for p in self.pieces() {
            if let Some((c, w)) = p.line {
                let stroke = Stroke { width: w as f32, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                to.stroke_path(&p.path, &paint(&Fill::Plain(c)), &stroke, place, None);
            }
            if let Some(f) = &p.fill {
                let rule = if p.even_odd { FillRule::EvenOdd } else { FillRule::Winding };
                to.fill_path(&p.path, &paint(f), rule, place, None);
            }
        }
        let data = to.pixels().iter().map(|p| p.demultiply()).flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
        Some(Rgba { width: to.width(), height: to.height(), data })
    }
}

fn paint(f: &Fill) -> Paint<'static> {
    let color = |c: &Color| tiny_skia::Color::from_rgba8(c[0], c[1], c[2], c[3]);
    let shader = match f {
        Fill::Plain(c) => tiny_skia::Shader::SolidColor(color(c)),
        Fill::Round { middle, r, stops } => {
            let m = Point::from_xy(middle[0] as f32, middle[1] as f32);
            let all = stops.iter().map(|(at, c)| tiny_skia::GradientStop::new(*at as f32, color(c))).collect();
            let plain = tiny_skia::Shader::SolidColor(color(&stops[0].1));
            tiny_skia::RadialGradient::new(m, m, *r as f32, all, tiny_skia::SpreadMode::Pad, Transform::identity()).unwrap_or(plain)
        }
    };
    Paint { shader, anti_alias: true, ..Paint::default() }
}

fn svg_color(what: &str, c: Color) -> String {
    let opaque = if c[3] == 255 { String::new() } else { format!(r#" {what}-opacity="{:.3}""#, c[3] as f64 / 255.0) };
    format!(r##" {what}="#{:02x}{:02x}{:02x}"{opaque}"##, c[0], c[1], c[2])
}

fn svg_path(p: &Path) -> String {
    let mut o = String::new();
    let put = |o: &mut String, c: char, all: &[Point]| {
        o.push(c);
        for (i, p) in all.iter().enumerate() {
            let _ = write!(o, "{}{} {}", if i > 0 { " " } else { "" }, short(p.x), short(p.y));
        }
    };
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(a) => put(&mut o, 'M', &[a]),
            PathSegment::LineTo(a) => put(&mut o, 'L', &[a]),
            PathSegment::QuadTo(a, b) => put(&mut o, 'Q', &[a, b]),
            PathSegment::CubicTo(a, b, c) => put(&mut o, 'C', &[a, b, c]),
            PathSegment::Close => o.push('Z'),
        }
    }
    o
}

fn short(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0" } else { s }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: &Rgba, x: f64, y: f64) -> [u8; 4] {
        let i = 4 * (y as usize * p.width as usize + x as usize);
        p.data[i..i + 4].try_into().unwrap()
    }

    fn sheet(shapes: Vec<Shape>) -> Overlay {
        Overlay { width: 200, height: 100, shapes, numbers: None }
    }

    #[test]
    fn it_is_drawn_at_the_size_that_is_wanted() {
        let line = Shape::Line { points: vec![[20.0, 50.0], [180.0, 50.0]], closed: false, color: [255, 0, 0, 255], width: 4.0, fill: None };
        let o = sheet(vec![line]);
        for times in [0.5, 1.0, 3.0] {
            let p = o.rgba(times).unwrap();
            assert_eq!((p.width, p.height), ((200.0 * times) as u32, (100.0 * times) as u32));
            // red in the line, its dark edge beside it, and nothing elsewhere: not red with a little of the black background
            assert_eq!((at(&p, 100.0 * times, 50.0 * times)[0] > 180, at(&p, 100.0 * times, 20.0 * times)), (true, [0; 4]), "{times}");
        }
        let three = o.rgba(3.0).unwrap();
        assert_eq!((at(&three, 300.0, 150.0), at(&three, 300.0, 157.0)), ([255, 0, 0, 255], [0, 0, 0, 140]));
        assert!(o.rgba(0.0).is_none() && o.rgba(f64::NAN).is_none());
    }

    #[test]
    fn the_earth_is_round_and_has_its_colors() {
        let p = sheet(vec![Shape::Earth { middle: [100.0, 50.0], r: 40.0, facing: (5.0, -25.0) }]).rgba(4.0).unwrap();
        let on = |x: f64, y: f64| at(&p, 4.0 * (100.0 + 40.0 * x), 4.0 * (50.0 + 40.0 * y));
        // the Atlantic in the middle, the Sahara at the upper right, and Antarctica below
        let (sea, sand, ice) = (on(0.0, 0.0), on(0.45, -0.3), on(0.1, 0.985));
        assert!(sea[2] > sea[0] + 60 && sand[0] > sand[2] + 40 && ice[3] > 200, "{sea:?} {sand:?} {ice:?}");
        let covered = p.data.as_chunks::<4>().0.iter().map(|c| c[3] as f64 / 255.0).sum::<f64>() / 16.0;
        assert!((covered / (std::f64::consts::PI * 1600.0) - 1.0).abs() < 0.01, "{covered}");
    }

    #[test]
    fn texts_are_as_wide_as_they_say_and_stay_where_they_are_turned() {
        let text =
            |turn| Shape::Text { at: [100.0, 50.0], text: "50\u{202f}000\u{a0}km".into(), size: 20.0, color: [255; 4], align: Align::Middle, turn };
        let edges = |turn| {
            let p = sheet(vec![text(turn)]).rgba(4.0).unwrap();
            let on: Vec<(f64, f64)> = (0..800 * 400)
                .filter(|i| p.data[4 * i + 3] > 200 && p.data[4 * i] > 200)
                .map(|i| ((i % 800) as f64 / 4.0, (i / 800) as f64 / 4.0))
                .collect();
            let of = |f: &dyn Fn(&(f64, f64)) -> f64| (on.iter().map(f).fold(1e9, f64::min), on.iter().map(f).fold(-1e9, f64::max));
            (of(&|p| p.0), of(&|p| p.1))
        };
        let ((l, r), (t, b)) = edges(0.0);
        assert!(
            (r - l - text_width("50\u{202f}000\u{a0}km", 20.0)).abs() < 3.0
                && ((l + r) / 2.0 - 100.0).abs() < 1.5
                && ((t + b) / 2.0 - 50.0).abs() < 1.0
        );
        let ((l2, r2), (t2, b2)) = edges(90.0);
        assert!((r2 - l2 - (b - t)).abs() < 1.0 && ((b2 - t2) - (r - l)).abs() < 1.0);
    }

    #[test]
    fn a_text_cannot_break_the_svg() {
        let s =
            sheet(vec![Shape::Text { at: [100.0, 50.0], text: "<a & \"b\">".into(), size: 20.0, color: [255; 4], align: Align::Middle, turn: 0.0 }])
                .svg();
        assert!(s.contains(r#"aria-label="&lt;a &amp; &quot;b&quot;>""#) && s.ends_with("</g></svg>") && !s.contains("NaN"));
    }

    #[test]
    fn a_circle_can_be_open() {
        let c = |gap| Shape::Circle { middle: [100.0, 50.0], r: 40.0, color: [255; 4], width: 2.0, fill: None, gap };
        let p = sheet(vec![c(Some([90.0, 40.0]))]).rgba(1.0).unwrap();
        assert!(at(&p, 140.0, 50.0)[3] == 0 && at(&p, 60.0, 50.0)[3] > 200 && at(&p, 100.0, 10.0)[3] > 200 && at(&p, 100.0, 90.0)[3] > 200);
        // all of it lies on the circle
        let whole = sheet(vec![c(None)]).rgba(1.0).unwrap();
        assert!(p.data.as_chunks::<4>().0.iter().zip(whole.data.as_chunks::<4>().0.iter()).all(|(a, b)| a[3] < 40 || b[3] > 0));
    }
}
