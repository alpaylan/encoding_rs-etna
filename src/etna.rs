//! ETNA framework-neutral property functions for encoding_rs.
//!
//! Each `property_<name>` is a pure function taking concrete, owned inputs and
//! returning `PropertyResult`. Framework adapters (proptest/quickcheck/crabcheck/hegel)
//! in `src/bin/etna.rs` and deterministic witness tests in `tests/etna_witnesses.rs`
//! both call these functions directly — no re-implementation of the invariant
//! inside any adapter.

#![allow(missing_docs)]

use crate::Encoding;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub enum PropertyResult {
    Pass,
    Fail(String),
    Discard,
}

// ──────────────────────────────────────────────────────────────────────────
// Property: Encoding::for_label must never panic.
//
// Regression for b9c57c27 ("Make overlong bogus labels not panic") — the
// pre-fix label-resolution loop wrote one byte past the end of a fixed-size
// 19-byte trim buffer when handed a 20+ character label, triggering an index
// out-of-bounds panic. The fixed code checks `trimmed_pos == LONGEST_LABEL_LENGTH`
// before writing and returns `None` for over-length labels.
//
// Invariant: for any input byte slice, `Encoding::for_label(bytes)` returns
// (either `Some(&Encoding)` or `None`) without panicking.
// ──────────────────────────────────────────────────────────────────────────
pub fn property_for_label_no_panic(bytes: Vec<u8>) -> PropertyResult {
    // Cap the size to keep randomized runs fast; labels with hundreds of bytes
    // aren't more interesting than labels with ~32 bytes for this invariant.
    if bytes.len() > 64 {
        return PropertyResult::Discard;
    }
    // If the call returns we pass (whatever it returns is fine — only
    // panic-freedom is being asserted). If it panics, the adapter's
    // `catch_unwind` wrapper reports Fail.
    let _ = Encoding::for_label(&bytes);
    PropertyResult::Pass
}

// ──────────────────────────────────────────────────────────────────────────
// Property: Encoder::encode_from_utf8 must not panic when the destination
// buffer is smaller than `NCR_EXTRA` (10) bytes.
//
// Regression for 234bf08f ("Avoid panic when the output buffer is too short
// for an NCR") — the pre-fix `effective_dst_len = dst_len - NCR_EXTRA`
// underflowed when `dst_len < NCR_EXTRA`, producing a panic on the
// `usize` subtraction. The fix returns `CoderResult::OutputFull` up front
// when the buffer is too small.
//
// The invariant is framed over a concrete non-UTF encoding (windows-1252)
// whose encoder takes the NCR code path; `encode_from_utf8` must return
// without panicking for any input text and destination buffer size, even
// zero-length destinations.
// ──────────────────────────────────────────────────────────────────────────
pub fn property_short_buffer_encode_no_panic(text: String, buf_len_byte: u8) -> PropertyResult {
    // Restrict input length so randomized trials stay quick.
    if text.len() > 64 {
        return PropertyResult::Discard;
    }
    // Choose an encoding that cannot encode everything (forces NCR path on
    // unmappables). windows-1252 is a stable, widely-supported choice.
    let enc = match Encoding::for_label(b"windows-1252") {
        Some(e) => e,
        None => return PropertyResult::Discard,
    };
    // Map the byte to a buffer length in [0, 15] — the bug triggers for any
    // `buf_len < 10`, but larger values exercise the non-panicking path too.
    let buf_len = (buf_len_byte as usize) % 16;
    let mut encoder = enc.new_encoder();
    let mut dst = vec![0u8; buf_len];
    // `last = true` forces the encoder to flush; `false` is also valid.
    let (_result, _read, _written, _had_unmappables) =
        encoder.encode_from_utf8(&text, &mut dst, true);
    PropertyResult::Pass
}

// ──────────────────────────────────────────────────────────────────────────
// Property: Encoder::encode_from_utf16 must not panic on the NCR spill path.
//
// Regression for d894e27d ("Fix subslicing with bad indices in
// Encoder::encode_from_utf16") — the pre-fix `encode_from_utf16_with_replacement`
// path lacked the post-write-ncr check that `encode_from_utf8` already had.
// After an unmappable was written, `total_written` could exceed
// `effective_dst_len` without the early-return, and the subsequent slice
// `&mut dst[total_written..]` panicked when a second NCR was emitted into the
// now-too-small buffer.
//
// Invariant: for any UTF-16 input and destination buffer, the encoder returns
// normally (never panics) on the NCR path.
// ──────────────────────────────────────────────────────────────────────────
pub fn property_short_buffer_encode_utf16_no_panic(
    code_units: Vec<u16>,
    buf_len_byte: u8,
) -> PropertyResult {
    if code_units.len() > 32 {
        return PropertyResult::Discard;
    }
    let enc = match Encoding::for_label(b"windows-1252") {
        Some(e) => e,
        None => return PropertyResult::Discard,
    };
    let buf_len = (buf_len_byte as usize) % 32;
    let mut encoder = enc.new_encoder();
    let mut dst = vec![0u8; buf_len];
    let (_result, _read, _written, _had_unmappables) =
        encoder.encode_from_utf16(&code_units, &mut dst, true);
    PropertyResult::Pass
}
