//! Proofs with Kani over every file up to a length; `scripts/proofs.sh` runs them.

use super::files::snapshot_body;

/// Long enough for a header and something behind it.
const LONGEST: usize = 12;

/// The contract of `snapshot_body` holds, and only a header is ever cut off (INV-9).
#[kani::proof]
#[kani::unwind(13)]
fn only_a_header_is_cut_off_a_snapshot() {
    let bytes: [u8; LONGEST] = kani::any();
    let length = kani::any_where(|length: &usize| *length <= bytes.len());
    let content = &bytes[..length];
    let body = snapshot_body(content);
    assert!(content.starts_with(b"---\n") || body.len() == content.len());
}
