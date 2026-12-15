/*
 * Narrow C surface over the LibRaw C++ API (docs/adr/0003).
 *
 * LibRaw's public C structs (libraw_data_t and friends) are a large ABI that
 * changes between releases. Instead of binding them with bindgen - which needs
 * libclang and would expose an unstable layout to Rust - this shim owns the
 * LibRaw object and exposes only the values our wrapper needs.
 *
 * Rules (CLAUDE.md §6 rule 7):
 * - every function is panic-free: no exceptions cross this boundary, and
 *   every entry point checks its arguments;
 * - the caller never frees memory it did not allocate: the pixel buffer is
 *   owned by the handle, filled by at_libraw_decode() and freed by
 *   at_libraw_free().
 *
 * License: this file is part of Autotone (LicenseRef-Proprietary). It links
 * the CDDL-1.0 option of LibRaw (docs/10, docs/adr/0002).
 */

#ifndef AT_LIBRAW_SHIM_H
#define AT_LIBRAW_SHIM_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct at_libraw_handle at_libraw_handle;

/* Metadata captured at open time. Fixed-size char arrays so the layout is
 * plain C with no ownership rules. */
typedef struct at_libraw_meta {
  int width;          /* processed width at open time (sizes.width)  */
  int height;         /* processed height at open time (sizes.height) */
  int raw_width;      /* full sensor width                  */
  int raw_height;     /* full sensor height                 */
  int colors;         /* colour channels in the source      */
  int raw_bps;        /* source bits per sample, if known   */
  int orientation;    /* LibRaw flip/flop code              */
  unsigned filters;   /* CFA filter pattern (0x94949494 etc.) */
  unsigned black;     /* sensor black level                 */
  unsigned maximum;   /* sensor white level                 */
  float iso;
  float shutter;      /* seconds */
  float aperture;     /* f-number */
  float focal_len;    /* mm */
  float cam_mul[4];   /* as-shot white balance gains        */
  float cam_xyz[12];  /* camera -> XYZ matrix, row major    */
  long long timestamp;
  int as_shot_wb_applied;
  char make[64];
  char model[64];
  char cdesc[5];      /* colour description, e.g. RGBG      */
} at_libraw_meta_t;

/* Create a handle with our fixed output parameters. NULL on allocation
 * failure. */
at_libraw_handle *at_libraw_new(void);

/* Free the handle and every buffer it owns. Safe on NULL. */
void at_libraw_free(at_libraw_handle *h);

/* Open a file and read its metadata. Does not unpack the image.
 * Returns 0 on success, a LibRaw error code otherwise. */
int at_libraw_open_file(at_libraw_handle *h, const char *path, int half_size);

/* Copy the metadata read by at_libraw_open_file(). Returns 0 on success. */
int at_libraw_meta(const at_libraw_handle *h, at_libraw_meta_t *out);

/* sizeof(at_libraw_meta_t) as the C compiler sees it. Lets the Rust side
 * assert that its repr(C) mirror has the same layout. */
size_t at_libraw_meta_sizeof(void);

/* Unpack, demosaic and convert to linear RGB16. The pixels stay owned by the
 * handle and are replaced by the next call. Returns 0 on success, a LibRaw
 * error code, or -1 for an invalid argument. */
int at_libraw_decode(at_libraw_handle *h);

/* The fixed output parameters this build sets (docs/03 §3.1), copied out so a
 * test can assert them against the spec. */
typedef struct at_libraw_output_params {
  int output_bps;
  int output_color;
  double gamm0;
  double gamm1;
  int no_auto_bright;
  float adjust_maximum_thr;
  int user_qual;
  int highlight;
  int use_camera_wb;
  int use_auto_wb;
  int use_camera_matrix;
  int fbdd_noiserd;
  int half_size;
} at_libraw_output_params_t;

int at_libraw_output_params(const at_libraw_handle *h, at_libraw_output_params_t *out);

/* Processed image geometry after at_libraw_decode(). 0 before a decode. */
int at_libraw_width(const at_libraw_handle *h);
int at_libraw_height(const at_libraw_handle *h);

/* Interleaved RGB16 samples from at_libraw_decode(), or NULL before a decode.
 * Valid until the handle is freed or decoded again. */
const unsigned short *at_libraw_pixels(const at_libraw_handle *h);

/* Sample count (width*height*3), 0 before a decode. */
size_t at_libraw_sample_count(const at_libraw_handle *h);

/* CFA colours at (0,0), (0,1), (1,0), (1,1) as LibRaw colour indices
 * (0=R, 1=G, 2=B, 3=G2). Returns 0 on success. */
int at_libraw_cfa_tile(at_libraw_handle *h, int out[4]);

/* Last error text set by this handle, or "" when none. */
const char *at_libraw_last_error(const at_libraw_handle *h);

/* LibRaw's error string for a code. Never NULL. */
const char *at_libraw_strerror(int code);

/* Version string of the linked LibRaw. Never NULL. */
const char *at_libraw_version(void);

/* Number of optional GPL demosaic packs compiled into this build. Always 0:
 * build.rs refuses to compile any source outside the vendored tree, and the
 * packs are not part of that tree (CLAUDE.md §6 rule 1, docs/01 D2). */
int at_libraw_gpl_demosaic_packs(void);

/* Demosaic quality actually requested from LibRaw (11 = DHT). */
int at_libraw_demosaic_quality(void);

/* Optional codecs compiled into this build: bit 0 = zlib (USE_ZLIB),
 * bit 1 = libjpeg (USE_JPEG). ADR 0002 option A. */
int at_libraw_codec_features(void);

/* Functional check of the linked codecs: bit 0 = zlib round trip, bit 1 =
 * baseline JPEG decode. Returns the bits that passed. */
int at_libraw_codec_selftest(void);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* AT_LIBRAW_SHIM_H */
