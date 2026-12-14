//! Dense 3×3 matrix helpers.
//!
//! Matrices are stored as `f32` because that is the pipeline's working
//! precision (docs/03 §1), but every construction and inversion is done in
//! `f64` first so the committed constants are not limited by float rounding.

/// Row-major 3×3 matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    /// Row-major entries `m[row * 3 + col]`.
    pub m: [f32; 9],
}

impl Mat3 {
    /// The identity matrix.
    pub const IDENTITY: Mat3 = Mat3 {
        m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };

    /// Wrap already-computed row-major entries.
    pub const fn new(m: [f32; 9]) -> Self {
        Self { m }
    }

    /// Wrap `f64` row-major entries, rounding to `f32`.
    pub fn from_f64(m: [f64; 9]) -> Self {
        Self {
            m: [
                m[0] as f32,
                m[1] as f32,
                m[2] as f32,
                m[3] as f32,
                m[4] as f32,
                m[5] as f32,
                m[6] as f32,
                m[7] as f32,
                m[8] as f32,
            ],
        }
    }

    /// `self · other`.
    pub fn product(self, other: Mat3) -> Mat3 {
        let mut m = [0.0f32; 9];
        for r in 0..3 {
            for c in 0..3 {
                m[r * 3 + c] = (0..3).map(|k| self.m[r * 3 + k] * other.m[k * 3 + c]).sum();
            }
        }
        Mat3 { m }
    }

    /// `self · v`.
    pub fn apply(self, v: [f32; 3]) -> [f32; 3] {
        [
            self.m[0] * v[0] + self.m[1] * v[1] + self.m[2] * v[2],
            self.m[3] * v[0] + self.m[4] * v[1] + self.m[5] * v[2],
            self.m[6] * v[0] + self.m[7] * v[1] + self.m[8] * v[2],
        ]
    }

    /// The inverse, computed in `f64` from the `f32` entries.
    ///
    /// `None` when the matrix is singular to `f64` precision, so a degenerate
    /// set of primaries can never panic the caller (CLAUDE.md §6 rule 7).
    pub fn invert(self) -> Option<Mat3> {
        let m: [f64; 9] = self.m.map(f64::from);
        let [a, b, c, d, e, f, g, h, i] = m;

        let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        if !det.is_finite() || det.abs() < 1.0e-12 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Mat3::from_f64([
            (e * i - f * h) * inv,
            (c * h - b * i) * inv,
            (b * f - c * e) * inv,
            (f * g - d * i) * inv,
            (a * i - c * g) * inv,
            (c * d - a * f) * inv,
            (d * h - e * g) * inv,
            (b * g - a * h) * inv,
            (a * e - b * d) * inv,
        ]))
    }

    /// Largest absolute difference from the identity, used by tests.
    pub fn distance_from_identity(self) -> f32 {
        let mut worst = 0.0f32;
        for (idx, v) in self.m.iter().enumerate() {
            let expected = if idx % 4 == 0 { 1.0 } else { 0.0 };
            worst = worst.max((v - expected).abs());
        }
        worst
    }
}
