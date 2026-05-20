use std::fmt;

use crabcheck::profiling::quickcheck;
use crabcheck::quickcheck::{Arbitrary, Mutate};
use encoding_rs::etna::{
    property_for_label_no_panic, property_short_buffer_encode_no_panic,
    property_short_buffer_encode_utf16_no_panic, PropertyResult,
};
use rand::Rng;

// Mirror src/bin/etna.rs CcArbitrary: len up to 64/32 bytes, u8 uniform.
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

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        return;
    }
    let result = match (args[1].as_str(), args[2].as_str()) {
        ("crabcheck", "ForLabelNoPanic") => quickcheck(|ForLabelInput(v)| {
            to_opt(property_for_label_no_panic(v))
        }),
        ("crabcheck", "ShortBufferEncodeNoPanic") => quickcheck(|v: ShortBufInput| {
            to_opt(property_short_buffer_encode_no_panic(v.text, v.buf_byte))
        }),
        ("crabcheck", "ShortBufferEncodeUtf16NoPanic") => quickcheck(|v: Utf16Input| {
            to_opt(property_short_buffer_encode_utf16_no_panic(v.code_units, v.buf_byte))
        }),
        (a, b) => panic!("Unknown: {a} {b}"),
    };
    println!("Result: {:?}", result);
}
