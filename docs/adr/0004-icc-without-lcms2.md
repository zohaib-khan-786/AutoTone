# 0004 — ICC handling without lcms2

Status: accepted (2026-12-15)
Supersedes: the "Embedded ICC via lcms2" line in docs/01 and docs/03 §3.2

## Context

docs/01 lists `lcms2` (MIT) as the ICC engine, and docs/03 §3.2 says "apply
embedded ICC (or assume sRGB)". ICC is a hard gate before P1-2 goldens: a
Display P3 or Adobe RGB file decoded as sRGB changes every colour, so the
pipeline cannot be pinned until the profile is applied.

`lcms2` is a C library with a large API surface. Using it means an `unsafe`
FFI layer in a crate CLAUDE.md §5b does not list, a new vendored C dependency,
and a CMM whose LUT interpolation we would then have to trust instead of test.

What the files we must handle actually contain: display and camera-export
profiles are **matrix/TRC** profiles — `rXYZ`/`gXYZ`/`bXYZ` plus one `curv` or
`para` curve per channel, in the D50 profile connection space. That shape is
about 300 lines to read correctly, and it is fully testable against published
chromaticities.

## Decision

Parse matrix/TRC ICC profiles in `crates/at-io/src/icc.rs` and convert with
`at-color` matrices and Bradford adaptation:

- decode: encoded RGB → profile TRC → profile matrix (XYZ D50) → Bradford
  D50→D65 → linear Rec.2020;
- encode: the exact inverse, so the exported file keeps its profile and its
  colour meaning;
- no profile: sRGB is assumed, as the spec says;
- a profile we cannot parse (LUT-based `A2B0`, CMYK, truncated, missing tags)
  is a **typed error**, never a silent sRGB guess.

## Consequences

- Positive: no new C dependency, `#![forbid(unsafe_code)]` intact, the
  conversion is covered by tests that check chromaticities of the primaries
  (`at-io::tests::display_p3_*`, `adobe_rgb_*`), and a tagged export round-trips
  within 1/100 of a linear unit.
- Negative: LUT-based (`mft2`/`mAB`) profiles and CMYK input are rejected. That
  is rare for camera/phone display-referred files and acceptable for now.
- Follow-up: TIFF ICC tags are not read yet (TIFF is treated as sRGB), and
  16-bit export/dithering stay in P1-7. If a real LUT-only profile appears in
  the corpus, add `lcms2` behind an ADR that records the FFI crate, the safety
  boundary and the parity test against this path.

## References

- docs/03 §3.2, docs/03 §8, docs/01 "ICC" row.
- `crates/at-io/src/icc.rs`, `crates/at-color/src/primaries.rs`
  (`bradford_adapt`, `ADOBE_RGB`, `D50`).
- `tools/make_icc.py` — generates the committed P3, Adobe RGB and sRGB
  fixtures from their published primaries.
