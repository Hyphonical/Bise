// SPDX-License-Identifier: AGPL-3.0-only
//! Clipstral text inference using named Burnpack tensors.

use std::path::Path;

use anyhow::Context;
use burn::tensor::Device;
use burn::tensor::Int;
use burn::tensor::Tensor;
use burn::tensor::TensorData;

use super::Attention;
use super::HEAD_DIM;
use super::Weights;
use super::embedding_values;
use super::rms_norm;

// ── Constants ────────────────────────────────────────────────────────────────
const HEADS: usize = 14;
const LAYERS: usize = 14;
const ROPE_THETA: f32 = 1_000_000.0;
const EOS: u32 = 2;

// ── Types ────────────────────────────────────────────────────────────────────
pub(super) struct TextModel {
    weights: Weights,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl TextModel {
    pub(super) fn load(path: &Path, device: &Device) -> Self {
        Self {
            weights: Weights::new(path, device),
        }
    }

    pub(super) fn encode(&mut self, ids: &[u32]) -> anyhow::Result<Vec<f32>> {
        let eos = ids
            .iter()
            .position(|id| *id == EOS)
            .context("text contains no end token")?;
        let mut hidden = self.embed_tokens(ids)?;
        let (cos, sin) = frequencies(ids.len(), self.weights.device());
        let mask = causal_mask(ids.len(), self.weights.device());
        #[rustfmt::skip]
        let attention = Attention {
            cos:  &cos,
            sin:  &sin,
            mask: Some(&mask),
        };

        for index in 0..LAYERS {
            let layer = format!("text_model.layers.{index}");
            hidden = self.weights.transformer_block::<HEADS>(hidden, &layer, &attention)?;
        }

        let norm = self.weights.vector("text_model.norm.weight")?;
        let hidden = rms_norm(hidden, norm).narrow(0, eos, 1);
        let embedding = self.weights.linear(hidden, "text_model.text_projection.weight")?;
        embedding_values(embedding, "reading embedding")
    }

    fn embed_tokens(&mut self, ids: &[u32]) -> anyhow::Result<Tensor<2>> {
        let indices: Vec<_> = ids.iter().copied().map(i64::from).collect();
        let indices = Tensor::<1, Int>::from_data(
            TensorData::new(indices, [ids.len()]),
            self.weights.device(),
        );
        let embedding = self.weights.matrix("text_model.embed_tokens.weight")?;
        Ok(embedding.select(0, indices))
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn frequencies(length: usize, device: &Device) -> (Tensor<3>, Tensor<3>) {
    let mut cos = Vec::with_capacity(length * HEAD_DIM / 2);
    let mut sin = Vec::with_capacity(length * HEAD_DIM / 2);
    let mut position = 0.0_f32;
    for _ in 0..length {
        let mut exponent = 0.0_f32;
        for _ in 0..HEAD_DIM / 2 {
            let phase = position / ROPE_THETA.powf(exponent);
            cos.push(phase.cos());
            sin.push(phase.sin());
            exponent += 1.0 / 64.0;
        }
        position += 1.0;
    }

    let shape = [1, length, HEAD_DIM / 2];
    (
        Tensor::from_data(TensorData::new(cos, shape), device),
        Tensor::from_data(TensorData::new(sin, shape), device),
    )
}

fn causal_mask(length: usize, device: &Device) -> Tensor<3> {
    let mut values = Vec::with_capacity(length * length);
    for row in 0..length {
        for column in 0..length {
            values.push(if column > row { f32::NEG_INFINITY } else { 0.0 });
        }
    }
    Tensor::from_data(TensorData::new(values, [1, length, length]), device)
}
