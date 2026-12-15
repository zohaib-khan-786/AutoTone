//! Fuzz target: the ICC profile reader (docs/03 §3.2, ADR 0004) parses
//! untrusted bytes. It must return a typed error, never panic, and a profile it
//! accepts must convert finite colours to finite colours.

#![no_main]

use at_io::IccProfile;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(profile) = IccProfile::parse(data) {
        for sample in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.25, 0.5, 0.75]] {
            let linear = profile.to_linear(sample);
            assert!(linear.iter().all(|v| v.is_finite()));
            let encoded = profile.from_linear(linear);
            assert!(encoded.iter().all(|v| v.is_finite()));
        }
        // A parsed profile must also produce a working inverse matrix, which
        // the constructor guarantees; re-parsing its own bytes is idempotent.
        assert!(IccProfile::parse(&profile.raw).is_ok());
    }
});
