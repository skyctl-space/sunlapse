//! Curves through points.

/// How the points are joined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Join {
    Straight,
    /// Catmull-Rom with a parabola in the first and the last piece: ImPPG's smooth curve. It stays close to the points.
    #[default]
    Smooth,
    /// H. Akima, J. ACM 17 (1970), and with fewer than five points a natural cubic spline: PixInsight's curves.
    Akima,
    /// The first and the last point joined by a power, whose exponent is one over this.
    Gamma(f32),
}

/// Brightness in, brightness out, both 0 to 1. Before the first and after the last point it is level.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// By rising x, no two the same.
    points: Vec<(f32, f32)>,
    /// How steep the curve is in each point.
    slopes: Vec<f64>,
    join: Join,
}

/// Points nearer than this in x cannot be told apart.
const NEAR: f32 = 1e-5;

impl Default for Curve {
    fn default() -> Curve {
        Curve::new(&[(0.0, 0.0), (1.0, 1.0)], Join::Smooth)
    }
}

impl Curve {
    /// Points in any order; numbers that are none are left out, and so is the second of two points above each other. Without points, a
    /// curve that changes nothing.
    pub fn new(points: &[(f32, f32)], join: Join) -> Curve {
        let mut p: Vec<_> = points.iter().copied().filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.dedup_by(|b, a| b.0 - a.0 < NEAR);
        if p.is_empty() {
            p = vec![(0.0, 0.0), (1.0, 1.0)];
        }
        let slopes = slopes(&p, join);
        Curve { points: p, slopes, join }
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    pub fn join(&self) -> Join {
        self.join
    }

    /// Whether it leaves every brightness as it is.
    pub fn is_neutral(&self) -> bool {
        let straight = self.points.iter().all(|p| p.0 == p.1) && !matches!(self.join, Join::Gamma(g) if g != 1.0);
        straight && self.points.first().is_some_and(|p| p.0 <= 0.0) && self.points.last().is_some_and(|p| p.0 >= 1.0)
    }

    pub fn at(&self, x: f32) -> f32 {
        let p = &self.points;
        let (first, last) = (p[0], p[p.len() - 1]);
        if x <= first.0 || p.len() == 1 {
            return first.1.clamp(0.0, 1.0);
        }
        if x >= last.0 {
            return last.1.clamp(0.0, 1.0);
        }
        if let Join::Gamma(g) = self.join {
            let t = (x - first.0) / (last.0 - first.0);
            return (first.1 + (last.1 - first.1) * t.powf(1.0 / g.max(1e-3))).clamp(0.0, 1.0);
        }
        let k = p.partition_point(|p| p.0 <= x) - 1;
        let ((x0, y0), (x1, y1)) = (p[k], p[k + 1]);
        let (wide, y0, y1) = ((x1 - x0) as f64, y0 as f64, y1 as f64);
        let t = (x - x0) as f64 / wide;
        let y = match self.join {
            Join::Straight => y0 + (y1 - y0) * t,
            _ => {
                let (m0, m1) = (self.slopes[k] * wide, self.slopes[k + 1] * wide);
                let (t2, t3) = (t * t, t * t * t);
                y0 * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + y1 * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2)
            }
        };
        (y as f32).clamp(0.0, 1.0)
    }

    pub fn table(&self) -> Table {
        // the ends of a curve can be steep: a point at 0.005 is common for prominences
        Table((0..=Table::STEPS + 1).map(|i| self.at(i as f32 / Table::STEPS as f32)).collect())
    }
}

/// A curve prepared for many pixels.
pub struct Table(Vec<f32>);

impl Table {
    const STEPS: usize = 1 << 15;

    pub fn at(&self, v: f32) -> f32 {
        let x = v.clamp(0.0, 1.0) * Self::STEPS as f32;
        let i = x as usize;
        let (a, b) = (self.0[i], self.0[i + 1]);
        a + (b - a) * (x - i as f32)
    }
}

fn slopes(p: &[(f32, f32)], join: Join) -> Vec<f64> {
    let n = p.len();
    if n < 2 || matches!(join, Join::Straight | Join::Gamma(_)) {
        return vec![0.0; n];
    }
    let (x, y): (Vec<f64>, Vec<f64>) = p.iter().map(|p| (p.0 as f64, p.1 as f64)).unzip();
    let wide: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let rise: Vec<f64> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / wide[i]).collect();
    if n == 2 {
        return vec![rise[0]; 2];
    }
    match join {
        Join::Akima if n >= 5 => {
            // two more pieces at each end, by Akima's rule
            let mut m = vec![0.0; n + 3];
            m[2..n + 1].copy_from_slice(&rise);
            (m[1], m[0]) = (2.0 * m[2] - m[3], 3.0 * m[2] - 2.0 * m[3]);
            (m[n + 1], m[n + 2]) = (2.0 * m[n] - m[n - 1], 3.0 * m[n] - 2.0 * m[n - 1]);
            (0..n)
                .map(|i| {
                    let (a, b) = ((m[i + 3] - m[i + 2]).abs(), (m[i + 1] - m[i]).abs());
                    if a + b < 1e-12 {
                        (m[i + 1] + m[i + 2]) / 2.0
                    } else {
                        (a * m[i + 1] + b * m[i + 2]) / (a + b)
                    }
                })
                .collect()
        }
        Join::Akima => {
            // natural spline: the slopes solve a system with three diagonals
            let (mut diag, mut right) = (vec![2.0; n], vec![0.0; n]);
            let (mut above, mut below) = (vec![1.0; n], vec![1.0; n]);
            (right[0], right[n - 1]) = (3.0 * rise[0], 3.0 * rise[n - 2]);
            for i in 1..n - 1 {
                (below[i], above[i]) = (1.0 / wide[i - 1], 1.0 / wide[i]);
                diag[i] = 2.0 * (below[i] + above[i]);
                right[i] = 3.0 * (rise[i - 1] * below[i] + rise[i] * above[i]);
            }
            for i in 1..n {
                let k = below[i] / diag[i - 1];
                diag[i] -= k * above[i - 1];
                right[i] -= k * right[i - 1];
            }
            for i in (0..n).rev() {
                let next = if i + 1 < n { above[i] * right[i + 1] } else { 0.0 };
                right[i] = (right[i] - next) / diag[i];
            }
            right
        }
        _ => {
            let mut m = vec![0.0; n];
            for i in 1..n - 1 {
                m[i] = (y[i + 1] - y[i - 1]) / (x[i + 1] - x[i - 1]);
            }
            m[0] = 2.0 * rise[0] - m[1];
            m[n - 1] = 2.0 * rise[n - 2] - m[n - 2];
            m
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISC: [(f32, f32); 8] =
        [(0.0, 0.0), (0.00493, 0.04286), (0.0312, 0.56905), (0.0821, 0.80714), (0.32184, 0.87619), (0.59606, 0.55952), (0.82759, 0.2119), (1.0, 0.0)];

    #[test]
    fn a_smooth_curve_is_the_one_that_imppg_draws() {
        // read from a ramp that ImPPG 2.1 processed with these points, at every sixteenth
        let seen = [
            0.0,
            0.766_550_4,
            0.846_580_7,
            0.882_928_5,
            0.89421374,
            0.88040936,
            0.83936936,
            0.7731266,
            0.691_597_8,
            0.604_802_5,
            0.51986545,
            0.42598265,
            0.32765552,
            0.23319599,
            0.14826491,
            0.07059553,
            0.0,
        ];
        let c = Curve::new(&DISC, Join::Smooth);
        let t = c.table();
        for (i, v) in seen.iter().enumerate() {
            let x = i as f32 / 16.0;
            assert!((c.at(x) - v).abs() < 1e-5 && (t.at(x) - v).abs() < 1e-5, "{x}: {} {v}", c.at(x));
        }
    }

    #[test]
    fn every_curve_goes_through_its_points_and_is_level_outside() {
        for join in [Join::Straight, Join::Smooth, Join::Akima] {
            for n in 1..=DISC.len() {
                let c = Curve::new(&DISC[..n], join);
                assert!(DISC[..n].iter().all(|p| (c.at(p.0) - p.1).abs() < 1e-5), "{join:?} {n}");
                assert_eq!((c.at(-1.0), c.at(2.0)), (DISC[0].1, DISC[n - 1].1));
            }
        }
    }

    #[test]
    fn a_natural_spline_with_three_points() {
        // the red curve of a PixInsight process; the values are from another implementation (SciPy)
        let c = Curve::new(&[(0.0, 0.0), (0.26694, 0.49078), (1.0, 1.0)], Join::Akima);
        for (x, y) in [(0.1, 0.196979), (0.5, 0.764783), (0.75, 0.918964)] {
            assert!((c.at(x) - y).abs() < 1e-5, "{x}: {}", c.at(x));
        }
    }

    #[test]
    fn akimas_spline_with_six_points() {
        let p = [(0.0, 0.0), (0.1, 0.3), (0.3, 0.35), (0.6, 0.7), (0.8, 0.72), (1.0, 1.0)];
        let c = Curve::new(&p, Join::Akima);
        for (x, y) in [0.05, 0.2, 0.5, 0.7, 0.9].into_iter().zip([0.19296875, 0.325_675_5, 0.59724487, 0.710_991_2, 0.825_897_9]) {
            assert!((c.at(x) - y).abs() < 1e-5, "{x}: {} {y}", c.at(x));
        }
    }

    #[test]
    fn a_gamma_curve_and_points_that_make_no_sense() {
        let c = Curve::new(&[(0.0, 0.0), (1.0, 1.0)], Join::Gamma(2.0));
        assert!((c.at(0.25) - 0.5).abs() < 1e-6 && !c.is_neutral());
        assert!(Curve::default().is_neutral() && Curve::new(&[], Join::Smooth).is_neutral() && !Curve::new(&[(0.0, 0.1)], Join::Smooth).is_neutral());
        let c = Curve::new(&[(0.5, 0.2), (f32::NAN, 0.0), (0.1, 0.9), (0.5, 0.8)], Join::Smooth);
        assert_eq!(c.points(), [(0.1, 0.9), (0.5, 0.2)]);
    }
}
