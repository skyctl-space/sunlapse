//! Where the Sun and the Moon are and how they are turned, as seen from the middle of the Earth.
//!
//! Every formula is from Jean Meeus, Astronomical Algorithms, 2nd edition (1998); the chapters are named where they are used.

use crate::moon;
use crate::time::Time;
use serde::{Deserialize, Serialize};

/// Kilometers in the astronomical unit (IAU 2012, resolution B2).
pub const AU_KM: f64 = 149_597_870.7;
/// The mean radius of the Earth (IUGG).
pub const EARTH_KM: f64 = 6371.0;
/// The mean distance from the Earth to the Moon.
pub const MOON_AWAY_KM: f64 = 384_400.0;

/// What is in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Body {
    #[default]
    Sun,
    Moon,
}

/// How the Sun or the Moon is seen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sky {
    pub body: Body,
    pub time: Time,
    pub distance_km: f64,
    /// The radius of the disc in arcseconds.
    pub radius: f64,
    /// The position angle of the north end of its axis: from north, eastward, in degrees.
    pub p: f64,
    /// The latitude and the longitude of the middle of the disc: B0 and L0 of the Sun, the libration of the Moon. Degrees.
    pub b0: f64,
    pub l0: f64,
    /// The number of the Sun's rotation, counted by Carrington; 0 for the Moon.
    pub rotation: u32,
    /// The latitude and longitude on the Earth from where it is seen straight overhead.
    pub below: (f64, f64),
}

impl Body {
    /// The radius in km: the nominal one of the Sun (IAU 2015, resolution B3), the mean one of the Moon (IAU 2015 working group).
    pub fn radius_km(self) -> f64 {
        match self {
            Body::Sun => 695_700.0,
            Body::Moon => 1737.4,
        }
    }

    pub fn sky(self, time: Time) -> Sky {
        let t = time.centuries();
        let sun = sun(t);
        let (nutation, tilt) = nutation(t);
        // chapter 12, with chapter 22 for the apparent sidereal time
        let day = time.julian() - 2_451_545.0;
        let sidereal = 280.46061837 + 360.98564736629 * day + 0.000387933 * t * t + nutation * cos(tilt);
        let below = |lon: f64, lat: f64| {
            let (ra, dec) = equator(lon, lat, tilt);
            (dec, half(ra - sidereal))
        };
        let radius = |km: f64| (self.radius_km() / km).asin().to_degrees() * 3600.0;
        match self {
            Body::Sun => {
                // chapter 29
                let seen = sun.lon - 0.00569;
                let k = 73.6667 + 1.3958333 * (time.julian() - 2_396_758.0) / 36525.0;
                let (i, along) = (7.25, seen - k);
                let x = (-cos(seen + nutation) * tan(tilt)).atan().to_degrees();
                let y = (-cos(along) * tan(i)).atan().to_degrees();
                let eta = (-sin(along) * cos(i)).atan2(-cos(along)).to_degrees();
                // Meeus turns the Sun by 360 / 25.38 degrees a day. The IAU now has 14.1844 (Archinal and others 2018), which makes 0.04 degrees
                // since 1992. The start is where it fits JPL Horizons best from 2000 to 2030.
                let l0 = (eta - 23.007 - day * 14.1844).rem_euclid(360.0);
                // a rotation begins when L0 is 360 degrees and ends when it is 0
                let turns = (time.julian() - 2_398_140.227) / 27.2752316;
                let rotation = (turns - (360.0 - l0) / 360.0).round().max(0.0) as u32;
                let km = sun.au * AU_KM;
                let b0 = (sin(along) * sin(i)).asin().to_degrees();
                Sky { body: self, time, distance_km: km, radius: radius(km), p: x + y, b0, l0, rotation, below: below(seen + nutation, 0.0) }
            }
            Body::Moon => {
                let m = moon::place(t);
                let (ra, _) = equator(m.lon + nutation, m.lat, tilt);
                let l = moon::libration(t, &m, nutation, tilt, ra);
                let below = below(m.lon + nutation, m.lat);
                Sky { body: self, time, distance_km: m.km, radius: radius(m.km), p: l.p, b0: l.lat, l0: l.lon, rotation: 0, below }
            }
        }
    }
}

struct Sun {
    /// The true longitude, for the equinox of the date.
    lon: f64,
    au: f64,
}

/// Chapter 25, the low accuracy: 0.01 degrees.
fn sun(t: f64) -> Sun {
    let mean = 280.46646 + 36000.76983 * t + 0.0003032 * t * t;
    let m = 357.52911 + 35999.05029 * t - 0.0001537 * t * t;
    let e = 0.016708634 - 0.000042037 * t - 0.0000001267 * t * t;
    let c = (1.914602 - 0.004817 * t - 0.000014 * t * t) * sin(m) + (0.019993 - 0.000101 * t) * sin(2.0 * m) + 0.000289 * sin(3.0 * m);
    Sun { lon: mean + c, au: 1.000001018 * (1.0 - e * e) / (1.0 + e * cos(m + c)) }
}

/// Chapter 22, with the largest terms: the nutation in longitude and the tilt of the Earth's axis, in degrees.
pub(crate) fn nutation(t: f64) -> (f64, f64) {
    let node = 125.04452 - 1934.136261 * t;
    let (sun, moon) = (280.4665 + 36000.7698 * t, 218.3165 + 481267.8813 * t);
    let lon = -17.20 * sin(node) - 1.32 * sin(2.0 * sun) - 0.23 * sin(2.0 * moon) + 0.21 * sin(2.0 * node);
    let tilt = 9.20 * cos(node) + 0.57 * cos(2.0 * sun) + 0.10 * cos(2.0 * moon) - 0.09 * cos(2.0 * node);
    (lon / 3600.0, 23.4392911 - 0.0130042 * t - 1.64e-7 * t * t + tilt / 3600.0)
}

/// Chapter 13: right ascension and declination from the longitude and latitude along the ecliptic.
fn equator(lon: f64, lat: f64, tilt: f64) -> (f64, f64) {
    let ra = (sin(lon) * cos(tilt) - tan(lat) * sin(tilt)).atan2(cos(lon));
    (ra.to_degrees(), (sin(lat) * cos(tilt) + cos(lat) * sin(tilt) * sin(lon)).asin().to_degrees())
}

/// An angle between -180 and 180 degrees.
pub(crate) fn half(a: f64) -> f64 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

pub(crate) fn sin(a: f64) -> f64 {
    a.to_radians().sin()
}

pub(crate) fn cos(a: f64) -> f64 {
    a.to_radians().cos()
}

fn tan(a: f64) -> f64 {
    a.to_radians().tan()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JPL Horizons (DE441), seen from the middle of the Earth, asked for on 24 December 2026: diameter in arcseconds, longitude and latitude of
    /// the middle, position angle of the axis, distance in km (without the way the light takes).
    /// The time is the Julian day in UTC.
    const SUN: [[f64; 6]; 9] = [
        [2448908.5, 1923.062, 238.624162, 5.989810, 26.2730, 149240081.3],
        [2455263.0, 1933.232, 250.298830, -7.250864, 337.0010, 148455004.1],
        [2456843.75, 1886.991, 264.418051, 3.309313, 359.1805, 152092823.0],
        [2458490.25, 1950.994, 132.687759, -3.631773, 359.4193, 147103413.0],
        [2460195.6, 1903.823, 302.528916, 7.251146, 22.6305, 150748189.5],
        [2460409.25, 1915.582, 6.427073, -6.055598, 333.7600, 149822802.5],
        [2461393.1514, 1949.680, 337.377936, -1.332538, 8.5480, 147202593.1],
        [2461398.0754, 1950.409, 272.509905, -1.948786, 6.2338, 147147555.2],
        [2462658.5, 1890.703, 197.852175, -0.099520, 346.5002, 151794263.6],
    ];
    const MOON: [[f64; 6]; 9] = [
        [2448908.5, 1822.086, 355.634173, -5.044758, 338.9796, 393366.7],
        [2455263.0, 1822.685, 6.922433, 3.717899, 7.8363, 393267.7],
        [2456843.75, 1811.910, 353.592536, 1.676586, 24.6289, 395528.0],
        [2458490.25, 1774.517, 1.993383, -0.364944, 348.5915, 403896.8],
        [2460195.6, 1807.579, 6.563216, -5.996742, 0.1211, 396552.5],
        [2460409.25, 1992.135, 1.951469, -0.437737, 339.2349, 359780.3],
        [2461393.1514, 1878.587, 352.080862, -5.161509, 337.9659, 381490.1],
        [2461398.0754, 2006.128, 358.497858, -5.585496, 356.8762, 357266.7],
        [2462658.5, 1811.778, 353.496508, 5.337599, 13.5859, 395564.8],
    ];

    /// The largest differences: diameter, longitude, latitude, position angle, share of the distance.
    fn worst(body: Body, all: &[[f64; 6]]) -> [f64; 5] {
        let mut w = [0f64; 5];
        for [day, wide, lon, lat, p, km] in all {
            let s = body.sky(Time((day - 2_440_587.5) * 86400.0));
            let off = [2.0 * s.radius - wide, half(s.l0 - lon), s.b0 - lat, half(s.p - p), s.distance_km / km - 1.0];
            println!("{body:?} {day}: {off:.5?}");
            w.iter_mut().zip(off).for_each(|(w, o)| *w = w.max(o.abs()));
        }
        w
    }

    #[test]
    fn the_sun_is_where_horizons_has_it() {
        let w = worst(Body::Sun, &SUN);
        assert!(w[0] < 0.15 && w[1] < 0.01 && w[2] < 0.005 && w[3] < 0.005 && w[4] < 6e-5, "{w:?}");
    }

    #[test]
    fn the_moon_is_where_horizons_has_it() {
        let w = worst(Body::Moon, &MOON);
        assert!(w[0] < 0.25 && w[1] < 0.01 && w[2] < 0.03 && w[3] < 0.01 && w[4] < 3e-5, "{w:?}");
    }

    #[test]
    fn the_worked_examples_of_meeus() {
        // 29.a: 13 October 1992 at 0h TD
        let s = Body::Sun.sky(Time::utc(1992, 10, 12, 23, 59, 0.8));
        assert!((s.p - 26.27).abs() < 0.01 && (s.b0 - 5.99).abs() < 0.01 && (s.l0 - 238.63).abs() < 0.02, "{s:?}");
        // 25.a, the same time: R = 0.99766
        assert!((s.distance_km / AU_KM - 0.99766).abs() < 1e-5);
        // 29.b: rotation 1699 began on 29.22 August 1980
        let r = |day, hour| Body::Sun.sky(Time::utc(1980, 8, day, hour, 0, 0.0)).rotation;
        assert_eq!((r(3, 0), r(29, 4), r(29, 7), r(31, 0)), (1698, 1698, 1699, 1699));
    }

    #[test]
    fn the_sun_is_overhead_at_noon() {
        // at the equinox in March over the equator; the equation of time is -7.4 minutes then
        let (lat, lon) = Body::Sun.sky(Time::utc(2024, 3, 20, 3, 6, 0.0)).below;
        assert!(lat.abs() < 0.01 && (lon - 135.35).abs() < 0.2, "{lat} {lon}");
        // the eclipse of 8 April 2024: both over the same place
        let t = Time::utc(2024, 4, 8, 18, 18, 0.0);
        let (s, m) = (Body::Sun.sky(t).below, Body::Moon.sky(t).below);
        assert!((s.0 - m.0).hypot(s.1 - m.1) < 0.5, "{s:?} {m:?}");
    }
}
