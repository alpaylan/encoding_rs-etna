# encoding_rs — Injected Bugs

Total mutations: 3

All three mutations are *panic-reintroduction* bugs: each reverts a targeted
fix commit so that a public API that should return a `CoderResult` / `Option`
on an edge case now panics inside the library. The property for every variant
asserts *panic-freedom* of that API; the witness fails on the variant branch
with a Rust panic message.

## Bug Index

| # | Name | Variant | File | Injection | Fix Commit |
|---|------|---------|------|-----------|------------|
| 1 | `Encoding::for_label overlong-label OOB` | `overlong_label_panic_b9c57c2_1` | `patches/overlong_label_panic_b9c57c2_1.patch` | `patch` | `b9c57c278742e095889c2ee1354c3efbd3eb7274` |
| 2 | `Encoder::encode_from_utf8 short-buffer NCR underflow` | `ncr_short_buffer_panic_234bf08f_1` | `patches/ncr_short_buffer_panic_234bf08f_1.patch` | `patch` | `234bf08f703e0e5cccdd35b1d009e64ac95b450c` |
| 3 | `Encoder::encode_from_utf16 NCR spill subslicing` | `encode_utf16_ncr_spill_panic_d894e27_1` | `patches/encode_utf16_ncr_spill_panic_d894e27_1.patch` | `patch` | `d894e27dfad14ec3b76e39e99dbb4fd00552a1dc` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `overlong_label_panic_b9c57c2_1` | `property_for_label_no_panic` | `witness_for_label_no_panic_case_twenty_a`, `witness_for_label_no_panic_case_twenty_z_upper` |
| `ncr_short_buffer_panic_234bf08f_1` | `property_short_buffer_encode_no_panic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`, `witness_short_buffer_encode_no_panic_case_five_byte_buffer` |
| `encode_utf16_ncr_spill_panic_d894e27_1` | `property_short_buffer_encode_utf16_no_panic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`, `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `property_for_label_no_panic` | ✓ | ✓ | ✓ | ✓ |
| `property_short_buffer_encode_no_panic` | ✓ | ✓ | ✓ | ✓ |
| `property_short_buffer_encode_utf16_no_panic` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. `Encoding::for_label` overlong-label OOB

- **Variant**: `overlong_label_panic_b9c57c2_1`
- **Location**: `patches/overlong_label_panic_b9c57c2_1.patch`
- **Property**: `property_for_label_no_panic`
- **Witness(es)**: `witness_for_label_no_panic_case_twenty_a`, `witness_for_label_no_panic_case_twenty_z_upper`
- **Fix commit**: `b9c57c278742e095889c2ee1354c3efbd3eb7274` — fix the bounds check on the trim buffer inside `Encoding::for_label`
- **Invariant violated**: `Encoding::for_label(bytes)` must never panic; for any unknown label it must return `None`.
- **How the mutation triggers**: In `Encoding::for_label`, the two bounds checks `if trimmed_pos == LONGEST_LABEL_LENGTH` are changed to `if trimmed_pos > LONGEST_LABEL_LENGTH`. On the 20th alphanumeric byte, `trimmed[trimmed_pos]` is written with `trimmed_pos == 19 == LONGEST_LABEL_LENGTH`, which is the first index *past* the end of the 19-byte `trimmed` buffer, so the write panics with `index out of bounds: the len is 19 but the index is 19`.

### 2. `Encoder::encode_from_utf8` short-buffer NCR underflow

- **Variant**: `ncr_short_buffer_panic_234bf08f_1`
- **Location**: `patches/ncr_short_buffer_panic_234bf08f_1.patch`
- **Property**: `property_short_buffer_encode_no_panic`
- **Witness(es)**: `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`, `witness_short_buffer_encode_no_panic_case_five_byte_buffer`
- **Fix commit**: `234bf08f703e0e5cccdd35b1d009e64ac95b450c` — "Avoid panic when the output buffer is too short for an NCR."
- **Invariant violated**: `Encoder::encode_from_utf8(src, dst, last)` must return a `CoderResult` for every `dst` length, including `dst.len() < NCR_EXTRA` (10), instead of panicking.
- **How the mutation triggers**: In `Encoder::encode_from_utf8`, the `if dst_len < NCR_EXTRA { return (CoderResult::OutputFull, 0, 0, false); }` guard is removed. On a non-UTF target encoding (e.g. `windows-1252`), `can_encode_everything()` is `false`, so the `else` branch evaluates `dst_len - NCR_EXTRA` with `dst_len < 10`. The subtraction underflows to a huge `usize`, which is then used to subslice `dst`, and the subslice index panics with `range end index … out of range for slice of length N`.

### 3. `Encoder::encode_from_utf16` NCR-spill subslicing

- **Variant**: `encode_utf16_ncr_spill_panic_d894e27_1`
- **Location**: `patches/encode_utf16_ncr_spill_panic_d894e27_1.patch`
- **Property**: `property_short_buffer_encode_utf16_no_panic`
- **Witness(es)**: `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`, `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables`
- **Fix commit**: `d894e27dfad14ec3b76e39e99dbb4fd00552a1dc` — "Fix subslicing with bad indices in `Encoder::encode_from_utf16`."
- **Invariant violated**: `Encoder::encode_from_utf16(src, dst, last)` must not panic when the caller supplies a `dst` that has room for exactly one NCR but *less* than room for another. It must return `CoderResult::OutputFull` / `InputEmpty`.
- **How the mutation triggers**: In `Encoder::encode_from_utf16`, the early-return block that checks `if total_written >= effective_dst_len { ... }` *after* `write_ncr(unmappable, &mut dst[total_written..])` is removed. An unmappable code unit (e.g. `U+4E00` in `windows-1252`) writes an 8-byte NCR (`&#19968;`) at `total_written`; with `effective_dst_len = dst.len() - NCR_EXTRA = 1` and `total_written = 8`, the *next* iteration subslices `&mut dst[total_written..effective_dst_len]` with `total_written (8) > effective_dst_len (1)` and panics with `slice index starts at 8 but ends at 1`.
