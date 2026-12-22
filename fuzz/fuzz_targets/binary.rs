#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    tuiverse_core::binary::evidence(bytes);
});
