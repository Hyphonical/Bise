// SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;
use std::time::Instant;

use burn::tensor::Device;
use burn::tensor::wgpu::wgpu::DeviceType;

use super::TextEncoder;

// ── Helpers ──────────────────────────────────────────────────────────────────
fn gpu_device() -> anyhow::Result<(Device, String)> {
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

#[test]
fn missing_text_weights_are_reported() {
    let result = TextEncoder::load(
        Path::new("missing-text.bpk"),
        Path::new("missing-tokenizer.json"),
        &Device::flex(),
    );
    assert!(result.is_err());
}

#[test]
#[ignore = "requires local model weights and a working GPU"]
fn gpu_matches_cpu_for_text() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("model");
    let weights = root.join("text.bpk");
    let tokenizer = root.join("tokenizer.json");
    let (gpu, name) = gpu_device()?;
    eprintln!("GPU: {name}");

    let mut cpu_model = TextEncoder::load(&weights, &tokenizer, &Device::flex())?;
    assert!(cpu_model.encode("  ").is_err());
    let start = Instant::now();
    let cpu = cpu_model.encode("a dog on a beach")?;
    eprintln!("CPU first: {:?}", start.elapsed());
    let start = Instant::now();
    let cpu_second = cpu_model.encode("a cat in a garden")?;
    eprintln!("CPU second: {:?}", start.elapsed());
    drop(cpu_model);

    let mut gpu_model = TextEncoder::load(&weights, &tokenizer, &gpu)?;
    let start = Instant::now();
    let output = gpu_model.encode("a dog on a beach")?;
    eprintln!("GPU first: {:?}", start.elapsed());
    let start = Instant::now();
    let output_second = gpu_model.encode("a cat in a garden")?;
    eprintln!("GPU second: {:?}", start.elapsed());

    for (cpu, gpu) in [(&cpu, &output), (&cpu_second, &output_second)] {
        let similarity: f32 = cpu.iter().zip(gpu).map(|(a, b)| a * b).sum();
        eprintln!("CPU/GPU cosine similarity: {similarity}");
        assert_eq!(gpu.len(), 1024);
        assert!(similarity > 0.999, "CPU/GPU similarity: {similarity}");
    }
    Ok(())
}
