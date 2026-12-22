#![no_main]

libfuzzer_sys::fuzz_target!(|text: &str| tuiverse_adapters::fuzzing::text(text));
