// SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use burn::tensor::Device;

use super::image::Image;
use super::vision::VisionModel;

#[test]
#[ignore = "requires local model weights"]
fn image_model_produces_finite_embedding() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut model = VisionModel::load(&root.join("model/vision.bpk"), &Device::flex());
    let image = Image {
        pixels: vec![0.0; 3 * 28 * 28],
        width: 28,
        height: 28,
    };
    let embedding = model.encode(image)?;
    assert_eq!(embedding.len(), 1024);
    assert!(embedding.iter().all(|value| value.is_finite()));
    Ok(())
}
