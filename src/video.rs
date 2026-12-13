// SPDX-License-Identifier: AGPL-3.0-only

mod container;
mod encoder;
mod preview;
mod tools;

use std::path::Path;

use burn::tensor::Device;

use crate::download;
use crate::model::VisionModel;

pub(crate) use container::content_type;
pub(crate) use preview::response;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct Indexer {
    tools: tools::Tools,
    encoder: Option<encoder::Encoder>,
}

pub(crate) struct IndexedVideo {
    pub embedding: Vec<f32>,
    pub duration_ms: u64,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Indexer {
    pub(crate) fn detect() -> anyhow::Result<Self> {
        Ok(Self {
            tools: tools::Tools::detect()?,
            encoder: None,
        })
    }

    pub(crate) fn embed(
        &mut self,
        path: &Path,
        vision: &mut VisionModel,
        device: &Device,
    ) -> anyhow::Result<IndexedVideo> {
        let clip = self.tools.read(path)?;
        if self.encoder.is_none() {
            let weights = download::resolve_weight("temporal.bpk")?;
            self.encoder = Some(encoder::Encoder::load(&weights, device));
        }
        let encoder = self
            .encoder
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("video encoder unavailable"))?;
        Ok(IndexedVideo {
            embedding: encoder.encode(vision, &clip.frames)?,
            duration_ms: clip.duration_ms,
        })
    }
}
