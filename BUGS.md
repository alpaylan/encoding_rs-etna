# encoding_rs — Injected Bugs

Total mutations: 3

## Bug Index

| # | Variant | Name | Location | Injection | Fix Commit |
|---|---------|------|----------|-----------|------------|
| 1 | `encode_utf16_ncr_spill_panic_d894e27_1` | `encode_utf16_ncr_spill_panic` | `src/lib.rs` | `patch` | `d894e27dfad14ec3b76e39e99dbb4fd00552a1dc` |
| 2 | `ncr_short_buffer_panic_234bf08_1` | `ncr_short_buffer_panic` | `src/lib.rs` | `patch` | `234bf08f703e0e5cccdd35b1d009e64ac95b450c` |
| 3 | `overlong_label_panic_b9c57c2_1` | `overlong_label_panic` | `src/lib.rs` | `patch` | `b9c57c278742e095889c2ee1354c3efbd3eb7274` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `encode_utf16_ncr_spill_panic_d894e27_1` | `ShortBufferEncodeUtf16NoPanic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`, `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables` |
| `ncr_short_buffer_panic_234bf08_1` | `ShortBufferEncodeNoPanic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`, `witness_short_buffer_encode_no_panic_case_five_byte_buffer` |
| `overlong_label_panic_b9c57c2_1` | `ForLabelNoPanic` | `witness_for_label_no_panic_case_twenty_a`, `witness_for_label_no_panic_case_twenty_z_upper` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `ShortBufferEncodeUtf16NoPanic` | ✓ | ✓ | ✓ | ✓ |
| `ShortBufferEncodeNoPanic` | ✓ | ✓ | ✓ | ✓ |
| `ForLabelNoPanic` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. encode_utf16_ncr_spill_panic

- **Variant**: `encode_utf16_ncr_spill_panic_d894e27_1`
- **Location**: `src/lib.rs`
- **Property**: `ShortBufferEncodeUtf16NoPanic`
- **Witness(es)**:
  - `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`
  - `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables`
- **Source**: Fix subslicing with bad indices in `Encoder::encode_from_utf16`.
  > `Encoder::encode_from_utf16` advanced `total_written` past `effective_dst_len` when writing an NCR into a buffer that had room for exactly one NCR but not another, then subsliced `dst[total_written..effective_dst_len]` with `total_written > effective_dst_len` and panicked; the fix stops iterating as soon as the NCR consumes all remaining room.
- **Fix commit**: `d894e27dfad14ec3b76e39e99dbb4fd00552a1dc` — Fix subslicing with bad indices in `Encoder::encode_from_utf16`.
- **Invariant violated**: `Encoder::encode_from_utf16(src, dst, last)` must not panic when the caller supplies a `dst` that has room for exactly one NCR but *less* than room for another. It must return `CoderResult::OutputFull` / `InputEmpty`.
- **How the mutation triggers**: In `Encoder::encode_from_utf16`, the early-return block that checks `if total_written >= effective_dst_len { ... }` *after* `write_ncr(unmappable, &mut dst[total_written..])` is removed. An unmappable code unit (e.g. `U+4E00` in `windows-1252`) writes an 8-byte NCR (`&#19968;`) at `total_written`; with `effective_dst_len = dst.len() - NCR_EXTRA = 1` and `total_written = 8`, the *next* iteration subslices `&mut dst[total_written..effective_dst_len]` with `total_written (8) > effective_dst_len (1)` and panics with `slice index starts at 8 but ends at 1`.

### 2. ncr_short_buffer_panic

- **Variant**: `ncr_short_buffer_panic_234bf08_1`
- **Location**: `src/lib.rs`
- **Property**: `ShortBufferEncodeNoPanic`
- **Witness(es)**:
  - `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`
  - `witness_short_buffer_encode_no_panic_case_five_byte_buffer`
- **Source**: Avoid panic when the output buffer is too short for an NCR.
  > `Encoder::encode_from_utf8` subtracted `NCR_EXTRA` from the destination length without first checking that the buffer was long enough; on a non-UTF target the subtraction underflowed `usize`, and the huge subslice index panicked instead of returning `CoderResult::OutputFull`.
- **Fix commit**: `234bf08f703e0e5cccdd35b1d009e64ac95b450c` — Avoid panic when the output buffer is too short for an NCR.
- **Invariant violated**: `Encoder::encode_from_utf8(src, dst, last)` must return a `CoderResult` for every `dst` length, including `dst.len() < NCR_EXTRA` (10), instead of panicking.
- **How the mutation triggers**: In `Encoder::encode_from_utf8`, the `if dst_len < NCR_EXTRA { return (CoderResult::OutputFull, 0, 0, false); }` guard is removed. On a non-UTF target encoding (e.g. `windows-1252`), `can_encode_everything()` is `false`, so the `else` branch evaluates `dst_len - NCR_EXTRA` with `dst_len < 10`. The subtraction underflows to a huge `usize`, which is then used to subslice `dst`, and the subslice index panics with `range end index … out of range for slice of length N`.

### 3. overlong_label_panic

- **Variant**: `overlong_label_panic_b9c57c2_1`
- **Location**: `src/lib.rs`
- **Property**: `ForLabelNoPanic`
- **Witness(es)**:
  - `witness_for_label_no_panic_case_twenty_a`
  - `witness_for_label_no_panic_case_twenty_z_upper`
- **Source**: Make overlong bogus labels not panic.
  > `Encoding::for_label` trimmed labels into a fixed-size `[u8; LONGEST_LABEL_LENGTH]` buffer but used `==` to stop writing; an overlong alphanumeric label kept writing past index 18 and panicked with an index-out-of-bounds instead of returning `None`.
- **Fix commit**: `b9c57c278742e095889c2ee1354c3efbd3eb7274` — Make overlong bogus labels not panic.
- **Invariant violated**: `Encoding::for_label(bytes)` must never panic; for any unknown label it must return `None`.
- **How the mutation triggers**: In `Encoding::for_label`, the two bounds checks `if trimmed_pos == LONGEST_LABEL_LENGTH` are changed to `if trimmed_pos > LONGEST_LABEL_LENGTH`. On the 20th alphanumeric byte, `trimmed[trimmed_pos]` is written with `trimmed_pos == 19 == LONGEST_LABEL_LENGTH`, which is the first index *past* the end of the 19-byte `trimmed` buffer, so the write panics with `index out of bounds: the len is 19 but the index is 19`.
