//! sRGB transfer functions (docs/03 §1: "sRGB OETF (piecewise)").
//!
//! Both directions clamp to `[0, 1]` and map non-finite input to `0`, so no
//! caller can push a NaN into the render (docs/09 §5 item 4).

/// sRGB electro-optical transfer function: linear light → encoded value.
///
/// Piecewise per IEC 61966-2-1:
/// `c <= 0.0031308 ? 12.92·c : 1.055·c^(1/2.4) − 0.055`.
///
/// The `[0, 1]` endpoints are returned exactly: the power branch evaluates
/// to `0.99999994` at `c = 1` in `f32`, which would leak into goldens.
pub fn encode_srgb(linear: f32) -> f32 {
    if !linear.is_finite() {
        return 0.0;
    }
    let c = linear.clamp(0.0, 1.0);
    if c <= 0.0 {
        return 0.0;
    }
    if c >= 1.0 {
        return 1.0;
    }
    let encoded = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    encoded.clamp(0.0, 1.0)
}

/// sRGB opto-electrical transfer function: encoded value → linear light.
///
/// The exact inverse of [`encode_srgb`] on `[0, 1]`.
pub fn decode_srgb(encoded: f32) -> f32 {
    if !encoded.is_finite() {
        return 0.0;
    }
    let c = encoded.clamp(0.0, 1.0);
    if c <= 0.0 {
        return 0.0;
    }
    if c >= 1.0 {
        return 1.0;
    }
    // Exactly `12.92 × 0.0031308`, the encode-side breakpoint, so the two
    // branches meet and encode/decode round-trip without a seam.
    if c <= 0.040_449_936 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
