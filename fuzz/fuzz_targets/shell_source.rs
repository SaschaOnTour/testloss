#![no_main]

libfuzzer_sys::fuzz_target!(|content: &[u8]| testloss::fuzzing::shell_source(content));
