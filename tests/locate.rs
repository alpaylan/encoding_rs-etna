//! Fault-localization integration tests for encoding_rs.
//!
//! One `#[test]` per property in src/bin/etna-faultloc.rs's dispatch.
//! Each test runs `crabcheck::quickcheck_with_locate!` on the property,
//! prints the report, and emits a single `@@LOCATE@@ {<json>}` line on
//! stdout. Tests never panic — the driver classifies success/failure
//! from the JSON.

#![cfg(feature = "etna")]

use std::fmt;

use crabcheck::quickcheck::{Arbitrary, Mutate};
use encoding_rs::etna::{
    property_for_label_no_panic, property_short_buffer_encode_no_panic,
    property_short_buffer_encode_utf16_no_panic, PropertyResult,
};
use rand::Rng;

#[derive(Clone)]
struct ForLabelInput(Vec<u8>);
impl fmt::Debug for ForLabelInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone)]
struct ShortBufInput {
    text: String,
    buf_byte: u8,
}
impl fmt::Debug for ShortBufInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}, buf_byte={}", self.text, self.buf_byte)
    }
}

#[derive(Clone)]
struct Utf16Input {
    code_units: Vec<u16>,
    buf_byte: u8,
}
impl fmt::Debug for Utf16Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}, buf_byte={}", self.code_units, self.buf_byte)
    }
}

impl<R: Rng> Arbitrary<R> for ForLabelInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 65) as usize;
        ForLabelInput((0..len).map(|_| rng.random()).collect())
    }
}

impl<R: Rng> Arbitrary<R> for ShortBufInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 33) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| rng.random()).collect();
        ShortBufInput {
            text: String::from_utf8_lossy(&bytes).into_owned(),
            buf_byte: rng.random(),
        }
    }
}

impl<R: Rng> Arbitrary<R> for Utf16Input {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 33) as usize;
        Utf16Input {
            code_units: (0..len).map(|_| rng.random()).collect(),
            buf_byte: rng.random(),
        }
    }
}

fn mutate_bytes<R: Rng>(rng: &mut R, v: &[u8], max: usize) -> Vec<u8> {
    let mut out = v.to_vec();
    match rng.random_range(0u8..3) {
        0 if !out.is_empty() => {
            let i = rng.random_range(0..out.len());
            let b = rng.random_range(0u32..8);
            out[i] ^= 1u8 << b;
        }
        1 if out.len() < max => out.push(rng.random()),
        _ if !out.is_empty() => {
            out.pop();
        }
        _ => {}
    }
    out
}

impl<R: Rng> Mutate<R> for ForLabelInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        ForLabelInput(mutate_bytes(rng, &self.0, 64))
    }
}

impl<R: Rng> Mutate<R> for ShortBufInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        if rng.random_bool(0.7) {
            let bytes = mutate_bytes(rng, out.text.as_bytes(), 32);
            out.text = String::from_utf8_lossy(&bytes).into_owned();
        } else {
            out.buf_byte ^= 1u8 << rng.random_range(0u32..8);
        }
        out
    }
}

impl<R: Rng> Mutate<R> for Utf16Input {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        match rng.random_range(0u8..3) {
            0 if !out.code_units.is_empty() => {
                let i = rng.random_range(0..out.code_units.len());
                let bit = rng.random_range(0u32..16);
                out.code_units[i] ^= 1u16 << bit;
            }
            1 if out.code_units.len() < 32 => out.code_units.push(rng.random()),
            _ => out.buf_byte ^= 1u8 << rng.random_range(0u32..8),
        }
        out
    }
}

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn property_for_label_no_panic_test(ForLabelInput(v): ForLabelInput) -> Option<bool> {
    to_opt(property_for_label_no_panic(v))
}

fn property_short_buffer_encode_no_panic_test(v: ShortBufInput) -> Option<bool> {
    to_opt(property_short_buffer_encode_no_panic(v.text, v.buf_byte))
}

fn property_short_buffer_encode_utf16_no_panic_test(v: Utf16Input) -> Option<bool> {
    to_opt(property_short_buffer_encode_utf16_no_panic(v.code_units, v.buf_byte))
}

fn emit_locate_json(r: &crabcheck::profiling::LocateResult) {
    use crabcheck::quickcheck::ResultStatus;
    let status = match &r.run.status {
        ResultStatus::Failed { .. } => "Failed",
        ResultStatus::Finished => "Finished",
        ResultStatus::GaveUp => "GaveUp",
        ResultStatus::TimedOut => "TimedOut",
        ResultStatus::Aborted { .. } => "Aborted",
    };
    let top = if let Some(s) = r.top() {
        serde_json::json!({
            "rank": s.rank,
            "file": s.region.file,
            "function": s.region.function,
            "start_line": s.region.start_line,
            "end_line": s.region.end_line,
            "ochiai": s.region.suspiciousness.ochiai,
            "delta": s.region.delta,
            "panic_overlap": s.panic_overlap,
            "confidence": format!("{}", s.confidence),
            "confidence_rule": s.confidence_rule,
        })
    } else {
        serde_json::Value::Null
    };
    let top_5: Vec<_> = r
        .suspects
        .iter()
        .take(5)
        .map(|s| {
            serde_json::json!({
                "rank": s.rank,
                "file": s.region.file,
                "function": s.region.function,
                "start_line": s.region.start_line,
                "end_line": s.region.end_line,
                "confidence": format!("{}", s.confidence),
                "confidence_rule": s.confidence_rule,
                "panic_overlap": s.panic_overlap,
            })
        })
        .collect();
    let diags: Vec<_> = r.diagnostics.iter().map(|d| d.tag()).collect();
    let out = serde_json::json!({
        "status": status,
        "passed": r.run.passed,
        "discarded": r.run.discarded,
        "n_panics": r.n_panics,
        "n_suspects": r.suspects.len(),
        "top": top,
        "top_5": top_5,
        "diagnostics": diags,
    });
    println!("@@LOCATE@@ {}", out);
}

#[test]
fn locate_for_label_no_panic() {
    let report =
        crabcheck::quickcheck_with_locate!(property_for_label_no_panic_test, "encoding_rs");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_short_buffer_encode_no_panic() {
    let report = crabcheck::quickcheck_with_locate!(
        property_short_buffer_encode_no_panic_test,
        "encoding_rs"
    );
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_short_buffer_encode_utf16_no_panic() {
    let report = crabcheck::quickcheck_with_locate!(
        property_short_buffer_encode_utf16_no_panic_test,
        "encoding_rs"
    );
    eprintln!("{report}");
    emit_locate_json(&report);
}
