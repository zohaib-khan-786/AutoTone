// Narrow C surface over the LibRaw C++ API. See at_libraw_shim.h and
// docs/adr/0003. This file is ours; LibRaw itself is the vendored submodule.

#include "at_libraw_shim.h"

#include <cstring>
#include <new>
#include <string>
#include <vector>

#include "libraw/libraw.h"

// DHT: the demosaic we ship (docs/03 §3.1, docs/01 D2a).
static const int AT_DEMOSAIC_DHT = 11;

struct at_libraw_handle {
  LibRaw raw;
  std::vector<unsigned short> rgb16;
  int width = 0;
  int height = 0;
  std::string error;

  at_libraw_handle() = default;
  // LibRaw must not be copied; the vector and string are fine.
  at_libraw_handle(const at_libraw_handle &) = delete;
  at_libraw_handle &operator=(const at_libraw_handle &) = delete;
};

extern "C" {

at_libraw_handle *at_libraw_new(void) {
  at_libraw_handle *h = new (std::nothrow) at_libraw_handle();
  if (!h) {
    return nullptr;
  }
  // docs/03 §3.1: linear 16-bit Rec.2020, as-shot WB, camera matrix, DHT.
  libraw_output_params_t &p = h->raw.imgdata.params;
  p.output_bps = 16;
  p.output_color = 8; // Rec.2020 in LibRaw 0.22.3
  p.gamm[0] = 1.0;
  p.gamm[1] = 1.0;
  p.no_auto_bright = 1;
  p.use_camera_wb = 1;
  p.use_auto_wb = 0;
  p.use_camera_matrix = 1;
  p.user_qual = AT_DEMOSAIC_DHT;
  p.highlight = 0;
  p.adjust_maximum_thr = 0.0f;
  p.fbdd_noiserd = 0;
  p.output_tiff = 0;
  p.half_size = 0;
  return h;
}

void at_libraw_free(at_libraw_handle *h) { delete h; }

int at_libraw_open_file(at_libraw_handle *h, const char *path, int half_size) {
  if (!h || !path) {
    return -1;
  }
  h->raw.imgdata.params.half_size = (half_size != 0) ? 1 : 0;
  int rc = h->raw.open_file(path);
  if (rc != LIBRAW_SUCCESS) {
    h->error.assign(at_libraw_strerror(rc));
    return rc;
  }
  return 0;
}

int at_libraw_meta(const at_libraw_handle *h, at_libraw_meta_t *out) {
  if (!h || !out) {
    return -1;
  }
  std::memset(out, 0, sizeof(*out));
  const libraw_data_t &d = h->raw.imgdata;
  out->width = d.sizes.width;
  out->height = d.sizes.height;
  out->raw_width = d.sizes.raw_width;
  out->raw_height = d.sizes.raw_height;
  out->colors = d.idata.colors;
  out->raw_bps = (int)d.color.raw_bps;
  out->orientation = d.sizes.flip;
  out->filters = d.idata.filters;
  out->black = d.color.black;
  out->maximum = d.color.maximum;
  out->iso = d.other.iso_speed;
  out->shutter = d.other.shutter;
  out->aperture = d.other.aperture;
  out->focal_len = d.other.focal_len;
  for (int i = 0; i < 4; ++i) {
    out->cam_mul[i] = d.color.cam_mul[i];
  }
  for (int i = 0; i < 4; ++i) {
    for (int j = 0; j < 3; ++j) {
      out->cam_xyz[i * 3 + j] = d.color.cam_xyz[i][j];
    }
  }
  out->timestamp = (long long)d.other.timestamp;
  out->as_shot_wb_applied = d.color.as_shot_wb_applied;
  std::memcpy(out->make, d.idata.make, sizeof(out->make));
  std::memcpy(out->model, d.idata.model, sizeof(out->model));
  std::memcpy(out->cdesc, d.idata.cdesc, sizeof(out->cdesc));
  out->make[sizeof(out->make) - 1] = '\0';
  out->model[sizeof(out->model) - 1] = '\0';
  out->cdesc[sizeof(out->cdesc) - 1] = '\0';
  return 0;
}

size_t at_libraw_meta_sizeof(void) { return sizeof(at_libraw_meta_t); }

int at_libraw_decode(at_libraw_handle *h) {
  if (!h) {
    return -1;
  }
  h->rgb16.clear();
  h->width = 0;
  h->height = 0;

  int rc = h->raw.unpack();
  if (rc != LIBRAW_SUCCESS) {
    h->error.assign(at_libraw_strerror(rc));
    return rc;
  }
  rc = h->raw.dcraw_process();
  if (rc != LIBRAW_SUCCESS) {
    h->error.assign(at_libraw_strerror(rc));
    return rc;
  }

  libraw_processed_image_t *img = h->raw.dcraw_make_mem_image(&rc);
  if (!img) {
    h->error.assign(at_libraw_strerror(rc));
    return (rc != LIBRAW_SUCCESS) ? rc : -1;
  }
  if (img->bits != 16 || img->colors != 3 || img->width == 0 || img->height == 0) {
    LibRaw::dcraw_clear_mem(img);
    h->error.assign("unexpected processed image format");
    return -1;
  }

  const size_t samples = static_cast<size_t>(img->width) * img->height * 3u;
  h->rgb16.resize(samples);
  std::memcpy(h->rgb16.data(), img->data, samples * sizeof(unsigned short));
  h->width = img->width;
  h->height = img->height;
  LibRaw::dcraw_clear_mem(img);
  h->error.clear();
  return 0;
}

int at_libraw_output_params(const at_libraw_handle *h, at_libraw_output_params_t *out) {
  if (!h || !out) {
    return -1;
  }
  const libraw_output_params_t &p = h->raw.imgdata.params;
  out->output_bps = p.output_bps;
  out->output_color = p.output_color;
  out->gamm0 = p.gamm[0];
  out->gamm1 = p.gamm[1];
  out->no_auto_bright = p.no_auto_bright;
  out->adjust_maximum_thr = p.adjust_maximum_thr;
  out->user_qual = p.user_qual;
  out->highlight = p.highlight;
  out->use_camera_wb = p.use_camera_wb;
  out->use_auto_wb = p.use_auto_wb;
  out->use_camera_matrix = p.use_camera_matrix;
  out->fbdd_noiserd = p.fbdd_noiserd;
  out->half_size = p.half_size;
  return 0;
}

int at_libraw_width(const at_libraw_handle *h) { return h ? h->width : 0; }

int at_libraw_height(const at_libraw_handle *h) { return h ? h->height : 0; }

const unsigned short *at_libraw_pixels(const at_libraw_handle *h) {
  if (!h || h->rgb16.empty()) {
    return nullptr;
  }
  return h->rgb16.data();
}

size_t at_libraw_sample_count(const at_libraw_handle *h) {
  return h ? h->rgb16.size() : 0;
}

int at_libraw_cfa_tile(at_libraw_handle *h, int out[4]) {
  if (!h || !out) {
    return -1;
  }
  if (h->raw.imgdata.idata.filters == 9) { // LIBRAW_XTRANS
    return 1;
  }
  out[0] = h->raw.COLOR(0, 0);
  out[1] = h->raw.COLOR(0, 1);
  out[2] = h->raw.COLOR(1, 0);
  out[3] = h->raw.COLOR(1, 1);
  return 0;
}

const char *at_libraw_last_error(const at_libraw_handle *h) {
  return h ? h->error.c_str() : "";
}

const char *at_libraw_strerror(int code) {
  const char *msg = LibRaw::strerror(code);
  return msg ? msg : "unknown LibRaw error";
}

const char *at_libraw_version(void) {
  const char *v = LibRaw::version();
  return v ? v : "unknown";
}

int at_libraw_gpl_demosaic_packs(void) { return 0; }

int at_libraw_demosaic_quality(void) { return AT_DEMOSAIC_DHT; }

int at_libraw_codec_features(void) {
  int features = 0;
#ifdef USE_ZLIB
  features |= 1;
#endif
#ifdef USE_JPEG
  features |= 2;
#endif
  return features;
}

} /* extern "C" */
