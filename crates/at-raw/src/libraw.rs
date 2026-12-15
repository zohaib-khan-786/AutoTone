//! The LibRaw decoder (P0-7).
//!
//! Output contract (docs/03 §3.1): scene-linear Rec.2020, 16-bit precision in
//! f32, as-shot white balance, camera matrix applied, DHT demosaic, no
//! auto-brighten, highlights clipped (our pipeline handles them later).

use std::ffi::{CStr, CString, c_char};
use std::path::Path;

use at_types::{CfaPattern, ColorSpace, ImageMeta, Orientation, SourceKind};

use crate::error::RawError;
use crate::ffi::{self, AtLibRawHandle, AtLibRawMeta};
use crate::{DecodeOptions, DecodedImage, RawBackend};

/// LibRaw tag this crate is built against (the submodule pin).
pub const LIBRAW_VERSION_PIN: &str = libraw_sys::LIBRAW_PINNED_VERSION;

/// The fixed LibRaw output parameters this build sets (docs/03 §3.1).
/// Field names mirror LibRaw's `libraw_output_params_t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputParams {
    /// Bits per sample of the processed image.
    pub output_bps: i32,
    /// LibRaw colour space index; `8` is Rec.2020 in 0.22.3.
    pub output_color: i32,
    /// Gamma curve inputs; `{1, 1}` means linear.
    pub gamm0: f64,
    /// Gamma curve inputs; `{1, 1}` means linear.
    pub gamm1: f64,
    /// `1`: never auto-brighten (our pipeline owns exposure).
    pub no_auto_bright: i32,
    /// Maximum-value adjustment threshold; `0` disables it.
    pub adjust_maximum_thr: f32,
    /// Demosaic quality; `11` is DHT.
    pub user_qual: i32,
    /// Highlight handling; `0` clips.
    pub highlight: i32,
    /// Use the camera's as-shot white balance.
    pub use_camera_wb: i32,
    /// Never estimate white balance automatically.
    pub use_auto_wb: i32,
    /// Apply the camera colour matrix.
    pub use_camera_matrix: i32,
    /// FBDD noise reduction level; `0` is off.
    pub fbdd_noiserd: i32,
    /// `1` when the last open used half-size decoding.
    pub half_size: i32,
}

/// RAW decode through LibRaw.
#[derive(Debug, Default, Clone, Copy)]
pub struct LibRawBackend;

impl LibRawBackend {
    /// New backend. Cheap: the LibRaw object is created per decode.
    pub fn new() -> Self {
        Self
    }

    /// Number of optional GPL demosaic packs in this build. Always `0`: they
    /// are not part of the vendored tree and `build.rs` rejects them
    /// (CLAUDE.md §6 rule 1, docs/01 D2).
    pub fn gpl_demosaic_packs() -> u32 {
        // SAFETY: pure read, no arguments, no state.
        u32::try_from(unsafe { ffi::at_libraw_gpl_demosaic_packs() }).unwrap_or(0)
    }

    /// Demosaic quality requested from LibRaw; `11` is DHT (docs/01 D2a).
    pub fn demosaic_quality() -> i32 {
        // SAFETY: pure read, no arguments, no state.
        unsafe { ffi::at_libraw_demosaic_quality() }
    }

    /// Optional codecs compiled in: bit 0 = zlib (`USE_ZLIB`), bit 1 = libjpeg
    /// (`USE_JPEG`). ADR 0002 option A enables both.
    pub fn codec_features() -> u32 {
        // SAFETY: pure read, no arguments, no state.
        u32::try_from(unsafe { ffi::at_libraw_codec_features() }).unwrap_or(0)
    }

    /// Functional check of the linked codecs: bit 0 = zlib round trip, bit 1
    /// = baseline JPEG decode. Returns the bits that passed.
    pub fn codec_selftest() -> u32 {
        // SAFETY: pure read, no arguments, no state.
        u32::try_from(unsafe { ffi::at_libraw_codec_selftest() }).unwrap_or(0)
    }

    /// `sizeof(at_libraw_meta_t)` as C sees it. The integration test compares
    /// this with the Rust mirror; both must agree (ABI guard).
    pub fn meta_struct_size() -> usize {
        // SAFETY: pure read, no arguments, no state.
        unsafe { ffi::at_libraw_meta_sizeof() }
    }

    /// `sizeof` of the Rust mirror of the metadata struct (ABI guard).
    pub fn meta_rust_size() -> usize {
        std::mem::size_of::<AtLibRawMeta>()
    }

    /// The fixed output parameters this build sets on every decode. Useful to
    /// assert the docs/03 §3.1 contract in tests.
    pub fn output_params() -> OutputParams {
        // SAFETY: the guard owns a valid handle and frees it on drop.
        let guard = HandleGuard::new().expect("a LibRaw handle is required for parameters");
        let mut raw = ffi::AtLibRawOutputParams::default();
        // SAFETY: the handle is live and `raw` is a correctly sized mirror.
        let rc = unsafe { ffi::at_libraw_output_params(guard.0, &mut raw) };
        assert_eq!(rc, 0, "the shim rejected a valid parameter read");
        OutputParams {
            output_bps: raw.output_bps,
            output_color: raw.output_color,
            gamm0: raw.gamm0,
            gamm1: raw.gamm1,
            no_auto_bright: raw.no_auto_bright,
            adjust_maximum_thr: raw.adjust_maximum_thr,
            user_qual: raw.user_qual,
            highlight: raw.highlight,
            use_camera_wb: raw.use_camera_wb,
            use_auto_wb: raw.use_auto_wb,
            use_camera_matrix: raw.use_camera_matrix,
            fbdd_noiserd: raw.fbdd_noiserd,
            half_size: raw.half_size,
        }
    }

    /// Version string of the linked LibRaw, e.g. `"0.22.3"`.
    pub fn version() -> &'static str {
        // SAFETY: `at_libraw_version` returns a pointer to a static string
        // owned by LibRaw for the life of the process, never NULL.
        let ptr = unsafe { ffi::at_libraw_version() };
        // The pointer is process-lifetime static, so 'static is correct here.
        c_str::<'static>(ptr).unwrap_or("unknown")
    }
}

impl RawBackend for LibRawBackend {
    fn decode(&self, path: &Path, opts: DecodeOptions) -> Result<DecodedImage, RawError> {
        // LibRaw takes a C string path. Non-UTF-8 paths are rejected rather
        // than silently mangled.
        let path_c = CString::new(path.as_os_str().to_string_lossy().as_bytes())
            .map_err(|_| RawError::Io("path contains a NUL byte".to_owned()))?;

        // SAFETY: creates a new handle with our fixed parameters. The guard
        // frees it on every return path below.
        let guard = HandleGuard::new()?;
        let handle = guard.0;

        let rc =
            unsafe { ffi::at_libraw_open_file(handle, path_c.as_ptr(), i32::from(opts.half_size)) };
        if rc != 0 {
            return Err(error_from(handle, rc));
        }

        let mut raw = AtLibRawMeta::default();
        // SAFETY: `handle` is live and `raw` is a valid, correctly sized
        // `repr(C)` mirror of the shim's struct (asserted by a test).
        let rc = unsafe { ffi::at_libraw_meta(handle, &mut raw) };
        if rc != 0 {
            return Err(error_from(handle, rc));
        }

        // Unpack + demosaic + convert. The shim owns the 16-bit buffer.
        // SAFETY: `handle` is live and was opened above.
        let rc = unsafe { ffi::at_libraw_decode(handle) };
        if rc != 0 {
            return Err(error_from(handle, rc));
        }

        // SAFETY: pure reads on a live handle, valid after a decode.
        let (width, height, samples, pixels) = unsafe {
            (
                ffi::at_libraw_width(handle),
                ffi::at_libraw_height(handle),
                ffi::at_libraw_sample_count(handle),
                ffi::at_libraw_pixels(handle),
            )
        };
        if width <= 0 || height <= 0 {
            return Err(RawError::Corrupt("image has no pixels".to_owned()));
        }
        let width =
            u32::try_from(width).map_err(|_| RawError::TooLarge("negative width".to_owned()))?;
        let height =
            u32::try_from(height).map_err(|_| RawError::TooLarge("negative height".to_owned()))?;
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(3))
            .ok_or_else(|| RawError::TooLarge("pixel count overflows usize".to_owned()))?;
        if samples != expected {
            return Err(RawError::UnexpectedFormat(format!(
                "expected {expected} samples, got {samples}"
            )));
        }
        if pixels.is_null() {
            return Err(RawError::Empty);
        }
        // SAFETY: the shim guarantees `samples` valid u16 values at `pixels`,
        // owned by the handle, valid until the next decode or free.
        let rgb16 = unsafe { std::slice::from_raw_parts(pixels, samples) };

        // 16-bit output is normalised so the white level is 1.0. The
        // multiplier is exact in f32 (2^-16).
        const SCALE: f32 = 1.0 / 65535.0;
        let pixels_f32: Vec<f32> = rgb16.iter().map(|&v| f32::from(v) * SCALE).collect();

        let cfa = cfa_pattern(handle, &raw);
        let meta = build_meta(&raw, width, height, cfa);
        Ok(DecodedImage {
            pixels: pixels_f32,
            width,
            height,
            meta,
        })
    }
}

/// Owns a `libraw-sys` handle and frees it on drop.
struct HandleGuard(*mut AtLibRawHandle);

impl HandleGuard {
    fn new() -> Result<Self, RawError> {
        // SAFETY: plain FFI constructor; NULL signals allocation failure.
        let handle = unsafe { ffi::at_libraw_new() };
        if handle.is_null() {
            return Err(RawError::TooLarge(
                "cannot allocate a LibRaw handle".to_owned(),
            ));
        }
        Ok(Self(handle))
    }
}

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from `at_libraw_new`, is owned by this
            // guard, and is freed exactly once here.
            unsafe { ffi::at_libraw_free(self.0) };
        }
    }
}

/// Read the shim's last error text and map the code.
fn error_from(handle: *mut AtLibRawHandle, code: i32) -> RawError {
    // SAFETY: `handle` is live; the returned pointer is owned by the handle.
    let last = unsafe { ffi::at_libraw_last_error(handle) };
    let last = c_str(last).filter(|s| !s.is_empty());
    let message = match last {
        Some(text) => text.to_owned(),
        None => {
            // SAFETY: returns a static string for any code, never NULL.
            let ptr = unsafe { ffi::at_libraw_strerror(code) };
            c_str(ptr).unwrap_or("unknown error").to_owned()
        }
    };
    RawError::from_libraw(code, &message)
}

/// Borrow a NUL-terminated C string. Returns `None` for NULL or invalid UTF-8.
/// The caller guarantees the pointer outlives the returned borrow.
fn c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees a non-NULL, NUL-terminated string that
    // outlives the returned borrow.
    let bytes = unsafe { CStr::from_ptr(ptr) };
    bytes.to_str().ok()
}

fn build_meta(raw: &AtLibRawMeta, width: u32, height: u32, cfa: CfaPattern) -> ImageMeta {
    ImageMeta {
        camera_make: fixed_string(&raw.make),
        camera_model: fixed_string(&raw.model),
        iso: (raw.iso > 0.0).then(|| raw.iso.round() as u32),
        exposure_time: (raw.shutter > 0.0).then_some(raw.shutter),
        f_number: (raw.aperture > 0.0).then_some(raw.aperture),
        focal_length: (raw.focal_len > 0.0).then_some(raw.focal_len),
        orientation: orientation_from_flip(raw.orientation),
        source_kind: SourceKind::Raw,
        color_space: ColorSpace::Rec2020,
        as_shot_wb: as_shot_wb(&raw.cam_mul),
        black_level: (raw.black > 0).then_some(raw.black),
        white_level: (raw.maximum > 0).then_some(raw.maximum),
        cfa_pattern: Some(cfa),
        width,
        height,
        bit_depth: 16,
        has_icc: false,
        capture_datetime: timestamp_to_rfc3339(raw.timestamp),
        // `no_auto_bright = 1` and a unit gamma mean LibRaw applied no
        // exposure scale; the normalisation is the 16-bit scaling above.
        exposure_baseline_ev: Some(0.0),
    }
}

/// Trim a fixed-size C char array at the first NUL and validate UTF-8.
fn fixed_string(bytes: &[c_char]) -> Option<String> {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let raw: Vec<u8> = bytes[..len].iter().map(|&b| b as u8).collect();
    let text = String::from_utf8(raw).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// LibRaw `flip` → EXIF orientation (docs/02 §4). LibRaw writes 0, 3, 5 or 6.
fn orientation_from_flip(flip: i32) -> Orientation {
    match flip {
        3 => Orientation::BottomRight,
        5 => Orientation::Rotate270Cw,
        6 => Orientation::Rotate90Cw,
        _ => Orientation::TopLeft,
    }
}

/// Normalised as-shot WB gains `[r, g, b]` from `cam_mul = [r, g1, b, g2]`.
fn as_shot_wb(cam_mul: &[f32; 4]) -> Option<[f32; 3]> {
    let g = cam_mul[1];
    let (r, b) = (cam_mul[0], cam_mul[2]);
    if !(g.is_finite() && r.is_finite() && b.is_finite()) || g <= 0.0 || r <= 0.0 || b <= 0.0 {
        return None;
    }
    Some([r / g, 1.0, b / g])
}

/// CFA pattern from LibRaw's own colour lookup for the 2x2 tile, so we do not
/// re-implement its filter encoding.
fn cfa_pattern(handle: *mut AtLibRawHandle, raw: &AtLibRawMeta) -> CfaPattern {
    if raw.colors == 1 {
        return CfaPattern::Mono;
    }
    let mut tile = [0i32; 4];
    // SAFETY: `handle` is live and `tile` has four writable ints.
    let rc = unsafe { ffi::at_libraw_cfa_tile(handle, tile.as_mut_ptr()) };
    if rc != 0 {
        // Non-zero means X-Trans (LibRaw filters == 9) or a bad argument.
        return if raw.filters == 9 {
            CfaPattern::XTrans
        } else {
            CfaPattern::Other
        };
    }
    match tile {
        [0, 1, 1, 2] => CfaPattern::BayerRGGB,
        [1, 0, 2, 1] => CfaPattern::BayerGRBG,
        [1, 2, 0, 1] => CfaPattern::BayerGBRG,
        [2, 1, 1, 0] => CfaPattern::BayerBGGR,
        _ => CfaPattern::Other,
    }
}

/// Unix seconds → RFC 3339 UTC. `None` for 0 (unknown) or out-of-range values.
fn timestamp_to_rfc3339(ts: i64) -> Option<String> {
    if ts <= 0 {
        return None;
    }
    // Reasonable range: 1970..=9999, so the date parts fit 4 digits.
    let days = ts.div_euclid(86_400);
    let secs_of_day = ts.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    if !(1970..=9999).contains(&year) {
        return None;
    }
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's civil_from_days.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}
