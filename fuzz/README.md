# Fuzz targets (P0-9)

The decoders consume untrusted input, so every decoder path is fuzzed
(`CLAUDE.md` §6 rule 7, docs/09 §7). Targets live here, outside the main
workspace, so `cargo build --workspace` never needs a nightly toolchain or a
sanitizer runtime.

## Targets

| Target | Covers | State |
|---|---|---|
| `fuzz_libraw_decode` | `at-raw::LibRawBackend` — open, unpack, demosaic, convert | runnable |
| `fuzz_jpeg_decode` | `at-io` JPEG, PNG and TIFF decode | runnable |
| `fuzz_sidecar` | `at-io` `*.atedit.json` parser + validation | runnable |
| `fuzz_icc` | `at-io::IccProfile` parser and its conversions | runnable |

## Run it (Linux or macOS, nightly)

```sh
just fuzz-seeds                 # derive corrupt variants into testdata/fuzz/
cargo install cargo-fuzz --version 0.13.2
cargo +nightly fuzz run fuzz_libraw_decode testdata/fuzz -- -max_total_time=60
```

The 60-second smoke run is the P0-9 acceptance gate. Nightly CI runs 30+ min
per target (docs/09 §7). Crash artifacts are saved under `fuzz/artifacts/` and
each fixed crash becomes a regression test.

## Windows and stable toolchains

libFuzzer is not available on Windows, and the sanitizer builds need nightly.
The equivalent check here is the stable-toolchain smoke test:

```sh
just fuzz-smoke
```

It runs `crates/at-raw/tests/fuzz_smoke.rs` (RAW seeds) and
`crates/at-io/tests/fuzz_smoke.rs` (JPEG/PNG/TIFF, ICC, sidecar seeds). Every
generated seed is parsed once and the test fails on a panic or an out-of-range
result. It is a regression net, not a substitute for coverage-guided fuzzing.

The seeds come from `just fuzz-seeds`, which writes `testdata/fuzz/` (RAW) and
`testdata/fuzz/io/` (image containers, ICC profiles, sidecar JSON, including an
intact copy of each so both parsers are actually exercised).

## Addressing sanitizers

`docs/09` §7 also asks for ASan/UBSan builds of the C++ path. On Linux:

```sh
CC=clang CXX=clang++ CFLAGS="-fsanitize=address -g" CXXFLAGS="-fsanitize=address -g" \
  cargo +nightly fuzz run fuzz_libraw_decode -- -max_total_time=60
```
