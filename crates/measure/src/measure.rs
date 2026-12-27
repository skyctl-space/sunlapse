//! What can be measured.

use crate::scene::{along, between, At, Refusal, Scene, Spot};
use crate::sky::{half, Body, EARTH_KM};
use crate::time::Time;
use crate::Words;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Something to be measured, with its places in units of the disc.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum What {
    /// Straight in the picture, as if everything was as far away as the middle of the disc.
    Straight { from: At, to: At },
    /// Along the surface, the shortest way.
    Surface { from: At, to: At },
    /// How far a point is above the edge.
    Height { top: At },
    /// Along the surface through several points, such as a filament.
    Path { points: Vec<At> },
    /// What an outline has in it.
    Area { points: Vec<At> },
    /// The same for an ellipse: its middle, its half axes, and how it is turned: degrees clockwise.
    Ellipse { middle: At, half: [f64; 2], turn: f64 },
    /// The coordinates of a place.
    Place { at: At },
}

/// What came out. The errors are what a pixel makes: how much the value changes when the points are one pixel off. They say nothing about an
/// edge of the disc that was found wrongly, or about things that are high above the surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Value {
    Length {
        km: f64,
        error: f64,
    },
    Height {
        km: f64,
        error: f64,
    },
    Area {
        /// As it looks, and as it is.
        seen_km2: f64,
        km2: f64,
        error: f64,
        /// In millionths of half the surface of the globe, as sunspots are given.
        millionths: f64,
        /// How many discs of the Earth would cover it.
        earths: f64,
    },
    Place {
        lat: f64,
        /// Counted from the middle of the disc, west positive. On the Moon it is the selenographic longitude, east on the Moon positive.
        lon: f64,
        /// Counted by Carrington, only for the Sun.
        carrington: Option<f64>,
        /// The angle on the globe between it and the middle of the disc.
        from_middle: f64,
        /// In degrees on the globe.
        error: f64,
    },
}

impl What {
    /// Whether it lies on the globe and turns with it, and not above the edge or straight across the picture.
    pub fn is_on_surface(&self) -> bool {
        !matches!(self, What::Straight { .. } | What::Height { .. })
    }

    fn each(&self, f: &dyn Fn(At) -> Result<At, Refusal>) -> Result<What, Refusal> {
        let all = |points: &[At]| points.iter().map(|p| f(*p)).collect::<Result<Vec<At>, Refusal>>();
        Ok(match self {
            What::Straight { from, to } => What::Straight { from: f(*from)?, to: f(*to)? },
            What::Surface { from, to } => What::Surface { from: f(*from)?, to: f(*to)? },
            What::Height { top } => What::Height { top: f(*top)? },
            What::Path { points } => What::Path { points: all(points)? },
            What::Area { points } => What::Area { points: all(points)? },
            What::Ellipse { middle, half, turn } => What::Area { points: all(&ellipse(*middle, *half, *turn)?)? },
            What::Place { at } => What::Place { at: f(*at)? },
        })
    }

    /// The same in a picture that is turned by some degrees clockwise.
    pub fn turned(&self, by: f64) -> What {
        match self {
            What::Ellipse { middle, half, turn } => What::Ellipse { middle: turned(*middle, by), half: *half, turn: turn + by },
            w => w.each(&|p| Ok(turned(p, by))).unwrap_or_else(|_| w.clone()),
        }
    }

    /// Where it is at another time, when it turns with the globe (see `Scene::follow`). An ellipse becomes an outline.
    pub fn follow(&self, scene: &Scene, time: Time) -> Result<What, Refusal> {
        self.each(&|p| scene.follow(p, time))
    }
}

/// A place in a picture that is turned by some degrees clockwise.
pub(crate) fn turned(p: At, by: f64) -> At {
    let (s, c) = by.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

/// The outline of an ellipse has as many corners.
const CORNERS: usize = 180;

impl Scene {
    pub fn measure(&self, what: &What) -> Result<Value, Refusal> {
        if !self.is_sound() {
            return Err(Refusal::NoNumber);
        }
        let km = self.body.radius_km();
        let length = |f: &dyn Fn(&[At]) -> Result<f64, Refusal>, points: &[At]| {
            let v = f(points)?;
            if v <= 0.0 {
                return Err(Refusal::NoSize);
            }
            Ok((v * km, self.error(f, points) * km))
        };
        Ok(match what {
            What::Straight { from, to } => {
                let (km, error) = length(&|p| finite((p[0][0] - p[1][0]).hypot(p[0][1] - p[1][1])), &[*from, *to])?;
                Value::Length { km, error }
            }
            What::Surface { from, to } => {
                let (km, error) = length(&|p| self.way(p), &[*from, *to])?;
                Value::Length { km, error }
            }
            What::Path { points } => {
                let (km, error) = length(&|p| self.way(p), points)?;
                Value::Length { km, error }
            }
            What::Height { top } => {
                let h = finite(top[0].hypot(top[1]) - 1.0)?;
                if h <= 0.0 {
                    return Err(Refusal::OnDisc);
                }
                Value::Height { km: h * km, error: km / self.recorded }
            }
            What::Area { points } => {
                let seen = area(points, &|_| 0.5)?;
                if crossed(points) {
                    return Err(Refusal::Crossed);
                }
                let mut on_globe = vec![];
                for p in points {
                    on_globe.push(self.lift_well(*p)?);
                }
                let real = |p: &[At]| area(p, &|r| self.under(r));
                let v = real(points)?;
                // the outline drawn one pixel farther in
                let all = points.len() as f64;
                let mid = points.iter().fold([0.0; 2], |m, p| [m[0] + p[0] / all, m[1] + p[1] / all]);
                let less = |p: &At| {
                    let far = (p[0] - mid[0]).hypot(p[1] - mid[1]);
                    let k = (1.0 - 1.0 / self.recorded / far.max(1e-12)).max(0.0);
                    [mid[0] + (p[0] - mid[0]) * k, mid[1] + (p[1] - mid[1]) * k]
                };
                let less: Vec<At> = points.iter().map(less).collect();
                let km2 = v * km * km;
                Value::Area {
                    seen_km2: seen * km * km,
                    km2,
                    error: (v - real(&less).unwrap_or(0.0)).abs() * km * km,
                    millionths: v / (2.0 * PI) * 1e6,
                    earths: km2 / (PI * EARTH_KM * EARTH_KM),
                }
            }
            What::Ellipse { middle, half, turn } => return self.measure(&What::Area { points: ellipse(*middle, *half, *turn)? }),
            What::Place { at } => {
                let s = self.lift_well(*at)?;
                let (lat, lon) = self.globe(s)?;
                let l0 = self.sky.ok_or(Refusal::NoTime)?.l0;
                let (lon, carrington) = match self.body {
                    Body::Sun => (lon, Some((lon + l0).rem_euclid(360.0))),
                    Body::Moon => (half(lon + l0), None),
                };
                // a pixel towards the edge is more degrees than one across
                let error = (1.0 / self.recorded / s[2]).to_degrees();
                Value::Place { lat, lon, carrington, from_middle: s[2].clamp(-1.0, 1.0).acos().to_degrees(), error }
            }
        })
    }

    /// The length of the way through the points, in radii of the globe.
    fn way(&self, points: &[At]) -> Result<f64, Refusal> {
        if points.len() < 2 {
            return Err(Refusal::NoSize);
        }
        let on = points.iter().map(|p| self.lift_well(*p)).collect::<Result<Vec<Spot>, Refusal>>()?;
        Ok(on.windows(2).map(|p| between(p[0], p[1])).sum())
    }

    /// How much a value changes when each point is one pixel off, each in its own direction.
    fn error(&self, f: &dyn Fn(&[At]) -> Result<f64, Refusal>, points: &[At]) -> f64 {
        let Ok(v) = f(points) else { return 0.0 };
        let mut p = points.to_vec();
        let mut sum = 0.0;
        for i in 0..p.len() {
            for k in 0..2 {
                let keep = p[i][k];
                // half a pixel to both sides, or a whole one to the side that can be measured
                let mut to = |by: f64| {
                    p[i][k] = keep + by / self.recorded;
                    f(&p)
                };
                let change = match (to(0.5), to(-0.5)) {
                    (Ok(a), Ok(b)) => a - b,
                    (Ok(a), _) | (_, Ok(a)) => 2.0 * (a - v),
                    _ => 0.0,
                };
                p[i][k] = keep;
                sum += change * change;
            }
        }
        sum.sqrt()
    }

    /// (1 - cos a) / r², where a is how far a place is from the middle on the globe and r how far in the picture.
    fn under(&self, r: f64) -> f64 {
        let r = r.max(1e-6);
        2.0 * ((self.lift_angle(r) / 2.0).sin() / r).powi(2)
    }
}

fn finite(v: f64) -> Result<f64, Refusal> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(Refusal::NoNumber)
    }
}

/// The area within an outline that is drawn with straight lines, by going around it once (Green's theorem).
///
/// Between two directions from the middle of the disc, dφ apart, the picture has r²/2 dφ up to the distance r, and the globe has (1 - cos a) dφ.
/// `under` is what is before r² dφ = x dy - y dx.
fn area(points: &[At], under: &dyn Fn(f64) -> f64) -> Result<f64, Refusal> {
    if points.len() < 3 {
        return Err(Refusal::NoSize);
    }
    // Gauss's rule with 3 places on each piece
    const RULE: [(f64, f64); 3] = [(0.1127016653792583, 5.0 / 18.0), (0.5, 8.0 / 18.0), (0.8872983346207417, 5.0 / 18.0)];
    let mut sum = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let cross = a[0] * dy - a[1] * dx;
        let pieces = finite(dx.hypot(dy) * 50.0)?.ceil().clamp(1.0, 1000.0);
        for k in 0..pieces as usize {
            for (t, weight) in RULE {
                let t = (k as f64 + t) / pieces;
                sum += weight / pieces * cross * under((a[0] + t * dx).hypot(a[1] + t * dy));
            }
        }
    }
    match finite(sum)?.abs() {
        v if v > 1e-12 => Ok(v),
        _ => Err(Refusal::NoSize),
    }
}

/// Whether two sides of an outline cross.
fn crossed(p: &[At]) -> bool {
    let n = p.len();
    let side = |a: At, b: At, c: At| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let cut = |i: usize, j: usize| {
        let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
        side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
    };
    (0..n).any(|i| (i + 2..n).any(|j| (j + 1) % n != i && cut(i, j)))
}

pub(crate) fn ellipse(middle: At, axes: [f64; 2], turn: f64) -> Result<Vec<At>, Refusal> {
    if !(axes[0] > 0.0 && axes[1] > 0.0) {
        return Err(Refusal::NoSize);
    }
    let step = 2.0 * PI / CORNERS as f64;
    // the corners lie a little outside, so that the area is right
    let grow = (step / step.sin()).sqrt();
    let (s, c) = turn.to_radians().sin_cos();
    let one = |i: usize| {
        let (y, x) = (i as f64 * step).sin_cos();
        let (x, y) = (x * axes[0] * grow, y * axes[1] * grow);
        [middle[0] + x * c - y * s, middle[1] + x * s + y * c]
    };
    Ok((0..CORNERS).map(one).collect())
}

/// Points along the shortest way on the globe, near enough to each other to look round.
pub(crate) fn arc(a: Spot, b: Spot) -> Vec<Spot> {
    let n = (between(a, b).to_degrees() / 2.0).ceil().max(1.0) as usize;
    (0..=n).map(|i| along(a, b, i as f64 / n as f64)).collect()
}

/// A number as it is written: in groups of three, with narrow spaces.
fn grouped(v: f64) -> String {
    let s = format!("{:.0}", v.abs());
    let mut o = if v <= -0.5 { "\u{2212}".to_string() } else { String::new() };
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('\u{202f}');
        }
        o.push(c);
    }
    o
}

/// Rounded to the first digit of its error: 41 837 with an error of 800 is 41 800.
fn rounded(v: f64, error: f64, words: &Words) -> String {
    if v < 10.0 && error < 1.0 {
        return if error < 0.1 { format!("{v:.2}") } else { format!("{v:.1}") }.replace('.', &words.point);
    }
    let digit = 10f64.powf(error.max(1.0).log10().floor());
    grouped((v / digit).round() * digit)
}

/// A length, for labels.
pub fn km(v: f64, error: f64, words: &Words) -> String {
    format!("{}\u{a0}km", rounded(v, error, words))
}

fn degrees(v: f64, words: &Words) -> String {
    format!("{:.1}°", v.abs()).replace('.', &words.point)
}

impl Value {
    /// What stands beside it in the picture: one or two lines.
    pub fn label(&self, body: Body, words: &Words) -> Vec<String> {
        let put = |form: &str, v: f64, error: f64| form.replace("{}", &rounded(v, error, words));
        match self {
            Value::Length { km: v, error } | Value::Height { km: v, error } => vec![km(*v, *error, words)],
            Value::Area { km2, error, .. } if body == Body::Moon => vec![put("{}\u{a0}km²", *km2, *error)],
            Value::Area { km2, error, millionths, earths, .. } => {
                let part = error / km2;
                vec![put(&words.millionths, *millionths, millionths * part), put(&words.earths, *earths, earths * part)]
            }
            Value::Place { lat, lon, carrington, .. } => {
                // longitudes grow to the west of the sky: that is west on the Sun, and east on the Moon
                let [north, east, south, west] = &words.sides;
                let ns = if *lat < 0.0 { south } else { north };
                let ew = if (*lon < 0.0) == (body == Body::Sun) { east } else { west };
                let mut o = vec![format!("{ns}\u{a0}{}  {ew}\u{a0}{}", degrees(*lat, words), degrees(*lon, words))];
                o.extend(carrington.map(|l| format!("L\u{a0}{}", degrees(l, words))));
                o
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Disc, North, Time};

    const R: f64 = 695_700.0;

    fn sun() -> Scene {
        Scene::new(Body::Sun, Disc { x: 1200.0, y: 1300.0, r: 1200.0 }).at(Time::utc(2026, 12, 18, 15, 38, 4.0)).north(North::default())
    }

    /// Where places on the globe are seen: `away` degrees from a middle that is `from` degrees from the middle of the disc, in the direction `turn`.
    fn ring(s: &Scene, from: f64, turn: f64, away: f64, n: usize) -> Vec<At> {
        let (sf, cf) = from.to_radians().sin_cos();
        let (st, ct) = turn.to_radians().sin_cos();
        let (sa, ca) = away.to_radians().sin_cos();
        let one = |i: usize| {
            let (sp, cp) = (2.0 * PI * i as f64 / n as f64).sin_cos();
            let (x, y, z) = (sa * cp, sa * sp, ca);
            let (x, z) = (x * cf + z * sf, z * cf - x * sf);
            s.drop([x * ct - y * st, x * st + y * ct, z]).unwrap()
        };
        (0..n).map(one).collect()
    }

    fn km_of(v: Value) -> f64 {
        match v {
            Value::Length { km, .. } | Value::Height { km, .. } => km,
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn a_value_reads_the_same_at_every_size() {
        let (s, english) = (sun(), Words::default());
        for what in [What::Height { top: [-0.8, -0.8] }, What::Surface { from: [0.1, 0.1], to: [0.3, 0.2] }, What::Place { at: [0.2, 0.3] }] {
            let v = s.measure(&what).unwrap();
            for times in [0.2, 0.5, 7.0] {
                assert_eq!(
                    s.cut(300.0, 200.0, times).measure(&what).unwrap().label(Body::Sun, &english),
                    v.label(Body::Sun, &english),
                    "{what:?} {times}"
                );
            }
        }
    }

    #[test]
    fn lengths_are_those_of_the_globe() {
        let s = sun();
        for (from, turn) in [(0.0, 0.0), (30.0, 100.0), (60.0, 250.0), (69.0, 20.0)] {
            // two points on opposite sides of a ring are 2 x 10 degrees from each other
            let p = ring(&s, from, turn, 10.0, 8);
            for i in 0..4 {
                let v = km_of(s.measure(&What::Surface { from: p[i], to: p[i + 4] }).unwrap());
                assert!((v / (20f64.to_radians() * R) - 1.0).abs() < 1e-9, "{from}: {v}");
            }
            let mid = ring(&s, from, turn, 0.0, 1)[0];
            let v = km_of(s.measure(&What::Path { points: vec![p[0], mid, p[2]] }).unwrap());
            assert!((v / (20f64.to_radians() * R) - 1.0).abs() < 1e-9);
        }
        let v = km_of(s.measure(&What::Straight { from: [-1.0, 0.0], to: [1.0, 0.0] }).unwrap());
        assert_eq!(v, 2.0 * R);
    }

    #[test]
    fn the_error_is_that_of_a_pixel() {
        let s = sun();
        // both ends one pixel off, each in its own direction
        let Value::Length { error, .. } = s.measure(&What::Straight { from: [0.0, 0.0], to: [0.5, 0.0] }).unwrap() else { panic!() };
        assert!((error / (2f64.sqrt() * R / 1200.0) - 1.0).abs() < 1e-3, "{error}");
        // near the edge it grows
        let of = |x: f64| match s.measure(&What::Surface { from: [x, 0.0], to: [x + 0.02, 0.0] }).unwrap() {
            Value::Length { error, .. } => error,
            _ => 0.0,
        };
        assert!(of(0.95) > 2.5 * of(0.0), "{} {}", of(0.95), of(0.0));
    }

    #[test]
    fn areas_are_those_of_the_globe() {
        let s = sun();
        for (from, away) in [(0.0, 5.0), (0.0, 60.0), (30.0, 1.0), (45.0, 12.0), (65.0, 5.0), (75.0, 2.0)] {
            let p = ring(&s, from, 77.0, away, 2000);
            let Value::Area { km2, seen_km2, millionths, earths, .. } = s.measure(&What::Area { points: p }).unwrap() else { panic!() };
            // a cap of the globe
            let cap = 2.0 * PI * (1.0 - away.to_radians().cos());
            assert!((km2 / (cap * R * R) - 1.0).abs() < 2e-5, "{from} {away}: {}", km2 / (cap * R * R));
            assert!((millionths / (cap / (2.0 * PI) * 1e6) - 1.0).abs() < 2e-5 && (earths * PI * EARTH_KM * EARTH_KM / km2 - 1.0).abs() < 1e-9);
            // what is in the middle is a little nearer than the edge and looks larger
            assert!(seen_km2 < km2 || from == 0.0);
        }
    }

    #[test]
    fn an_ellipse_is_an_area() {
        let s = sun();
        let of = |middle, half| match s.measure(&What::Ellipse { middle, half, turn: 30.0 }).unwrap() {
            Value::Area { seen_km2, km2, .. } => (seen_km2, km2),
            v => panic!("{v:?}"),
        };
        let (seen, real) = of([0.0, 0.0], [0.02, 0.01]);
        assert!((seen / (PI * 0.0002 * R * R) - 1.0).abs() < 1e-6 && (real / seen - 1.0).abs() < 0.01);
        // at 60 degrees from the middle everything is seen at half its size
        let x = ring(&s, 60.0, 0.0, 0.0, 1)[0];
        let (seen, real) = of(x, [0.01, 0.01]);
        assert!((real / seen - 2.0).abs() < 0.02, "{}", real / seen);
        assert_eq!(s.measure(&What::Ellipse { middle: [0.0, 0.0], half: [0.1, 0.0], turn: 0.0 }), Err(Refusal::NoSize));
    }

    #[test]
    fn heights_and_places() {
        let s = sun();
        assert!((km_of(s.measure(&What::Height { top: [0.0, -1.1] }).unwrap()) - 0.1 * R).abs() < 1e-6);
        let Value::Place { lat, lon, carrington, from_middle, .. } = s.measure(&What::Place { at: [0.0, 0.0] }).unwrap() else { panic!() };
        assert!((lat + 1.33).abs() < 0.01 && lon.abs() < 1e-9 && (carrington.unwrap() - 337.38).abs() < 0.01 && from_middle < 1e-6);
    }

    #[test]
    fn what_cannot_be_measured_is_refused() {
        let s = sun();
        let r = |w: What| s.measure(&w).unwrap_err();
        assert_eq!(r(What::Surface { from: [0.0, 0.0], to: [1.2, 0.0] }), Refusal::OffDisc);
        assert_eq!(r(What::Surface { from: [0.0, 0.0], to: [0.995, 0.0] }), Refusal::NearEdge);
        assert_eq!(r(What::Surface { from: [0.1, 0.0], to: [0.1, 0.0] }), Refusal::NoSize);
        assert_eq!(r(What::Path { points: vec![[0.0, 0.0]] }), Refusal::NoSize);
        assert_eq!(r(What::Height { top: [0.5, 0.5] }), Refusal::OnDisc);
        assert_eq!(r(What::Area { points: vec![[0.0, 0.0], [0.1, 0.1]] }), Refusal::NoSize);
        assert_eq!(r(What::Area { points: vec![[0.0, 0.0], [0.1, 0.1], [0.2, 0.2]] }), Refusal::NoSize);
        assert_eq!(r(What::Area { points: vec![[0.0, 0.0], [0.2, 0.2], [0.2, 0.0], [0.0, 0.1]] }), Refusal::Crossed);
        assert_eq!(r(What::Area { points: vec![[0.0, 0.0], [0.99, 0.0], [0.0, 0.2]] }), Refusal::NearEdge);
        assert_eq!(r(What::Straight { from: [0.0, f64::NAN], to: [0.1, 0.0] }), Refusal::NoNumber);
        let place = What::Place { at: [0.1, 0.0] };
        assert_eq!(Scene::new(Body::Sun, s.disc).measure(&place), Err(Refusal::NoTime));
        assert_eq!(Scene { north: None, ..s }.measure(&place), Err(Refusal::NoNorth));
        assert_eq!(Scene::new(Body::Sun, Disc { x: 0.0, y: 0.0, r: 0.0 }).measure(&place), Err(Refusal::NoNumber));
    }

    #[test]
    fn numbers_have_no_more_digits_than_they_deserve() {
        let t = |v, e| rounded(v, e, &Words::default()).replace('\u{202f}', " ");
        assert_eq!(
            (t(41837.0, 803.0), t(1_234_567.0, 12000.0), t(3.456, 0.2), t(0.123, 0.01), t(87.6, 2.0)),
            ("41 800".into(), "1 230 000".into(), "3.5".into(), "0.12".into(), "88".into())
        );
        let v = Value::Place { lat: -18.04, lon: -21.3, carrington: Some(316.1), from_middle: 0.0, error: 0.1 };
        assert_eq!(v.label(Body::Sun, &Words::default()), ["S\u{a0}18.0°  E\u{a0}21.3°", "L\u{a0}316.1°"]);
        let french = Words { sides: ["N", "E", "S", "O"].map(String::from), earths: "{} × la Terre".into(), point: ",".into(), ..Words::default() };
        let v = Value::Place { lat: 17.0, lon: 21.3, carrington: None, from_middle: 0.0, error: 0.1 };
        assert_eq!(v.label(Body::Sun, &french), ["N\u{a0}17,0°  O\u{a0}21,3°"]);
        // on the Moon east is where Mare Crisium is, and the longitudes grow there
        let v = Value::Place { lat: 17.0, lon: 59.0, carrington: None, from_middle: 0.0, error: 0.1 };
        assert_eq!(v.label(Body::Moon, &Words::default()), ["N\u{a0}17.0°  E\u{a0}59.0°"]);
    }

    #[test]
    fn it_can_be_saved() {
        let w = What::Ellipse { middle: [0.1, 0.2], half: [0.01, 0.02], turn: 30.0 };
        let t = serde_json::to_string(&w).unwrap();
        assert_eq!(t, r#"{"kind":"ellipse","middle":[0.1,0.2],"half":[0.01,0.02],"turn":30.0}"#);
        assert_eq!(serde_json::from_str::<What>(&t).unwrap(), w);
    }
}
