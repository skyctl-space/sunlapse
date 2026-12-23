//! Turns in space. x goes to the right and y down, as in a picture; z goes towards the one who looks at it.

#[derive(Clone, Copy, Debug)]
pub struct Vec3(pub [f64; 3]);

/// A rotation.
#[derive(Clone, Copy, Debug)]
pub struct Mat(pub [[f64; 3]; 3]);

impl Vec3 {
    pub fn length(self) -> f64 {
        self.0.iter().map(|x| x * x).sum::<f64>().sqrt()
    }
    pub fn times(self, k: f64) -> Vec3 {
        Vec3(self.0.map(|x| x * k))
    }
}

impl Mat {
    /// Around the axis v by its length in radians (Rodrigues).
    pub fn turn(v: Vec3) -> Mat {
        let a = v.length();
        if a < 1e-15 {
            return Mat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        }
        let [x, y, z] = v.times(1.0 / a).0;
        let (s, c) = a.sin_cos();
        let k = 1.0 - c;
        Mat([
            [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
            [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
            [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
        ])
    }

    /// Around the line of sight, clockwise as it is seen, in degrees.
    pub fn rolled(degrees: f64) -> Mat {
        Mat::turn(Vec3([0.0, 0.0, degrees.to_radians()]))
    }

    pub fn of(&self, p: Vec3) -> Vec3 {
        Vec3(std::array::from_fn(|i| (0..3).map(|k| self.0[i][k] * p.0[k]).sum()))
    }

    /// First `other`, then this one.
    pub fn then_after(&self, other: &Mat) -> Mat {
        Mat(std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| self.0[i][k] * other.0[k][j]).sum())))
    }

    pub fn back(&self) -> Mat {
        Mat(std::array::from_fn(|i| std::array::from_fn(|j| self.0[j][i])))
    }

    /// The angle around the line of sight in degrees, when that is nearly all there is.
    pub fn roll(&self) -> f64 {
        (self.0[1][0] - self.0[0][1]).atan2(self.0[0][0] + self.0[1][1]).to_degrees()
    }

    /// The axis with the angle as its length, for turns of less than half a circle.
    pub fn axis(&self) -> Vec3 {
        let m = &self.0;
        let v = Vec3([(m[2][1] - m[1][2]) / 2.0, (m[0][2] - m[2][0]) / 2.0, (m[1][0] - m[0][1]) / 2.0]);
        let s = v.length();
        let a = s.atan2((m[0][0] + m[1][1] + m[2][2] - 1.0) / 2.0);
        if s < 1e-12 {
            v
        } else {
            v.times(a / s)
        }
    }
}

pub fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let x = solve(m.iter().map(|l| l.to_vec()).collect(), r.to_vec())?;
    Some([x[0], x[1], x[2]])
}

/// Gaussian elimination with pivoting.
pub fn solve(mut m: Vec<Vec<f64>>, mut r: Vec<f64>) -> Option<Vec<f64>> {
    let n = r.len();
    for i in 0..n {
        let k = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, k);
        r.swap(i, k);
        if m[i][i].abs() < 1e-12 {
            return None;
        }
        let top = m[i].clone();
        for j in i + 1..n {
            let f = m[j][i] / top[i];
            m[j].iter_mut().zip(&top).skip(i).for_each(|(x, t)| *x -= f * t);
            r[j] -= f * r[i];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (r[i] - (i + 1..n).map(|k| m[i][k] * x[k]).sum::<f64>()) / m[i][i];
    }
    Some(x)
}
