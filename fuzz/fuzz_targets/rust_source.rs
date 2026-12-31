#![no_main]

libfuzzer_sys::fuzz_target!(|content: &[u8]| testloss::fuzzing::rust_source(content));
