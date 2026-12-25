//! How much the field turns from frame to frame when only a part of the solar disc is in the picture, as with a long focal length. The mount
//! follows the Sun then, but if its axis is not quite parallel to that of the Earth, the picture turns by a degree or two over the day.
//!
//! A turning field and the turning Sun look much alike on a part of the disc, and the edge of the disc is only found to a pixel or so. What
//! tells them apart is that the Sun's axis keeps its direction and its speed all day long. So all pairs of some sharp frames are compared as
//! turned globes, and one axis, one speed and an angle for each of these frames are found that agree best with all of them.

use crate::space::{self, Mat, Vec3};
use crate::{at, blur, direction, features, from_middle, median, places, refine, smooth, Rolls, N, R};
use rayon::prelude::*;

/// So many sharp frames are compared with each other, and only over so many hours: features change.
const KEYS: usize = 24;
const HOURS: f64 = 2.5;
/// How alike two of them have to be.
const LIKE: f64 = 0.3;
/// Any other frame has to be so much of what is usual on this day like those next to it. Below that the errors grow quickly.
const USUAL: f64 = 0.65;
/// When two neighbours are not alike, the camera may have been turned by hand between them. It is looked for in steps, in degrees: the
/// comparison finds its way from about twice as far.
const STEP: f64 = 2.0;
const FAR: usize = 30;
/// A turn of at least this between two frames, in degrees, is not smoothed over.
const JUMP: f64 = 0.3;
/// The Sun's equator as seen from the Earth, in degrees per hour, is accepted within these. It is at 0.557.
const SPEEDS: std::ops::Range<f64> = 0.42..0.72;
/// With pairs that contradict each other by more than this, in degrees, nothing is told.
const UNSURE: f64 = 0.3;

/// The features of the part of a disc that is in the picture, always at the same size.
pub struct Part {
    fine: Vec<f32>,
    there: Vec<bool>,
}

/// One frame of the day.
pub struct Frame {
    /// In seconds.
    pub time: f64,
    /// The higher the sharper. One below 0 only gets the angle of its neighbours, unless most are like that.
    pub quality: f64,
    /// On which side of a meridian flip it is.
    pub flipped: bool,
    pub part: Option<Part>,
}

impl Part {
    /// `data` has its rows from the top; the disc has its middle at (x, y), in the picture or not, and the radius r. With `turned` the picture
    /// is taken upside down, as after a meridian flip. `None` if less than a tenth of the disc is seen.
    pub fn new((w, h): (usize, usize), data: &[f32], (x, y, r): (f64, f64, f64), turned: bool) -> Option<Part> {
        assert_eq!(data.len(), w * h);
        let k = r / R as f64 * if turned { -1.0 } else { 1.0 };
        let place = |i: usize| {
            let (a, b) = from_middle(i);
            let (px, py) = (x + a * k, y + b * k);
            let seen = px >= 1.0 && py >= 1.0 && px <= w as f64 - 2.0 && py <= h as f64 - 2.0;
            (seen && a.hypot(b) <= 0.97 * R as f64).then(|| at(data, w, h, px, py)).filter(|v| v.is_finite())
        };
        let seen: Vec<Option<f32>> = (0..N * N).map(place).collect();
        let there: Vec<bool> = seen.iter().map(Option::is_some).collect();
        let count = there.iter().filter(|t| **t).count();
        if (count as f64) < 0.1 * std::f64::consts::PI * (R * R) as f64 {
            return None;
        }
        let fine = features(seen.into_iter().map(|v| v.unwrap_or(0.0)).collect(), &there);
        // beside the border the features are not what they are elsewhere
        let mask: Vec<f32> = there.iter().map(|t| *t as u8 as f32).collect();
        let there = blur(&mask, 2.0).iter().map(|m| *m > 0.999).collect();
        Some(Part { fine, there })
    }
}

/// The Sun's own turning: its axis lies in the picture, and the length tells how many degrees its equator goes in an hour. That it can lean
/// towards us by up to 7 degrees looks like a slow turning of the field, 0.07 degrees per hour at most, and cannot be told from it.
#[derive(Clone, Copy)]
struct Spin(f64, f64);

impl Spin {
    fn speed(self) -> f64 {
        self.0.hypot(self.1)
    }

    /// Where a place goes in some hours, from a picture at the angle `from` to one at `to`, in degrees. Near the poles the Sun turns slower
    /// (Snodgrass 1983).
    fn moves(self, p: Vec3, hours: f64, from: f64, to: f64) -> Vec3 {
        let speed = self.speed();
        let Vec3(p) = Mat::rolled(-from).of(p);
        if speed < 1e-9 {
            return Mat::rolled(to).of(Vec3(p));
        }
        let n = [self.0 / speed, self.1 / speed];
        let up = p[0] * n[0] + p[1] * n[1];
        let part = 1.0 - 0.172 * up.powi(2) - 0.121 * up.powi(4);
        let (s, c) = (speed * part * hours).to_radians().sin_cos();
        let across = [n[1] * p[2], -n[0] * p[2], n[0] * p[1] - n[1] * p[0]];
        let along = [n[0] * up, n[1] * up, 0.0];
        Mat::rolled(to).of(Vec3(std::array::from_fn(|i| p[i] * c + across[i] * s + along[i] * (1.0 - c))))
    }
}

/// What is left between two key frames after what is known so far was taken off: a small turn, in degrees.
struct Pair {
    a: usize,
    b: usize,
    hours: f64,
    left: [f64; 3],
    firm: [[f64; 3]; 3],
}

fn compare(a: &Part, b: &Part, (spin, hours, from, to): (Spin, f64, f64, f64), start: Mat) -> Match {
    let mut all = places(&a.fine, Some(&a.there));
    all.iter_mut().for_each(|p| p.0 = spin.moves(p.0, hours, from, to));
    let f = refine(&all, &b.fine, Some(&b.there), start, true);
    let size = (f.firm[0][0] + f.firm[1][1] + f.firm[2][2]).max(1e-12) / 3.0;
    (f.turn, f.like, f.firm.map(|l| l.map(|x| x / size)))
}

/// The turn that is left, how alike the two are then, and how firm it is held around each axis.
type Match = (Mat, f64, [[f64; 3]; 3]);

struct Known {
    spin: Spin,
    /// For each key; `None` if it hangs on nothing.
    angles: Vec<Option<f64>>,
    error: f64,
}

/// Improves the spin and the angles so that they agree best with all pairs.
fn agree(n: usize, pairs: &[Pair], spin: Spin, angles: &[f64]) -> Option<Known> {
    let count = |i: usize| pairs.iter().filter(|p| p.a == i || p.b == i).count();
    let start = (0..n).max_by_key(|i| count(*i))?;
    let mut reached = vec![false; n];
    reached[start] = true;
    while let Some(p) = pairs.iter().find(|p| reached[p.a] != reached[p.b]) {
        (reached[p.a], reached[p.b]) = (true, true);
    }
    // the unknowns are the change of the spin, and that of each angle
    let row = |p: &Pair| {
        let (s, c) = ((angles[p.a] + angles[p.b]) / 2.0).to_radians().sin_cos();
        let mut j = [vec![0.0; n + 2], vec![0.0; n + 2], vec![0.0; n + 2]];
        (j[0][0], j[0][1]) = (c * p.hours, -s * p.hours);
        (j[1][0], j[1][1]) = (s * p.hours, c * p.hours);
        (j[2][2 + p.a], j[2][2 + p.b]) = (-1.0, 1.0);
        j
    };
    let rows: Vec<[Vec<f64>; 3]> = pairs.iter().map(row).collect();
    let (mut trust, mut x, mut error) = (vec![1.0; pairs.len()], vec![0.0; n + 2], 0.0);
    for _ in 0..8 {
        let mut m = vec![vec![0.0; n + 2]; n + 2];
        let mut r = vec![0.0; n + 2];
        (0..n + 2).for_each(|i| m[i][i] = 1e-9);
        m[2 + start][2 + start] = 1e6;
        for ((p, j), t) in pairs.iter().zip(&rows).zip(&trust) {
            let used = [0, 1, 2 + p.a, 2 + p.b];
            for u in used {
                // how firm it is held in the direction of this unknown
                let f: [f64; 3] = std::array::from_fn(|k| (0..3).map(|l| p.firm[k][l] * j[l][u]).sum::<f64>() * t);
                r[u] += (0..3).map(|k| f[k] * p.left[k]).sum::<f64>();
                used.iter().for_each(|v| m[u][*v] += (0..3).map(|k| f[k] * j[k][*v]).sum::<f64>());
            }
        }
        x = space::solve(m, r)?;
        let off = |(p, j): (&Pair, &[Vec<f64>; 3])| {
            (0..3).map(|k| (p.left[k] - [0, 1, 2 + p.a, 2 + p.b].iter().map(|u| j[k][*u] * x[*u]).sum::<f64>()).powi(2)).sum::<f64>().sqrt()
        };
        let off: Vec<f64> = pairs.iter().zip(&rows).map(off).collect();
        error = (1.4826 * median(off.clone())?).max(1e-3);
        // a pair that the others contradict counts less
        trust = off.iter().map(|o| 1.0 / (1.0 + (o / error).powi(2))).collect();
    }
    let angles = (0..n).map(|i| reached[i].then(|| angles[i] + x[2 + i])).collect();
    Some(Known { spin: Spin(spin.0 + x[0], spin.1 + x[1]), angles, error })
}

/// The same from several angles to begin with, for two pictures that are not alike as they are.
fn compare_far(a: &Part, b: &Part) -> Match {
    let from = |angle: f64| compare(a, b, (Spin(0.0, 0.0), 0.0, 0.0, 0.0), Mat::rolled(angle));
    let near = from(0.0);
    if near.1 > 2.0 * LIKE {
        return near;
    }
    let all = (1..=FAR).into_par_iter().flat_map_iter(|k| [k as f64 * STEP, k as f64 * -STEP]).map(from);
    all.chain([near]).max_by(|a, b| a.1.total_cmp(&b.1)).expect("at least one")
}

/// Where the angle jumps: before these frames begins another part of the day.
fn jumps(found: &[Option<f64>], flipped: &[bool]) -> Vec<usize> {
    let known: Vec<(usize, f64)> = found.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
    let mut cuts: Vec<usize> = (1..flipped.len()).filter(|i| flipped[*i] != flipped[i - 1]).collect();
    for k in 2..known.len().saturating_sub(1) {
        let of = |r: std::ops::Range<usize>| median(known[r].iter().map(|v| v.1).collect()).unwrap_or(0.0);
        let step = of(k..(k + 5).min(known.len())) - of(k.saturating_sub(5)..k);
        // a steady turning goes on between all of them, and not mostly between these two
        let here = known[k].1 - known[k - 1].1;
        if step.abs() > JUMP && here / step > 0.6 {
            cuts.push(known[k].0);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts
}

/// Measures the whole day. The frames have to be in the order of their time. `None` when too little is seen to tell, or when what is seen
/// does not turn like the Sun.
pub fn measure(frames: &[Frame]) -> Option<Rolls> {
    let there: Vec<usize> = (0..frames.len()).filter(|i| frames[*i].part.is_some()).collect();
    if there.len() < 6 || there.len() * 2 < frames.len() {
        return None;
    }
    let part = |i: usize| frames[i].part.as_ref().expect("chosen for it");
    let n = KEYS.min(there.len());
    let sharpest = |c: &[usize]| c.iter().copied().max_by(|a, b| frames[*a].quality.total_cmp(&frames[*b].quality)).expect("not empty");
    let keys: Vec<usize> = (0..n).map(|k| sharpest(&there[k * there.len() / n..(k + 1) * there.len() / n])).collect();
    let hours = |a: usize, b: usize| (frames[b].time - frames[a].time) / 3600.0;
    let list: Vec<(usize, usize)> =
        (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b))).filter(|(a, b)| b - a == 1 || hours(keys[*a], keys[*b]) <= HOURS).collect();

    // at first nothing is known, but what is between two frames says where to begin with two that are farther apart
    let mut turns: Vec<Vec<Option<Mat>>> = vec![vec![None; n]; n];
    let mut pairs: Vec<Pair> = vec![];
    for lag in 1..n {
        let found: Vec<(usize, usize, Match)> = list
            .par_iter()
            .filter(|(a, b)| b - a == lag)
            .map(|(a, b)| {
                let mid = (a + b) / 2;
                let start = turns[*a][mid].zip(turns[mid][*b]).map(|(x, y)| y.then_after(&x));
                let (x, y) = (part(keys[*a]), part(keys[*b]));
                let m = match start {
                    Some(start) => compare(x, y, (Spin(0.0, 0.0), 0.0, 0.0, 0.0), start),
                    None if lag <= 2 => compare_far(x, y),
                    None => compare(x, y, (Spin(0.0, 0.0), 0.0, 0.0, 0.0), Mat::rolled(0.0)),
                };
                (*a, *b, m)
            })
            .collect();
        for (a, b, (m, _, firm)) in found.into_iter().filter(|f| f.2 .1 > LIKE) {
            turns[a][b] = Some(m);
            pairs.push(Pair { a, b, hours: hours(keys[a], keys[b]), left: m.axis().0.map(f64::to_degrees), firm });
        }
    }
    let mut now = agree(n, &pairs, Spin(0.0, 0.0), &vec![0.0; n])?;
    for _ in 0..3 {
        // one that hangs on nothing yet begins like the one next to it
        let near = |i: usize| (0..n).filter(|k| now.angles[*k].is_some()).min_by_key(|k| k.abs_diff(i)).and_then(|k| now.angles[k]).unwrap_or(0.0);
        let angles: Vec<f64> = (0..n).map(near).collect();
        let found = list.par_iter().filter_map(|(a, b)| {
            let known = (now.spin, hours(keys[*a], keys[*b]), angles[*a], angles[*b]);
            let (m, like, firm) = compare(part(keys[*a]), part(keys[*b]), known, Mat::rolled(0.0));
            (like > LIKE).then(|| Pair { a: *a, b: *b, hours: known.1, left: m.axis().0.map(f64::to_degrees), firm })
        });
        let pairs: Vec<Pair> = found.collect();
        now = agree(n, &pairs, now.spin, &angles)?;
    }
    if !SPEEDS.contains(&now.spin.speed()) || now.error > UNSURE {
        return None;
    }

    // every frame against the keys before and after it
    let votes = |i: usize| frames[i].part.is_some() && frames[i].quality >= 0.0;
    let count = (0..frames.len()).filter(|i| votes(*i)).count();
    let votes = |i: usize| frames[i].part.is_some() && (votes(i) || count * 2 < there.len());
    let one = |i: usize| -> Vec<(f64, f64, f64)> {
        let Some(own) = frames[i].part.as_ref().filter(|_| votes(i)) else { return vec![] };
        let next = keys.partition_point(|k| *k <= i);
        let beside: Vec<(usize, f64)> =
            [next.checked_sub(1), Some(next)].into_iter().flatten().filter_map(|k| Some((k, (*now.angles.get(k)?)?))).collect();
        let mean = beside.iter().map(|b| b.1).sum::<f64>() / beside.len().max(1) as f64;
        beside
            .iter()
            .map(|(k, angle)| {
                let away = hours(keys[*k], i);
                if keys[*k] == i {
                    return (*angle, 1.0, 0.0);
                }
                // it may be turned like this key, like the other one, or in between
                let from = |to: f64| {
                    let (m, like, _) = compare(part(keys[*k]), own, (now.spin, away, *angle, to), Mat::rolled(0.0));
                    (to + m.axis().0[2].to_degrees(), like, away.abs())
                };
                let mut best = from(*angle);
                for to in beside.iter().map(|b| b.1).filter(|b| b != angle).chain([mean]) {
                    if best.1 < 2.0 * LIKE && (to - angle).abs() > 0.5 {
                        best = Some(from(to)).filter(|f| f.1 > best.1).unwrap_or(best);
                    }
                }
                best
            })
            .collect()
    };
    let all: Vec<Vec<(f64, f64, f64)>> = (0..frames.len()).into_par_iter().map(one).collect();
    let least = USUAL * median(all.iter().flatten().filter(|f| f.2 > 0.0).map(|f| f.1).collect()).unwrap_or(0.0);
    let found: Vec<Option<f64>> = all
        .iter()
        .map(|v| {
            let good = || v.iter().filter(|f| f.1 > least.max(LIKE)).map(|f| (f.0, f.1 * f.1 / (f.2 + 0.02)));
            let sum = good().fold((0.0, 0.0), |s, (a, w)| (s.0 + a * w, s.1 + w));
            (sum.1 > 0.0).then_some(sum.0 / sum.1)
        })
        .collect();
    let measured = found.iter().flatten().count();
    if measured < 6 || measured * 2 < (0..frames.len()).filter(|i| votes(*i)).count() {
        return None;
    }
    // each side of a flip for itself: the camera is not quite square to the mount's axis, or bends, so the angle jumps there
    let mut cuts = jumps(&found, &frames.iter().map(|f| f.flipped).collect::<Vec<_>>());
    cuts.push(frames.len());
    let (mut angles, mut noise, mut from) = (Vec::with_capacity(frames.len()), 0f64, 0);
    for to in cuts {
        if found[from..to].iter().all(Option::is_none) {
            let last = angles.last().copied().or_else(|| found.iter().flatten().next().copied()).unwrap_or(0.0);
            angles.resize(to, last);
        } else {
            let (a, e) = smooth(&frames[from..to].iter().map(|f| f.time).collect::<Vec<_>>(), &found[from..to]);
            angles.extend(a);
            noise = noise.max(e);
        }
        from = to;
    }
    let zero = angles[0];
    let axis = direction(Vec3([now.spin.0, now.spin.1, 0.0])) + zero;
    Some(Rolls { angles: angles.iter().map(|a| a - zero).collect(), noise, measured: measured as f64 / frames.len() as f64, axis: Some(axis) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Shot, Sun};

    const HALPHA: Sun = Sun { seed: 5, north: 24.0, lean: 0.0, structure: 0.5 };

    /// About a third of the disc, for some hours. The middle is only found to a tenth of a pixel, and what comes after `flip` is upside down.
    fn day(sun: &Sun, n: usize, hours: f64, flip: f64, roll: impl Fn(f64) -> f64 + Sync) -> (Vec<Frame>, Vec<f64>) {
        let one = |i: usize| {
            let t = hours * i as f64 / (n - 1) as f64;
            let wobble = |k: f64| 5.0 * (i as f64 * k).sin();
            let blur = 0.6 + 0.6 * (i as f64 * 0.7).sin();
            let (w, h, r) = (290, 220, 184.0);
            let flipped = t > flip;
            let (x, y) = (150.0 + wobble(0.31), 5.0 + wobble(0.23));
            let (x, y) = if flipped { (w as f64 - 1.0 - x, h as f64 - 1.0 - y) } else { (x, y) };
            let turn = roll(t) + if flipped { 180.0 } else { 0.0 };
            let data = sun.shot(&Shot { w, h, x, y, r, roll: turn, hours: t, blur, noise: 0.02, seed: i as u32 * 7919 });
            let part = Part::new((w, h), &data, (x + 0.02 * wobble(1.7), y - 0.02 * wobble(2.9), r), flipped);
            (Frame { time: t * 3600.0, quality: 2.0 - blur, flipped, part }, roll(t) - roll(0.0))
        };
        (0..n).into_par_iter().map(one).collect::<Vec<_>>().into_iter().unzip()
    }

    fn worst(r: &Rolls, truth: &[f64]) -> f64 {
        r.angles.iter().zip(truth).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn a_slow_turn_is_told_from_that_of_the_sun() {
        let (frames, truth) = day(&HALPHA, 90, 6.0, 3.5, |t| -0.35 * t + if t > 3.5 { 0.8 } else { 0.0 });
        let r = measure(&frames).unwrap();
        println!("{} noise {} axis {:?}", worst(&r, &truth), r.noise, r.axis);
        assert!(worst(&r, &truth) < 0.2, "{}", worst(&r, &truth));
        assert!((r.axis.unwrap() - 24.0).abs() < 6.0, "{:?}", r.axis);
    }

    #[test]
    fn a_camera_turned_by_hand_is_a_jump() {
        let (mut frames, truth) = day(&HALPHA, 80, 5.0, 9.0, |t| if t > 2.0 { 11.0 } else { 0.0 });
        frames[50].quality = -1.0;
        let r = measure(&frames).unwrap();
        println!("{} noise {}", worst(&r, &truth), r.noise);
        assert!(worst(&r, &truth) < 0.2, "{}", worst(&r, &truth));
    }

    #[test]
    fn nothing_is_told_from_an_empty_disc_or_a_strip() {
        let empty = |i: usize| {
            let grain = |k: usize| ((k as u32 ^ (i as u32 * 7717)).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.0;
            let data: Vec<f32> = (0..290 * 220).map(|k| 0.8 + 0.02 * grain(k)).collect();
            let part = Part::new((290, 220), &data, (150.0, 5.0, 184.0), false);
            Frame { time: i as f64 * 600.0, quality: 1.0, flipped: false, part }
        };
        let frames: Vec<Frame> = (0..30).map(empty).collect();
        assert_eq!(measure(&frames), None);
        assert!(Part::new((300, 40), &[1.0; 12_000], (150.0, -100.0, 200.0), false).is_none());
    }
}
