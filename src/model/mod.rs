// SPDX-License-Identifier: AGPL-3.0-only
//! Clipstral inference on Burn devices.

mod image;
mod text;
mod vision;

use std::collections::HashMap;
use std::path::Path;

use ::image::ImageFormat;
use anyhow::Context;
use anyhow::ensure;
use burn::tensor::Device;
use burn::tensor::DeviceKind;
use burn::tensor::Tensor;
use burn::tensor::activation;
#[cfg(test)]
use burn::tensor::wgpu::wgpu::DeviceType;
use burn_store::BurnpackStore;
use burn_store::ModuleStore;

use crate::tokenizer::Tokenizer;

// ── Constants ────────────────────────────────────────────────────────────────
const EPSILON: f32 = 1e-5;
const HEAD_DIM: usize = 128;
const ATTENTION_SCALE_BASE: f32 = 128.0;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct TextEncoder {
    tokenizer: Tokenizer,
    model: text::TextModel,
}

pub(crate) struct ImageEncoder {
    model: vision::VisionModel,
}

#[rustfmt::skip]
pub(super) struct Weights {
    store:    BurnpackStore,
    device:   Device,
    vectors:  HashMap<String, Tensor<1>>,
    matrices: HashMap<String, Tensor<2>>,
}

#[rustfmt::skip]
struct Attention<'a> {
    cos:  &'a Tensor<3>,
    sin:  &'a Tensor<3>,
    mask: Option<&'a Tensor<3>>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl TextEncoder {
    pub(crate) fn load(weights: &Path, tokenizer: &Path, device: &Device) -> anyhow::Result<Self> {
        anyhow::ensure!(
            weights.is_file(),
            "text weights not found: {}",
            weights.display()
        );
        Ok(Self {
            tokenizer: Tokenizer::load(tokenizer)?,
            model: text::TextModel::load(weights, device),
        })
    }

    pub(crate) fn encode(&mut self, text: &str) -> anyhow::Result<Vec<f32>> {
        anyhow::ensure!(!text.trim().is_empty(), "search text is empty");
        let tokens = self.tokenizer.encode(text)?;
        self.encode_tokens(&tokens)
    }

    fn encode_tokens(&mut self, tokens: &[u32]) -> anyhow::Result<Vec<f32>> {
        let embedding = self.model.encode(tokens)?;
        anyhow::ensure!(
            embedding.len() == 1024,
            "text embedding has an unexpected size"
        );
        anyhow::ensure!(
            embedding.iter().all(|value| value.is_finite()),
            "text embedding contains non-finite values"
        );
        Ok(embedding)
    }
}

impl ImageEncoder {
    pub(crate) fn load(weights: &Path, device: &Device) -> anyhow::Result<Self> {
        anyhow::ensure!(
            weights.is_file(),
            "vision weights not found: {}",
            weights.display()
        );
        Ok(Self {
            model: vision::VisionModel::load(weights, device),
        })
    }

    pub(crate) fn encode(&mut self, bytes: &[u8], format: ImageFormat) -> anyhow::Result<Vec<f32>> {
        self.model.encode(image::load_bytes(bytes, format)?)
    }
}

impl Weights {
    fn new(path: &Path, device: &Device) -> Self {
        Self {
            store: BurnpackStore::from_file(path),
            device: device.clone(),
            vectors: HashMap::new(),
            matrices: HashMap::new(),
        }
    }

    fn device(&self) -> &Device {
        &self.device
    }

    fn store(&mut self) -> &mut BurnpackStore {
        &mut self.store
    }

    fn cached_matrix(&self, name: &str) -> Option<Tensor<2>> {
        self.matrices.get(name).cloned()
    }

    fn insert_matrix(&mut self, name: &str, tensor: Tensor<2>) {
        self.matrices.insert(name.to_owned(), tensor);
    }

    fn vector(&mut self, name: &str) -> anyhow::Result<Tensor<1>> {
        Self::weight(&mut self.store, &self.device, &mut self.vectors, name)
    }

    fn matrix(&mut self, name: &str) -> anyhow::Result<Tensor<2>> {
        Self::weight(&mut self.store, &self.device, &mut self.matrices, name)
    }

    fn linear(&mut self, input: Tensor<2>, name: &str) -> anyhow::Result<Tensor<2>> {
        Ok(input.matmul(self.matrix(name)?.transpose()))
    }

    fn transformer_block<const HEADS: usize>(
        &mut self,
        hidden: Tensor<2>,
        layer: &str,
        position: &Attention<'_>,
    ) -> anyhow::Result<Tensor<2>> {
        let weight = self.vector(&format!("{layer}.input_layernorm.weight"))?;
        let normalized = rms_norm(hidden.clone(), weight);
        let attended = self.attend::<HEADS>(normalized, layer, position)?;
        let hidden = hidden + self.linear(attended, &format!("{layer}.self_attn.o_proj.weight"))?;
        self.feed_forward(hidden, layer)
    }

    fn attend<const HEADS: usize>(
        &mut self,
        input: Tensor<2>,
        layer: &str,
        position: &Attention<'_>,
    ) -> anyhow::Result<Tensor<2>> {
        let query = self.linear(input.clone(), &format!("{layer}.self_attn.q_proj.weight"))?;
        let key = self.linear(input.clone(), &format!("{layer}.self_attn.k_proj.weight"))?;
        let value = self.linear(input, &format!("{layer}.self_attn.v_proj.weight"))?;
        let length = query.dims()[0];

        let split_heads = |tensor: Tensor<2>| {
            tensor.reshape([length, HEADS, HEAD_DIM]).swap_dims(0, 1)
        };
        let query = rotary(split_heads(query), position.cos.clone(), position.sin.clone());
        let key = rotary(split_heads(key), position.cos.clone(), position.sin.clone());
        let value = split_heads(value);

        let scores = query.matmul(key.swap_dims(1, 2)) / ATTENTION_SCALE_BASE.sqrt();
        let scores = match position.mask {
            Some(mask) => scores + mask.clone(),
            None => scores,
        };
        let attended = activation::softmax(scores, 2)
            .matmul(value)
            .swap_dims(0, 1)
            .reshape([length, HEADS * HEAD_DIM]);
        Ok(attended)
    }

    fn feed_forward(&mut self, hidden: Tensor<2>, layer: &str) -> anyhow::Result<Tensor<2>> {
        let weight = self.vector(&format!("{layer}.post_attention_layernorm.weight"))?;
        let input = rms_norm(hidden.clone(), weight);
        let gate = self.linear(input.clone(), &format!("{layer}.mlp.gate_proj.weight"))?;
        let up = self.linear(input, &format!("{layer}.mlp.up_proj.weight"))?;
        let output = self.linear(
            activation::silu(gate) * up,
            &format!("{layer}.mlp.down_proj.weight"),
        )?;
        Ok(hidden + output)
    }

    fn weight<const D: usize>(
        store: &mut BurnpackStore,
        device: &Device,
        cache: &mut HashMap<String, Tensor<D>>,
        name: &str,
    ) -> anyhow::Result<Tensor<D>> {
        if let Some(tensor) = cache.get(name) {
            return Ok(tensor.clone());
        }

        let tensor = store
            .get_tensor(name)?
            .with_context(|| format!("missing tensor {name}"))?;
        ensure!(
            tensor.shape().len() == D,
            "tensor {name} has unexpected rank"
        );

        let tensor = Tensor::from_data(tensor.to_data()?.convert::<f32>(), device);
        cache.insert(name.to_owned(), tensor.clone());

        Ok(tensor)
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
#[cfg(test)]
pub(crate) fn device() -> Device {
    Device::flex()
}

pub(crate) fn preferred_device() -> (Device, String, bool) {
    for kind in [DeviceKind::DiscreteGpu(0), DeviceKind::IntegratedGpu(0)] {
        if let Ok((device, setup)) = Device::wgpu_options().device_kind(kind).init_with_setup() {
            return (device, setup.adapter.get_info().name, true);
        }
    }
    (Device::flex(), "CPU".to_string(), false)
}

#[cfg(test)]
pub(crate) fn gpu_device() -> anyhow::Result<(Device, String)> {
    let (device, setup) = Device::wgpu_options()
        .init_with_setup()
        .map_err(|error| anyhow::anyhow!("failed to initialize GPU: {error}"))?;
    let adapter = setup.adapter.get_info();
    anyhow::ensure!(
        matches!(
            adapter.device_type,
            DeviceType::DiscreteGpu | DeviceType::IntegratedGpu | DeviceType::VirtualGpu
        ),
        "WGPU selected a non-GPU device: {}",
        adapter.name
    );
    Ok((device, adapter.name))
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn rms_norm(input: Tensor<2>, weight: Tensor<1>) -> Tensor<2> {
    let variance = input.clone().powf_scalar(2.0).mean_dim(1);
    input / (variance + EPSILON).sqrt() * weight.unsqueeze::<2>()
}

fn rotary(input: Tensor<3>, cos: Tensor<3>, sin: Tensor<3>) -> Tensor<3> {
    let [heads, length, dim] = input.dims();
    let pairs = input.reshape([heads, length, dim / 2, 2]);
    let real = pairs
        .clone()
        .slice([0..heads, 0..length, 0..dim / 2, 0..1])
        .reshape([heads, length, dim / 2]);
    let imaginary = pairs
        .slice([0..heads, 0..length, 0..dim / 2, 1..2])
        .reshape([heads, length, dim / 2]);
    let rotated_real = real.clone() * cos.clone() - imaginary.clone() * sin.clone();
    let rotated_imaginary = real * sin + imaginary * cos;
    Tensor::stack::<4>(vec![rotated_real, rotated_imaginary], 3).reshape([heads, length, dim])
}

fn embedding_values(embedding: Tensor<2>, read_error: &'static str) -> anyhow::Result<Vec<f32>> {
    let magnitude = embedding
        .clone()
        .powf_scalar(2.0)
        .sum()
        .sqrt()
        .unsqueeze::<2>();
    let data = (embedding / magnitude).try_into_data().context(read_error)?;
    data.try_into_vec::<f32>().map_err(Into::into)
}

#[cfg(test)]
#[path = "../../tests/model/mod.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/model/vision.rs"]
mod vision_tests;

#[cfg(test)]
#[path = "../../tests/model/image.rs"]
mod image_tests;
