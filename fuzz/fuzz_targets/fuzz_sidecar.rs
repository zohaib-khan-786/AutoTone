//! Fuzz target: the `*.atedit.json` sidecar parser must reject bad JSON with a
//! typed error and never panic (docs/02 §10, CLAUDE.md §6 rule 7).

#![no_main]

use at_io::Sidecar;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(sidecar) = Sidecar::from_json(text) {
        // A parse that succeeds must still survive validation without a panic.
        let _ = sidecar.validate();
    }
});
