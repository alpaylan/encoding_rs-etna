# encoding_rs — ETNA Tasks

Total tasks: 12

ETNA tasks are **mutation/property/witness triplets**. Each row below is one
runnable task. All properties assert *panic-freedom* of a public API; the
runner wraps every invocation in `catch_unwind` so a panic is reported as a
counterexample and the process always exits 0 with JSON on stdout.

## Task Index

| Task | Variant | Framework | Property | Witness | Command |
|------|---------|-----------|----------|---------|---------|
| 001  | `overlong_label_panic_b9c57c2_1`        | proptest    | `property_for_label_no_panic`                  | `witness_for_label_no_panic_case_twenty_a`                                | `cargo run --release --bin etna -- proptest ForLabelNoPanic` |
| 002  | `overlong_label_panic_b9c57c2_1`        | quickcheck  | `property_for_label_no_panic`                  | `witness_for_label_no_panic_case_twenty_a`                                | `cargo run --release --bin etna -- quickcheck ForLabelNoPanic` |
| 003  | `overlong_label_panic_b9c57c2_1`        | crabcheck   | `property_for_label_no_panic`                  | `witness_for_label_no_panic_case_twenty_a`                                | `cargo run --release --bin etna -- crabcheck ForLabelNoPanic` |
| 004  | `overlong_label_panic_b9c57c2_1`        | hegel       | `property_for_label_no_panic`                  | `witness_for_label_no_panic_case_twenty_a`                                | `cargo run --release --bin etna -- hegel ForLabelNoPanic` |
| 005  | `ncr_short_buffer_panic_234bf08f_1`     | proptest    | `property_short_buffer_encode_no_panic`        | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`       | `cargo run --release --bin etna -- proptest ShortBufferEncodeNoPanic` |
| 006  | `ncr_short_buffer_panic_234bf08f_1`     | quickcheck  | `property_short_buffer_encode_no_panic`        | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`       | `cargo run --release --bin etna -- quickcheck ShortBufferEncodeNoPanic` |
| 007  | `ncr_short_buffer_panic_234bf08f_1`     | crabcheck   | `property_short_buffer_encode_no_panic`        | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`       | `cargo run --release --bin etna -- crabcheck ShortBufferEncodeNoPanic` |
| 008  | `ncr_short_buffer_panic_234bf08f_1`     | hegel       | `property_short_buffer_encode_no_panic`        | `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text`       | `cargo run --release --bin etna -- hegel ShortBufferEncodeNoPanic` |
| 009  | `encode_utf16_ncr_spill_panic_d894e27_1`| proptest    | `property_short_buffer_encode_utf16_no_panic`  | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`          | `cargo run --release --bin etna -- proptest ShortBufferEncodeUtf16NoPanic` |
| 010  | `encode_utf16_ncr_spill_panic_d894e27_1`| quickcheck  | `property_short_buffer_encode_utf16_no_panic`  | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`          | `cargo run --release --bin etna -- quickcheck ShortBufferEncodeUtf16NoPanic` |
| 011  | `encode_utf16_ncr_spill_panic_d894e27_1`| crabcheck   | `property_short_buffer_encode_utf16_no_panic`  | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`          | `cargo run --release --bin etna -- crabcheck ShortBufferEncodeUtf16NoPanic` |
| 012  | `encode_utf16_ncr_spill_panic_d894e27_1`| hegel       | `property_short_buffer_encode_utf16_no_panic`  | `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable`          | `cargo run --release --bin etna -- hegel ShortBufferEncodeUtf16NoPanic` |

## Witness catalog

Each witness is a deterministic concrete test. Base build: all 6 pass. On the
matching `etna/<variant>` branch the variant's 2 witnesses fail with a panic;
the other 4 still pass.

- `witness_for_label_no_panic_case_twenty_a` — `b"aaaaaaaaaaaaaaaaaaaa"` → `Encoding::for_label` must return `None`; buggy build panics with `index out of bounds: the len is 19 but the index is 19` on the 20th `a`.
- `witness_for_label_no_panic_case_twenty_z_upper` — `b"ZZZZZZZZZZZZZZZZZZZZ"` → exercises the `b'A'..=b'Z'` arm of the same trim-buffer check.
- `witness_short_buffer_encode_no_panic_case_empty_dst_nonempty_text` — `text="a"`, `buf_len=0` → `windows-1252` encoder; buggy build panics on `dst_len - NCR_EXTRA` underflow.
- `witness_short_buffer_encode_no_panic_case_five_byte_buffer` — `text="abc"`, `buf_len=5` → still below `NCR_EXTRA (10)`; same underflow.
- `witness_short_buffer_encode_utf16_no_panic_case_one_unmappable` — `[0x4E00]`, `buf_len=11` → one NCR (8 bytes) lands past `effective_dst_len=1`; buggy build subslices `dst[8..1]` and panics.
- `witness_short_buffer_encode_utf16_no_panic_case_two_unmappables` — `[0x4E00, 0x4E01]`, `buf_len=14` → two unmappables; second iteration subslices past-end.
