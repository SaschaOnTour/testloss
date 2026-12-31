#![no_main]

libfuzzer_sys::fuzz_target!(|content: &[u8]| testloss::fuzzing::git_answers(content));
