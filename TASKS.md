# encoding_rs — ETNA Tasks

Total tasks: 12

## Task Index

| Task | Variant | Framework | Property | Witness |
|------|---------|-----------|----------|---------|
| 001 | `encode_utf16_ncr_spill_panic_d894e27_1` | proptest | `ShortBufferEncodeUtf16NoPanic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` |
| 002 | `encode_utf16_ncr_spill_panic_d894e27_1` | quickcheck | `ShortBufferEncodeUtf16NoPanic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` |
| 003 | `encode_utf16_ncr_spill_panic_d894e27_1` | crabcheck | `ShortBufferEncodeUtf16NoPanic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` |
| 004 | `encode_utf16_ncr_spill_panic_d894e27_1` | hegel | `ShortBufferEncodeUtf16NoPanic` | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` |
| 005 | `ncr_short_buffer_panic_234bf08_1` | proptest | `ShortBufferEncodeNoPanic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` |
| 006 | `ncr_short_buffer_panic_234bf08_1` | quickcheck | `ShortBufferEncodeNoPanic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` |
| 007 | `ncr_short_buffer_panic_234bf08_1` | crabcheck | `ShortBufferEncodeNoPanic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` |
| 008 | `ncr_short_buffer_panic_234bf08_1` | hegel | `ShortBufferEncodeNoPanic` | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` |
| 009 | `overlong_label_panic_b9c57c2_1` | proptest | `ForLabelNoPanic` | `witness_for_label_no_panic_case_twenty_a` |
| 010 | `overlong_label_panic_b9c57c2_1` | quickcheck | `ForLabelNoPanic` | `witness_for_label_no_panic_case_twenty_a` |
| 011 | `overlong_label_panic_b9c57c2_1` | crabcheck | `ForLabelNoPanic` | `witness_for_label_no_panic_case_twenty_a` |
| 012 | `overlong_label_panic_b9c57c2_1` | hegel | `ForLabelNoPanic` | `witness_for_label_no_panic_case_twenty_a` |

## Witness Catalog

- `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` — base passes, variant fails
- `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables` — base passes, variant fails
- `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` — base passes, variant fails
- `witness_short_buffer_encode_no_panic_case_five_byte_buffer` — base passes, variant fails
- `witness_for_label_no_panic_case_twenty_a` — base passes, variant fails
- `witness_for_label_no_panic_case_twenty_z_upper` — base passes, variant fails
