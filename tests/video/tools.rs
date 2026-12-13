// SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use super::Tools;

#[test]
#[ignore = "requires FFmpeg, FFprobe, and the local demo clip"]
fn samples_the_portrait_demo_in_memory() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tools = Tools::detect()?;
    let clip = tools.read(&root.join("demo/Space.mp4"))?;
    assert_eq!(clip.frames.len(), 16);
    assert!(
        clip.frames
            .iter()
            .all(|frame| frame.dimensions() == (140, 224))
    );
    assert_ne!(clip.frames.first(), clip.frames.last());
    assert!((18_000..19_000).contains(&clip.duration_ms));
    assert!(tools.read(&root.join("Cargo.toml")).is_err());
    Ok(())
}
