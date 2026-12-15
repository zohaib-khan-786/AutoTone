//! RGB primaries and the matrices derived from them (docs/03 §1).
//!
//! Every RGB↔XYZ matrix is **computed** here from chromaticities — none is
//! typed from memory, which is what docs/03 §1 requires and what keeps the
//! Rec.2020 luminance row honest.

use crate::matrix::Mat3;

/// CIE 1931 xy chromaticity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chromaticity {
    /// x chromaticity coordinate.
    pub x: f64,
    /// y chromaticity coordinate.
    pub y: f64,
}

/// The three primaries and the white point of one RGB colour space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbPrimaries {
    /// Red primary.
    pub red: Chromaticity,
    /// Green primary.
    pub green: Chromaticity,
    /// Blue primary.
    pub blue: Chromaticity,
    /// White point.
    pub white: Chromaticity,
}

/// D65 white, CIE 1931 xy — the white point of sRGB, Display P3 and Rec. 2020
/// (docs/03 §1).
pub const D65: Chromaticity = Chromaticity {
    x: 0.3127,
    y: 0.3290,
};

/// D50 white, the ICC profile connection space white point.
pub const D50: Chromaticity = Chromaticity {
    x: 0.3457,
    y: 0.3585,
};

/// Adobe RGB (1998) primaries, D65 white.
pub const ADOBE_RGB: RgbPrimaries = RgbPrimaries {
    red: Chromaticity { x: 0.640, y: 0.330 },
    green: Chromaticity { x: 0.210, y: 0.710 },
    blue: Chromaticity { x: 0.150, y: 0.060 },
    white: D65,
};

/// sRGB / Rec. 709 primaries.
pub const SRGB: RgbPrimaries = RgbPrimaries {
    red: Chromaticity { x: 0.640, y: 0.330 },
    green: Chromaticity { x: 0.300, y: 0.600 },
    blue: Chromaticity { x: 0.150, y: 0.060 },
    white: D65,
};

/// Display P3 primaries — sRGB's transfer function on wider primaries
/// (docs/03 §1).
pub const DISPLAY_P3: RgbPrimaries = RgbPrimaries {
    red: Chromaticity { x: 0.680, y: 0.320 },
    green: Chromaticity { x: 0.265, y: 0.690 },
    blue: Chromaticity { x: 0.150, y: 0.060 },
    white: D65,
};

/// ITU-R BT.2020 primaries — the engine's working space (docs/03 §1).
pub const REC2020: RgbPrimaries = RgbPrimaries {
    red: Chromaticity { x: 0.708, y: 0.292 },
    green: Chromaticity { x: 0.170, y: 0.797 },
    blue: Chromaticity { x: 0.131, y: 0.046 },
    white: D65,
};

/// Bradford chromatic adaptation from one white point to another.
///
/// `None` when a chromaticity is degenerate. The Bradford cone-response matrix
/// is the one ICC profiles are built with, so a D50-adapted profile matrix
/// adapts back to D65 with its exact inverse here.
pub fn bradford_adapt(from: Chromaticity, to: Chromaticity) -> Option<Mat3> {
    const BRADFORD: [[f64; 3]; 3] = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];
    let cone = |c: Chromaticity| -> Option<[f64; 3]> {
        if !(c.y.is_finite() && c.y > 0.0) {
            return None;
        }
        let xyz = [c.x / c.y, 1.0, (1.0 - c.x - c.y) / c.y];
        let mut out = [0.0f64; 3];
        for (i, row) in BRADFORD.iter().enumerate() {
            out[i] = row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2];
        }
        Some(out)
    };
    let (src, dst) = (cone(from)?, cone(to)?);
    let mut scale = [0.0f64; 9];
    for i in 0..3 {
        scale[i * 3 + i] = dst[i] / src[i];
    }
    let mut bradford = [0.0f64; 9];
    for i in 0..3 {
        for j in 0..3 {
            bradford[i * 3 + j] = BRADFORD[i][j];
        }
    }
    let bradford = Mat3::from_f64(bradford);
    Some(
        bradford
            .invert()?
            .product(Mat3::from_f64(scale))
            .product(bradford),
    )
}

impl RgbPrimaries {
    /// Linear RGB → CIE XYZ, computed from the chromaticities.
    ///
    /// `None` when the primaries are degenerate (a zero `y`, or a singular
    /// system), so a bad constant fails loudly at the call site instead of
    /// panicking mid-render.
    pub fn rgb_to_xyz(&self) -> Option<Mat3> {
        self.matrices().map(|(to_xyz, _)| to_xyz)
    }

    /// CIE XYZ → linear RGB for the same primaries.
    pub fn xyz_to_rgb(&self) -> Option<Mat3> {
        self.matrices().map(|(_, to_rgb)| to_rgb)
    }

    /// Both matrices, so the inverse is always the exact inverse of the
    /// forward matrix that was actually computed.
    fn matrices(&self) -> Option<(Mat3, Mat3)> {
        let p = [self.red, self.green, self.blue];
        // Column i is the unscaled XYZ of primary i: (x/y, 1, (1-x-y)/y).
        let mut cols = [[0.0f64; 3]; 3];
        for (i, c) in p.iter().enumerate() {
            if !(c.y.is_finite() && c.y > 0.0) {
                return None;
            }
            cols[0][i] = c.x / c.y;
            cols[1][i] = 1.0;
            cols[2][i] = (1.0 - c.x - c.y) / c.y;
        }

        let w = self.white;
        if !(w.y.is_finite() && w.y > 0.0) {
            return None;
        }
        let white = [w.x / w.y, 1.0, (1.0 - w.x - w.y) / w.y];

        // Solve cols · s = white for the per-primary scale factors.
        let system = [
            [cols[0][0], cols[0][1], cols[0][2]],
            [cols[1][0], cols[1][1], cols[1][2]],
            [cols[2][0], cols[2][1], cols[2][2]],
        ];
        let s = solve3(system, white)?;

        let mut m = [0.0f64; 9];
        for i in 0..3 {
            m[i] = cols[0][i] * s[i];
            m[3 + i] = cols[1][i] * s[i];
            m[6 + i] = cols[2][i] * s[i];
        }
        let to_xyz = Mat3::from_f64(m);
        let to_rgb = to_xyz.invert()?;
        Some((to_xyz, to_rgb))
    }
}

/// Solve `a · x = b` for a 3×3 system in `f64`, by Gaussian elimination with
/// partial pivoting. `None` when the system is singular.
fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let mut m = [
        [a[0][0], a[0][1], a[0][2], b[0]],
        [a[1][0], a[1][1], a[1][2], b[1]],
        [a[2][0], a[2][1], a[2][2], b[2]],
    ];

    for col in 0..3 {
        let pivot = (col..3)
            .map(|r| (r, m[r][col].abs()))
            .filter(|(_, v)| v.is_finite())
            .max_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal))?
            .0;
        if m[pivot][col].abs() < 1.0e-12 {
            return None;
        }
        m.swap(col, pivot);
        let div = m[col][col];
        for entry in m[col].iter_mut() {
            *entry /= div;
        }
        for r in 0..3 {
            if r == col {
                continue;
            }
            let factor = m[r][col];
            for k in col..4 {
                m[r][k] -= factor * m[col][k];
            }
        }
    }

    let x = [m[0][3], m[1][3], m[2][3]];
    x.iter().all(|v| v.is_finite()).then_some(x)
}
