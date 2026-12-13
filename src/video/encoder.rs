// SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use anyhow::Context;
use anyhow::ensure;
use burn::tensor::Device;
use burn::tensor::Tensor;
use burn::tensor::TensorData;
use burn::tensor::activation;
use image::RgbImage;

use crate::model::VisionModel;
use crate::model::Weights;
use crate::model::prepare_rgb;

// ── Constants ────────────────────────────────────────────────────────────────
const HEADS: usize = 8;
const HEAD_DIM: usize = 128;
const DIM: usize = HEADS * HEAD_DIM;
const HALF: usize = HEAD_DIM / 2;
const SPATIAL_FREQUENCIES: u16 = 21;
const TEMPORAL_FREQUENCIES: u16 = 22;
const THETA: f32 = 10_000.0;
const ATTENTION_SCALE: f32 = 128.0;
const EPSILON: f32 = 1e-5;
const BLOCKS: usize = 4;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct Encoder {
    weights: Weights,
}

struct Rotation {
    cos: Tensor<3>,
    sin: Tensor<3>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Encoder {
    pub(crate) fn load(path: &Path, device: &Device) -> Self {
        Self {
            weights: Weights::new(path, device),
        }
    }

    pub(crate) fn encode(
        &mut self,
        vision: &mut VisionModel,
        frames: &[RgbImage],
    ) -> anyhow::Result<Vec<f32>> {
        let first = frames.first().context("video has no frames")?;
        let dimensions = first.dimensions();
        let mut tokens = Vec::with_capacity(frames.len());
        let mut grid = [0, 0];
        for frame in frames {
            ensure!(
                frame.dimensions() == dimensions,
                "video changes frame dimensions"
            );
            let (patches, [height, width]) = vision.patch_tokens(prepare_rgb(frame)?)?;
            tokens.push(vision.merge_patches(patches, [height, width])?);
            grid = [height / 2, width / 2];
        }
        let rotation = Rotation::new(frames.len(), grid, self.weights.device())?;
        let mut hidden = Tensor::cat(tokens, 0);
        for index in 0..BLOCKS {
            let layer = format!("temporal_encoder.blocks.{index}");
            hidden = self.block(hidden, &layer, &rotation)?;
        }
        let hidden = self.normalize(hidden, "temporal_encoder.norm")?;
        vision
            .project_tokens(hidden)
            .context("projecting video embedding")
    }

    fn block(
        &mut self,
        input: Tensor<2>,
        layer: &str,
        rotation: &Rotation,
    ) -> anyhow::Result<Tensor<2>> {
        let normalized = self.normalize(input.clone(), &format!("{layer}.norm1"))?;
        let attended = self.attend(normalized, layer, rotation)?;
        let hidden = input + self.linear(attended, &format!("{layer}.out_proj"))?;

        let normalized = self.normalize(hidden.clone(), &format!("{layer}.norm2"))?;
        let expanded = self.linear(normalized, &format!("{layer}.mlp.c_fc"))?;
        let contracted = self.linear(activation::gelu(expanded), &format!("{layer}.mlp.c_proj"))?;
        Ok(hidden + contracted)
    }

    fn attend(
        &mut self,
        input: Tensor<2>,
        layer: &str,
        rotation: &Rotation,
    ) -> anyhow::Result<Tensor<2>> {
        let length = input.dims()[0];
        let split = |tensor: Tensor<2>| tensor.reshape([length, HEADS, HEAD_DIM]).swap_dims(0, 1);
        let query = self.linear(input.clone(), &format!("{layer}.q_proj"))?;
        let key = self.linear(input.clone(), &format!("{layer}.k_proj"))?;
        let value = self.linear(input, &format!("{layer}.v_proj"))?;
        let query = rotation.apply(split(query));
        let key = rotation.apply(split(key));
        let scores = query.matmul(key.swap_dims(1, 2)) / ATTENTION_SCALE.sqrt();
        let attended = activation::softmax(scores, 2).matmul(split(value));
        Ok(attended.swap_dims(0, 1).reshape([length, DIM]))
    }

    fn normalize(&mut self, input: Tensor<2>, name: &str) -> anyhow::Result<Tensor<2>> {
        let weight = self.weights.vector(&format!("{name}.weight"))?;
        let bias = self.weights.vector(&format!("{name}.bias"))?;
        let centered = input.clone() - input.mean_dim(1);
        let variance = centered.clone().powf_scalar(2.0).mean_dim(1);
        Ok(
            centered / (variance + EPSILON).sqrt() * weight.unsqueeze::<2>()
                + bias.unsqueeze::<2>(),
        )
    }

    fn linear(&mut self, input: Tensor<2>, name: &str) -> anyhow::Result<Tensor<2>> {
        let output = self.weights.linear(input, &format!("{name}.weight"))?;
        let bias = self.weights.vector(&format!("{name}.bias"))?;
        Ok(output + bias.unsqueeze::<2>())
    }
}

impl Rotation {
    fn new(frames: usize, [height, width]: [usize; 2], device: &Device) -> anyhow::Result<Self> {
        let patches = height * width;
        let length = frames * patches;
        let mut cos = Vec::with_capacity(length * HALF);
        let mut sin = Vec::with_capacity(length * HALF);
        for token in 0..length {
            let patch = token % patches;
            #[rustfmt::skip]
            let axes = [
                (token / patches, TEMPORAL_FREQUENCIES),
                (patch / width,   SPATIAL_FREQUENCIES),
                (patch % width,   SPATIAL_FREQUENCIES),
            ];
            for (position, count) in axes {
                push_angles(&mut cos, &mut sin, u16::try_from(position)?, count);
            }
        }
        let shape = [1, length, HALF];
        Ok(Self {
            cos: Tensor::from_data(TensorData::new(cos, shape), device),
            sin: Tensor::from_data(TensorData::new(sin, shape), device),
        })
    }

    fn apply(&self, input: Tensor<3>) -> Tensor<3> {
        let [heads, length, _] = input.dims();
        let first = input.clone().slice([0..heads, 0..length, 0..HALF]);
        let second = input.slice([0..heads, 0..length, HALF..HEAD_DIM]);
        let real = first.clone() * self.cos.clone() - second.clone() * self.sin.clone();
        let imaginary = first * self.sin.clone() + second * self.cos.clone();
        Tensor::cat(vec![real, imaginary], 2)
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn push_angles(cos: &mut Vec<f32>, sin: &mut Vec<f32>, position: u16, count: u16) {
    for index in 0..count {
        let exponent = f32::from(index) / f32::from(count);
        let phase = f32::from(position) / THETA.powf(exponent);
        cos.push(phase.cos());
        sin.push(phase.sin());
    }
}
