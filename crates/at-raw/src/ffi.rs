//! Raw declarations for `libraw-sys/shim/at_libraw_shim.h`.
//!
//! The shim owns the LibRaw object; Rust only sees this small surface. The
//! `at_libraw_meta_t` mirror is `repr(C)` and a unit test compares its size with
//! the C compiler's `sizeof`, so a layout drift fails the build.

use std::ffi::{c_char, c_int, c_longlong, c_uint, c_ushort};

/// Opaque LibRaw handle.
#[repr(C)]
pub struct AtLibRawHandle {
    _private: [u8; 0],
}

/// Mirror of `at_libraw_meta_t` in the shim header. Field order and types must
/// match exactly.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AtLibRawMeta {
    pub width: c_int,
    pub height: c_int,
    pub raw_width: c_int,
    pub raw_height: c_int,
    pub colors: c_int,
    pub raw_bps: c_int,
    pub orientation: c_int,
    pub filters: c_uint,
    pub black: c_uint,
    pub maximum: c_uint,
    pub iso: f32,
    pub shutter: f32,
    pub aperture: f32,
    pub focal_len: f32,
    pub cam_mul: [f32; 4],
    pub cam_xyz: [f32; 12],
    pub timestamp: c_longlong,
    pub as_shot_wb_applied: c_int,
    pub make: [c_char; 64],
    pub model: [c_char; 64],
    pub cdesc: [c_char; 5],
}

impl Default for AtLibRawMeta {
    fn default() -> Self {
        // SAFETY: `AtLibRawMeta` is `repr(C)` and every field is plain data, so
        // an all-zero byte pattern is a valid value (integers are 0, floats are
        // 0.0, char arrays are NUL-filled). We never read a `Default` value,
        // only overwrite it from the shim.
        unsafe { std::mem::zeroed() }
    }
}

/// Mirror of `at_libraw_output_params_t` in the shim header.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AtLibRawOutputParams {
    pub output_bps: c_int,
    pub output_color: c_int,
    pub gamm0: f64,
    pub gamm1: f64,
    pub no_auto_bright: c_int,
    pub adjust_maximum_thr: f32,
    pub user_qual: c_int,
    pub highlight: c_int,
    pub use_camera_wb: c_int,
    pub use_auto_wb: c_int,
    pub use_camera_matrix: c_int,
    pub fbdd_noiserd: c_int,
    pub half_size: c_int,
}

unsafe extern "C" {
    pub fn at_libraw_new() -> *mut AtLibRawHandle;
    pub fn at_libraw_free(h: *mut AtLibRawHandle);
    pub fn at_libraw_open_file(
        h: *mut AtLibRawHandle,
        path: *const c_char,
        half_size: c_int,
    ) -> c_int;
    pub fn at_libraw_meta(h: *const AtLibRawHandle, out: *mut AtLibRawMeta) -> c_int;
    pub fn at_libraw_meta_sizeof() -> usize;
    pub fn at_libraw_decode(h: *mut AtLibRawHandle) -> c_int;
    pub fn at_libraw_width(h: *const AtLibRawHandle) -> c_int;
    pub fn at_libraw_height(h: *const AtLibRawHandle) -> c_int;
    pub fn at_libraw_pixels(h: *const AtLibRawHandle) -> *const c_ushort;
    pub fn at_libraw_sample_count(h: *const AtLibRawHandle) -> usize;
    pub fn at_libraw_cfa_tile(h: *mut AtLibRawHandle, out: *mut c_int) -> c_int;
    pub fn at_libraw_output_params(
        h: *const AtLibRawHandle,
        out: *mut AtLibRawOutputParams,
    ) -> c_int;
    pub fn at_libraw_last_error(h: *const AtLibRawHandle) -> *const c_char;
    pub fn at_libraw_strerror(code: c_int) -> *const c_char;
    pub fn at_libraw_version() -> *const c_char;
    pub fn at_libraw_gpl_demosaic_packs() -> c_int;
    pub fn at_libraw_demosaic_quality() -> c_int;
    pub fn at_libraw_codec_features() -> c_int;
    pub fn at_libraw_codec_selftest() -> c_int;
}
