//! How much the picture of a whole solar disc is turned from frame to frame. An alt-azimuth mount keeps the Sun in the middle but lets the
//! field turn, by more than 100 degrees in a day. This measures it from what is seen on the disc: no place, no time zone and no mount needed.
//!
//! The Sun turns too, by half a degree an hour around an axis across the picture. A few spots on one side of the disc then look as if the
//! picture itself had turned. So two frames are compared as turned spheres: a turn around the line of sight is the field's, a turn around an
//! axis across it is the Sun's own, and both are found together.
//!
//! `part` does the same for pictures that show only a part of the disc, where the field turns by a degree or so because the mount is not
//! aligned well.

pub mod fake;
pub mod part;
mod space;

use rayon::prelude::*;
use space::{Mat, Vec3};

/// The disc's radius in the small copies that are compared, in pixels.
const R: usize = 150;
const N: usize = 2 * R + 1;
/// The part of the disc that is compared: at the very limb everything is squeezed.
const USED: f64 = 0.9;
/// Steps around the disc and rings, for the first search over all angles.
const STEPS: usize = 720;
const RINGS: usize = 31;
/// How alike two frames have to be (1: the same, 0: unrelated) before their angle is believed.
const LIKE: f64 = 0.1;
/// The Sun's own rotation as seen from the Earth at middle latitudes, in degrees per hour, and what is accepted as such.
const SPIN: f64 = 0.545;
const SPINS: std::ops::Range<f64> = 0.3..0.85;

/// The features of a disc, without its darkening towards the limb and without uneven light, always at the same size.
pub struct Disc {
    fine: Vec<f32>,
    rings: Vec<f32>,
}

/// One frame of the day.
pub struct Frame {
    /// In seconds.
    pub time: f64,
    /// The higher the sharper; the best ones are what the others are compared with.
    pub quality: f64,
    /// `None` when the disc was not found.
    pub disc: Option<Disc>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rolls {
    /// For every frame, by how many degrees its picture is turned against the first one, clockwise as it is seen. It goes on beyond 180.
    pub angles: Vec<f64>,
    /// The usual error of one frame before smoothing, in degrees.
    pub noise: f64,
    /// The part of the frames that could be measured; the others are between their neighbours.
    pub measured: f64,
    /// Where the Sun's axis points to in the first picture, in degrees from up, clockwise: to the south end, or to the north end when the
    /// picture is mirrored. Which of the two it is cannot be seen.
    pub axis: Option<f64>,
}

impl Rolls {
    /// How far the picture turned in all.
    pub fn span(&self) -> f64 {
        let (lo, hi) = self.angles.iter().fold((f64::MAX, f64::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
        (hi - lo).max(0.0)
    }
}

fn at(d: &[f32], w: usize, h: usize, x: f64, y: f64) -> f32 {
    let (x, y) = (x.clamp(0.0, (w - 1) as f64 - 1e-6), y.clamp(0.0, (h - 1) as f64 - 1e-6));
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
    let p = |a: usize, b: usize| d[b * w + a];
    (p(i, j) * (1.0 - fx) + p(i + 1, j) * fx) * (1.0 - fy) + (p(i, j + 1) * (1.0 - fx) + p(i + 1, j + 1) * fx) * fy
}

/// A blur of the N x N copy, by running means: three of them are close to a Gaussian.
fn blur(d: &[f32], sigma: f64) -> Vec<f32> {
    let k = ((4.0 * sigma * sigma + 1.0).sqrt() / 2.0).round().max(1.0) as usize; // 2k + 1 wide
    let mut v = d.to_vec();
    for _ in 0..2 {
        for _ in 0..3 {
            let old = v.clone();
            for (row, new) in old.as_chunks::<N>().0.iter().zip(v.as_chunks_mut::<N>().0) {
                let mut sum: f64 = row[..k].iter().map(|x| *x as f64).sum();
                for i in 0..N {
                    if i + k < N {
                        sum += row[i + k] as f64;
                    }
                    if i > k {
                        sum -= row[i - k - 1] as f64;
                    }
                    new[i] = (sum / (2 * k + 1) as f64) as f32;
                }
            }
        }
        // the columns are the rows of the turned picture
        let old = v.clone();
        for y in 0..N {
            for x in 0..N {
                v[x * N + y] = old[y * N + x];
            }
        }
    }
    v
}

fn from_middle(i: usize) -> (f64, f64) {
    ((i % N) as f64 - R as f64, (i / N) as f64 - R as f64)
}

/// What is seen on the disc where it is `there`, freed from everything that is not a feature of it.
fn features(mut v: Vec<f32>, there: &[bool]) -> Vec<f32> {
    // what is the same all around is the darkening towards the limb
    let ring = |i: usize| {
        let (a, b) = from_middle(i);
        a.hypot(b).round() as usize
    };
    let mut mean = vec![(0f64, 0f64); R + 2];
    (0..N * N).filter(|i| there[*i]).for_each(|i| {
        let m = &mut mean[ring(i)];
        *m = (m.0 + v[i] as f64, m.1 + 1.0);
    });
    let mask: Vec<f32> = there.iter().map(|t| *t as u8 as f32).collect();
    for i in (0..N * N).filter(|i| there[*i]) {
        let m = mean[ring(i)];
        v[i] = (v[i] as f64 / (m.0 / m.1).max(1e-12) - 1.0) as f32;
    }
    let smooth = |v: &[f32], sigma: f64| -> Vec<f32> {
        let (a, b) = (blur(v, sigma), blur(&mask, sigma));
        a.iter().zip(&b).zip(&mask).map(|((a, b), m)| if *m > 0.0 { a / b.max(1e-6) } else { 0.0 }).collect()
    };
    let slow = smooth(&v, R as f64 / 10.0);
    v.iter_mut().zip(slow).for_each(|(v, s)| *v -= s);
    let mut v = smooth(&v, 1.0);
    // one large spot must not outweigh everything else
    let spread = |v: &[f32]| (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / mask.iter().map(|m| *m as f64).sum::<f64>()).sqrt() as f32;
    for limit in [3.0, 3.0] {
        let s = spread(&v) * limit;
        v.iter_mut().for_each(|x| *x = x.clamp(-s, s));
    }
    let s = spread(&v).max(1e-12);
    v.iter_mut().for_each(|x| *x /= s);
    v
}

impl Disc {
    /// `data` has its rows from the top; the disc has its middle at (x, y) and the radius r, and has to be in the picture as a whole.
    /// A picture made smaller by whole steps is good enough while its disc has a radius of about 150 pixels.
    pub fn new(w: usize, h: usize, data: &[f32], x: f64, y: f64, r: f64) -> Disc {
        assert_eq!(data.len(), w * h);
        let k = r / R as f64;
        let edge = 0.97 * R as f64;
        let inside = |i: usize| {
            let (a, b) = from_middle(i);
            a.hypot(b) <= edge
        };
        let there: Vec<bool> = (0..N * N).map(inside).collect();
        let v = (0..N * N)
            .map(|i| {
                let (a, b) = from_middle(i);
                let p = at(data, w, h, x + a * k, y + b * k);
                if there[i] && p.is_finite() {
                    p
                } else {
                    0.0
                }
            })
            .collect();
        let v = features(v, &there);
        let rings = (0..RINGS)
            .flat_map(|j| {
                let r = R as f64 * (0.15 + (USED - 0.15) * j as f64 / (RINGS - 1) as f64);
                let line: Vec<f32> = (0..STEPS)
                    .map(|a| {
                        let (s, c) = (a as f64 / STEPS as f64 * std::f64::consts::TAU).sin_cos();
                        at(&v, N, N, R as f64 + r * c, R as f64 + r * s)
                    })
                    .collect();
                let m = line.iter().sum::<f32>() / STEPS as f32;
                // an outer ring is longer, so it counts more
                line.into_iter().map(move |x| (x - m) * (r / R as f64).sqrt() as f32)
            })
            .collect();
        Disc { fine: v, rings }
    }
}

/// The angle between two frames over the whole circle, to about half a degree.
fn search(a: &Disc, b: &Disc) -> f64 {
    let mut sum = vec![0f32; STEPS];
    for (x, y) in a.rings.as_chunks::<STEPS>().0.iter().zip(b.rings.as_chunks::<STEPS>().0) {
        let twice: Vec<f32> = y.iter().chain(y).copied().collect();
        for (k, s) in sum.iter_mut().enumerate() {
            *s += x.iter().zip(&twice[k..k + STEPS]).map(|(p, q)| p * q).sum::<f32>();
        }
    }
    let k = (0..STEPS).max_by(|i, j| sum[*i].total_cmp(&sum[*j])).unwrap_or(0);
    let (l, m, r) = (sum[(k + STEPS - 1) % STEPS], sum[k], sum[(k + 1) % STEPS]);
    let part = if 2.0 * m - l - r > 0.0 { 0.5 * (r - l) / (2.0 * m - l - r) } else { 0.0 };
    wrap((k as f64 + part as f64) * 360.0 / STEPS as f64)
}

fn wrap(a: f64) -> f64 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// Places on the globe as they are seen in one frame, with the brightness there. Every second pixel in both directions is enough.
fn places(d: &[f32], there: Option<&[bool]>) -> Vec<(Vec3, f64)> {
    let r = R as f64;
    (0..N * N)
        .filter(|i| (i % N).is_multiple_of(2) && (i / N).is_multiple_of(2) && there.is_none_or(|t| t[*i]))
        .filter_map(|i| {
            let (x, y) = from_middle(i);
            let (x, y) = (x / r, y / r);
            let q = x * x + y * y;
            (q < USED * USED).then(|| (Vec3([x, y, (1.0 - q).sqrt()]), d[i] as f64))
        })
        .collect()
}

/// How two frames lie on each other.
struct Fit {
    turn: Mat,
    like: f64,
    /// How well a small turn around each axis can be told.
    firm: [[f64; 3]; 3],
}

/// Fewer places than this in common tell nothing.
const FEW: usize = 400;

/// Improves the turn `m` that brings what is at p in one frame to m p in `b`, and tells how alike they are then. With `all` the turn may go
/// around any axis; otherwise only the angle around the line of sight changes, on top of `m`.
fn refine(a: &[(Vec3, f64)], b: &[f32], there: Option<&[bool]>, mut m: Mat, all: bool) -> Fit {
    let r = R as f64;
    let (mut like, mut firm) = (0.0, [[0f64; 3]; 3]);
    for step in 0..14 {
        let (mut h, mut g) = ([[0f64; 3]; 3], [0f64; 3]);
        let (mut aa, mut bb, mut ab) = (1e-12, 1e-12, 0.0);
        let mut rows: Vec<([f64; 3], f64, f64)> = Vec::with_capacity(a.len());
        for (p, v) in a {
            let q = m.of(*p);
            if q.0[2] < 0.3 {
                continue;
            }
            let (x, y) = (r + q.0[0] * r, r + q.0[1] * r);
            if there.is_some_and(|t| !t[y.round() as usize * N + x.round() as usize]) {
                continue;
            }
            let s = |x: f64, y: f64| at(b, N, N, x, y) as f64;
            let (gx, gy) = ((s(x + 1.0, y) - s(x - 1.0, y)) / 2.0 * r, (s(x, y + 1.0) - s(x, y - 1.0)) / 2.0 * r);
            let w = s(x, y);
            (aa, bb, ab) = (aa + v * v, bb + w * w, ab + v * w);
            // a small turn d moves q by d x q
            rows.push(([-gy * q.0[2], gx * q.0[2], gy * q.0[0] - gx * q.0[1]], w, *v));
        }
        if rows.len() < FEW {
            return Fit { turn: m, like: 0.0, firm };
        }
        like = ab / (aa * bb).sqrt();
        if step == 13 {
            break;
        }
        let gain = (ab / aa).max(0.05);
        for (j, w, v) in &rows {
            let e = w - gain * v;
            for i in 0..3 {
                g[i] += j[i] * e;
                for k in 0..3 {
                    h[i][k] += j[i] * j[k];
                }
            }
        }
        firm = h;
        let d = if all { space::solve3(h, g).map(|d| Vec3(d.map(|x| -x))) } else { (h[2][2] > 0.0).then(|| Vec3([0.0, 0.0, -g[2] / h[2][2]])) };
        let Some(d) = d else { return Fit { turn: m, like: 0.0, firm } };
        let size = d.length();
        // never further than the features are wide
        let d = if size > 0.02 { d.times(0.02 / size) } else { d };
        m = Mat::turn(d).then_after(&m);
        if size < 2e-6 {
            break;
        }
    }
    Fit { turn: m, like, firm }
}

/// The same for two whole discs.
fn lay(a: &[f32], b: &[f32], m: Mat, all: bool) -> (Mat, f64) {
    let f = refine(&places(a, None), b, None, m, all);
    (f.turn, f.like)
}

/// A measured angle between two of the key frames.
struct Edge {
    a: usize,
    b: usize,
    angle: f64,
    weight: f64,
}

/// The angles that agree best with all that was measured between the frames; `None` for those that hang on nothing.
fn settle(n: usize, edges: &[Edge]) -> Vec<Option<f64>> {
    // first along the edges, to know how many whole turns there are
    let mut first: Vec<Option<f64>> = vec![None; n];
    let count = |i: usize| edges.iter().filter(|e| e.a == i || e.b == i).count();
    let Some(start) = (0..n).max_by_key(|i| count(*i)) else { return first };
    first[start] = Some(0.0);
    let mut order: Vec<&Edge> = edges.iter().collect();
    order.sort_by_key(|e| e.b - e.a);
    // always the shortest edge that adds a frame
    while let Some((i, v)) = order.iter().find_map(|e| match (first[e.a], first[e.b]) {
        (Some(x), None) => Some((e.b, x + e.angle)),
        (None, Some(x)) => Some((e.a, x - e.angle)),
        _ => None,
    }) {
        first[i] = Some(v);
    }
    let mut weights: Vec<f64> = edges.iter().map(|e| e.weight).collect();
    let mut now = first.clone();
    for _ in 0..4 {
        let mut m = vec![vec![0f64; n]; n];
        let mut r = vec![0f64; n];
        (0..n).for_each(|i| m[i][i] = 1e-6);
        m[start][start] = 1e6;
        for (e, w) in edges.iter().zip(&weights) {
            let (Some(x), Some(y)) = (first[e.a], first[e.b]) else { continue };
            // how much the difference of the two has to change
            let d = wrap(e.angle - (y - x)) * w;
            m[e.a][e.a] += w;
            m[e.b][e.b] += w;
            m[e.a][e.b] -= w;
            m[e.b][e.a] -= w;
            r[e.a] -= d;
            r[e.b] += d;
        }
        let Some(x) = space::solve(m, r) else { break };
        now = first.iter().zip(&x).map(|(f, x)| f.map(|f| f + x)).collect();
        // an edge that the others contradict counts less
        for (e, w) in edges.iter().zip(&mut weights) {
            if let (Some(x), Some(y)) = (now[e.a], now[e.b]) {
                *w = e.weight / (1.0 + (wrap(e.angle - (y - x)) / 0.1).powi(2));
            }
        }
    }
    now
}

/// Where a turn's axis points to in the picture, in degrees from up, clockwise.
fn direction(axis: Vec3) -> f64 {
    axis.0[0].atan2(-axis.0[1]).to_degrees()
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Measures the whole day. The frames have to be in the order of their time. `None` when too little is seen on the disc to tell.
pub fn measure(frames: &[Frame]) -> Option<Rolls> {
    let there: Vec<usize> = (0..frames.len()).filter(|i| frames[*i].disc.is_some()).collect();
    if there.len() < 2 {
        return None;
    }
    let disc = |i: usize| frames[i].disc.as_ref().expect("chosen for it");
    // the sharpest of every few frames, compared with each other over short and long times, so that small errors do not add up
    let group = (there.len() / 12).clamp(1, 8);
    let keys: Vec<usize> =
        there.chunks(group).map(|c| *c.iter().max_by(|a, b| frames[**a].quality.total_cmp(&frames[**b].quality)).expect("not empty")).collect();
    let hours = |a: usize, b: usize| (frames[b].time - frames[a].time) / 3600.0;
    let pairs = |lags: &[usize], most: f64| -> Vec<(usize, usize)> {
        let all = lags.iter().flat_map(|l| (0..keys.len().saturating_sub(*l)).map(move |i| (i, i + l)));
        all.filter(|(a, b)| b - a == 1 || hours(keys[*a], keys[*b]) <= most).collect()
    };
    let compare = |list: &[(usize, usize)], start: &(dyn Fn(usize, usize) -> Mat + Sync)| -> Vec<Edge> {
        list.par_iter()
            .filter_map(|(a, b)| {
                let (m, like) = lay(&disc(keys[*a]).fine, &disc(keys[*b]).fine, start(*a, *b), false);
                (like > LIKE).then(|| Edge { a: *a, b: *b, angle: m.roll(), weight: like * like })
            })
            .collect()
    };
    let near = pairs(&[1, 2], 3.0);
    let rough = settle(keys.len(), &compare(&near, &|a, b| Mat::rolled(search(disc(keys[a]), disc(keys[b])))));

    // the Sun's own rotation, as an axis in the picture of the first key: from frames so far apart that it shows
    let days: Vec<(usize, usize)> = (0..keys.len())
        .flat_map(|a| (a + 1..keys.len()).map(move |b| (a, b)))
        .filter(|(a, b)| (0.7..3.0).contains(&hours(keys[*a], keys[*b])) && rough[*a].is_some() && rough[*b].is_some())
        .collect();
    let days: Vec<(usize, usize)> = days.iter().step_by(days.len().div_ceil(80).max(1)).copied().collect();
    let spins: Vec<(f64, f64)> = days
        .par_iter()
        .filter_map(|(a, b)| {
            let (x, y) = (rough[*a]?, rough[*b]?);
            let (p, q) = (disc(keys[*a]), disc(keys[*b]));
            // softer copies first: in three hours a feature moves further than it is wide
            let (m, _) = lay(&blur(&p.fine, 3.5), &blur(&q.fine, 3.5), Mat::rolled(y - x), true);
            let (m, like) = lay(&p.fine, &q.fine, m, true);
            let s = Mat::rolled(-y).then_after(&m).then_after(&Mat::rolled(x)).axis().times(1.0 / hours(keys[*a], keys[*b]));
            (like > LIKE).then_some((s.0[0].to_degrees(), s.0[1].to_degrees()))
        })
        .collect();
    let spin = median(spins.iter().map(|s| s.0).collect()).zip(median(spins.iter().map(|s| s.1).collect()));
    let spin = spin.filter(|s| spins.len() >= 3 && SPINS.contains(&s.0.hypot(s.1))).map_or(Vec3([0.0; 3]), |(x, y)| {
        let k = (SPIN / x.hypot(y)).to_radians();
        Vec3([x * k, y * k, 0.0])
    });
    // from a frame at the angle x to one at y, some hours later
    let turned = |x: f64, y: f64, hours: f64| Mat::rolled(y).then_after(&Mat::turn(spin.times(hours))).then_after(&Mat::rolled(-x));

    // again with it: now only the field's own angle is left to find
    let list = pairs(&[1, 2, 4, 8, 13], 2.5);
    let known: Vec<(usize, usize)> = list.into_iter().filter(|(a, b)| rough[*a].is_some() && rough[*b].is_some()).collect();
    let part = |(a, b): &(usize, usize)| turned(rough[*a].unwrap_or(0.0), rough[*b].unwrap_or(0.0), hours(keys[*a], keys[*b]));
    let edges: Vec<Edge> = known
        .par_iter()
        .filter_map(|p| {
            let start = part(p);
            let (m, like) = lay(&disc(keys[p.0]).fine, &disc(keys[p.1]).fine, start, false);
            let more = m.then_after(&start.back()).roll();
            let angle = rough[p.1]? - rough[p.0]? + more;
            (like > LIKE).then(|| Edge { a: p.0, b: p.1, angle: wrap(angle), weight: like * like })
        })
        .collect();
    let angles = settle(keys.len(), &edges);
    // both begin at some key, but the axis is known for where the first ones begin
    let apart = median(angles.iter().zip(&rough).filter_map(|(a, r)| Some((*a)? - (*r)?)).collect()).unwrap_or(0.0);
    let angles: Vec<Option<f64>> = angles.into_iter().map(|a| a.map(|a| a - apart)).collect();

    // every frame against the keys before and after it
    let place = |i: usize| keys.partition_point(|k| *k <= i);
    let mut found: Vec<Option<f64>> = (0..frames.len())
        .into_par_iter()
        .map(|i| {
            frames[i].disc.as_ref()?;
            let n = place(i);
            let mut sum = (0.0, 0.0);
            let mut first = None;
            for k in [n.checked_sub(1), Some(n)].into_iter().flatten().filter(|k| *k < keys.len()) {
                let Some(x) = angles[k] else { continue };
                if keys[k] == i {
                    return Some(x);
                }
                let guess = search(disc(keys[k]), disc(i));
                let start = turned(x, x + guess, hours(keys[k], i));
                let (m, like) = lay(&disc(keys[k]).fine, &disc(i).fine, start, false);
                if like < LIKE {
                    continue;
                }
                let angle = x + guess + m.then_after(&start.back()).roll();
                // the second one says the same, up to a whole turn
                let angle = first.map_or(angle, |f: f64| f + wrap(angle - f));
                first.get_or_insert(angle);
                let w = like * like / (hours(keys[k], i).abs() + 0.02);
                sum = (sum.0 + angle * w, sum.1 + w);
            }
            (sum.1 > 0.0).then_some(sum.0 / sum.1)
        })
        .collect();
    // no whole turns between neighbours
    let mut last: Option<f64> = None;
    for f in found.iter_mut().flatten() {
        *f = last.map_or(*f, |l| l + wrap(*f - l));
        last = Some(*f);
    }
    let measured = found.iter().flatten().count();
    if measured < 2 || measured * 2 < frames.len() {
        return None;
    }
    let times: Vec<f64> = frames.iter().map(|f| f.time).collect();
    let (angles, noise) = smooth(&times, &found);
    let zero = angles[0];
    let axis = (spin.length() > 0.0).then(|| direction(spin) + zero);
    Some(Rolls { angles: angles.iter().map(|a| a - zero).collect(), noise, measured: measured as f64 / frames.len() as f64, axis })
}

/// The field of a mount turns evenly over minutes, so the errors of single frames can be told from it. Where it does not (the camera was
/// turned by hand, the Sun passes overhead), the measured angle is kept. Frames without one get what is between their neighbours.
fn smooth(t: &[f64], v: &[Option<f64>]) -> (Vec<f64>, f64) {
    let known: Vec<(f64, f64)> = t.iter().zip(v).filter_map(|(t, v)| v.map(|v| (*t, v))).collect();
    let bends = known.windows(3).map(|w| {
        let k = (w[1].0 - w[0].0) / (w[2].0 - w[0].0).max(1e-9);
        (w[0].1 * (1.0 - k) + w[2].1 * k - w[1].1).abs()
    });
    let noise = (1.4826 * median(bends.collect()).unwrap_or(0.0) / 1.5f64.sqrt()).max(0.002);
    let fit = |time: f64, half: usize| -> Option<(f64, f64)> {
        let mid = known.partition_point(|k| k.0 < time);
        let near = &known[mid.saturating_sub(half)..(mid + half + 1).min(known.len())];
        if near.len() < 6 {
            return None;
        }
        let wide = near.iter().map(|k| (k.0 - time).abs()).fold(1e-9, f64::max) * 1.1;
        let mut trust = vec![1.0; near.len()];
        let mut value = (0.0, f64::MAX);
        for _ in 0..4 {
            let (mut h, mut g) = ([[0f64; 3]; 3], [0f64; 3]);
            for ((x, y), w) in near.iter().zip(&trust) {
                let u = (x - time) / wide;
                let w = w * (1.0 - (u * u * u).abs()).powi(3);
                let j = [1.0, u, u * u];
                for i in 0..3 {
                    g[i] += w * j[i] * (y - near[0].1);
                    (0..3).for_each(|k| h[i][k] += w * j[i] * j[k]);
                }
            }
            let c = space::solve3(h, g)?;
            let off: Vec<f64> =
                near.iter().map(|(x, y)| (y - near[0].1 - c[0] - c[1] * (x - time) / wide - c[2] * ((x - time) / wide).powi(2)).abs()).collect();
            let s = 1.4826 * median(off.clone())?;
            value = (c[0] + near[0].1, s);
            trust = off.iter().map(|o| if *o < 4.0 * s.max(noise) { 1.0 } else { 0.0 }).collect();
        }
        Some(value)
    };
    let between = |time: f64| {
        let i = known.partition_point(|k| k.0 < time);
        match (i.checked_sub(1).map(|i| known[i]), known.get(i)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (time - a.0) / (b.0 - a.0).max(1e-9),
            (Some(a), None) => a.1,
            (None, Some(b)) => b.1,
            _ => 0.0,
        }
    };
    let out = t.iter().zip(v).map(|(t, v)| {
        let even = [12, 7, 4].into_iter().find_map(|h| fit(*t, h).filter(|f| f.1 < 1.6 * noise)).map(|f| f.0);
        // a single frame that stands off is an error if its neighbours agree with each other, but not a jump at the edge of two of them
        match (even, v) {
            (Some(e), Some(v)) if (e - v).abs() > 25.0 * noise.max(0.02) => {
                if (between(*t) - v).abs() < 1e-9 || (e - v).abs() < 1.0 {
                    *v
                } else {
                    e
                }
            }
            (Some(e), _) => e,
            (None, Some(v)) => *v,
            (None, None) => between(*t),
        }
    });
    (out.collect(), noise)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake::{Shot, Sun};

    fn day(sun: &Sun, n: usize, minutes: f64, roll: impl Fn(f64) -> f64 + Sync) -> (Vec<Frame>, Vec<f64>) {
        let frames: Vec<(Frame, f64)> = (0..n)
            .into_par_iter()
            .map(|i| {
                let hours = i as f64 * minutes / 60.0;
                let wobble = |k: f64| 6.0 * (i as f64 * k).sin();
                let blur = 0.6 + 0.6 * (i as f64 * 0.7).sin();
                let (x, y, r) = (220.0 + wobble(0.31), 200.0 + wobble(0.23), 165.0);
                let shot = Shot { w: 440, h: 400, x, y, r, roll: roll(hours), hours, blur, noise: 0.02, seed: i as u32 * 7919 };
                // the limb is found to a fraction of a pixel, not exactly
                let disc = Disc::new(440, 400, &sun.shot(&shot), x + 0.02 * wobble(1.7), y - 0.02 * wobble(2.9), r);
                (Frame { time: hours * 3600.0, quality: -blur, disc: Some(disc) }, roll(hours) - roll(0.0))
            })
            .collect();
        frames.into_iter().unzip()
    }

    fn worst(a: &[f64], b: &[f64]) -> f64 {
        // the angle of the first frame has an error of its own, which turns the whole video and is not seen
        let off = median(a.iter().zip(b).map(|(a, b)| a - b).collect()).unwrap();
        a.iter().zip(b).map(|(a, b)| (a - b - off).abs()).fold(0.0, f64::max)
    }

    /// The field at a place 10 degrees north when the Sun passes 13 degrees from overhead.
    fn altaz(hours: f64) -> f64 {
        let h = ((hours - 3.0) * 15.0f64).to_radians();
        let (lat, dec) = (10f64.to_radians(), (-3f64).to_radians());
        // continued through the south, where the formula jumps by a whole turn
        -h.sin().atan2(lat.tan() * dec.cos() - dec.sin() * h.cos()).to_degrees()
    }

    const HALPHA: Sun = Sun { seed: 5, north: 24.0, lean: 5.0, structure: 0.5 };

    #[test]
    fn the_field_of_an_altaz_mount_is_measured() {
        let (frames, truth) = day(&HALPHA, 144, 2.5, altaz);
        let r = measure(&frames).unwrap();
        println!("{:?} span {} noise {} measured {}", worst(&r.angles, &truth), r.span(), r.noise, r.measured);
        assert!(r.span() > 100.0 && r.measured == 1.0);
        assert!((r.axis.unwrap() - HALPHA.north - altaz(0.0)).abs() < 5.0, "{:?}", r.axis);
        assert!(worst(&r.angles, &truth) < 0.4, "{}", worst(&r.angles, &truth));
    }

    #[test]
    fn a_few_spots_on_one_side_do_not_look_like_a_turning_field() {
        let sun = Sun { structure: 0.0, ..HALPHA };
        let (frames, truth) = day(&sun, 100, 3.0, |_| 0.0);
        let r = measure(&frames).unwrap();
        println!("spots: {} span {}", worst(&r.angles, &truth), r.span());
        assert!(worst(&r.angles, &truth) < 0.8);
    }

    #[test]
    fn a_still_field_stays_still_and_a_turned_camera_is_a_jump() {
        let (frames, truth) = day(&HALPHA, 60, 3.0, |_| 0.0);
        let r = measure(&frames).unwrap();
        println!("still: {} span {}", worst(&r.angles, &truth), r.span());
        assert!(r.span() < 0.3, "{}", r.span());
        let (frames, truth) = day(&HALPHA, 60, 3.0, |h| if h > 1.4 { 137.0 } else { 0.0 });
        let r = measure(&frames).unwrap();
        println!("jump: {}", worst(&r.angles, &truth));
        assert!(worst(&r.angles, &truth) < 0.4, "{:?}", r.angles);
    }

    #[test]
    fn an_empty_disc_tells_nothing() {
        let frames: Vec<Frame> = (0..12)
            .map(|i| {
                let d: Vec<f32> = (0..160_000)
                    .map(|k| {
                        let (x, y) = ((k % 400) as f64 - 200.0, (k / 400) as f64 - 200.0);
                        let noise = ((k as u32 ^ (i * 7717)).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.0;
                        if x.hypot(y) < 165.0 {
                            0.8 + 0.02 * noise
                        } else {
                            0.01
                        }
                    })
                    .collect();
                Frame { time: i as f64 * 60.0, quality: 1.0, disc: Some(Disc::new(400, 400, &d, 200.0, 200.0, 165.0)) }
            })
            .collect();
        assert_eq!(measure(&frames), None);
    }

    #[test]
    fn clouds_leave_no_hole() {
        let (mut frames, truth) = day(&HALPHA, 60, 3.0, altaz);
        (20..26).for_each(|i| frames[i].disc = None);
        let r = measure(&frames).unwrap();
        assert!((r.measured - 0.9).abs() < 0.01 && worst(&r.angles, &truth) < 1.0, "{}", worst(&r.angles, &truth));
    }
}
