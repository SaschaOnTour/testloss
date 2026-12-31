//! Proofs with Kani over every answer up to a length; `scripts/proofs.sh` runs them.

use super::blobs::first;

/// More bytes add no new case, only time.
const LONGEST: usize = 12;

/// Whatever git answers, the first content is cut out without a panic and lies within it (INV-8).
#[kani::proof]
#[kani::unwind(14)]
fn the_first_content_lies_within_the_answer() {
    let bytes: [u8; LONGEST] = kani::any();
    let length = kani::any_where(|length: &usize| *length <= bytes.len());
    if let Some((content, rest)) = first(&bytes[..length], "a") {
        assert!(content.len() + rest.len() < length);
    }
}
