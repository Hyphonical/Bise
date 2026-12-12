// SPDX-License-Identifier: AGPL-3.0-only
//! Four-bit, data-oblivious quantization for 1024-dimensional embeddings.

use anyhow::ensure;

// ── Constants ────────────────────────────────────────────────────────────────
pub(super) const DIMENSIONS: usize = 1024;
pub(super) const CODE_BYTES: usize = DIMENSIONS / 2;
const SCALE: f32 = 32.0;
const CODE_BITS: u32 = 4;
const CODE_MASK: u8 = 0x0F;

// Lloyd-Max centroids for a standard normal distribution.
const CENTROIDS: [f32; 16] = [
    -2.732_589_5,
    -2.069_017_2,
    -1.618_046_4,
    -1.256_231_2,
    -0.942_340_5,
    -0.656_759_14,
    -0.388_048_32,
    -0.128_395_04,
    0.128_395_04,
    0.388_048_32,
    0.656_759_14,
    0.942_340_5,
    1.256_231_2,
    1.618_046_4,
    2.069_017_2,
    2.732_589_5,
];

// ── Types ────────────────────────────────────────────────────────────────────
pub(super) type Code = [u8; CODE_BYTES];

pub(super) struct Quantizer {
    signs: [f32; DIMENSIONS],
}

pub(super) struct Query(Code);

// ── Impls ────────────────────────────────────────────────────────────────────
impl Quantizer {
    pub(super) fn new(seed: u64) -> Self {
        let mut state = seed;
        let mut signs = [0.0; DIMENSIONS];
        for sign in &mut signs {
            *sign = if splitmix64(&mut state) & 1 == 0 {
                -1.0
            } else {
                1.0
            };
        }
        Self { signs }
    }

    pub(super) fn encode(&self, input: &[f32]) -> anyhow::Result<Code> {
        let mut vector = checked_vector(input)?;
        normalize(&mut vector);
        self.rotate(&mut vector);

        let mut code = [0; CODE_BYTES];
        let (pairs, _) = vector.as_chunks::<2>();
        for (byte, &[first, second]) in code.iter_mut().zip(pairs) {
            let low = quantize(first * SCALE);
            let high = quantize(second * SCALE);
            *byte = low | (high << CODE_BITS);
        }
        Ok(code)
    }

    pub(super) fn prepare_query(&self, input: &[f32]) -> anyhow::Result<Query> {
        self.encode(input).map(Query)
    }

    fn rotate(&self, vector: &mut [f32; DIMENSIONS]) {
        for (value, &sign) in vector.iter_mut().zip(&self.signs) {
            *value *= sign;
        }
        hadamard(vector);
    }
}

impl Query {
    pub(super) fn score(&self, code: &Code) -> f32 {
        let mut dot = 0.0;
        let mut query_norm = 0.0;
        let mut item_norm = 0.0;

        for (&query, &item) in self.0.iter().zip(code) {
            for (query, item) in [
                (centroid(query & CODE_MASK), centroid(item & CODE_MASK)),
                (centroid(query >> CODE_BITS), centroid(item >> CODE_BITS)),
            ] {
                dot += query * item;
                query_norm += query * query;
                item_norm += item * item;
            }
        }

        (dot / (query_norm * item_norm).sqrt()).clamp(-1.0, 1.0)
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn distance(left: &Code, right: &Code) -> f64 {
    let squared: f64 = left
        .iter()
        .zip(right)
        .map(|(&left, &right)| {
            let low = centroid_distance(left & CODE_MASK, right & CODE_MASK);
            let high = centroid_distance(left >> CODE_BITS, right >> CODE_BITS);
            low + high
        })
        .sum();

    squared.sqrt() / f64::from(SCALE)
}

/// Return mean pairwise cosine and the image with the highest mean similarity to its peers.
pub(super) fn group_quality(codes: &[&Code]) -> Option<(f64, usize)> {
    let norms: Vec<_> = codes.iter().map(|code| dot(code, code).sqrt()).collect();
    let mut scores = vec![0.0; codes.len()];
    let mut pairs = 0.0;
    for (index, left) in codes.iter().enumerate() {
        for (next, right) in codes.iter().enumerate().skip(index + 1) {
            let cosine = (dot(left, right) / (norms[index] * norms[next])).clamp(-1.0, 1.0);
            scores[index] += cosine;
            scores[next] += cosine;
            pairs += 1.0;
        }
    }

    let (representative, _) = scores
        .iter()
        .enumerate()
        .max_by(|(a, left), (b, right)| left.total_cmp(right).then_with(|| b.cmp(a)))?;
    let cohesion = if pairs > 0.0 {
        (scores.iter().sum::<f64>() / (2.0 * pairs)).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    Some((cohesion, representative))
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn dot(left: &Code, right: &Code) -> f64 {
    left.iter()
        .zip(right)
        .map(|(&left, &right)| {
            let low =
                f64::from(centroid(left & CODE_MASK)) * f64::from(centroid(right & CODE_MASK));
            let high =
                f64::from(centroid(left >> CODE_BITS)) * f64::from(centroid(right >> CODE_BITS));
            low + high
        })
        .sum()
}

fn splitmix64(state: &mut u64) -> u64 {
    // These exact constants and shifts define the transform for persisted seeds.
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn checked_vector(input: &[f32]) -> anyhow::Result<[f32; DIMENSIONS]> {
    let vector: [f32; DIMENSIONS] = input
        .try_into()
        .map_err(|_| anyhow::anyhow!("expected {DIMENSIONS} dimensions, got {}", input.len()))?;

    ensure!(
        vector.iter().all(|value| value.is_finite()),
        "embedding contains a non-finite value"
    );
    ensure!(
        vector.iter().any(|&value| value != 0.0),
        "embedding is zero"
    );
    Ok(vector)
}

fn normalize(vector: &mut [f32; DIMENSIONS]) {
    let norm = vector
        .iter()
        .map(|&value| f64::from(value).powi(2))
        .sum::<f64>()
        .sqrt();

    for value in vector {
        // Round back to f32 before rotation to preserve the stored code's arithmetic.
        *value = (f64::from(*value) / norm) as f32;
    }
}

fn quantize(value: f32) -> u8 {
    CENTROIDS
        .windows(2)
        .zip(1_u8..)
        .take_while(|(pair, _)| value > f32::midpoint(pair[0], pair[1]))
        .last()
        .map_or(0, |(_, code)| code)
}

fn centroid(code: u8) -> f32 {
    CENTROIDS[usize::from(code)]
}

fn centroid_distance(left: u8, right: u8) -> f64 {
    let difference = f64::from(centroid(left)) - f64::from(centroid(right));
    difference * difference
}

fn hadamard(vector: &mut [f32; DIMENSIONS]) {
    let mut width = 1;
    while width < DIMENSIONS {
        for block in vector.chunks_exact_mut(width * 2) {
            let (left, right) = block.split_at_mut(width);
            for (a, b) in left.iter_mut().zip(right) {
                let (x, y) = (*a, *b);
                *a = x + y;
                *b = x - y;
            }
        }
        width *= 2;
    }

    for value in vector {
        *value /= SCALE;
    }
}

#[cfg(test)]
#[path = "../../tests/store/quant.rs"]
mod tests;
