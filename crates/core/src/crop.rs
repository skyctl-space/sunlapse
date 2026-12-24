//! How much of the picture survives the alignment. The limb is kept in place, so what is left is the frame less the spread of the
//! disc's centre: one frame taken while the mount was bumped can cost a large part of every other one.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

impl Size {
    pub fn area(self) -> f64 {
        self.w as f64 * self.h as f64
    }
}

/// One frame: its index in the session, its size, and the disc's centre, after rotation.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub index: usize,
    pub size: Size,
    pub x: f64,
    pub y: f64,
}

/// The common area of the given frames once their limbs lie on each other.
pub fn common(pts: &[Point]) -> Size {
    let least = |v: fn(&Point) -> f64| pts.iter().map(v).reduce(f64::min).unwrap_or(0.0);
    let both = |a: f64, b: f64| (a + b).max(0.0).floor() as u32;
    Size { w: both(least(|p| p.x), least(|p| p.size.w as f64 - p.x)), h: both(least(|p| p.y), least(|p| p.size.h as f64 - p.y)) }
}

/// Every frame with the way it has to go to lie on the first one.
pub fn moves(pts: &[Point]) -> Vec<limb_align::Moved> {
    let Some(first) = pts.first() else { return vec![] };
    pts.iter().map(|p| ((p.size.w as usize, p.size.h as usize), (first.x - p.x, first.y - p.y))).collect()
}

/// The size that most of them have, and of equals the largest.
pub fn usual(all: impl Iterator<Item = Size>) -> Option<Size> {
    let mut all: Vec<Size> = all.collect();
    all.sort_by(|a, b| a.area().total_cmp(&b.area()).then(a.w.cmp(&b.w)));
    all.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map(|c| c[0])
}

/// The picture that is left when the frames are turned around the disc's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub size: Size,
    /// The first pixel, from the disc's middle.
    pub corner: (f64, f64),
    /// Only what is within this distance of the middle is in every frame. Beyond it there is nothing but sky, and that is made even.
    pub round: Option<f64>,
}

/// How far the disc's middle is from the nearest edge of the frame.
pub fn room(frame: Size, x: f64, y: f64) -> f64 {
    x.min(frame.w as f64 - 1.0 - x).min(y).min(frame.h as f64 - 1.0 - y)
}

/// `pts` has the disc's middle and the angle of every frame, `r` the disc's radius. While the frames are turned by a few degrees only, the
/// part that all of them have is a rectangle that is wide enough. With more it would cut the disc: then it is the circle that they share.
pub fn turned(r: f64, pts: &[(Point, f64)]) -> Turned {
    let half: Vec<(f64, f64, f64, f64)> = pts
        .iter()
        .map(|(p, a)| {
            let (s, c) = a.to_radians().sin_cos();
            (p.x.min(p.size.w as f64 - 1.0 - p.x), p.y.min(p.size.h as f64 - 1.0 - p.y), s.abs().max(1e-9), c.abs().max(1e-9))
        })
        .collect();
    let circle = pts.iter().map(|(p, _)| room(p.size, p.x, p.y)).fold(f64::MAX, f64::min).clamp(0.0, 1e5);
    let high = |a: f64| half.iter().map(|(x, y, s, c)| ((x - a * c) / s).min((y - a * s) / c)).fold(f64::MAX, f64::min).max(0.0);
    let area = |a: &f64| a * high(*a);
    let wide = pts.iter().map(|(p, _)| p.size.w).max().unwrap_or(0) as f64;
    let best = (1..400).map(|i| i as f64 / 400.0 * wide / 2.0).max_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or(0.0);
    let (a, b) = (best.floor(), high(best).floor());
    if a.min(b) >= circle.min(1.12 * r) - 1.0 && a * b >= 0.9 * circle * circle {
        return Turned { size: Size { w: 2 * a as u32, h: 2 * b as u32 }, corner: (0.5 - a, 0.5 - b), round: None };
    }
    let c = circle.floor();
    Turned { size: Size { w: 2 * c as u32, h: 2 * c as u32 }, corner: (0.5 - c, 0.5 - c), round: Some(c - 1.0) }
}

/// Frames worth dropping for the crop, with the area gained by each group, as a fraction of the area before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub indices: Vec<usize>,
    pub gain: f64,
    pub after: Size,
}

/// Picks the frames that cost the most, at most `budget` in all. The frames at one edge of the spread are taken together, because a bump
/// lasts for a few frames and dropping only one of them gains nothing. A group is dropped only when it gains at least `min_gain`.
pub fn worst(pts: &[Point], budget: usize, min_gain: f64) -> Vec<Drop> {
    let mut left = pts.to_vec();
    let mut out = vec![];
    let mut budget = budget.min(pts.len().saturating_sub(2));
    while budget > 0 {
        let before = common(&left).area();
        let mut best: Option<(f64, usize, Vec<Point>)> = None;
        let sides: [fn(&Point) -> f64; 4] = [|p| p.x, |p| -p.x, |p| p.y, |p| -p.y];
        for side in sides {
            let mut s = left.clone();
            s.sort_by(|a, b| side(a).total_cmp(&side(b)));
            for k in 1..=budget {
                let area = common(&s[k..]).area();
                let gain = if before > 0.0 {
                    area / before - 1.0
                } else if area > 0.0 {
                    f64::MAX
                } else {
                    0.0
                };
                if gain >= min_gain && best.as_ref().is_none_or(|b| gain / k as f64 > b.0) {
                    best = Some((gain / k as f64, k, s.clone()));
                }
            }
        }
        let Some((_, k, s)) = best else { break };
        let after = common(&s[k..]);
        out.push(Drop {
            indices: s[..k].iter().map(|p| p.index).collect(),
            gain: if before > 0.0 { after.area() / before - 1.0 } else { 1.0 },
            after,
        });
        left = s[k..].to_vec();
        budget -= k;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turning_field_keeps_the_whole_disc() {
        let f = Size { w: 1900, h: 1400 };
        let day = |span: f64| (0..50).map(|i| (Point { index: i, size: f, x: 950.0, y: 700.0 }, span * i as f64 / 49.0)).collect::<Vec<_>>();
        let (few, many) = (turned(560.0, &day(2.0)), turned(560.0, &day(140.0)));
        assert!(few.round.is_none() && few.size.w > 1700 && few.size.h > 1290, "{few:?}");
        assert!(many.round.is_some() && many.size.w == many.size.h && many.size.w > 1390, "{many:?}");
        // every pixel of the rectangle is in every frame
        for (_, a) in day(2.0) {
            let (s, c) = a.to_radians().sin_cos();
            let (x, y) = few.corner;
            assert!((c * x).abs() + (s * y).abs() <= 950.0 && (s * x).abs() + (c * y).abs() <= 700.0);
        }
    }

    const FRAME: Size = Size { w: 1000, h: 800 };

    fn steady(n: usize) -> Vec<Point> {
        (0..n).map(|i| Point { index: i, size: FRAME, x: 500.0 + (i % 5) as f64, y: 700.0 + (i % 3) as f64 }).collect()
    }

    #[test]
    fn a_steady_mount_loses_only_the_drift() {
        assert_eq!(common(&steady(50)), Size { w: 996, h: 798 });
        assert_eq!(usual([(5, 5), (9, 9), (5, 5), (9, 9), (1, 1)].into_iter().map(|(w, h)| Size { w, h })), Some(Size { w: 9, h: 9 }));
        assert!(worst(&steady(50), 5, 0.05).is_empty());
    }

    #[test]
    fn a_bump_of_several_frames_is_dropped_as_a_whole() {
        let mut p = steady(100);
        for (i, dx) in [(40, 300.0), (41, 280.0), (42, 290.0)] {
            p[i].x += dx;
        }
        let d = worst(&p, 5, 0.05);
        assert_eq!(d.len(), 1);
        let mut i = d[0].indices.clone();
        i.sort();
        assert_eq!(i, vec![40, 41, 42]);
        assert_eq!(d[0].after, Size { w: 996, h: 798 });
    }

    #[test]
    fn a_bump_longer_than_the_budget_is_kept() {
        let mut p = steady(100);
        p[40..50].iter_mut().for_each(|q| q.x += 300.0);
        assert!(worst(&p, 5, 0.05).is_empty());
    }
}
