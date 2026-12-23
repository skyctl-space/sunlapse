//! An artificial Sun in hydrogen light, turned by known angles: there is no recording with an alt-azimuth mount to try this on. It has what
//! the measurement could stumble over: its own rotation (faster at the equator), features that change within hours, few spots on one side,
//! uneven light, blur that comes and goes, and noise.

use crate::space::{Mat, Vec3};
use std::f64::consts::{PI, TAU};

pub struct Sun {
    pub seed: u32,
    /// Where its north is, clockwise from the top, and how far it leans towards us, in degrees.
    pub north: f64,
    pub lean: f64,
    /// How strong the fine structure is; 0 leaves only a few spots, as in white light.
    pub structure: f64,
}

/// How one picture is taken.
#[derive(Clone, Copy)]
pub struct Shot {
    pub w: usize,
    pub h: usize,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    /// By how much the picture is turned, clockwise in degrees, and how many hours after the first one it is taken.
    pub roll: f64,
    pub hours: f64,
    /// In pixels, and as a part of the light.
    pub blur: f64,
    pub noise: f64,
    pub seed: u32,
}

fn hash(mut h: u32) -> f64 {
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    (h ^ (h >> 16)) as f64 / u32::MAX as f64
}

/// Smooth noise from 0 to 1 in space.
fn cloud(p: [f64; 3], seed: u32) -> f64 {
    let i = p.map(|x| x.floor());
    let f: [f64; 3] = std::array::from_fn(|k| {
        let t = p[k] - i[k];
        t * t * (3.0 - 2.0 * t)
    });
    let c = |a: u32, b: u32, c: u32| {
        let n = |k: usize, d: u32| (i[k] as i64 as u32).wrapping_add(d);
        hash(
            n(0, a).wrapping_mul(0x9e37_79b1)
                ^ n(1, b).wrapping_mul(0x85eb_ca77)
                ^ n(2, c).wrapping_mul(0xc2b2_ae3d)
                ^ seed.wrapping_mul(0x27d4_eb2f),
        )
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let plane = |z: u32| mix(mix(c(0, 0, z), c(1, 0, z), f[0]), mix(c(0, 1, z), c(1, 1, z), f[0]), f[1]);
    mix(plane(0), plane(1), f[2])
}

impl Sun {
    /// The brightness from 0 to about 1, rows from the top.
    pub fn shot(&self, s: &Shot) -> Vec<f32> {
        let (n, b) = (self.north.to_radians(), self.lean.to_radians());
        let north = Vec3([n.sin() * b.cos(), -n.cos() * b.cos(), b.sin()]);
        let unroll = Mat::rolled(-s.roll);
        let soft = 0.8 + s.blur;
        let mut out = vec![0f32; s.w * s.h];
        for (i, v) in out.iter_mut().enumerate() {
            let (x, y) = (((i % s.w) as f64 - s.x) / s.r, ((i / s.w) as f64 - s.y) / s.r);
            let q = x.hypot(y);
            let mut light = 0.012 / (q * q).max(0.5);
            let edge = 1.0 / (1.0 + ((q - 1.0) * s.r / soft).exp());
            if q < 1.0 {
                let p = unroll.of(Vec3([x, y, (1.0 - q * q).sqrt()]));
                let mu = (1.0 - q * q).sqrt();
                light += (0.35 + 0.65 * mu.powf(0.7)) * self.surface(p, north, s) * edge;
            } else if q < 1.25 {
                light += 0.3 * edge + self.prominence(unroll.of(Vec3([x, y, 0.0])), q, s.hours);
            }
            // the filter lets more light through on one side of the camera
            light *= 1.0 + 0.06 * x + 0.03 * y;
            let grain = (hash((i as u32).wrapping_mul(0x9e37_79b1) ^ s.seed) + hash((i as u32).wrapping_mul(0x51ed_270b) ^ s.seed ^ 77) - 1.0) * 2.4;
            *v = (0.85 * light * (1.0 + s.noise * grain)).max(0.0) as f32;
        }
        out
    }

    /// The structure at a place of the disc as it stands in the first picture.
    fn surface(&self, p: Vec3, north: Vec3, s: &Shot) -> f64 {
        let up: f64 = (0..3).map(|k| p.0[k] * north.0[k]).sum();
        // degrees per day, less what the Earth goes on (Snodgrass)
        let speed = 14.71 - 2.39 * up.powi(2) - 1.79 * up.powi(4) - 0.986;
        // where this was at the beginning
        let o = Mat::turn(north.times(-(speed * s.hours / 24.0).to_radians())).of(p);
        let scale = |k: f64, life: f64, seed: u32| {
            // the change is a way through the noise from inside outwards
            let d = 1.0 + s.hours / (life * k);
            cloud(o.0.map(|x| x * k * d + 100.0), self.seed ^ seed)
        };
        let fine = (0.9 - 0.25 * s.blur).max(0.1);
        let mut v = 1.0
            + self.structure * (0.55 * (scale(14.0, 9.0, 1) - 0.5) + 0.5 * (scale(33.0, 3.0, 2) - 0.5) + 0.5 * fine * (scale(80.0, 1.2, 3) - 0.5));
        let bright = (scale(3.2, 40.0, 4) - 0.68).max(0.0) * 2.6;
        v += self.structure * bright;
        // spots, most of them on one side
        for k in 0..7u32 {
            let h = |n: u32| hash(self.seed.wrapping_mul(31) ^ (k * 97 + n));
            let (a, z) = (h(1) * 1.6 - 0.2, 0.25 + 0.55 * h(2));
            let c = [z.sqrt() * a.cos() * 0.9, z.sqrt() * a.sin() * 0.9];
            let c = [c[0], c[1], (1.0 - c[0] * c[0] - c[1] * c[1]).max(0.0).sqrt()];
            let far: f64 = (0..3).map(|i| (o.0[i] - c[i]).powi(2)).sum::<f64>().sqrt();
            v *= 1.0 - 0.75 * (-(far / (0.012 + 0.02 * h(3))).powi(2)).exp();
        }
        // dark filaments
        for k in 0..(6.0 * self.structure.min(1.0)) as u32 {
            let h = |n: u32| hash(self.seed.wrapping_mul(17) ^ (k * 131 + n));
            let (a, z, d) = (h(1) * TAU, 0.3 + 0.5 * h(2), h(3) * TAU);
            let (dx, dy) = (o.0[0] - z * a.cos(), o.0[1] - z * a.sin());
            let (u, w) = (dx * d.cos() + dy * d.sin(), dy * d.cos() - dx * d.sin());
            v *= 1.0 - 0.55 * (-(u / 0.12).powi(2) - ((w - 1.5 * u * u) / 0.012).powi(2)).exp();
        }
        v
    }

    fn prominence(&self, p: Vec3, q: f64, hours: f64) -> f64 {
        let a = p.0[1].atan2(p.0[0]);
        let mut v = 0.0;
        for k in 0..5u32 {
            let h = |n: u32| hash(self.seed.wrapping_mul(13) ^ (k * 57 + n));
            let (at, wide, high) = (h(1) * TAU - PI, 0.03 + 0.05 * h(2), 0.04 + 0.12 * h(3));
            let d = (a - at + 3.0 * PI).rem_euclid(TAU) - PI;
            let thread = cloud([a * 60.0, q * 60.0 - hours * 0.8, hours * 0.6 + 50.0], self.seed ^ 9);
            v += 0.5 * (-(d / wide).powi(2) - ((q - 1.0) / high).powi(2)).exp() * thread;
        }
        v
    }
}
