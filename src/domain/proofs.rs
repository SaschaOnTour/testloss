//! Proofs with Kani over every file up to a length; `scripts/proofs.sh` runs them.

use super::files::split_header;

/// Long enough for a header and something behind it.
const LONGEST: usize = 12;

/// The contract of `split_header` holds, so no byte is lost or doubled (INV-9). Whether insta wrote
/// what it splits off is a matter for the tests of small inputs.
#[kani::proof]
#[kani::unwind(13)]
fn a_snapshot_is_split_without_losing_a_byte() {
    let bytes: [u8; LONGEST] = kani::any();
    let length = kani::any_where(|length: &usize| *length <= bytes.len());
    split_header(&bytes[..length]);
}
