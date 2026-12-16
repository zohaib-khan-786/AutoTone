//! Reference implementation of pipeline stage D1 (vibrance + saturation in OKLCH).
//!
//! Spec: docs/03-IMAGE-PIPELINE-SPEC.md §5 D1, plan: docs/plans/P1-2-D1-vibrance-saturation.md.
//!
//! This file is SELF-CONTAINED so it can be compiled and tested on its own. To integrate into
//! `at-pipeline-ref`, replace the private helpers `rec2020_to_srgb`, `srgb_to_rec2020`,
//! `srgb_to_oklab` and `oklab_to_srgb` with the equivalents from `at-color` (matrices derived from
//! primaries) and keep everything else. The test module is written against the public API
//! (`d1_pixel`, `CmaxTable`, `skin_gain`) so it can be moved to `tests/d1.rs` unchanged.
//!
//! Working space: linear Rec.2020, f32. Gamut used for Cmax: linear sRGB.
//!
//! Decisions recorded for ADR 0006:
//! * Negative vibrance uses the mirrored weight `(C/Cmax)^2` (saturated colours are muted more).
//! * `g_skin` (0.5 at the band centre, 1 outside, raised cosine) is applied to both signs.
//! * Output is `in + (recon(L,C',h) - recon(L,C,h))`, so the OKLab round-trip error cancels and
//!   `C' == C` returns the input (almost) exactly. Pixels with C < 1e-4 are returned untouched.

use std::sync::OnceLock;

/// Skin hue band in OKLCH degrees. INITIAL VALUES (docs/03 D1) — calibrate on a skin-tone set.
pub const SKIN_CENTER_DEG: f32 = 55.0;
pub const SKIN_HALF_WIDTH_DEG: f32 = 25.0;
/// Weight multiplier at the band centre (docs/03 D1: 0.5).
pub const SKIN_MIN_GAIN: f32 = 0.5;

/// Chroma below which hue is undefined and the pixel is returned untouched.
pub const ACHROMATIC_EPS: f32 = 1e-4;

pub const CMAX_N_L: usize = 64;
pub const CMAX_N_H: usize = 64;
const GAMUT_EPS: f32 = 1e-4;
const CMAX_SEARCH_MAX: f32 = 0.5;
const CMAX_ITERS: usize = 24;

// ---------------------------------------------------------------------------------------------
// Colour helpers (replace with at-color when integrating)
// ---------------------------------------------------------------------------------------------

/// Linear Rec.2020 -> linear sRGB (D65), BT.2087 matrix.
const R2020_TO_SRGB: [[f32; 3]; 3] = [
    [1.660_491, -0.587_641, -0.072_850],
    [-0.124_550, 1.132_9, -0.008_349],
    [-0.018_151, -0.100_579, 1.118_73],
];
/// Linear sRGB -> linear Rec.2020 (D65).
const SRGB_TO_R2020: [[f32; 3]; 3] = [
    [0.627_404, 0.329_283, 0.043_313],
    [0.069_097, 0.919_540, 0.011_362],
    [0.016_391, 0.088_013, 0.895_595],
];

fn mul3(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

pub fn rec2020_to_srgb(c: [f32; 3]) -> [f32; 3] {
    mul3(&R2020_TO_SRGB, c)
}
pub fn srgb_to_rec2020(c: [f32; 3]) -> [f32; 3] {
    mul3(&SRGB_TO_R2020, c)
}

/// Linear sRGB -> OKLab (Ottosson).
pub fn srgb_to_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = 0.412_221_47 * c[0] + 0.536_332_55 * c[1] + 0.051_445_995 * c[2];
    let m = 0.211_903_5 * c[0] + 0.680_699_5 * c[1] + 0.107_396_96 * c[2];
    let s = 0.088_302_46 * c[0] + 0.281_718_85 * c[1] + 0.629_978_7 * c[2];
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// OKLab -> linear sRGB.
pub fn oklab_to_srgb(lab: [f32; 3]) -> [f32; 3] {
    let l = lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2];
    let m = lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2];
    let s = lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// Linear Rec.2020 -> (L, C, h in degrees [0, 360)).
#[allow(dead_code)]
pub fn rec2020_to_oklch(rgb: [f32; 3]) -> [f32; 3] {
    let lab = srgb_to_oklab(rec2020_to_srgb(rgb));
    let c = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
    let h = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
    [lab[0], c, h]
}

/// (L, C, h degrees) -> linear Rec.2020.
#[allow(dead_code)]
pub fn oklch_to_rec2020(lch: [f32; 3]) -> [f32; 3] {
    let h = lch[2].to_radians();
    let lab = [lch[0], lch[1] * h.cos(), lch[1] * h.sin()];
    srgb_to_rec2020(oklab_to_srgb(lab))
}

fn oklch_to_srgb(l: f32, c: f32, h_deg: f32) -> [f32; 3] {
    let h = h_deg.to_radians();
    oklab_to_srgb([l, c * h.cos(), c * h.sin()])
}

fn in_srgb_gamut(c: [f32; 3]) -> bool {
    c.iter()
        .all(|&v| (-GAMUT_EPS..=1.0 + GAMUT_EPS).contains(&v))
}

// ---------------------------------------------------------------------------------------------
// Skin protection
// ---------------------------------------------------------------------------------------------

/// `g_skin(h)`: 1 outside the skin band, `SKIN_MIN_GAIN` at its centre, raised-cosine in between.
pub fn skin_gain(h_deg: f32) -> f32 {
    let mut d = (h_deg - SKIN_CENTER_DEG).rem_euclid(360.0);
    if d > 180.0 {
        d = 360.0 - d;
    }
    if d >= SKIN_HALF_WIDTH_DEG {
        return 1.0;
    }
    let bump = 0.5 * (1.0 + (std::f32::consts::PI * d / SKIN_HALF_WIDTH_DEG).cos()); // 1 at centre, 0 at edge
    1.0 - (1.0 - SKIN_MIN_GAIN) * bump
}

// ---------------------------------------------------------------------------------------------
// Cmax(L, h) table for the sRGB gamut
// ---------------------------------------------------------------------------------------------

/// Largest in-gamut chroma found by bisection for exactly (l, h).
pub fn cmax_search(l: f32, h_deg: f32) -> f32 {
    if l <= 0.0 || l >= 1.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0f32, CMAX_SEARCH_MAX);
    for _ in 0..CMAX_ITERS {
        let mid = 0.5 * (lo + hi);
        if in_srgb_gamut(oklch_to_srgb(l, mid, h_deg)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

pub struct CmaxTable {
    data: Vec<f32>, // CMAX_N_L * CMAX_N_H, row = L index, column = hue index
}

impl CmaxTable {
    pub fn build() -> Self {
        let mut data = Vec::with_capacity(CMAX_N_L * CMAX_N_H);
        for il in 0..CMAX_N_L {
            let l = il as f32 / (CMAX_N_L - 1) as f32;
            for ih in 0..CMAX_N_H {
                let h = 360.0 * ih as f32 / CMAX_N_H as f32;
                data.push(cmax_search(l, h));
            }
        }
        Self { data }
    }

    /// Process-wide table (built once).
    pub fn global() -> &'static CmaxTable {
        static T: OnceLock<CmaxTable> = OnceLock::new();
        T.get_or_init(CmaxTable::build)
    }

    #[allow(dead_code)]
    pub fn l_of(il: usize) -> f32 {
        il as f32 / (CMAX_N_L - 1) as f32
    }
    #[allow(dead_code)]
    pub fn h_of(ih: usize) -> f32 {
        360.0 * ih as f32 / CMAX_N_H as f32
    }
    pub fn node(&self, il: usize, ih: usize) -> f32 {
        self.data[il * CMAX_N_H + ih]
    }

    /// Bilinear lookup; L clamped to [0, 1], hue wraps.
    pub fn lookup(&self, l: f32, h_deg: f32) -> f32 {
        let lf = l.clamp(0.0, 1.0) * (CMAX_N_L - 1) as f32;
        let il0 = (lf.floor() as usize).min(CMAX_N_L - 2);
        let tl = lf - il0 as f32;
        let hf = h_deg.rem_euclid(360.0) / 360.0 * CMAX_N_H as f32;
        let ih0 = (hf.floor() as usize) % CMAX_N_H;
        let ih1 = (ih0 + 1) % CMAX_N_H;
        let th = hf - hf.floor();
        let a = self.node(il0, ih0) * (1.0 - th) + self.node(il0, ih1) * th;
        let b = self.node(il0 + 1, ih0) * (1.0 - th) + self.node(il0 + 1, ih1) * th;
        a * (1.0 - tl) + b * tl
    }
}

// ---------------------------------------------------------------------------------------------
// The stage
// ---------------------------------------------------------------------------------------------

/// Apply D1 to one linear-Rec.2020 pixel. `saturation` and `vibrance` are in [-100, 100].
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn d1_pixel(rgb: [f32; 3], saturation: f32, vibrance: f32, cmax: &CmaxTable) -> [f32; 3] {
    // Neutral short-circuit: must test BOTH sliders; exact identity.
    if saturation == 0.0 && vibrance == 0.0 {
        return rgb;
    }
    // Work in Cartesian OKLab: hue is unchanged by D1, so scale (a, b) instead of rebuilding from
    // (C, h) with sin/cos. Hue is only needed for the Cmax lookup and the skin weight.
    let lab = srgb_to_oklab(rec2020_to_srgb(rgb));
    let c = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
    if !(c >= ACHROMATIC_EPS) {
        return rgb; // achromatic (or NaN chroma): hue undefined, nothing to scale
    }
    let h = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
    let s = saturation / 100.0;
    let v = vibrance / 100.0;
    let cm = cmax.lookup(lab[0], h).max(1e-6);
    let r = (c / cm).clamp(0.0, 1.0);
    let w = if v >= 0.0 {
        (1.0 - r) * (1.0 - r)
    } else {
        r * r
    } * skin_gain(h);
    let factor = ((1.0 + s) * (1.0 + v * w)).max(0.0);
    // Round-trip-error-cancelling output: out = in + recon(scaled) - recon(original); both
    // reconstructions carry the same error, so a factor of 1 returns the input.
    let scaled = oklab_to_srgb([lab[0], lab[1] * factor, lab[2] * factor]);
    let orig = oklab_to_srgb(lab);
    let d = srgb_to_rec2020([
        scaled[0] - orig[0],
        scaled[1] - orig[1],
        scaled[2] - orig[2],
    ]);
    [rgb[0] + d[0], rgb[1] + d[1], rgb[2] + d[2]]
}

// ---------------------------------------------------------------------------------------------
// Tests (derived from docs/plans/P1-2-D1-vibrance-saturation.md §3)
// ---------------------------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 40) as f32) / (1u64 << 24) as f32
        }
        fn range(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * self.next()
        }
    }

    fn table() -> &'static CmaxTable {
        CmaxTable::global()
    }

    fn hue_diff(a: f32, b: f32) -> f32 {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    }

    #[test]
    fn matrices_are_inverses() {
        for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.2, 0.5, 0.9]] {
            let r = srgb_to_rec2020(rec2020_to_srgb(v));
            for i in 0..3 {
                assert!((r[i] - v[i]).abs() < 2e-5, "{r:?} vs {v:?}");
            }
        }
    }

    #[test]
    fn oklab_white_is_neutral() {
        let lab = srgb_to_oklab([1.0, 1.0, 1.0]);
        assert!(
            (lab[0] - 1.0).abs() < 1e-4 && lab[1].abs() < 1e-4 && lab[2].abs() < 1e-4,
            "{lab:?}"
        );
    }

    #[test]
    fn d1_identity_at_neutral() {
        let mut rng = Rng(0x1234_5678_9abc_def1);
        for _ in 0..5000 {
            let p = [
                rng.range(-0.1, 4.0),
                rng.range(-0.1, 4.0),
                rng.range(-0.1, 4.0),
            ];
            let o = d1_pixel(p, 0.0, 0.0, table());
            assert_eq!(o.map(f32::to_bits), p.map(f32::to_bits));
        }
    }

    #[test]
    fn d1_saturation_minus100_is_gray() {
        let mut rng = Rng(42);
        for _ in 0..3000 {
            let p = [
                rng.range(0.02, 0.9),
                rng.range(0.02, 0.9),
                rng.range(0.02, 0.9),
            ];
            let before = rec2020_to_oklch(p);
            let o = d1_pixel(p, -100.0, 0.0, table());
            let after = rec2020_to_oklch(o);
            assert!(after[1] <= 2e-5, "chroma {} for {p:?}", after[1]);
            assert!(
                (after[0] - before[0]).abs() < 1e-4,
                "L moved {} -> {}",
                before[0],
                after[0]
            );
        }
    }

    #[test]
    fn d1_saturation_gain_is_one_plus_s() {
        let mut rng = Rng(7);
        for _ in 0..3000 {
            let p = [
                rng.range(0.05, 0.8),
                rng.range(0.05, 0.8),
                rng.range(0.05, 0.8),
            ];
            let [l0, c0, _] = rec2020_to_oklch(p);
            if c0 < 0.02 {
                continue;
            }
            for s in [-60.0f32, -20.0, 25.0, 60.0, 100.0] {
                let o = d1_pixel(p, s, 0.0, table());
                let [l1, c1, _] = rec2020_to_oklch(o);
                let want = c0 * (1.0 + s / 100.0);
                assert!((c1 - want).abs() < 1e-4, "s={s} C {c0}->{c1} want {want}");
                assert!((l1 - l0).abs() < 1e-4);
            }
            // monotone in slider
            let c_lo = rec2020_to_oklch(d1_pixel(p, -30.0, 0.0, table()))[1];
            let c_hi = rec2020_to_oklch(d1_pixel(p, 30.0, 0.0, table()))[1];
            assert!(c_hi >= c_lo);
        }
    }

    #[test]
    fn d1_hue_and_lightness_preserved() {
        let mut rng = Rng(99);
        let mut checked = 0;
        for _ in 0..6000 {
            let p = [
                rng.range(0.02, 0.9),
                rng.range(0.02, 0.9),
                rng.range(0.02, 0.9),
            ];
            let before = rec2020_to_oklch(p);
            let s = rng.range(-100.0, 100.0);
            let v = rng.range(-100.0, 100.0);
            let after = rec2020_to_oklch(d1_pixel(p, s, v, table()));
            if before[1] < 0.02 || after[1] < 0.02 {
                continue;
            }
            checked += 1;
            assert!(
                hue_diff(before[2], after[2]) < 0.1,
                "hue {} -> {} (s={s}, v={v})",
                before[2],
                after[2]
            );
            assert!((before[0] - after[0]).abs() < 1e-4);
        }
        assert!(checked > 2000);
    }

    #[test]
    fn d1_neutral_grays_unchanged() {
        for g in [0.0f32, 1e-4, 0.05, 0.18, 0.5, 1.0, 3.0] {
            for (s, v) in [
                (100.0, 0.0),
                (-100.0, 0.0),
                (0.0, 100.0),
                (0.0, -100.0),
                (60.0, 60.0),
            ] {
                let p = [g, g, g];
                let o = d1_pixel(p, s, v, table());
                for i in 0..3 {
                    assert!((o[i] - p[i]).abs() <= 1e-6, "gray {g} s={s} v={v} -> {o:?}");
                }
            }
        }
    }

    /// Build a pixel at (L, C = k * Cmax(L,h), h) in linear Rec.2020 and return (pixel, C).
    fn pixel_at(l: f32, h: f32, k: f32) -> ([f32; 3], f32) {
        let cm = table().lookup(l, h);
        let c = k * cm;
        (oklch_to_rec2020([l, c, h]), c)
    }

    #[test]
    fn d1_vibrance_prefers_low_chroma() {
        let (lo_px, lo_c) = pixel_at(0.6, 200.0, 0.3);
        let (hi_px, hi_c) = pixel_at(0.6, 200.0, 0.9);
        let gain_lo = rec2020_to_oklch(d1_pixel(lo_px, 0.0, 100.0, table()))[1] / lo_c;
        let gain_hi = rec2020_to_oklch(d1_pixel(hi_px, 0.0, 100.0, table()))[1] / hi_c;
        assert!(
            (gain_lo - 1.49).abs() < 0.05,
            "gain at 0.3*Cmax = {gain_lo}"
        );
        assert!(
            (gain_hi - 1.01).abs() < 0.05,
            "gain at 0.9*Cmax = {gain_hi}"
        );
        assert!(gain_lo > gain_hi + 0.3);
    }

    #[test]
    fn d1_vibrance_skin_protection() {
        // Same relative chroma k at a skin hue and a non-skin hue; the extra gain must differ by g_skin.
        for (h_skin, h_other) in [(55.0f32, 200.0f32), (55.0, 280.0)] {
            let k = 0.4;
            let (p_s, c_s) = pixel_at(0.65, h_skin, k);
            let (p_o, c_o) = pixel_at(0.65, h_other, k);
            let extra_s = rec2020_to_oklch(d1_pixel(p_s, 0.0, 100.0, table()))[1] / c_s - 1.0;
            let extra_o = rec2020_to_oklch(d1_pixel(p_o, 0.0, 100.0, table()))[1] / c_o - 1.0;
            let ratio = extra_s / extra_o;
            assert!(
                (ratio - SKIN_MIN_GAIN).abs() < 0.02,
                "ratio {ratio} for hues {h_skin}/{h_other}"
            );
        }
        assert!((skin_gain(55.0) - 0.5).abs() < 1e-6);
        assert_eq!(skin_gain(55.0 + 25.0), 1.0);
        assert_eq!(skin_gain(200.0), 1.0);
        assert!((skin_gain(0.0 + 360.0 + 55.0) - 0.5).abs() < 1e-6); // wrap
    }

    #[test]
    fn d1_vibrance_zero_gain_at_gamut_boundary() {
        for h in [20.0f32, 110.0, 200.0, 300.0] {
            let (p, c) = pixel_at(0.6, h, 1.0);
            let after = rec2020_to_oklch(d1_pixel(p, 0.0, 100.0, table()))[1];
            assert!((after - c).abs() < 1e-4, "h={h}: C {c} -> {after}");
        }
    }

    #[test]
    fn d1_negative_vibrance_mutes_saturated_more() {
        let (lo_px, lo_c) = pixel_at(0.6, 200.0, 0.2);
        let (hi_px, hi_c) = pixel_at(0.6, 200.0, 0.9);
        let g_lo = rec2020_to_oklch(d1_pixel(lo_px, 0.0, -100.0, table()))[1] / lo_c;
        let g_hi = rec2020_to_oklch(d1_pixel(hi_px, 0.0, -100.0, table()))[1] / hi_c;
        assert!(g_hi < g_lo, "{g_hi} vs {g_lo}");
        assert!(g_hi >= 0.0);
    }

    #[test]
    fn d1_no_nan_inf() {
        let mut rng = Rng(2024);
        let extremes = [-100.0f32, -50.0, 0.0, 50.0, 100.0];
        for _ in 0..4000 {
            let p = [
                rng.range(-0.1, 100.0),
                rng.range(-0.1, 100.0),
                rng.range(-0.1, 100.0),
            ];
            for &s in &extremes {
                for &v in &extremes {
                    let o = d1_pixel(p, s, v, table());
                    assert!(
                        o.iter().all(|x| x.is_finite()),
                        "{p:?} s={s} v={v} -> {o:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn d1_cmax_table_is_gamut_boundary() {
        // Grid nodes: in gamut at Cmax, out of gamut at Cmax + 0.01.
        let t = table();
        let mut checked = 0;
        for il in 1..CMAX_N_L - 1 {
            for ih in (0..CMAX_N_H).step_by(3) {
                let (l, h, cm) = (CmaxTable::l_of(il), CmaxTable::h_of(ih), t.node(il, ih));
                assert!(
                    in_srgb_gamut(oklch_to_srgb(l, cm, h)),
                    "node ({il},{ih}) Cmax={cm} not in gamut"
                );
                assert!(
                    !in_srgb_gamut(oklch_to_srgb(l, cm + 0.01, h)),
                    "node ({il},{ih}) Cmax+0.01 still in gamut"
                );
                checked += 1;
            }
        }
        assert!(checked > 1000);
        assert_eq!(t.node(0, 10), 0.0);
        assert_eq!(t.node(CMAX_N_L - 1, 10), 0.0);
    }

    #[test]
    fn d1_cmax_interpolation_is_close_to_exact() {
        // Off-grid lookups must agree with a fresh bisection to within the table resolution.
        let mut rng = Rng(5);
        let mut worst = 0.0f32;
        for _ in 0..400 {
            let l = rng.range(0.1, 0.9);
            let h = rng.range(0.0, 360.0);
            let exact = cmax_search(l, h);
            let interp = table().lookup(l, h);
            worst = worst.max((exact - interp).abs());
        }
        // Measured (OKLab C units, Cmax range ~0..0.32): 64x64 table -> worst ~0.041 near gamut cusps,
        // 128x128 -> ~0.028, 256x256 -> ~0.009. The limit below documents the 64x64 behaviour; raise
        // CMAX_N_L/CMAX_N_H if vibrance shows banding near cusps (cost: table build time only).
        assert!(worst < 0.05, "worst interpolation error {worst}");
        println!("worst off-grid Cmax interpolation error: {worst}");
    }
}
