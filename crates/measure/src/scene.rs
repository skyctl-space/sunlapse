//! The disc in the picture as the globe that it is: from pixels to places on it, and back.
//!
//! Places in the picture are given to everything else in units of the disc: from its middle, its radius is 1, x to the right and y down, as
//! in the picture. So they stay right when the picture is cut in another way or resized.
//!
//! The geometry is that of W. T. Thompson, "Coordinate systems for solar image data", A&A 449, 791 (2006), sections 3 and 4. It minds that
//! the observer is not infinitely far away: at the edge one sees 0.27 degrees less than half of the globe.

use crate::sky::{Body, Sky};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A place in the picture, in units of the disc.
pub type At = [f64; 2];

/// The disc in the picture, in pixels. It can lie partly outside.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Disc {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// How the sky lies in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct North {
    /// Where celestial north is: degrees from up, clockwise.
    pub angle: f64,
    /// In the sky, east is to the left when north is up. In a mirrored picture it is to the right.
    pub mirrored: bool,
}

impl North {
    /// From the direction of the north end of the axis instead, as in the pictures of most observatories of the Sun.
    pub fn of_axis(angle: f64, mirrored: bool, sky: &Sky) -> North {
        North { angle: angle + if mirrored { -sky.p } else { sky.p }, mirrored }
    }

    /// The same in a picture that is turned by some degrees clockwise.
    pub fn turned(self, by: f64) -> North {
        North { angle: (self.angle + by).rem_euclid(360.0), ..self }
    }

    /// The directions to north and to west in the picture.
    pub(crate) fn directions(&self) -> (At, At) {
        let (s, c) = self.angle.to_radians().sin_cos();
        ([s, -c], if self.mirrored { [-c, -s] } else { [c, s] })
    }
}

/// Why something cannot be measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    OffDisc,
    NearEdge,
    OnDisc,
    NoSize,
    Crossed,
    NoTime,
    NoNorth,
    Hidden,
    NoNumber,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Refusal::OffDisc => "a point is not on the disc",
            Refusal::NearEdge => "a point is too near the edge of the disc: there it cannot be told how far things are from each other",
            Refusal::OnDisc => "this point is on the disc: heights are measured outside of it",
            Refusal::NoSize => "there are too few points, or they are all at the same place",
            Refusal::Crossed => "the outline crosses itself",
            Refusal::NoTime => "for this the time of the picture must be known",
            Refusal::NoNorth => "for this it must be known where north is in the picture",
            Refusal::Hidden => "this place is on the far side",
            Refusal::NoNumber => "a number is missing",
        })
    }
}

impl std::error::Error for Refusal {}

/// A direction from the middle of the globe, of length 1: to the right, down, and to the observer.
pub(crate) type Spot = [f64; 3];

/// Farther than this from the middle of the disc, in degrees on the globe, nothing is corrected. Here everything looks six times narrower.
pub const NEAR_EDGE: f64 = 80.0;

/// A picture: what is in it, where, and as far as they are known when it was taken and where north is.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub body: Body,
    pub disc: Disc,
    pub sky: Option<Sky>,
    pub north: Option<North>,
    /// The radius of the disc in the pixels that were recorded. A picture of another size knows nothing better, so errors, and with them the
    /// digits of a value, come from these.
    pub recorded: f64,
}

impl Scene {
    pub fn new(body: Body, disc: Disc) -> Scene {
        Scene { body, disc, sky: None, north: None, recorded: disc.r }
    }

    pub fn at(mut self, time: crate::Time) -> Scene {
        self.sky = Some(self.body.sky(time));
        self
    }

    pub fn north(mut self, north: North) -> Scene {
        self.north = Some(north);
        self
    }

    /// The same for a part of the picture that begins at `left` and `top`, and is then resized.
    pub fn cut(mut self, left: f64, top: f64, times: f64) -> Scene {
        let d = self.disc;
        self.disc = Disc { x: (d.x - left) * times, y: (d.y - top) * times, r: d.r * times };
        self
    }

    pub fn is_sound(&self) -> bool {
        self.disc.x.is_finite() && self.disc.y.is_finite() && self.disc.r.is_finite() && self.disc.r > 1.0
    }

    pub fn to_disc(&self, x: f64, y: f64) -> At {
        [(x - self.disc.x) / self.disc.r, (y - self.disc.y) / self.disc.r]
    }

    pub fn to_picture(&self, at: At) -> [f64; 2] {
        [self.disc.x + at[0] * self.disc.r, self.disc.y + at[1] * self.disc.r]
    }

    /// Straight across the line of sight, at the distance of the middle.
    pub fn km_per_pixel(&self) -> f64 {
        self.body.radius_km() / self.disc.r
    }

    pub fn arcseconds_per_pixel(&self) -> Option<f64> {
        self.sky.map(|s| s.radius / self.disc.r)
    }

    /// The radius of the disc as an angle, in radians; its mean when the time is not known.
    fn wide(&self) -> f64 {
        let mean = match self.body {
            Body::Sun => 959.63,
            Body::Moon => 932.0,
        };
        (self.sky.map_or(mean, |s| s.radius) / 3600.0).to_radians()
    }

    /// How far a place on the globe is from the middle of the disc, as an angle, for a distance from it in the picture (Thompson 2006, section 4.1).
    pub(crate) fn lift_angle(&self, r: f64) -> f64 {
        let wide = self.wide();
        let seen = wide * r;
        (seen.sin() / wide.sin()).clamp(-1.0, 1.0).asin() - seen
    }

    /// The place on the globe under a point.
    pub(crate) fn lift(&self, at: At) -> Result<Spot, Refusal> {
        let r = at[0].hypot(at[1]);
        if !r.is_finite() {
            return Err(Refusal::NoNumber);
        }
        if r > 1.0 {
            return Err(Refusal::OffDisc);
        }
        let a = self.lift_angle(r);
        let k = if r > 0.0 { a.sin() / r } else { 0.0 };
        Ok([at[0] * k, at[1] * k, a.cos()])
    }

    /// The same where it can be used for a corrected value.
    pub(crate) fn lift_well(&self, at: At) -> Result<Spot, Refusal> {
        let s = self.lift(at)?;
        if s[2] < NEAR_EDGE.to_radians().cos() {
            return Err(Refusal::NearEdge);
        }
        Ok(s)
    }

    /// Where a place on the globe is seen. `None` when it is on the far side.
    pub(crate) fn drop(&self, s: Spot) -> Option<At> {
        let wide = self.wide();
        let far = 1.0 / wide.sin();
        if s[2] * far <= 1.0 {
            return None;
        }
        let side = s[0].hypot(s[1]);
        let k = if side > 0.0 { side.atan2(far - s[2]) / wide / side } else { 0.0 };
        Some([s[0] * k, s[1] * k])
    }

    /// The directions to the north and west ends of the globe, and the latitude in the middle.
    fn axis(&self) -> Result<(At, At, Sky), Refusal> {
        let sky = self.sky.ok_or(Refusal::NoTime)?;
        let (n, w) = self.north.ok_or(Refusal::NoNorth)?.directions();
        // the axis points p degrees to the east of north
        let (s, c) = sky.p.to_radians().sin_cos();
        Ok(([c * n[0] - s * w[0], c * n[1] - s * w[1]], [c * w[0] + s * n[0], c * w[1] + s * n[1]], sky))
    }

    /// The latitude, and the longitude counted from the middle of the disc, in degrees (Thompson 2006, equations 11 and 12). Longitudes
    /// grow to the west of the sky, on the Sun and on the Moon.
    pub(crate) fn globe(&self, s: Spot) -> Result<(f64, f64), Refusal> {
        let (n, w, sky) = self.axis()?;
        let (x, y, z) = (s[0] * w[0] + s[1] * w[1], s[0] * n[0] + s[1] * n[1], s[2]);
        let (sb, cb) = sky.b0.to_radians().sin_cos();
        let lat = (y * cb + z * sb).clamp(-1.0, 1.0).asin();
        Ok((lat.to_degrees(), x.atan2(z * cb - y * sb).to_degrees()))
    }

    pub(crate) fn on_globe(&self, lat: f64, lon: f64) -> Result<Spot, Refusal> {
        let (n, w, sky) = self.axis()?;
        let ((sb, cb), (sa, ca), (so, co)) = (sky.b0.to_radians().sin_cos(), lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
        // Thompson 2006, equation 10
        let (x, y, z) = (ca * so, sa * cb - ca * co * sb, sa * sb + ca * co * cb);
        Ok([x * w[0] + y * n[0], x * w[1] + y * n[1], z])
    }

    /// Where a place on the Sun or the Moon is in the picture. The longitude is that of Carrington, or the selenographic one.
    pub fn find(&self, lat: f64, lon: f64) -> Result<At, Refusal> {
        let l0 = self.sky.ok_or(Refusal::NoTime)?.l0;
        self.drop(self.on_globe(lat, lon - l0)?).ok_or(Refusal::Hidden)
    }

    /// Where what is at a place now will be at another time. The Sun turns, faster at its equator than near its poles, as Snodgrass measured
    /// it for magnetic fields (ApJ 270, 288, 1983): 2.902 - 0.464 sin² B - 0.328 sin⁴ B millionths of a radian in a second. The Moon moves by
    /// its libration only.
    pub fn follow(&self, at: At, time: crate::Time) -> Result<At, Refusal> {
        let (lat, lon) = self.globe(self.lift_well(at)?)?;
        let now = self.sky.ok_or(Refusal::NoTime)?;
        let then = self.at(time);
        let away = match self.body {
            Body::Moon => 0.0,
            Body::Sun => {
                let s = lat.to_radians().sin().powi(2);
                let rate = ((2.902 - 0.464 * s - 0.328 * s * s) * 1e-6 * 86400.0).to_degrees();
                (rate - 14.1844) * (time.0 - now.time.0) / 86400.0
            }
        };
        then.find(lat, now.l0 + lon + away)
    }

    /// A map for seeing a place from straight above, as if one flew over it: for each pixel of a square picture of `n` x `n`, where it is in this
    /// picture, in pixels. The square is `km` wide. The globe is turned the shortest way, so what was up stays about up. `None` is where nothing
    /// was seen, or nearly nothing.
    pub fn above(&self, at: At, km: f64, n: usize) -> Result<Vec<Option<[f64; 2]>>, Refusal> {
        let to = self.lift_well(at)?;
        let step = km / self.body.radius_km() / n as f64;
        if !(step.is_finite() && step > 0.0) {
            return Err(Refusal::NoNumber);
        }
        let mid = (n as f64 - 1.0) / 2.0;
        let one = |i: usize| {
            let (a, b) = (((i % n) as f64 - mid) * step, ((i / n) as f64 - mid) * step);
            let z = 1.0 - a * a - b * b;
            if z <= 0.0 {
                return None;
            }
            let s = tilt([a, b, z.sqrt()], to);
            if s[2] < NEAR_EDGE.to_radians().cos() {
                return None;
            }
            self.drop(s).map(|p| self.to_picture(p))
        };
        Ok((0..n * n).map(one).collect())
    }
}

/// Turns the globe the shortest way so that its front comes to `to` (Rodrigues' formula with the axis in the plane of the picture).
fn tilt(v: Spot, to: Spot) -> Spot {
    let [x, y, c] = to;
    // the axis times the sine is (-y, x, 0)
    let dot = -y * v[0] + x * v[1];
    let k = dot / (1.0 + c);
    [v[0] * c + x * v[2] - y * k, v[1] * c + y * v[2] + x * k, v[2] * c - y * v[1] - x * v[0]]
}

pub(crate) fn dot(a: Spot, b: Spot) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The angle between two places on the globe, in radians.
pub(crate) fn between(a: Spot, b: Spot) -> f64 {
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    dot(c, c).sqrt().atan2(dot(a, b))
}

/// The place at part `t` of the shortest way from one to another.
pub(crate) fn along(a: Spot, b: Spot, t: f64) -> Spot {
    let all = between(a, b);
    if all < 1e-9 {
        return a;
    }
    let (u, v) = (((1.0 - t) * all).sin() / all.sin(), (t * all).sin() / all.sin());
    [u * a[0] + v * b[0], u * a[1] + v * b[1], u * a[2] + v * b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Time;

    const DISC: Disc = Disc { x: 500.0, y: 480.0, r: 400.0 };

    #[test]
    fn places_go_to_the_picture_and_back() {
        for (angle, mirrored) in [(0.0, false), (37.0, false), (-101.0, true)] {
            for body in [Body::Sun, Body::Moon] {
                let s = Scene::new(body, DISC).at(Time::utc(2026, 9, 7, 3, 0, 0.0)).north(North { angle, mirrored });
                for (x, y) in [(0.0, 0.0), (0.3, -0.5), (-0.7, 0.1), (0.05, 0.9), (0.6, 0.7)] {
                    let spot = s.lift([x, y]).unwrap();
                    assert!((dot(spot, spot) - 1.0).abs() < 1e-12);
                    let (lat, lon) = s.globe(spot).unwrap();
                    let back = s.find(lat, lon + s.sky.unwrap().l0).unwrap();
                    assert!((back[0] - x).hypot(back[1] - y) < 1e-9, "{x} {y}: {back:?}");
                }
            }
        }
    }

    #[test]
    fn north_east_and_the_axis_are_where_they_should_be() {
        let t = Time::utc(2026, 9, 7, 3, 0, 0.0);
        let sun = Scene::new(Body::Sun, DISC).at(t).north(North { angle: 0.0, mirrored: false });
        let sky = sun.sky.unwrap();
        // B0 is 7.2 degrees: the north pole is on the near side, P degrees to the left (east) of up
        assert!((sky.b0 - 7.2).abs() < 0.1 && sky.p > 20.0);
        let pole = sun.find(90.0, 0.0).unwrap();
        assert!((pole[0].atan2(-pole[1]).to_degrees() + sky.p).abs() < 1e-6 && pole[1] < -0.9);
        assert_eq!(sun.find(-90.0, 0.0), Err(Refusal::Hidden));
        // the middle has the latitude B0, and the west side of the sky the larger longitudes
        let (lat, lon) = sun.globe([0.0, 0.0, 1.0]).unwrap();
        assert!((lat - sky.b0).abs() < 1e-9 && lon.abs() < 1e-9);
        assert!(sun.globe(sun.lift([0.5, 0.0]).unwrap()).unwrap().1 > 20.0);
        let mirrored = sun.north(North { angle: 0.0, mirrored: true });
        assert!(mirrored.globe(sun.lift([0.5, 0.0]).unwrap()).unwrap().1 < -20.0);
        for mirrored in [false, true] {
            let s = sun.north(North::of_axis(25.0, mirrored, &sky));
            let p = s.find(90.0, 0.0).unwrap();
            assert!((p[0].atan2(-p[1]).to_degrees() - 25.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_little_less_than_half_of_the_globe_is_seen() {
        let s = Scene::new(Body::Sun, DISC);
        let edge = s.lift([1.0, 0.0]).unwrap()[2].acos().to_degrees();
        assert!((edge - (90.0 - 959.63 / 3600.0)).abs() < 1e-3, "{edge}");
        assert_eq!((s.lift([1.001, 0.0]), s.lift_well([0.99, 0.0])), (Err(Refusal::OffDisc), Err(Refusal::NearEdge)));
        assert_eq!(s.lift([f64::NAN, 0.0]), Err(Refusal::NoNumber));
    }

    #[test]
    fn a_place_moves_with_the_sun() {
        let t = Time::utc(2026, 6, 6, 0, 0, 0.0);
        let s = Scene::new(Body::Sun, DISC).at(t).north(North::default());
        // seen from the Earth, the equator turns by 13.4 degrees in a day: 2.902 millionths of a radian in a second less the way of the Earth
        let a = s.find(0.0, s.sky.unwrap().l0).unwrap();
        let b = s.follow(a, Time(t.0 + 86400.0)).unwrap();
        let d = between(s.lift(a).unwrap(), s.lift(b).unwrap()).to_degrees();
        assert!((d - (14.366 - 0.957)).abs() < 0.02, "{d}");
        assert_eq!(s.follow(a, Time(t.0 + 10.0 * 86400.0)), Err(Refusal::Hidden));
        assert_eq!(Scene::new(Body::Sun, DISC).follow(a, t), Err(Refusal::NoTime));
    }

    #[test]
    fn a_round_spot_is_round_from_above() {
        let s = Scene::new(Body::Sun, DISC);
        let at = [0.55, -0.6];
        let mid = s.lift(at).unwrap();
        let n = 61;
        let map = s.above(at, 200_000.0, n).unwrap();
        let px = 200_000.0 / 695_700.0 / n as f64;
        for (i, p) in map.iter().enumerate() {
            let p = p.unwrap();
            let there = s.lift(s.to_disc(p[0], p[1])).unwrap();
            let far = ((i % n) as f64 - 30.0).hypot((i / n) as f64 - 30.0) * px;
            assert!((between(mid, there).sin() - far).abs() < 1e-9);
        }
        let p = map[30 * n + 30].unwrap();
        let q = s.to_picture(at);
        assert!((p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6);
        // what lies towards the middle of the disc stays on that side
        assert!(map[30 * n].unwrap()[0] < q[0] && map[60 * n + 30].unwrap()[1] > q[1]);
        // close to the edge there is a part that was not seen
        assert!(s.above([0.0, 0.97], 400_000.0, n).unwrap().iter().any(|p| p.is_none()));
    }
}
