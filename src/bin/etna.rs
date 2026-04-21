// ETNA workload runner for encoding_rs.
//
// Usage: cargo run --release --bin etna -- <tool> <property>
//   tool:     etna | proptest | quickcheck | crabcheck | hegel
//   property: ForLabelNoPanic | ShortBufferEncodeNoPanic
//             | ShortBufferEncodeUtf16NoPanic | All
//
// Each invocation emits a single JSON line on stdout and exits 0
// (usage errors exit 2). Every property asserts *panic-freedom* of a
// public API; a panic inside the library-under-test is caught by each
// framework (or by our explicit `catch_unwind` wrapper for hegel) and
// surfaced as a counterexample.

use crabcheck::quickcheck as crabcheck_qc;
use crabcheck::quickcheck::Arbitrary as CcArbitrary;
use encoding_rs::etna::{
    property_for_label_no_panic, property_short_buffer_encode_no_panic,
    property_short_buffer_encode_utf16_no_panic, PropertyResult,
};
use hegel::{generators as hgen, HealthCheck, Hegel, Settings as HegelSettings, TestCase};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestError};
use quickcheck::{Arbitrary as QcArbitrary, Gen, QuickCheck, ResultStatus, TestResult};
use rand::Rng;

use std::fmt;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy)]
struct Metrics {
    inputs: u64,
    elapsed_us: u128,
}

impl Metrics {
    fn combine(self, other: Metrics) -> Metrics {
        Metrics {
            inputs: self.inputs + other.inputs,
            elapsed_us: self.elapsed_us + other.elapsed_us,
        }
    }
}

type Outcome = (Result<(), String>, Metrics);

fn to_err(r: PropertyResult) -> Result<(), String> {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
        PropertyResult::Fail(m) => Err(m),
    }
}

const ALL_PROPERTIES: &[&str] = &[
    "ForLabelNoPanic",
    "ShortBufferEncodeNoPanic",
    "ShortBufferEncodeUtf16NoPanic",
];

fn cases_budget() -> u64 {
    std::env::var("ETNA_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000)
}

fn run_all<F: FnMut(&str) -> Outcome>(mut f: F) -> Outcome {
    let mut total = Metrics::default();
    for p in ALL_PROPERTIES {
        let (r, m) = f(p);
        total = total.combine(m);
        if let Err(e) = r {
            return (Err(e), total);
        }
    }
    (Ok(()), total)
}

// ============================================================================
// Input wrappers — each property's concrete args bundled into one value so
// quickcheck / crabcheck Arbitrary impls can describe them as a single param.
// Debug + Display are both required by the quickcheck fork's `etna` bound.
// ============================================================================

#[derive(Clone)]
struct ForLabelInput {
    bytes: Vec<u8>,
}

impl fmt::Debug for ForLabelInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.bytes)
    }
}

impl fmt::Display for ForLabelInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[derive(Clone)]
struct ShortBufInput {
    text: String,
    buf_byte: u8,
}

impl fmt::Debug for ShortBufInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}", self.text, self.buf_byte)
    }
}

impl fmt::Display for ShortBufInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[derive(Clone)]
struct Utf16Input {
    code_units: Vec<u16>,
    buf_byte: u8,
}

impl fmt::Debug for Utf16Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}", self.code_units, self.buf_byte)
    }
}

impl fmt::Display for Utf16Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

// ============================================================================
// Canonical witness inputs — used by `tool=etna` to deterministically replay
// the frozen counterexamples. Must match tests/etna_witnesses.rs.
// ============================================================================

fn check_for_label_no_panic() -> Result<(), String> {
    to_err(property_for_label_no_panic(b"aaaaaaaaaaaaaaaaaaaa".to_vec()))?;
    to_err(property_for_label_no_panic(b"ZZZZZZZZZZZZZZZZZZZZ".to_vec()))?;
    Ok(())
}

fn check_short_buffer_encode_no_panic() -> Result<(), String> {
    to_err(property_short_buffer_encode_no_panic("a".to_string(), 0))?;
    to_err(property_short_buffer_encode_no_panic("abc".to_string(), 5))?;
    Ok(())
}

fn check_short_buffer_encode_utf16_no_panic() -> Result<(), String> {
    to_err(property_short_buffer_encode_utf16_no_panic(vec![0x4E00u16], 11))?;
    to_err(property_short_buffer_encode_utf16_no_panic(
        vec![0x4E00u16, 0x4E01u16],
        14,
    ))?;
    Ok(())
}

fn run_etna_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_etna_property);
    }
    let t0 = Instant::now();
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| match property {
        "ForLabelNoPanic" => check_for_label_no_panic(),
        "ShortBufferEncodeNoPanic" => check_short_buffer_encode_no_panic(),
        "ShortBufferEncodeUtf16NoPanic" => check_short_buffer_encode_utf16_no_panic(),
        _ => Err(format!("Unknown property for etna: {}", property)),
    }));
    let elapsed_us = t0.elapsed().as_micros();
    let status = match result {
        Ok(r) => r,
        Err(payload) => Err(panic_msg(payload)),
    };
    (status, Metrics { inputs: 1, elapsed_us })
}

fn panic_msg(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "panic with non-string payload".to_string()
    }
}

// ============================================================================
// quickcheck Arbitrary
// ============================================================================

impl QcArbitrary for ForLabelInput {
    fn arbitrary(g: &mut Gen) -> Self {
        let len = (<u8 as QcArbitrary>::arbitrary(g) % 65) as usize;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(<u8 as QcArbitrary>::arbitrary(g));
        }
        ForLabelInput { bytes }
    }
}

impl QcArbitrary for ShortBufInput {
    fn arbitrary(g: &mut Gen) -> Self {
        let len = (<u8 as QcArbitrary>::arbitrary(g) % 33) as usize;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(<u8 as QcArbitrary>::arbitrary(g));
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let buf_byte = <u8 as QcArbitrary>::arbitrary(g);
        ShortBufInput { text, buf_byte }
    }
}

impl QcArbitrary for Utf16Input {
    fn arbitrary(g: &mut Gen) -> Self {
        let len = (<u8 as QcArbitrary>::arbitrary(g) % 33) as usize;
        let mut code_units = Vec::with_capacity(len);
        for _ in 0..len {
            code_units.push(<u16 as QcArbitrary>::arbitrary(g));
        }
        let buf_byte = <u8 as QcArbitrary>::arbitrary(g);
        Utf16Input { code_units, buf_byte }
    }
}

// ============================================================================
// crabcheck Arbitrary
// ============================================================================

impl<R: Rng> CcArbitrary<R> for ForLabelInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 65) as usize;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(rng.random::<u8>());
        }
        ForLabelInput { bytes }
    }
}

impl<R: Rng> CcArbitrary<R> for ShortBufInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 33) as usize;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(rng.random::<u8>());
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let buf_byte = rng.random::<u8>();
        ShortBufInput { text, buf_byte }
    }
}

impl<R: Rng> CcArbitrary<R> for Utf16Input {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let len = (rng.random::<u8>() % 33) as usize;
        let mut code_units = Vec::with_capacity(len);
        for _ in 0..len {
            code_units.push(rng.random::<u16>());
        }
        let buf_byte = rng.random::<u8>();
        Utf16Input { code_units, buf_byte }
    }
}

// ============================================================================
// proptest strategies
// ============================================================================

fn for_label_strategy() -> BoxedStrategy<ForLabelInput> {
    prop::collection::vec(any::<u8>(), 0..=64)
        .prop_map(|bytes| ForLabelInput { bytes })
        .boxed()
}

fn short_buf_strategy() -> BoxedStrategy<ShortBufInput> {
    (".{0,32}", any::<u8>())
        .prop_map(|(text, buf_byte)| ShortBufInput { text, buf_byte })
        .boxed()
}

fn utf16_strategy() -> BoxedStrategy<Utf16Input> {
    (prop::collection::vec(any::<u16>(), 0..=32), any::<u8>())
        .prop_map(|(code_units, buf_byte)| Utf16Input { code_units, buf_byte })
        .boxed()
}

// ============================================================================
// proptest adapter
// ============================================================================

fn run_proptest_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_proptest_property);
    }
    let counter = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let cfg = ProptestConfig {
        cases: cases_budget().min(u32::MAX as u64) as u32,
        max_shrink_iters: 32,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let mut runner = proptest::test_runner::TestRunner::new(cfg);
    let c = counter.clone();
    let result: Result<(), String> = match property {
        "ForLabelNoPanic" => runner
            .run(&for_label_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_for_label_no_panic(v.bytes.clone())
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "ShortBufferEncodeNoPanic" => runner
            .run(&short_buf_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_short_buffer_encode_no_panic(v.text.clone(), v.buf_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "ShortBufferEncodeUtf16NoPanic" => runner
            .run(&utf16_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_short_buffer_encode_utf16_no_panic(
                        v.code_units.clone(),
                        v.buf_byte,
                    )
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        _ => {
            return (
                Err(format!("Unknown property for proptest: {}", property)),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = counter.load(Ordering::Relaxed);
    (result, Metrics { inputs, elapsed_us })
}

// ============================================================================
// quickcheck adapter (fork with `etna` feature — fn-pointer API)
// ============================================================================

static QC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn qc_for_label_no_panic(v: ForLabelInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_for_label_no_panic(v.bytes) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn qc_short_buffer_encode_no_panic(v: ShortBufInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_short_buffer_encode_no_panic(v.text, v.buf_byte) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn qc_short_buffer_encode_utf16_no_panic(v: Utf16Input) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_short_buffer_encode_utf16_no_panic(v.code_units, v.buf_byte) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn run_quickcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_quickcheck_property);
    }
    QC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let budget = cases_budget();
    let mut qc = QuickCheck::new()
        .tests(budget)
        .max_tests(budget.saturating_mul(4))
        .max_time(Duration::from_secs(86_400));
    let result = match property {
        "ForLabelNoPanic" => qc.quicktest(qc_for_label_no_panic as fn(ForLabelInput) -> TestResult),
        "ShortBufferEncodeNoPanic" => {
            qc.quicktest(qc_short_buffer_encode_no_panic as fn(ShortBufInput) -> TestResult)
        }
        "ShortBufferEncodeUtf16NoPanic" => qc.quicktest(
            qc_short_buffer_encode_utf16_no_panic as fn(Utf16Input) -> TestResult,
        ),
        _ => {
            return (
                Err(format!("Unknown property for quickcheck: {}", property)),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = QC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        ResultStatus::Finished => Ok(()),
        ResultStatus::Failed { arguments } => Err(format!("({})", arguments.join(" "))),
        ResultStatus::Aborted { err } => Err(format!("quickcheck aborted: {:?}", err)),
        ResultStatus::TimedOut => Err("quickcheck timed out".to_string()),
        ResultStatus::GaveUp => Err(format!(
            "quickcheck gave up after {} tests",
            result.n_tests_passed
        )),
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// crabcheck adapter
// ============================================================================

static CC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cc_for_label_no_panic(v: ForLabelInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_for_label_no_panic(v.bytes) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_short_buffer_encode_no_panic(v: ShortBufInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_short_buffer_encode_no_panic(v.text, v.buf_byte) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_short_buffer_encode_utf16_no_panic(v: Utf16Input) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_short_buffer_encode_utf16_no_panic(v.code_units, v.buf_byte) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn run_crabcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_crabcheck_property);
    }
    CC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let cfg = crabcheck_qc::Config {
        tests: cases_budget(),
    };
    let result = match property {
        "ForLabelNoPanic" => crabcheck_qc::quickcheck_with_config(cfg, cc_for_label_no_panic),
        "ShortBufferEncodeNoPanic" => {
            crabcheck_qc::quickcheck_with_config(cfg, cc_short_buffer_encode_no_panic)
        }
        "ShortBufferEncodeUtf16NoPanic" => {
            crabcheck_qc::quickcheck_with_config(cfg, cc_short_buffer_encode_utf16_no_panic)
        }
        _ => {
            return (
                Err(format!("Unknown property for crabcheck: {}", property)),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = CC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        crabcheck_qc::ResultStatus::Finished => Ok(()),
        crabcheck_qc::ResultStatus::Failed { arguments } => {
            Err(format!("({})", arguments.join(" ")))
        }
        crabcheck_qc::ResultStatus::TimedOut => Err("crabcheck timed out".to_string()),
        crabcheck_qc::ResultStatus::GaveUp => Err(format!(
            "crabcheck gave up: passed={}, discarded={}",
            result.passed, result.discarded
        )),
        crabcheck_qc::ResultStatus::Aborted { error } => {
            Err(format!("crabcheck aborted: {}", error))
        }
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// hegel adapter (real hegeltest 0.3.7 — panic-on-cex API)
// ============================================================================

static HG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn hegel_settings() -> HegelSettings {
    HegelSettings::new()
        .test_cases(cases_budget())
        .suppress_health_check(HealthCheck::all())
}

fn hg_draw_u8(tc: &TestCase) -> u8 {
    let v = tc.draw(hgen::integers::<u32>().min_value(0).max_value(255));
    v as u8
}

fn hg_draw_u16(tc: &TestCase) -> u16 {
    let v = tc.draw(hgen::integers::<u32>().min_value(0).max_value(65535));
    v as u16
}

fn run_hegel_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_hegel_property);
    }
    HG_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let settings = hegel_settings();
    let run_result = std::panic::catch_unwind(AssertUnwindSafe(|| match property {
        "ForLabelNoPanic" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let len = (hg_draw_u8(&tc) % 65) as usize;
                let mut bytes = Vec::with_capacity(len);
                for _ in 0..len {
                    bytes.push(hg_draw_u8(&tc));
                }
                let cex = format!("({:?})", bytes);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_for_label_no_panic(bytes.clone())
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "ShortBufferEncodeNoPanic" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let len = (hg_draw_u8(&tc) % 33) as usize;
                let mut bytes = Vec::with_capacity(len);
                for _ in 0..len {
                    bytes.push(hg_draw_u8(&tc));
                }
                let text = String::from_utf8_lossy(&bytes).into_owned();
                let buf_byte = hg_draw_u8(&tc);
                let cex = format!("({:?} {})", text, buf_byte);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_short_buffer_encode_no_panic(text.clone(), buf_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "ShortBufferEncodeUtf16NoPanic" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let len = (hg_draw_u8(&tc) % 33) as usize;
                let mut code_units = Vec::with_capacity(len);
                for _ in 0..len {
                    code_units.push(hg_draw_u16(&tc));
                }
                let buf_byte = hg_draw_u8(&tc);
                let cex = format!("({:?} {})", code_units, buf_byte);
                let out = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    property_short_buffer_encode_utf16_no_panic(
                        code_units.clone(),
                        buf_byte,
                    )
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        _ => panic!("__unknown_property:{}", property),
    }));
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = HG_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match run_result {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = panic_msg(e);
            if let Some(rest) = msg.strip_prefix("__unknown_property:") {
                return (
                    Err(format!("Unknown property for hegel: {}", rest)),
                    Metrics::default(),
                );
            }
            Err(msg
                .strip_prefix("Property test failed: ")
                .unwrap_or(&msg)
                .to_string())
        }
    };
    (status, metrics)
}

fn run(tool: &str, property: &str) -> Outcome {
    match tool {
        "etna" => run_etna_property(property),
        "proptest" => run_proptest_property(property),
        "quickcheck" => run_quickcheck_property(property),
        "crabcheck" => run_crabcheck_property(property),
        "hegel" => run_hegel_property(property),
        _ => (Err(format!("Unknown tool: {}", tool)), Metrics::default()),
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn emit_json(
    tool: &str,
    property: &str,
    status: &str,
    metrics: Metrics,
    counterexample: Option<&str>,
    error: Option<&str>,
) {
    let cex = counterexample.map_or("null".to_string(), json_str);
    let err = error.map_or("null".to_string(), json_str);
    println!(
        "{{\"status\":{},\"tests\":{},\"discards\":0,\"time\":{},\"counterexample\":{},\"error\":{},\"tool\":{},\"property\":{}}}",
        json_str(status),
        metrics.inputs,
        json_str(&format!("{}us", metrics.elapsed_us)),
        cex,
        err,
        json_str(tool),
        json_str(property),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property>", args[0]);
        eprintln!("Tools: etna | proptest | quickcheck | crabcheck | hegel");
        eprintln!(
            "Properties: ForLabelNoPanic | ShortBufferEncodeNoPanic | ShortBufferEncodeUtf16NoPanic | All"
        );
        std::process::exit(2);
    }
    let (tool, property) = (args[1].as_str(), args[2].as_str());

    // Silence library-under-test panic noise; frameworks catch panics
    // internally, but the default hook still prints to stderr.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught = std::panic::catch_unwind(AssertUnwindSafe(|| run(tool, property)));
    std::panic::set_hook(previous_hook);

    let (result, metrics) = match caught {
        Ok(outcome) => outcome,
        Err(payload) => {
            emit_json(
                tool,
                property,
                "aborted",
                Metrics::default(),
                None,
                Some(&format!("adapter panic: {}", panic_msg(payload))),
            );
            return;
        }
    };

    match result {
        Ok(()) => emit_json(tool, property, "passed", metrics, None, None),
        Err(msg) => emit_json(tool, property, "failed", metrics, Some(&msg), None),
    }
}
