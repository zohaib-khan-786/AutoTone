# 0003 — LibRaw build, bindings strategy and shim

Status: accepted
Date: 2026-12-14
Task: P0-7

## Context

P0-7 needs LibRaw inside the Rust workspace: a pinned source tree, a build that
**cannot** include the GPL demosaic packs, and a safe wrapper that produces
scene-linear Rec.2020 f32 plus metadata (docs/03 §3.1, docs/12 P0-7).

Two facts changed the plan sketched in the first draft of this ADR:

1. **No libclang on the build machines.** `bindgen` needs LLVM, and neither
   this Windows machine nor a stock CI runner is guaranteed to have it. A
   pre-generated binding file would fix that, but it must be regenerated
   whenever LibRaw changes, and LibRaw's C structs (`libraw_data_t` is ~100 KB
   of nested structs) are an unstable ABI target.
2. **LibRaw's C structs are large and versioned.** Mirroring them by hand in
   Rust would be a permanent maintenance and safety liability.

## Decision

### 1. Build the vendored tree, with an explicit source list

`crates/vendored/libraw` is a submodule at tag **0.22.3**
(commit `cf02d66eb5c19d4e46df7aee0582e47a4918509a`; pinned by the superproject
commit, recorded in `docs/adr/0000-toolchain-pins.md`).

`crates/libraw-sys/build.rs` compiles an explicit list: LibRaw's
`Makefile.am` `lib_libraw_a_SOURCES` for 0.22.3, minus `libraw_c_api.cpp`
(see §2). The list is explicit, not a directory glob, because LibRaw ships
`*_ph.cpp` placeholder files that redefine the same symbols as the real
implementations (`flip_index`, `dcraw_process`, `dcraw_make_mem_image`, ...);
compiling them all produces duplicate-symbol link errors.

The build defines `LIBRAW_NODLL` (static build; without it MSVC treats the
public C API as `dllimport` and refuses to define its data members, C2491) and
leaves OpenMP off.

### 2. No bindgen: a narrow C shim is the ABI

`crates/libraw-sys/shim/at_libraw_shim.{h,cpp}` owns the `LibRaw` object and
exposes only the values the engine needs: open, metadata, decode, geometry,
pixel pointer, CFA tile, error text, version. Rust declares that surface in
`crates/at-raw/src/ffi.rs` with `repr(C)` mirrors.

Consequences of this choice:

- No libclang, no generated file, no build-time ABI surprise. The shim is
  reviewed like our own code.
- The C++ class API is used directly, so `libraw_c_api.cpp` is not compiled.
- The metadata struct is mirrored by hand, so a unit test compares
  `sizeof(at_libraw_meta_t)` from C with `size_of::<AtLibRawMeta>()` and fails
  on any drift.
- `unsafe` stays where CLAUDE.md §5b allows it: in `at-raw`. `libraw-sys`
  itself is `#![forbid(unsafe_code)]` and only builds and links.

### 3. Output parameters (docs/03 §3.1)

`at_libraw_new` sets `output_bps=16`, `output_color=8` (Rec.2020 in 0.22.3),
`gamm={1,1}`, `no_auto_bright=1`, `use_camera_wb=1`, `use_auto_wb=0`,
`use_camera_matrix=1`, `user_qual=11` (DHT), `highlight=0`,
`adjust_maximum_thr=0`, `fbdd_noiserd=0`, `half_size` per request.
`no_interpolation` stays 0 so demosaic runs; the pixels are not rotated (LibRaw
reports `sizes.flip`, which `at-raw` maps to `ImageMeta::orientation`).

### 4. GPL demosaic packs are impossible to enable silently

LibRaw 0.22.3 contains no GPL demosaic source: the optional packs are separate
downloads. `build.rs` additionally fails the build if `src/demosaic` contains
any file outside the six known CDDL/LGPL implementations, and a test asserts
that the shim reports zero packs and that DHT is the requested demosaic.

### 5. Optional JPEG and zlib support are deferred

`USE_JPEG` (lossy-JPEG DNG) and `USE_ZLIB` (floating-point DNG) both need a
native library the project has not vendored yet. They are off in this build and
tracked in `docs/DEFERRED.md`. No file in the committed corpus needs them; ADR
0002 covers the libjpeg-turbo supply plan for when they land.

## Alternatives considered

| Option | Pros | Cons | Verdict |
|---|---|---|---|
| `bindgen` + pre-generated bindings | No shim to maintain; full struct access | Needs libclang to regenerate; exposes unstable struct layouts; generated file reviewed on every LibRaw bump | Rejected |
| `cxx` bridge | Ergonomic C++ interop | Binds classes via macro soup, still needs a build-time codegen pass; more machinery than 15 functions need | Rejected |
| `libraw-rs` or similar crate | Less code | LGPL wrapper crate outside the approval table; different output settings than docs/03 demands; no control over GPL config | Rejected |
| CMake/autoconf build invoked from `build.rs` | Mirrors upstream build exactly | Needs `cmake`/`sh`/MSYS on every dev machine and CI; harder to audit the compile flags | Rejected |

## Consequences

- Positive: builds on this Windows machine with only rustup + MSVC Build Tools;
  ~2 minutes for the full C++ tree on first build; the shim keeps the C++ ABI
  out of Rust.

### Maintenance trade-off (accepted by the human, 2026-12-14)

We are trading away bindgen's automatic coverage for a small, owned surface.
The cost is explicit and bounded:

1. **Every LibRaw upgrade is a manual review of three places**: the source list
   in `build.rs` (compared against upstream `Makefile.am`), the metadata struct
   in the shim and its Rust mirror, and the shim's function bodies against
   `libraw.h`. The `sizeof` test catches struct drift, but a *semantic* change
   (a renamed field, a new output parameter) is caught only by review and by
   the decode tests against `testdata/MANIFEST`.
2. **New LibRaw features need a shim function first.** We cannot reach a field
   the shim does not expose. That is deliberate: it keeps the C++ ABI out of
   Rust, but it means "just read `imgdata.x.y`" is a two-language change.
3. **The shim is our code and is treated as such**: no `unwrap`, no panics
   across the boundary, every entry point validates its arguments, and it is
   covered by the same fuzzing as the Rust wrapper (P0-9).

If that burden becomes disproportionate — for example if we start needing many
LibRaw fields for analysis or for `NativeBackend` parity — the fallback is
bindgen with a pinned pre-generated file, and this ADR is superseded.

- Negative: the explicit source list must be updated when LibRaw is upgraded;
  the metadata struct needs both sides changed together (the size test catches
  it).
- Follow-ups: vendor zlib and libjpeg-turbo and turn `USE_ZLIB`/`USE_JPEG` on
  (DEFERRED(P0-7)); pre-generated shims for sandboxed child-process decoding
  (P2-8) reuse this crate unchanged; ASan/UBSan build for the C++ path lands
  with the fuzz harness (P0-9).
