// SPDX-License-Identifier: AGPL-3.0-only
//! Vision embedding inference.

use std::path::Path;

use anyhow::Context;
use anyhow::ensure;
use burn::tensor::Device;
use burn::tensor::Tensor;
use burn::tensor::TensorData;
use burn_store::ModuleStore;

use super::Attention;
use super::HEAD_DIM;
use super::Weights;
use super::embedding_values;
use super::image::Image;
use super::rms_norm;

// ── Constants ────────────────────────────────────────────────────────────────
const DIM: usize = 1024;
const HEADS: usize = 8;
const PATCH: usize = 14;
const PATCH_VALUES: usize = 3 * PATCH * PATCH;
const LAYERS: usize = 24;
const THETA: f32 = 10_000.0;
const MAX_SCORE_BYTES: usize = 512 * 1024 * 1024;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct VisionModel {
    weights: Weights,
}

#[rustfmt::skip]
struct PatchGrid {
    height: usize,
    width:  usize,
    count:  usize,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl VisionModel {
    pub(crate) fn load(path: &Path, device: &Device) -> Self {
        Self {
            weights: Weights::new(path, device),
        }
    }

    pub(super) fn encode(&mut self, image: Image) -> anyhow::Result<Vec<f32>> {
        let (hidden, [height, width]) = self.patch_tokens(image)?;
        let merged = self.merge_patches(hidden, [height, width])?;
        self.project_tokens(merged)
    }

    pub(crate) fn patch_tokens(&mut self, image: Image) -> anyhow::Result<(Tensor<2>, [usize; 2])> {
        let grid = PatchGrid::new(&image)?;
        let pixels = patch_pixels(&image, &grid);
        drop(image);

        let mut hidden = self.embed_patches(pixels, &grid)?;
        let (cos, sin) = frequencies(&grid, self.weights.device());
        #[rustfmt::skip]
        let attention = Attention {
            cos:  &cos,
            sin:  &sin,
            mask: None,
        };
        for index in 0..LAYERS {
            let layer = format!("vision_model.layers.{index}");
            hidden = self
                .weights
                .transformer_block::<HEADS>(hidden, &layer, &attention)?;
        }

        let weight = self
            .weights
            .vector("vision_model.pre_mm_projector_norm.weight")?;
        Ok((rms_norm(hidden, weight), [grid.height, grid.width]))
    }

    pub(crate) fn merge_patches(
        &mut self,
        patches: Tensor<2>,
        [height, width]: [usize; 2],
    ) -> anyhow::Result<Tensor<2>> {
        let merged = patches
            .reshape([height / 2, 2, width / 2, 2, DIM])
            .permute([0, 2, 4, 1, 3])
            .reshape([height * width / 4, DIM * 4]);
        self.weights
            .linear(merged, "vision_model.patch_merger.merging_layer.weight")
    }

    pub(crate) fn project_tokens(&mut self, tokens: Tensor<2>) -> anyhow::Result<Vec<f32>> {
        let weight = self
            .weights
            .vector("vision_model.contrastive_pre_norm.weight")?;
        let pooled = rms_norm(tokens, weight).max_dim(0);
        let embedding = self
            .weights
            .linear(pooled, "vision_model.visual_projection.weight")?;
        let result = embedding_values(embedding, "reading image embedding")?;
        ensure!(
            result.len() == DIM && result.iter().all(|value| value.is_finite()),
            "invalid image embedding"
        );
        Ok(result)
    }

    fn embed_patches(&mut self, pixels: Vec<f32>, grid: &PatchGrid) -> anyhow::Result<Tensor<2>> {
        let input = Tensor::<2>::from_data(
            TensorData::new(pixels, [grid.count, PATCH_VALUES]),
            self.weights.device(),
        );
        let hidden = input.matmul(self.patch_weight()?.transpose());
        let weight = self.weights.vector("vision_model.ln_pre.weight")?;
        Ok(rms_norm(hidden, weight))
    }

    fn patch_weight(&mut self) -> anyhow::Result<Tensor<2>> {
        let name = "vision_model.patch_conv.weight";
        if let Some(weight) = self.weights.cached_matrix(name) {
            return Ok(weight);
        }

        let tensor = self
            .weights
            .store()
            .get_tensor(name)?
            .with_context(|| format!("missing tensor {name}"))?;
        ensure!(
            tensor.shape() == [DIM, 3, PATCH, PATCH],
            "unexpected patch weight shape"
        );

        let data = tensor.to_data()?.convert::<f32>();
        let weight =
            Tensor::<4>::from_data(data, self.weights.device()).reshape([DIM, PATCH_VALUES]);
        self.weights.insert_matrix(name, weight.clone());
        Ok(weight)
    }
}

impl PatchGrid {
    fn new(image: &Image) -> anyhow::Result<Self> {
        let height = image.height / PATCH;
        let width = image.width / PATCH;
        let count = height.checked_mul(width).context("image is too large")?;
        let score_bytes = count
            .checked_mul(count)
            .and_then(|size| size.checked_mul(HEADS * size_of::<f32>()))
            .context("image is too large")?;
        ensure!(
            score_bytes <= MAX_SCORE_BYTES,
            "image is too large for vision attention without resizing"
        );
        Ok(Self {
            height,
            width,
            count,
        })
    }

    fn positions(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.height).flat_map(|row| (0..self.width).map(move |column| (row, column)))
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn patch_pixels(image: &Image, grid: &PatchGrid) -> Vec<f32> {
    let mut patches = Vec::with_capacity(grid.count * PATCH_VALUES);
    for (row, column) in grid.positions() {
        for channel in 0..3 {
            for y in 0..PATCH {
                let offset = channel * image.height * image.width
                    + (row * PATCH + y) * image.width
                    + column * PATCH;
                patches.extend_from_slice(&image.pixels[offset..offset + PATCH]);
            }
        }
    }
    patches
}

fn frequencies(grid: &PatchGrid, device: &Device) -> (Tensor<3>, Tensor<3>) {
    let mut cos = Vec::with_capacity(grid.count * HEAD_DIM / 2);
    let mut sin = Vec::with_capacity(grid.count * HEAD_DIM / 2);
    for (row, column) in grid.positions() {
        for (axis, coordinate) in [row, column].into_iter().enumerate() {
            for index in 0..HEAD_DIM / 4 {
                let exponent = (4 * index + 2 * axis) as f32 / HEAD_DIM as f32;
                let phase = coordinate as f32 / THETA.powf(exponent);
                cos.push(phase.cos());
                sin.push(phase.sin());
            }
        }
    }

    let shape = [1, grid.count, HEAD_DIM / 2];
    (
        Tensor::from_data(TensorData::new(cos, shape), device),
        Tensor::from_data(TensorData::new(sin, shape), device),
    )
}
