//! Deterministic witness tests for encoding_rs ETNA variants.
//!
//! Each `witness_<name>_case_<tag>` passes on the base HEAD and fails under the
//! corresponding `etna/<variant>` branch (or with the matching patch applied).
//! Witnesses call `property_<name>` directly with frozen inputs — no
//! proptest/quickcheck/RNG/clock machinery.
//!
//! All properties in this workload assert *panic-freedom* of a public API on a
//! carefully chosen input. The property function returns `Pass` whenever the
//! call returns without panicking; a panic in the library-under-test aborts
//! the property call and the witness fails with the Rust panic message. That
//! is by design — the injected mutations reintroduce the very panic the fix
//! commit silenced, so the witness expectation is "the call completed without
//! panicking".

use encoding_rs::etna::{
    property_for_label_no_panic, property_short_buffer_encode_no_panic,
    property_short_buffer_encode_utf16_no_panic, PropertyResult,
};

fn expect_pass(r: PropertyResult, what: &str) {
    match r {
        PropertyResult::Pass => {}
        PropertyResult::Fail(m) => panic!("{}: property failed: {}", what, m),
        PropertyResult::Discard => panic!("{}: unexpected discard", what),
    }
}

// ──────────────────────────────────────────────────────────────────────────
// Variant: overlong_label_panic_b9c57c2_1
//
// `Encoding::for_label(bytes)` with a label longer than LONGEST_LABEL_LENGTH
// (19) bytes must return `None` without panicking. The buggy version (comparison
// `trimmed_pos > LONGEST_LABEL_LENGTH` instead of `==`) writes past the end of
// the 19-byte trim buffer on the 20th alphanumeric byte, triggering a bounds
// panic.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn witness_for_label_no_panic_case_twenty_a() {
    // 20 lowercase 'a' bytes — all match the `b'a'..=b'z'` arm and are copied
    // into the 19-byte trim buffer. Index 19 is out of bounds.
    expect_pass(
        property_for_label_no_panic(b"aaaaaaaaaaaaaaaaaaaa".to_vec()),
        "for_label_no_panic / twenty_a",
    );
}

#[test]
fn witness_for_label_no_panic_case_twenty_z_upper() {
    // 20 uppercase 'Z' bytes — exercises the `b'A'..=b'Z'` arm, which shares
    // the same bounds-check bug.
    expect_pass(
        property_for_label_no_panic(b"ZZZZZZZZZZZZZZZZZZZZ".to_vec()),
        "for_label_no_panic / twenty_z_upper",
    );
}

// ──────────────────────────────────────────────────────────────────────────
// Variant: ncr_short_buffer_panic_234bf08f_1
//
// `Encoder::encode_from_utf8(src, dst, last)` must return a CoderResult when
// `dst.len() < NCR_EXTRA` (10) instead of panicking on an underflowing
// `dst.len() - NCR_EXTRA`. A non-UTF encoding (windows-1252) is required so
// that `can_encode_everything()` is false and the subtraction is taken.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text() {
    // buf_len_byte = 0 → buf_len = 0, text = "a" ensures the encoder enters
    // the sub-10 path on a non-UTF encoding.
    expect_pass(
        property_short_buffer_encode_no_panic("a".to_string(), 0),
        "short_buffer_encode_no_panic / empty_dst_nonempty_text",
    );
}

#[test]
fn witness_short_buffer_encode_no_panic_case_five_byte_buffer() {
    // buf_len_byte = 5 → buf_len = 5; still below NCR_EXTRA (10) and still
    // panics under the buggy path.
    expect_pass(
        property_short_buffer_encode_no_panic("abc".to_string(), 5),
        "short_buffer_encode_no_panic / five_byte_buffer",
    );
}

// ──────────────────────────────────────────────────────────────────────────
// Variant: encode_utf16_ncr_spill_panic_d894e27_1
//
// `Encoder::encode_from_utf16(src, dst, last)` must not panic on subslicing
// after an NCR is written into a buffer that has room for one NCR but less
// than room for another. The fix commit (d894e27d) added an early return
// after `write_ncr` when `total_written >= effective_dst_len`; the buggy
// version subslices `&mut dst[total_written..effective_dst_len]` with
// `total_written > effective_dst_len`.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn witness_short_buffer_encode_utf16_no_panic_case_one_unmappable() {
    // U+4E00 is not in windows-1252. NCR output "&#19968;" is 8 bytes.
    // buf_len = 11 → effective_dst_len = 1. After write_ncr, total_written = 8,
    // which is > effective_dst_len (1), triggering the subslicing panic.
    expect_pass(
        property_short_buffer_encode_utf16_no_panic(vec![0x4E00u16], 11),
        "short_buffer_encode_utf16_no_panic / one_unmappable",
    );
}

#[test]
fn witness_short_buffer_encode_utf16_no_panic_case_two_unmappables() {
    // Two unmappables — first write_ncr spills total_written past
    // effective_dst_len, second iteration panics.
    expect_pass(
        property_short_buffer_encode_utf16_no_panic(vec![0x4E00u16, 0x4E01u16], 14),
        "short_buffer_encode_utf16_no_panic / two_unmappables",
    );
}
