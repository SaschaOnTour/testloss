//! The doors hold for inputs of each sort, so a target that fails has found something.

use super::{git_answers, python_source, rust_source, shell_source};

#[test]
fn rust_and_anything_else_can_be_read() {
    let own = include_bytes!("mod.rs");
    for content in [&own[..], b"fn (", b"\xff", b""] {
        rust_source(content);
    }
}

#[test]
fn python_and_anything_else_can_be_read() {
    for content in [&b"def test_a(): assert a()"[..], b"def (", b"\xff", b""] {
        python_source(content);
    }
}

#[test]
fn shell_and_anything_else_can_be_read() {
    let own = b"@test \"a\" {\n  skip\n  assert_x\n}\nrun a \"b\"\n";
    for content in [&own[..], b"f() {", b"\xff", b""] {
        shell_source(content);
    }
}

#[test]
fn lists_and_anything_else_can_be_read() {
    for content in [&b"100644 blob a\ta.rs\0"[..], b"H a.rs\0", b"\xff", b""] {
        git_answers(content);
    }
}
