// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::Context;

use super::*;

impl Quantizer {
    fn decode(&self, code: &Code) -> [f32; DIMENSIONS] {
        let mut vector = [0.0; DIMENSIONS];
        for (pair, &byte) in vector.chunks_exact_mut(2).zip(code) {
            pair[0] = CENTROIDS[usize::from(byte & 15)] / SCALE;
            pair[1] = CENTROIDS[usize::from(byte >> 4)] / SCALE;
        }
        hadamard(&mut vector);
        for (value, sign) in vector.iter_mut().zip(self.signs) {
            *value *= sign;
        }
        vector
    }
}

fn vector(offset: f32) -> [f32; DIMENSIONS] {
    std::array::from_fn(|i| ((i as f32 + 1.0) * 0.137 + offset).sin())
}

#[test]
fn transform_preserves_norm_and_round_trips() {
    let quantizer = Quantizer::new(37);
    let original = vector(0.0);
    let mut rotated = original;
    quantizer.rotate(&mut rotated);
    let norm = |v: &[f32; DIMENSIONS]| v.iter().map(|x| x * x).sum::<f32>();
    assert!((norm(&original) - norm(&rotated)).abs() < 0.01);
    hadamard(&mut rotated);
    for (value, sign) in rotated.iter_mut().zip(quantizer.signs) {
        *value *= sign;
    }
    assert!(
        original
            .iter()
            .zip(rotated)
            .all(|(a, b)| (a - b).abs() < 0.00001)
    );
}

#[test]
fn nibble_pairs_round_trip() {
    for low in 0..16u8 {
        for high in 0..16u8 {
            let byte = low | (high << 4);
            assert_eq!((byte & 15, byte >> 4), (low, high));
        }
    }
}

#[test]
fn reconstruction_and_score_match() -> anyhow::Result<()> {
    let quantizer = Quantizer::new(42);
    let input = vector(0.2);
    let code = quantizer.encode(&input)?;
    let decoded = quantizer.decode(&code);
    let norm = input.iter().map(|x| x * x).sum::<f32>().sqrt();
    let mse: f32 = input
        .iter()
        .zip(decoded)
        .map(|(x, y)| (x / norm - y).powi(2))
        .sum();
    assert!((0.003..0.025).contains(&mse), "MSE: {mse}");
    let query = vector(0.7);
    let decoded_query = quantizer.decode(&quantizer.encode(&query)?);
    let dot: f32 = decoded_query.iter().zip(decoded).map(|(x, y)| x * y).sum();
    let query_norm = decoded_query.iter().map(|x| x * x).sum::<f32>().sqrt();
    let item_norm = decoded.iter().map(|x| x * x).sum::<f32>().sqrt();
    let expected = dot / (query_norm * item_norm);
    assert!((quantizer.prepare_query(&query)?.score(&code) - expected).abs() < 0.0001);
    assert_eq!(code, Quantizer::new(42).encode(&input)?);
    Ok(())
}

#[test]
fn cosine_handles_identical_and_opposite_vectors() -> anyhow::Result<()> {
    let quantizer = Quantizer::new(42);
    let input = vector(0.2);
    let opposite = input.map(|value| -value);
    let query = quantizer.prepare_query(&input)?;

    assert!((query.score(&quantizer.encode(&input)?) - 1.0).abs() < 0.0001);
    assert!((query.score(&quantizer.encode(&opposite)?) + 1.0).abs() < 0.0001);
    Ok(())
}

#[test]
fn packed_distance_counts_both_nibbles() {
    let left = [0; CODE_BYTES];
    let mut right = left;
    right[0] = 0x11;

    let step = f64::from(CENTROIDS[1]) - f64::from(CENTROIDS[0]);
    let expected = 2.0_f64.sqrt() * step / f64::from(SCALE);
    for (actual, expected) in [
        (distance(&left, &right), expected),
        (distance(&right, &left), expected),
        (distance(&left, &left), 0.0),
    ] {
        assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
    }
}

#[test]
fn packed_group_quality_finds_the_member_closest_to_its_peers() -> anyhow::Result<()> {
    let negative = [0x77; CODE_BYTES];
    let positive = [0x88; CODE_BYTES];
    let mut middle = negative;
    middle[..CODE_BYTES / 2].fill(0x88);

    let (cohesion, representative) =
        group_quality(&[&negative, &positive, &middle]).context("missing group quality")?;
    assert!((cohesion + 1.0 / 3.0).abs() < 1e-12);
    assert_eq!(representative, 2);
    Ok(())
}

#[test]
fn clustered_recall() -> anyhow::Result<()> {
    let quantizer = Quantizer::new(19);
    let query = vector(0.0);
    let mut exact = Vec::new();
    let mut compressed = Vec::new();
    let prepared = quantizer.prepare_query(&query)?;
    for i in 0..100 {
        let candidate = vector(i as f32 * 0.012);
        let norm = candidate.iter().map(|x| x * x).sum::<f32>().sqrt();
        let score: f32 = query.iter().zip(candidate).map(|(a, b)| a * b / norm).sum();
        exact.push((i, score));
        compressed.push((i, prepared.score(&quantizer.encode(&candidate)?)));
    }
    exact.sort_by(|a, b| b.1.total_cmp(&a.1));
    compressed.sort_by(|a, b| b.1.total_cmp(&a.1));
    let hits = compressed[..10]
        .iter()
        .filter(|(id, _)| exact[..10].iter().any(|(other, _)| id == other))
        .count();
    assert!(hits >= 9, "recall@10: {hits}/10");
    Ok(())
}

#[test]
fn validates_inputs() {
    let quantizer = Quantizer::new(1);
    assert!(quantizer.encode(&[]).is_err());
    assert!(quantizer.encode(&[0.0; DIMENSIONS]).is_err());
    assert!(quantizer.prepare_query(&[f32::NAN; DIMENSIONS]).is_err());
}
