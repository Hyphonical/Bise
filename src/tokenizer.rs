// SPDX-License-Identifier: AGPL-3.0-only
//! `HuggingFace` tokenizer over `tokenizer.json`.

use std::path::Path;

use tokenizers::Tokenizer as HfTokenizer;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct Tokenizer {
    inner: HfTokenizer,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Tokenizer {
    pub(crate) fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let inner = HfTokenizer::from_file(path)
            .map_err(|error| anyhow::anyhow!("failed to load tokenizer: {error}"))?;

        Ok(Self { inner })
    }

    pub(crate) fn encode(&self, text: &str) -> anyhow::Result<Vec<u32>> {
        let encoding = self
            .inner
            .encode(text, true)
            .map_err(|error| anyhow::anyhow!("failed to encode text: {error}"))?;
        Ok(encoding.get_ids().to_vec())
    }
}

#[cfg(test)]
#[path = "../tests/tokenizer/mod.rs"]
mod tests;
