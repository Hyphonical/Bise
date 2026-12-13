// SPDX-License-Identifier: AGPL-3.0-only
//! Decode and prepare images for the vision encoder.

use std::io::Cursor;

use anyhow::Context;
use anyhow::ensure;
use image::ImageFormat;
use image::ImageReader;
use image::RgbImage;
use image::imageops::FilterType;

// ── Constants ────────────────────────────────────────────────────────────────
const GRID: u32 = 28;
const MAX_SIDE: u32 = 672;
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
pub(crate) struct Image {
    pub pixels: Vec<f32>,
    pub width:  usize,
    pub height: usize,
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn load_bytes(bytes: &[u8], format: ImageFormat) -> anyhow::Result<Image> {
    let decoded = ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .context("decoding image")?;

    let resized = resize(decoded.into_rgb8()).context("resizing image")?;
    normalize(&resized).context("preparing image pixels")
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn resize(image: RgbImage) -> anyhow::Result<RgbImage> {
    let (width, height) = image.dimensions();
    ensure!(width > 0 && height > 0, "image has zero dimensions");

    let longest = width.max(height);
    if longest <= MAX_SIDE {
        return Ok(image);
    }

    let longest = u64::from(longest);
    let scale = |side: u32| {
        let rounded = (u64::from(side) * u64::from(MAX_SIDE) + longest / 2) / longest;
        u32::try_from(rounded.max(1)).context("scaled dimension is out of range")
    };
    Ok(image::imageops::resize(
        &image,
        scale(width)?,
        scale(height)?,
        FilterType::Triangle,
    ))
}

pub(crate) fn normalize(image: &RgbImage) -> anyhow::Result<Image> {
    let round_up = |size: u32| -> anyhow::Result<u32> {
        let blocks = size.checked_add(GRID - 1).context("image is too large")? / GRID;
        blocks.checked_mul(GRID).context("image is too large")
    };

    let (content_width, content_height) = image.dimensions();
    let width = round_up(content_width)?;
    let height = round_up(content_height)?;
    let offset_x = (width - content_width) / 2;
    let offset_y = (height - content_height) / 2;

    let width = usize::try_from(width)?;
    let height = usize::try_from(height)?;
    let plane = width.checked_mul(height).context("image is too large")?;
    // Zero after normalization is the model's mean color.
    let mut pixels = vec![0.0; plane.checked_mul(3).context("image is too large")?];

    for (x, y, pixel) in image.enumerate_pixels() {
        let index = usize::try_from(y + offset_y)? * width + usize::try_from(x + offset_x)?;
        for channel in 0..3 {
            pixels[channel * plane + index] =
                (f32::from(pixel[channel]) / 255.0 - MEAN[channel]) / STD[channel];
        }
    }

    Ok(Image {
        pixels,
        width,
        height,
    })
}
